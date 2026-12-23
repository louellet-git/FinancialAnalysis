//! The command `fa trade base-sleeve`: the table of section 4 of the registered design
//! `trading/research/2026-12-23-base-sleeve-design.md` (ticket `T-20261223-base-sleeve`).
//!
//! A mix of a share w in the market and 1 - w in bills, traded back to w when it is out of the band. It is a
//! measurement of a fixed rule, not a strategy test: it has no trial and no option price. It sends no order.
//! The band, the cost, the check day and the list of w are frozen by the design (condition A).

use super::calendar::{civil_from_days, days_from_civil, iso, Date};
use super::data::read_series;
use crate::portfolio::french::{newest_zip, parse_monthly, unzip_first};
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

/// Trade back only if the market share is more than this far from w.
pub const BAND: f64 = 0.05;
/// Cost of a trade, as a part of the traded value.
pub const COST: f64 = 0.001;
/// The shares of the design, in percent, the largest first.
pub const SHARES: [u32; 7] = [100, 90, 80, 70, 60, 50, 40];
/// Float tolerance of the two comparisons with a limit (the band and L).
const EPS: f64 = 1e-12;

/// The French months of the registered run (`YYYYMM`).
const FRENCH_FIRST: i64 = 196_307;
const FRENCH_LAST: i64 = 202_609;
/// The stress line.
const STRESS_FIRST: i64 = 192_601;
const STRESS_LAST: i64 = 196_212;
/// The first month of TB3MS. Before it the bill rate of the stress line is 0.
const TB3MS_FIRST: i64 = 193_401;

const FRENCH_PREFIX: &str = "F-F_Research_Data_5_Factors_2x3_CSV";
const FRENCH_COLUMNS: [&str; 6] = ["Mkt-RF", "SMB", "HML", "RMW", "CMA", "RF"];

pub const USAGE: &str = "\
fa trade base-sleeve - the table of the base sleeve (a fixed share in the market, the rest in bills)

USAGE:
  fa trade base-sleeve --max-fall L [--cache DIR]

  --max-fall L  necessary: the largest fall from the peak that the owner accepts, in percent (35 is 35%).
                The command reads no data without it.
  --cache DIR   the data folder with macro/french, macro/shiller, macro/fred and trading (default data/raw)

The rule is in trading/research/2026-12-23-base-sleeve-design.md. No order is sent.";

/// How a series counts time.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Freq {
    Monthly,
    Daily,
}

impl Freq {
    fn per_year(self) -> f64 {
        match self {
            Freq::Monthly => 12.0,
            Freq::Daily => 252.0,
        }
    }

    /// Periods in 12 months.
    fn window(self) -> usize {
        match self {
            Freq::Monthly => 12,
            Freq::Daily => 252,
        }
    }
}

/// Points 0..=n with a date each, and the n returns between them.
#[derive(Debug, Clone)]
pub struct Series {
    pub freq: Freq,
    pub dates: Vec<Date>,
    pub market: Vec<f64>,
    pub bill: Vec<f64>,
}

impl Series {
    /// Is point `i` a check day? Daily: the first trading day of a month. Monthly: each month end but the last is
    /// the start of a month that has a return (the start point 0 is the start allocation, not a check).
    fn is_check(&self, i: usize) -> bool {
        match self.freq {
            Freq::Monthly => i > 0 && i + 1 < self.dates.len(),
            Freq::Daily => i > 0 && month_of(self.dates[i]) != month_of(self.dates[i - 1]),
        }
    }

    fn label(&self, i: usize) -> String {
        let s = iso(self.dates[i]);
        match self.freq {
            Freq::Monthly => s[..7].to_string(),
            Freq::Daily => s,
        }
    }

    /// Months from point `a` to point `b`.
    fn months(&self, a: usize, b: usize) -> f64 {
        match self.freq {
            Freq::Monthly => (b - a) as f64,
            Freq::Daily => (self.dates[b] - self.dates[a]) as f64 / (365.25 / 12.0),
        }
    }

    fn years(&self) -> f64 {
        match self.freq {
            Freq::Monthly => self.market.len() as f64 / 12.0,
            Freq::Daily => (self.dates[self.dates.len() - 1] - self.dates[0]) as f64 / 365.25,
        }
    }
}

/// The value of the mix at each point, from a capital of 1 before the start allocation, and the number of trades
/// (the start allocation is the first one). A check and its trade use the value at the same point.
pub fn simulate(s: &Series, w: f64) -> (Vec<f64>, usize) {
    let start = 1.0 - COST * w;
    let (mut stock, mut bills) = (w * start, (1.0 - w) * start);
    let mut trades = 1;
    let mut wealth = vec![start];
    for i in 1..s.dates.len() {
        stock *= 1.0 + s.market[i - 1];
        bills *= 1.0 + s.bill[i - 1];
        let mut value = stock + bills;
        if s.is_check(i) && (stock / value - w).abs() > BAND + EPS {
            value -= COST * (stock - w * value).abs();
            stock = w * value;
            bills = value - stock;
            trades += 1;
        }
        wealth.push(value);
    }
    (wealth, trades)
}

#[derive(Debug, Clone, PartialEq)]
pub struct Stats {
    pub annual: f64,
    pub vol: f64,
    /// The largest fall from a peak, as a positive part (0.25 is 25%).
    pub fall: f64,
    pub peak: usize,
    pub trough: usize,
    /// The first point after the trough that is back at the peak value.
    pub recovered: Option<usize>,
    /// The longest time below a peak, in months, and whether that time has not ended at the last point.
    pub longest_months: f64,
    pub longest_open: bool,
    pub worst_12m: Option<f64>,
    pub trades: usize,
}

pub fn stats(s: &Series, w: f64) -> Stats {
    let (v, trades) = simulate(s, w);
    let rets: Vec<f64> = v.windows(2).map(|p| p[1] / p[0] - 1.0).collect();
    let mean = rets.iter().sum::<f64>() / rets.len() as f64;
    let var = rets.iter().map(|r| (r - mean).powi(2)).sum::<f64>() / (rets.len() as f64 - 1.0);
    let (mut at, mut fall, mut peak, mut trough) = (0, 0.0, 0, 0);
    let (mut longest, mut longest_open) = (0.0_f64, false);
    for i in 1..v.len() {
        if v[i] >= v[at] {
            if i > at + 1 && s.months(at, i) > longest {
                longest = s.months(at, i);
            }
            at = i;
        } else if 1.0 - v[i] / v[at] > fall {
            (fall, peak, trough) = (1.0 - v[i] / v[at], at, i);
        }
    }
    let last = v.len() - 1;
    if at < last && s.months(at, last) > longest {
        (longest, longest_open) = (s.months(at, last), true);
    }
    let recovered = (fall > 0.0).then(|| (trough + 1..v.len()).find(|&i| v[i] >= v[peak])).flatten();
    let k = s.freq.window();
    let worst_12m = (k..v.len()).map(|i| v[i] / v[i - k] - 1.0).min_by(f64::total_cmp);
    Stats {
        annual: v[last].powf(1.0 / s.years()) - 1.0,
        vol: var.sqrt() * s.freq.per_year().sqrt(),
        fall,
        peak,
        trough,
        recovered,
        longest_months: longest,
        longest_open,
        worst_12m,
        trades,
    }
}

/// The largest share whose largest fall is not larger than `l` on BOTH series. The falls are in the order of `SHARES`.
/// The stress line is not an input of this function.
pub fn choose(l: f64, falls_1: &[f64], falls_2: &[f64]) -> Option<u32> {
    SHARES.iter().zip(falls_1.iter().zip(falls_2)).filter(|(_, (a, b))| **a <= l + EPS && **b <= l + EPS).map(|(w, _)| *w).max()
}

fn month_of(d: Date) -> i64 {
    let (y, m, _) = civil_from_days(d);
    i64::from(y) * 100 + i64::from(m)
}

fn next_month(m: i64) -> i64 {
    if m % 100 == 12 {
        m + 89
    } else {
        m + 1
    }
}

fn prev_month(m: i64) -> i64 {
    if m % 100 == 1 {
        m - 89
    } else {
        m - 1
    }
}

fn first_day(m: i64) -> Date {
    days_from_civil((m / 100) as i32, (m % 100) as u32, 1)
}

fn month_text(m: i64) -> String {
    format!("{:04}-{:02}", m / 100, m % 100)
}

/// Each month from `first` to `last`.
fn months(first: i64, last: i64) -> impl Iterator<Item = i64> {
    std::iter::successors(Some(first), |m| Some(next_month(*m))).take_while(move |m| *m <= last)
}

/// The month ends of `first..=last`, with the month end before `first` as point 0.
fn month_ends(first: i64, last: i64) -> Vec<Date> {
    months(first, next_month(last)).map(|m| first_day(m) - 1).collect()
}

fn read_text(path: &Path) -> Result<String, String> {
    std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))
}

/// Series 1 and the bill returns of each month of the French file (series 2 uses them).
pub fn load_french(cache: &Path) -> Result<(Series, BTreeMap<i64, f64>), String> {
    let path = newest_zip(&cache.join("macro/french"), FRENCH_PREFIX)?;
    let bytes = std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let (_, csv) = unzip_first(&bytes).map_err(|e| format!("{}: {e}", path.display()))?;
    let rows = parse_monthly(&String::from_utf8_lossy(&csv), &FRENCH_COLUMNS).map_err(|e| format!("{}: {e}", path.display()))?;
    let table: BTreeMap<i64, (f64, f64)> = rows.iter().map(|(m, v)| (*m, (v[0] + v[5], v[5]))).collect();
    let (mut market, mut bill) = (Vec::new(), Vec::new());
    for m in months(FRENCH_FIRST, FRENCH_LAST) {
        let (r, rf) = table.get(&m).ok_or_else(|| format!("{}: the month {} is missing", path.display(), month_text(m)))?;
        market.push(*r);
        bill.push(*rf);
    }
    let rf = table.into_iter().map(|(m, v)| (m, v.1)).collect();
    Ok((Series { freq: Freq::Monthly, dates: month_ends(FRENCH_FIRST, FRENCH_LAST), market, bill }, rf))
}

/// The bill return from the close of `from` to the close of `to`: each calendar day gets its part of the monthly
/// rate of its month, so a full month compounds to the rate of the month. After the last month of `rf`, the last value.
pub fn bill_between(rf: &BTreeMap<i64, f64>, from: Date, to: Date) -> Result<f64, String> {
    let (&last, &last_rate) = rf.iter().next_back().ok_or("no bill rate")?;
    let mut growth = 1.0;
    for d in from + 1..=to {
        let m = month_of(d);
        let rate = if m > last { last_rate } else { *rf.get(&m).ok_or_else(|| format!("no bill rate for the month {}", month_text(m)))? };
        let days = first_day(next_month(m)) - first_day(m);
        growth *= (1.0 + rate).powf(1.0 / f64::from(days));
    }
    Ok(growth - 1.0)
}

/// Series 2: the daily closes of SPY (price only, no dividends).
pub fn load_spy(cache: &Path, rf: &BTreeMap<i64, f64>) -> Result<Series, String> {
    let path = cache.join("trading/SPY_1d.csv");
    let file = read_series(&path)?;
    let (dates, close) = (file.date, file.px.close);
    if dates.len() < 3 {
        return Err(format!("{}: fewer than 3 closes", path.display()));
    }
    if let Some(i) = close.iter().position(|c| !(c.is_finite() && *c > 0.0)) {
        return Err(format!("{}: no good close on {}", path.display(), iso(dates[i])));
    }
    let (mut market, mut bill) = (Vec::new(), Vec::new());
    for i in 1..dates.len() {
        let (a, b) = (dates[i - 1], dates[i]);
        if b <= a {
            return Err(format!("{}: the dates are not in order at {}", path.display(), iso(b)));
        }
        if month_of(b) != month_of(a) && month_of(b) != next_month(month_of(a)) {
            return Err(format!("{}: a month is missing between {} and {}", path.display(), iso(a), iso(b)));
        }
        market.push(close[i] / close[i - 1] - 1.0);
        bill.push(bill_between(rf, a, b)?);
    }
    Ok(Series { freq: Freq::Daily, dates, market, bill })
}

/// Series 3, the stress line: the Shiller monthly mean price plus one twelfth of the annual dividend rate; bills
/// from TB3MS (rate / 12) from 1934, 0 before it (the store has no bill rate for 1926 to 1933).
pub fn load_stress(cache: &Path) -> Result<Series, String> {
    let path = cache.join("macro/shiller/shiller_monthly.csv");
    let obs = crate::dcf::market::read_shiller(&read_text(&path)?, "shiller_monthly.csv").map_err(|e| e.to_string())?;
    let shiller: BTreeMap<i64, (f64, Option<f64>)> = obs.iter().map(|o| (i64::from(o.year) * 100 + i64::from(o.month), (o.price, o.dividend))).collect();
    let tb_path = cache.join("macro/fred/TB3MS.csv");
    let mut tb: BTreeMap<i64, f64> = BTreeMap::new();
    for line in read_text(&tb_path)?.lines().skip(1) {
        let bad = || format!("{}: bad line '{line}'", tb_path.display());
        let (date, value) = line.split_once(',').ok_or_else(bad)?;
        let d = super::calendar::parse_iso(date).ok_or_else(bad)?;
        tb.insert(month_of(d), value.trim().parse::<f64>().map_err(|_| bad())?);
    }
    let row = |m: i64| shiller.get(&m).ok_or_else(|| format!("shiller_monthly.csv: the month {} is missing", month_text(m)));
    let (mut market, mut bill) = (Vec::new(), Vec::new());
    for m in months(STRESS_FIRST, STRESS_LAST) {
        let (price, dividend) = *row(m)?;
        let dividend = dividend.ok_or_else(|| format!("shiller_monthly.csv: no dividend in {}", month_text(m)))?;
        market.push((price + dividend / 12.0) / row(prev_month(m))?.0 - 1.0);
        bill.push(if m < TB3MS_FIRST { 0.0 } else { tb.get(&m).ok_or_else(|| format!("TB3MS: the month {} is missing", month_text(m)))? / 1200.0 });
    }
    Ok(Series { freq: Freq::Monthly, dates: month_ends(STRESS_FIRST, STRESS_LAST), market, bill })
}

fn pct(x: f64) -> String {
    format!("{:.1}%", 100.0 * x)
}

const NAMES: [&str; 3] = [
    "Series 1: French US market (Mkt-RF + RF) and RF, monthly",
    "Series 2: SPY daily closes, price only (no dividends, so the fall is a little too large); bills: the French monthly RF of the month spread over its calendar days, the last value after the last RF month",
    "Series 3, stress line: Shiller monthly mean price and dividend (monthly means show falls that are too small); bills: FRED TB3MS / 12 from 1934-01, 0% for 1926 to 1933 (no bill rate in the store)",
];

/// The page: one table for each series, then the choice. `l` is a part (0.35 is 35%).
pub fn report(series: &[Series; 3], l: f64) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "Base sleeve table. Measurement of a fixed mix, no options, no order. L = {}.", pct(l));
    let _ = writeln!(
        out,
        "Rule: check on the first trading day of a month (monthly data: each month start); trade back to w if the market share is more than {:.0} points away; cost {:.2}% of the traded value, the start allocation too. No fund fee and no tax.",
        100.0 * BAND,
        100.0 * COST
    );
    let _ = writeln!(out, "Cost vs 100%: the return a year at 100% minus the return at w. Trades include the start allocation.");
    let all: Vec<Vec<Stats>> = series.iter().map(|s| SHARES.iter().map(|w| stats(s, f64::from(*w) / 100.0)).collect()).collect();
    for ((name, s), rows) in NAMES.iter().zip(series).zip(&all) {
        let last = s.dates.len() - 1;
        // a monthly series starts at the month end before its first return
        let first = if s.freq == Freq::Monthly { iso(s.dates[0] + 1)[..7].to_string() } else { s.label(0) };
        let _ = writeln!(out, "\n{name}\n{first} to {}, {} returns", s.label(last), last);
        let _ = writeln!(out, "| w | return a year | volatility | largest fall | peak | trough | back at peak | longest below peak, months | worst 12 months | trades | cost vs 100% |");
        let _ = writeln!(out, "|---|---|---|---|---|---|---|---|---|---|---|");
        for (w, r) in SHARES.iter().zip(rows) {
            let date = |i: usize| if r.fall > 0.0 { s.label(i) } else { "-".into() };
            let back = r.recovered.map(|i| s.label(i)).unwrap_or_else(|| if r.fall > 0.0 { "not yet".into() } else { "-".into() });
            let _ = writeln!(
                out,
                "| {w}% | {} | {} | {} | {} | {} | {back} | {:.0}{} | {} | {} | {} |",
                pct(r.annual),
                pct(r.vol),
                pct(r.fall),
                date(r.peak),
                date(r.trough),
                r.longest_months,
                if r.longest_open { " (not ended)" } else { "" },
                r.worst_12m.map(pct).unwrap_or_else(|| "-".into()),
                r.trades,
                pct(rows[0].annual - r.annual),
            );
        }
    }
    let falls = |k: usize| all[k].iter().map(|r| r.fall).collect::<Vec<_>>();
    out.push('\n');
    match choose(l, &falls(0), &falls(1)) {
        Some(w) => {
            let i = SHARES.iter().position(|x| *x == w).unwrap_or(0);
            let _ = writeln!(out, "Chosen w = {w}%: the largest w whose largest fall is not larger than L = {} on both series 1 and series 2.", pct(l));
            for (k, rows) in all.iter().enumerate().take(2) {
                let _ = writeln!(out, "Series {}: largest fall {}; cost of the risk control {} a year.", k + 1, pct(rows[i].fall), pct(rows[0].annual - rows[i].annual));
            }
            let _ = writeln!(out, "Stress line (does not choose w): largest fall {} at w = {w}%, L = {}: the past gives no upper limit.", pct(all[2][i].fall), pct(l));
        }
        None => {
            let _ = writeln!(out, "No w from 40% to 100% meets L = {} on both series 1 and series 2. No share is chosen.", pct(l));
        }
    }
    out
}

/// L as a part and the data folder. A value below 1 is refused, so that 0.35 is not read as 0.35%.
fn parse_args(repo: &Path, args: &[String]) -> Result<(f64, PathBuf), String> {
    let (mut l, mut cache) = (None, repo.join("data/raw"));
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--max-fall" => {
                let v = it.next().ok_or("--max-fall needs a value")?;
                let x: f64 = v.parse().map_err(|_| format!("bad number for --max-fall: '{v}'"))?;
                if !(1.0..100.0).contains(&x) {
                    return Err(format!("--max-fall is in percent, from 1 to below 100 (35 is 35%), not '{v}'"));
                }
                l = Some(x / 100.0);
            }
            "--cache" => cache = PathBuf::from(it.next().ok_or("--cache needs a folder")?),
            other => return Err(format!("unknown option '{other}'")),
        }
    }
    let l = l.ok_or("--max-fall L is necessary: the owner gives L before the run (design, condition D)")?;
    Ok((l, cache))
}

fn load(cache: &Path) -> Result<[Series; 3], String> {
    let (french, rf) = load_french(cache)?;
    Ok([french, load_spy(cache, &rf)?, load_stress(cache)?])
}

pub fn command(repo: &Path, args: &[String]) -> Result<i32, String> {
    if args.iter().any(|a| a == "--help" || a == "-h") {
        println!("{USAGE}");
        return Ok(0);
    }
    let (l, cache) = parse_args(repo, args)?;
    print!("{}", report(&load(&cache)?, l));
    Ok(0)
}

#[cfg(test)]
#[path = "base_sleeve_tests.rs"]
mod tests;
