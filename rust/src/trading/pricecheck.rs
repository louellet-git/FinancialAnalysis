//! `fa trade pricecheck`: the gap between the model price of the option bots and the close of an Alpaca
//! historical option bar.
//!
//! WHAT THIS IS. The bar is a daily bar of the Alpaca option data of our plan. The plan has the
//! indicative feed, so the bar is probably indicative and not an OPRA trade (`docs/DATA-SOURCES.md`, "Alpaca
//! paper trading", "Options"). The close of a bar is the last trade of the day, not a quote: in a thin contract
//! it can be old. So the result is "the gap between our model price and the Alpaca bar close". It is not the gap
//! to the market. No past bid and ask exist.
//!
//! The bars are read at run time into a local cache (`<repo>/data/local/alpaca_option_bars/`, git ignores
//! `data/`). Nothing of them goes into git, the store, or a test (tests use invented values). A day with no bar is
//! a day with no trade: it is NOT priced and it is NOT a fill (a missing day is not a model price).
//!
//! Sample (`--fetch`): for each week, 10 cells of (call or put) x (moneyness K/S 0.85 to 1.05) x (calendar days
//! to expiry 1 to 45), chosen by a seeded shuffle; for each cell one target contract and its two neighbour strikes
//! (the contract list is not read: a symbol with no bar is a contract with no trade or no listing). The bars of the
//! sample week are read, up to 100 symbols in a request, with a pause of 0.7 s (about 85 requests a minute).

use super::calendar::{civil_from_days, days_from_civil, is_session, iso, next_listed_expiry, parse_iso, session_count, weekday, Date};
use super::data::{load_market, Interval, MarketData, Store};
use super::pricing::{bs_price, dividend_yield, set_atm_mult, set_price_knobs, year_fraction, SyntheticPricer, VolSnapshot, CLOSE_MINUTE};
use crate::market::alpaca::{Bar, Client, Keys};
use crate::market::keys::read_key;
use crate::market::members_cli::{guard_not_store, local_dir};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

pub const USAGE: &str = "\
fa trade pricecheck - the gap between the model price of the option bots and the Alpaca historical bar close

USAGE:
  fa trade pricecheck --from D --to D [--cache DIR] [--underlying SPY|QQQ] [--min-volume N] [--min-price P]
                      [--skew-mult X] [--atm-mult X]
  fa trade pricecheck --fetch --from D --to D [--cache DIR] [--per-week N] [--seed N]

  --from, --to      first and last day, YYYY-MM-DD (the Alpaca option history starts in February 2024)
  --cache DIR       the local cache (default: data/local/alpaca_option_bars in the repository; not in the clone of the data store)
  --fetch           read the Alpaca bars into the cache (the keys APCA_API_KEY_ID and APCA_API_SECRET_KEY; the secret
                    can be set by a proxy). Without --fetch the command reads the cache only and makes no request.
  --per-week N      cells of the sample for each week (default 10)
  --min-volume N    drop a bar with a volume below N contracts (default 10): a thin close can be old
  --min-price P     drop a bar with a close below P dollars (default 0.10): a tick of noise
  --skew-mult X     the skew knob of the pricer (default 1; 0 is a flat smile)
  --atm-mult X      a further multiplier of the ATM volatility, on top of the scale of the symbol (SPY 0.95, QQQ 1.03; default 1)

The bars are daily bars of the Alpaca option data of our plan (the feed is probably indicative, not OPRA). The close
is the last trade of the day, not a quote. The result is the gap between our model price and the Alpaca bar
close, not the gap to the market. The bot data are the files of `fa trade fetch`.";

/// Moneyness K/S edges and calendar-day edges of the sample and of the report rows.
const MONEY_BANDS: [(f64, f64); 4] = [(0.85, 0.90), (0.90, 0.95), (0.95, 1.00), (1.00, 1.05)];
const DTE_BANDS: [(i64, i64); 3] = [(1, 5), (6, 15), (16, 45)];
/// The report rows: K/S edges of 0.85 to 1.05 and days to expiry 1 to 45.
const REPORT_MONEY: [(f64, f64); 5] = [(0.85, 0.90), (0.90, 0.95), (0.95, 0.98), (0.98, 1.02), (1.02, 1.05)];
const REPORT_DTE: [(i64, i64); 4] = [(1, 2), (3, 7), (8, 21), (22, 45)];
/// Stress windows (the bars of these days are also in the rows above).
const STRESS: [(&str, &str, &str); 2] = [("stress Aug 2024", "2024-07-29", "2024-08-16"), ("stress Apr 2025", "2025-04-02", "2025-04-25")];
const PAUSE_SECONDS: f64 = 0.7;

#[derive(Debug, Clone, PartialEq)]
pub struct Options {
    pub from: String,
    pub to: String,
    pub cache: Option<PathBuf>,
    pub fetch: bool,
    pub underlying: String,
    pub per_week: usize,
    pub seed: u64,
    pub min_volume: f64,
    pub min_price: f64,
    pub skew_mult: f64,
    pub atm_mult: Option<f64>,
}

fn parse_args(args: &[String]) -> Result<Options, String> {
    let mut o = Options { from: String::new(), to: String::new(), cache: None, fetch: false, underlying: "SPY".into(), per_week: 10, seed: 7, min_volume: 10.0, min_price: 0.10, skew_mult: 1.0, atm_mult: None };
    let mut it = args.iter();
    let num = |name: &str, v: Option<&String>| -> Result<f64, String> { v.ok_or(format!("{name} needs a number"))?.parse::<f64>().map_err(|_| format!("{name} needs a number")) };
    while let Some(a) = it.next() {
        match a.as_str() {
            "--from" => o.from = it.next().ok_or("--from needs a date")?.clone(),
            "--to" => o.to = it.next().ok_or("--to needs a date")?.clone(),
            "--cache" => o.cache = Some(PathBuf::from(it.next().ok_or("--cache needs a directory")?)),
            "--fetch" => o.fetch = true,
            "--underlying" => o.underlying = it.next().ok_or("--underlying needs SPY or QQQ")?.to_uppercase(),
            "--per-week" => o.per_week = num(a, it.next())? as usize,
            "--seed" => o.seed = num(a, it.next())? as u64,
            "--min-volume" => o.min_volume = num(a, it.next())?,
            "--min-price" => o.min_price = num(a, it.next())?,
            "--skew-mult" => o.skew_mult = num(a, it.next())?,
            "--atm-mult" => o.atm_mult = Some(num(a, it.next())?),
            other => return Err(format!("unknown option {other}")),
        }
    }
    if parse_iso(&o.from).is_none() || parse_iso(&o.to).is_none() {
        return Err("--from and --to need dates, YYYY-MM-DD".into());
    }
    if o.from > o.to {
        return Err("--from is after --to".into());
    }
    if !matches!(o.underlying.as_str(), "SPY" | "QQQ") {
        return Err("--underlying must be SPY or QQQ (the bot symbols)".into());
    }
    if o.per_week == 0 || o.per_week > MONEY_BANDS.len() * DTE_BANDS.len() * 2 {
        return Err(format!("--per-week must be 1 to {}", MONEY_BANDS.len() * DTE_BANDS.len() * 2));
    }
    Ok(o)
}

// ------------------------------------------------------------------ OCC symbols and the cache

/// `SPY240301C00500000`.
pub fn occ_symbol(underlying: &str, expiry: Date, call: bool, strike: f64) -> String {
    let (y, m, d) = civil_from_days(expiry);
    format!("{underlying}{:02}{m:02}{d:02}{}{:08}", y % 100, if call { 'C' } else { 'P' }, (strike * 1000.0).round() as i64)
}

/// (expiry, call, strike) of an OCC symbol with a root of `underlying`.
pub fn parse_occ(underlying: &str, symbol: &str) -> Option<(Date, bool, f64)> {
    let rest = symbol.strip_prefix(underlying)?;
    if rest.len() != 15 || !rest.is_ascii() {
        return None;
    }
    let yy: i32 = rest[0..2].parse().ok()?;
    let m: u32 = rest[2..4].parse().ok()?;
    let d: u32 = rest[4..6].parse().ok()?;
    let call = match &rest[6..7] {
        "C" => true,
        "P" => false,
        _ => return None,
    };
    let strike: f64 = rest[7..15].parse::<f64>().ok()? / 1000.0;
    Some((days_from_civil(2000 + yy, m, d), call, strike))
}

/// One contract of the sample: the week it was drawn for, and the last day of the bar window.
#[derive(Debug, Clone, PartialEq)]
pub struct Sampled {
    pub symbol: String,
    pub sample: Date,
    pub window_end: Date,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BarRow {
    pub symbol: String,
    pub date: Date,
    pub close: f64,
    pub volume: f64,
}

fn paths(cache: &Path, underlying: &str) -> (PathBuf, PathBuf) {
    (cache.join(format!("{underlying}_sample.csv")), cache.join(format!("{underlying}_bars.csv")))
}

fn read_sample(path: &Path) -> Vec<Sampled> {
    let Ok(text) = std::fs::read_to_string(path) else { return Vec::new() };
    text.lines()
        .skip(1)
        .filter_map(|l| {
            let c: Vec<&str> = l.split(',').collect();
            Some(Sampled { symbol: c.first()?.to_string(), sample: parse_iso(c.get(1)?)?, window_end: parse_iso(c.get(2)?)? })
        })
        .collect()
}

pub(crate) fn read_bars(path: &Path) -> Vec<BarRow> {
    let Ok(text) = std::fs::read_to_string(path) else { return Vec::new() };
    let mut seen = BTreeSet::new();
    text.lines()
        .skip(1)
        .filter_map(|l| {
            let c: Vec<&str> = l.split(',').collect();
            let r = BarRow { symbol: c.first()?.to_string(), date: parse_iso(c.get(1)?)?, close: c.get(2)?.parse().ok()?, volume: c.get(3)?.parse().ok()? };
            seen.insert((r.symbol.clone(), r.date)).then_some(r)
        })
        .collect()
}

pub(crate) fn append(path: &Path, header: &str, lines: &[String]) -> Result<(), String> {
    use std::io::Write;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    let new = !path.exists();
    let mut f = std::fs::OpenOptions::new().create(true).append(true).open(path).map_err(|e| format!("{}: {e}", path.display()))?;
    if new {
        writeln!(f, "{header}").map_err(|e| e.to_string())?;
    }
    for l in lines {
        writeln!(f, "{l}").map_err(|e| e.to_string())?;
    }
    Ok(())
}

// ------------------------------------------------------------------ the sample

/// A seeded generator (xorshift64*), so the sample of a week is the same each time.
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Rng {
        Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }
    pub fn next_u64(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
    pub fn unit(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / (1u64 << 53) as f64
    }
    pub fn below(&mut self, n: usize) -> usize {
        (self.next_u64() % n as u64) as usize
    }
}

/// The candidate symbols of one week: `per_week` cells, one target contract and its two neighbour strikes for each.
pub fn week_candidates(underlying: &str, sample: Date, spot: f64, per_week: usize, seed: u64) -> Vec<String> {
    let mut rng = Rng::new(seed ^ (sample as u64).wrapping_mul(2_654_435_761));
    let mut cells: Vec<(bool, usize, usize)> = Vec::new();
    for call in [true, false] {
        for m in 0..MONEY_BANDS.len() {
            for d in 0..DTE_BANDS.len() {
                cells.push((call, m, d));
            }
        }
    }
    for i in (1..cells.len()).rev() {
        cells.swap(i, rng.below(i + 1));
    }
    let mut out: Vec<String> = Vec::new();
    for &(call, m, d) in cells.iter().take(per_week) {
        let (lo, hi) = MONEY_BANDS[m];
        let target = ((lo + (hi - lo) * rng.unit()) * spot).round();
        let (dl, dh) = DTE_BANDS[d];
        let dte = dl + rng.below((dh - dl + 1) as usize) as i64;
        let expiry = next_listed_expiry(sample + dte as i32);
        for k in [target - 1.0, target, target + 1.0] {
            if k >= 1.0 {
                let s = occ_symbol(underlying, expiry, call, k);
                if !out.contains(&s) {
                    out.push(s);
                }
            }
        }
    }
    out
}

/// The weeks of `[from, to]`: (first session, last session) of each Monday-to-Sunday week that has a session in the window.
pub fn weeks(from: Date, to: Date) -> Vec<(Date, Date)> {
    let mut out = Vec::new();
    let mut monday = from - weekday(from) as i32;
    while monday <= to {
        let days: Vec<Date> = (monday..monday + 7).filter(|&d| d >= from && d <= to && is_session(d)).collect();
        if let (Some(&a), Some(&b)) = (days.first(), days.last()) {
            out.push((a, b));
        }
        monday += 7;
    }
    out
}

fn spot_on(md: &MarketData, date: Date) -> Option<f64> {
    md.date.binary_search(&date).ok().map(|i| md.bars[0].close[i])
}

fn fetch(repo: &Path, store: &Store, o: &Options, cache: &Path) -> Result<(), String> {
    guard_not_store(cache)?;
    let Some(id) = read_key(repo, "APCA_API_KEY_ID") else { return Err("no APCA_API_KEY_ID: --fetch needs the Alpaca key".into()) };
    // The secret key can be set by a proxy that adds it to the request: a placeholder keeps the header.
    let secret = read_key(repo, "APCA_API_SECRET_KEY").unwrap_or_else(|| "set-by-proxy".into());
    let keys = Keys { id, secret };
    let get: crate::market::price_source::Get = {
        let k = keys.clone();
        Box::new(move |url| {
            let h = [("APCA-API-KEY-ID", k.id.as_str()), ("APCA-API-SECRET-KEY", k.secret.as_str())];
            crate::hostnet::get_api(url, &h, PAUSE_SECONDS).map_err(|e| k.scrub(&e))
        })
    };
    let client = Client::new(keys, get);
    let u: &'static str = if o.underlying == "SPY" { "SPY" } else { "QQQ" };
    let (from, to) = (parse_iso(&o.from).unwrap_or(0), parse_iso(&o.to).unwrap_or(0));
    let md = load_market(store, &[u], Interval::Daily, Some(from - 7), Some(to))?;
    let (sample_path, bars_path) = paths(cache, u);
    let done: BTreeSet<Date> = read_sample(&sample_path).iter().map(|s| s.sample).collect();
    let (mut weeks_done, mut weeks_new, mut sym_total, mut bars_total) = (0, 0, 0, 0);
    for (first, last) in weeks(from, to) {
        if done.contains(&first) {
            weeks_done += 1;
            continue;
        }
        let Some(spot) = spot_on(&md, first) else { continue };
        let symbols = week_candidates(u, first, spot, o.per_week, o.seed);
        let bars: BTreeMap<String, Vec<Bar>> = client.option_bars(&symbols, &iso(first), &iso(last)).map_err(|e| e.to_string())?;
        let mut lines = Vec::new();
        for (s, v) in &bars {
            for b in v {
                lines.push(format!("{s},{},{},{}", crate::market::alpaca::ny_day(b.utc).0, b.c, b.v));
            }
        }
        bars_total += lines.len();
        append(&bars_path, "symbol,date,close,volume", &lines)?;
        let sample_lines: Vec<String> = symbols.iter().map(|s| format!("{s},{},{}", iso(first), iso(last))).collect();
        append(&sample_path, "symbol,sample_date,window_end", &sample_lines)?;
        sym_total += symbols.len();
        weeks_new += 1;
    }
    eprintln!("fa: pricecheck fetch {u}: {weeks_new} new weeks, {weeks_done} weeks already in the cache, {sym_total} candidate symbols, {bars_total} bar rows, {} requests; cache {}", client.requests(), cache.display());
    Ok(())
}

// ------------------------------------------------------------------ the comparison

/// Why a bar did not enter the comparison.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Drop {
    OutsideRange,
    NoModelData,
    ThinVolume,
    LowPrice,
    BelowIntrinsic,
    BadSymbol,
}

impl Drop {
    fn label(self) -> &'static str {
        match self {
            Drop::OutsideRange => "outside the K/S 0.85-1.05 or 1-45 day range at that day",
            Drop::NoModelData => "no model input on that day (no bar of the underlying or the index)",
            Drop::ThinVolume => "volume below the minimum (a thin close can be old)",
            Drop::LowPrice => "close below the minimum price (tick noise)",
            Drop::BelowIntrinsic => "close below intrinsic value at the underlying close by more than $0.05 (stale trade)",
            Drop::BadSymbol => "symbol not read",
        }
    }
}

/// One priced pair: a bar and the model.
#[derive(Debug, Clone, PartialEq)]
pub struct Pair {
    pub date: Date,
    pub call: bool,
    pub money: f64,
    pub dte: i64,
    pub bar: f64,
    pub model: f64,
    pub bid: f64,
    pub ask: f64,
    /// Model implied vol minus the vol of the bar close, in vol points; `None` if the close has no implied vol.
    pub iv_gap: Option<f64>,
}

/// Black-Scholes-Merton implied volatility by bisection; `None` when the price is outside the no-arbitrage range.
pub fn implied_vol(call: bool, spot: f64, strike: f64, t: f64, rate: f64, div: f64, price: f64) -> Option<f64> {
    let (mut lo, mut hi) = (1e-4, 5.0);
    if price < bs_price(call, spot, strike, t, rate, div, lo) || price > bs_price(call, spot, strike, t, rate, div, hi) {
        return None;
    }
    for _ in 0..80 {
        let mid = 0.5 * (lo + hi);
        if bs_price(call, spot, strike, t, rate, div, mid) < price {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    Some(0.5 * (lo + hi))
}

/// Price one bar with the model at the close of its day. `vol` is the snapshot of that day, `spot` the underlying close.
pub fn compare(underlying: &str, bar: &BarRow, o: &Options, spot: f64, vol: &VolSnapshot) -> Result<Pair, Drop> {
    let Some((expiry, call, strike)) = parse_occ(underlying, &bar.symbol) else { return Err(Drop::BadSymbol) };
    let dte = (expiry - bar.date) as i64;
    let money = strike / spot;
    if !(1..=45).contains(&dte) || !(0.85..=1.05).contains(&money) {
        return Err(Drop::OutsideRange);
    }
    if bar.volume < o.min_volume {
        return Err(Drop::ThinVolume);
    }
    if bar.close < o.min_price {
        return Err(Drop::LowPrice);
    }
    let intrinsic = if call { (spot - strike).max(0.0) } else { (strike - spot).max(0.0) };
    if bar.close < intrinsic - 0.05 {
        return Err(Drop::BelowIntrinsic);
    }
    let q = SyntheticPricer::quote(call, strike, expiry, bar.date, CLOSE_MINUTE, spot, vol);
    let t = year_fraction(bar.date, CLOSE_MINUTE, expiry);
    // The vol of a close is read for the out-of-the-money side and near the money only: the close of a deep
    // in-the-money option hardly depends on the vol (the parity partner on the other side has the same vol).
    let otm_side = if call { money >= 0.99 } else { money <= 1.01 };
    let iv_gap = if otm_side { implied_vol(call, spot, strike, t, vol.rate, vol.div, bar.close).map(|v| 100.0 * (q.iv - v)) } else { None };
    Ok(Pair { date: bar.date, call, money, dte, bar: bar.close, model: q.mid, bid: q.bid, ask: q.ask, iv_gap })
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct RowStats {
    pub n: usize,
    pub pct_mean: f64,
    pub pct_median: f64,
    pub pct_sd: f64,
    pub usd_mean: f64,
    pub usd_abs_mean: f64,
    pub in_spread_pct: f64,
    pub iv_n: usize,
    pub iv_mean: f64,
    pub iv_sd: f64,
}

fn mean(v: &[f64]) -> f64 {
    if v.is_empty() {
        0.0
    } else {
        v.iter().sum::<f64>() / v.len() as f64
    }
}

fn sd(v: &[f64]) -> f64 {
    if v.len() < 2 {
        return 0.0;
    }
    let m = mean(v);
    (v.iter().map(|x| (x - m) * (x - m)).sum::<f64>() / (v.len() - 1) as f64).sqrt()
}

fn median(v: &[f64]) -> f64 {
    if v.is_empty() {
        return 0.0;
    }
    let mut s = v.to_vec();
    s.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let n = s.len();
    if n % 2 == 1 {
        s[n / 2]
    } else {
        0.5 * (s[n / 2 - 1] + s[n / 2])
    }
}

/// The gap is model minus bar. Percent is of the bar close.
pub fn row_stats(pairs: &[&Pair]) -> RowStats {
    let pct: Vec<f64> = pairs.iter().map(|p| 100.0 * (p.model - p.bar) / p.bar).collect();
    let usd: Vec<f64> = pairs.iter().map(|p| p.model - p.bar).collect();
    let iv: Vec<f64> = pairs.iter().filter_map(|p| p.iv_gap).collect();
    let inside = pairs.iter().filter(|p| p.bar >= p.bid - 1e-12 && p.bar <= p.ask + 1e-12).count();
    RowStats {
        n: pairs.len(),
        pct_mean: mean(&pct),
        pct_median: median(&pct),
        pct_sd: sd(&pct),
        usd_mean: mean(&usd),
        usd_abs_mean: mean(&usd.iter().map(|x| x.abs()).collect::<Vec<_>>()),
        in_spread_pct: if pairs.is_empty() { 0.0 } else { 100.0 * inside as f64 / pairs.len() as f64 },
        iv_n: iv.len(),
        iv_mean: mean(&iv),
        iv_sd: sd(&iv),
    }
}

fn row_line(label: &str, s: &RowStats) -> String {
    if s.n == 0 {
        return format!("{label:<30} {:>5}", 0);
    }
    format!(
        "{label:<30} {:>5} {:>+9.1} {:>+8.1} {:>7.1} {:>+9.3} {:>8.3} {:>8.0} {:>+9.2} {:>6.2} {:>5}",
        s.n, s.pct_mean, s.pct_median, s.pct_sd, s.usd_mean, s.usd_abs_mean, s.in_spread_pct, s.iv_mean, s.iv_sd, s.iv_n
    )
}

const HEADER: &str = "row                                n  gap%mean gap%med  gap%sd   gap$mean  |gap$|  in-sprd%  ivpt-mean ivpt-sd  iv-n";

/// The text of the report (the table of rows) for a set of pairs.
pub fn format_rows(pairs: &[Pair], stress: &[(&str, Date, Date)]) -> String {
    let mut out = String::new();
    out.push_str(HEADER);
    out.push('\n');
    let all: Vec<&Pair> = pairs.iter().collect();
    out.push_str(&row_line("ALL", &row_stats(&all)));
    out.push('\n');
    for (name, call) in [("CALL", true), ("PUT", false)] {
        let of_type: Vec<&Pair> = pairs.iter().filter(|p| p.call == call).collect();
        out.push_str(&row_line(name, &row_stats(&of_type)));
        out.push('\n');
    }
    out.push_str("-- by moneyness K/S (calls, then puts)\n");
    for call in [true, false] {
        for (lo, hi) in REPORT_MONEY {
            let sel: Vec<&Pair> = pairs.iter().filter(|p| p.call == call && p.money >= lo && (p.money < hi || (hi >= 1.05 && p.money <= hi))).collect();
            out.push_str(&row_line(&format!("{} K/S {lo:.2}-{hi:.2}", if call { "call" } else { "put " }), &row_stats(&sel)));
            out.push('\n');
        }
    }
    out.push_str("-- by calendar days to expiry (calls, then puts)\n");
    for call in [true, false] {
        for (lo, hi) in REPORT_DTE {
            let sel: Vec<&Pair> = pairs.iter().filter(|p| p.call == call && p.dte >= lo && p.dte <= hi).collect();
            out.push_str(&row_line(&format!("{} {lo}-{hi} days", if call { "call" } else { "put " }), &row_stats(&sel)));
            out.push('\n');
        }
    }
    out.push_str("-- stress windows (the same bars are also in the rows above)\n");
    for (name, a, b) in stress {
        for (suffix, filter) in [("all", None), ("calls", Some(true)), ("puts", Some(false))] {
            let sel: Vec<&Pair> = pairs.iter().filter(|p| p.date >= *a && p.date <= *b && filter.is_none_or(|c| p.call == c)).collect();
            out.push_str(&row_line(&format!("{name} {suffix}"), &row_stats(&sel)));
            out.push('\n');
        }
    }
    out
}

/// No-trade days of the contracts of the sample: for each contract, the sessions of its window (from the sample day to
/// the last day of the window or the expiry) minus the days with a bar. Returns (contracts with a bar, contracts
/// with no bar, sessions, days with a bar, per-contract no-trade counts of the contracts with a bar).
pub fn no_trade_days(sample: &[Sampled], bars: &[BarRow], underlying: &str) -> (usize, usize, usize, usize, Vec<i32>) {
    let mut by_symbol: BTreeMap<&str, BTreeSet<Date>> = BTreeMap::new();
    for b in bars {
        by_symbol.entry(b.symbol.as_str()).or_default().insert(b.date);
    }
    let (mut with_bar, mut without, mut sessions, mut bar_days) = (0, 0, 0, 0);
    let mut counts = Vec::new();
    for s in sample {
        let Some((expiry, _, _)) = parse_occ(underlying, &s.symbol) else { continue };
        let end = s.window_end.min(expiry);
        let n = session_count(s.sample, end + 1);
        match by_symbol.get(s.symbol.as_str()) {
            Some(days) => {
                let have = days.iter().filter(|&&d| d >= s.sample && d <= end).count() as i32;
                with_bar += 1;
                sessions += n.max(0) as usize;
                bar_days += have as usize;
                counts.push((n - have).max(0));
            }
            None => without += 1,
        }
    }
    (with_bar, without, sessions, bar_days, counts)
}

fn report(o: &Options, store: &Store, cache: &Path) -> Result<i32, String> {
    let u: &'static str = if o.underlying == "SPY" { "SPY" } else { "QQQ" };
    let (from, to) = (parse_iso(&o.from).unwrap_or(0), parse_iso(&o.to).unwrap_or(0));
    let (sample_path, bars_path) = paths(cache, u);
    let sample = read_sample(&sample_path);
    let bars = read_bars(&bars_path);
    if bars.is_empty() {
        return Err(format!("no bars in {} (run `fa trade pricecheck --fetch --from D --to D` first)", bars_path.display()));
    }
    let md = load_market(store, &[u], Interval::Daily, Some(from - 7), Some(to))?;
    set_price_knobs(1.0, o.skew_mult, false);
    if let Some(m) = o.atm_mult {
        set_atm_mult(m);
    }
    let div = dividend_yield(u);
    let scale = super::pricing::atm_scale(u);
    let mut dropped: BTreeMap<Drop, usize> = BTreeMap::new();
    let mut pairs: Vec<Pair> = Vec::new();
    let in_window: Vec<&BarRow> = bars.iter().filter(|b| b.date >= from && b.date <= to).collect();
    for b in &in_window {
        let Ok(i) = md.date.binary_search(&b.date) else {
            *dropped.entry(Drop::NoModelData).or_default() += 1;
            continue;
        };
        let v = &md.vol[0];
        if !(v.atm_close[i] > 0.0 && v.short_close[i] > 0.0 && md.bars[0].close[i] > 0.0) {
            *dropped.entry(Drop::NoModelData).or_default() += 1;
            continue;
        }
        let snap = VolSnapshot::for_symbol(u, v.atm_close[i], v.short_close[i], md.rate[i]);
        match compare(u, b, o, md.bars[0].close[i], &snap) {
            Ok(p) => pairs.push(p),
            Err(d) => *dropped.entry(d).or_default() += 1,
        }
    }
    let atm = format!("{scale} (the scale of {u}) x {}", super::pricing::atm_mult());
    println!("fa trade pricecheck: model price against the Alpaca historical bar close (feed of our plan: probably indicative), {u}, {} to {}", o.from, o.to);
    println!("A bar close is the last trade of the day, not a quote. The result is the gap between our model price and the Alpaca bar close, not the gap to the market.");
    println!("model: Black-Scholes-Merton at the close of the day, q {div}, ATM = index x {atm}, skew knob {}, price = model mid; gap = model - bar; percent of the bar close; ivpt = model vol - bar vol in vol points (out-of-the-money side and K/S 0.99-1.01 only)", o.skew_mult);
    println!("filters: volume >= {}, close >= ${:.2}, close >= intrinsic - $0.05, 1-45 calendar days, K/S 0.85-1.05; a day with no bar is a day with no trade and is not priced", o.min_volume, o.min_price);
    let (w, wo, sessions, bar_days, counts) = no_trade_days(&sample, &bars, u);
    println!(
        "bar rows in the window: {}; compared: {}; dropped: {}",
        in_window.len(),
        pairs.len(),
        dropped.values().sum::<usize>()
    );
    for (d, n) in &dropped {
        println!("  dropped {n:>6}  {}", d.label());
    }
    println!(
        "no-trade days: {w} contracts of the sample have a bar in their window ({} contracts have none: no trade or no listing); sessions in those windows {sessions}, with a bar {bar_days}; no-trade days per contract: min {} median {} max {} (per-contract counts: `{}`)",
        wo,
        counts.iter().min().copied().unwrap_or(0),
        median(&counts.iter().map(|&x| x as f64).collect::<Vec<_>>()),
        counts.iter().max().copied().unwrap_or(0),
        cache.join(format!("{u}_notrade.csv")).display()
    );
    write_notrade(cache, u, &sample, &bars)?;
    let stress: Vec<(&str, Date, Date)> = STRESS.iter().filter_map(|(n, a, b)| Some((*n, parse_iso(a)?, parse_iso(b)?))).collect();
    print!("{}", format_rows(&pairs, &stress));
    Ok(0)
}

fn write_notrade(cache: &Path, u: &str, sample: &[Sampled], bars: &[BarRow]) -> Result<(), String> {
    let mut by_symbol: BTreeMap<&str, BTreeSet<Date>> = BTreeMap::new();
    for b in bars {
        by_symbol.entry(b.symbol.as_str()).or_default().insert(b.date);
    }
    let mut text = String::from("symbol,sample_date,window_end,sessions,days_with_bar,no_trade_days\n");
    for s in sample {
        let Some((expiry, _, _)) = parse_occ(u, &s.symbol) else { continue };
        let end = s.window_end.min(expiry);
        let n = session_count(s.sample, end + 1).max(0);
        let have = by_symbol.get(s.symbol.as_str()).map_or(0, |d| d.iter().filter(|&&x| x >= s.sample && x <= end).count() as i32);
        text.push_str(&format!("{},{},{},{n},{have},{}\n", s.symbol, iso(s.sample), iso(s.window_end), (n - have).max(0)));
    }
    std::fs::create_dir_all(cache).map_err(|e| format!("{}: {e}", cache.display()))?;
    std::fs::write(cache.join(format!("{u}_notrade.csv")), text).map_err(|e| e.to_string())
}

/// The folder of the option bars. The default is outside `data/raw`, which can be the clone of the data store: a bar never goes there.
pub fn bar_cache(repo: &Path, given: Option<&Path>) -> PathBuf {
    given.map_or_else(|| local_dir(repo).join("alpaca_option_bars"), Path::to_path_buf)
}

/// `fa trade pricecheck`.
pub fn command(repo: &Path, args: &[String]) -> Result<i32, String> {
    if args.iter().any(|a| a == "-h" || a == "--help") {
        println!("{USAGE}");
        return Ok(0);
    }
    let o = parse_args(args)?;
    let cache = bar_cache(repo, o.cache.as_deref());
    let store = Store::from_env(repo);
    if o.fetch {
        fetch(repo, &store, &o, &cache)?;
    }
    report(&o, &store, &cache)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn opts() -> Options {
        parse_args(&["--from".into(), "2024-03-01".into(), "--to".into(), "2024-03-29".into()]).unwrap()
    }

    #[test]
    fn a_bar_never_goes_into_the_store_clone() {
        let repo = std::env::temp_dir().join(format!("fa-bar-cache-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&repo);
        assert_eq!(bar_cache(&repo, None), repo.join("data/local/alpaca_option_bars"));
        assert_eq!(bar_cache(&repo, Some(Path::new("/x"))), Path::new("/x"));
        // The store clone at data/raw: the fetch stops before it reads a key or sends a request.
        let clone = repo.join("data/raw");
        std::fs::create_dir_all(clone.join(".git")).unwrap();
        std::fs::write(clone.join(".git/config"), "[remote \"origin\"]\n\turl = https://github.com/louellet-git/fa-data\n").unwrap();
        let e = fetch(&repo, &Store::new(clone.clone()), &opts(), &clone.join("alpaca_option_bars")).unwrap_err();
        assert!(e.contains("fa-data") && e.contains("data/local"), "{e}");
        let _ = std::fs::remove_dir_all(&repo);
    }

    // Invented values only: no real bar is in a test.
    fn bar(symbol: &str, date: Date, close: f64, volume: f64) -> BarRow {
        BarRow { symbol: symbol.into(), date, close, volume }
    }

    #[test]
    fn occ_symbols_round_trip() {
        let d = days_from_civil(2024, 3, 1);
        assert_eq!(occ_symbol("SPY", d, true, 500.0), "SPY240301C00500000");
        assert_eq!(occ_symbol("SPY", d, false, 497.5), "SPY240301P00497500");
        assert_eq!(parse_occ("SPY", "SPY240301P00497500"), Some((d, false, 497.5)));
        assert_eq!(parse_occ("SPY", "QQQ240301C00500000"), None);
        assert_eq!(parse_occ("SPY", "SPY24030C00500000"), None);
    }

    #[test]
    fn arguments_and_errors() {
        let o = opts();
        assert_eq!((o.per_week, o.min_volume, o.underlying.as_str(), o.fetch), (10, 10.0, "SPY", false));
        assert!(parse_args(&["--from".into(), "2024-03-01".into()]).is_err());
        assert!(parse_args(&["--from".into(), "2024-03-09".into(), "--to".into(), "2024-03-01".into()]).is_err());
        assert!(parse_args(&["--from".into(), "2024-03-01".into(), "--to".into(), "2024-03-09".into(), "--underlying".into(), "IWM".into()]).is_err());
        assert!(parse_args(&["--bogus".into()]).is_err());
    }

    #[test]
    fn a_week_has_its_sessions_and_the_sample_is_fixed() {
        let w = weeks(days_from_civil(2026, 11, 23), days_from_civil(2026, 12, 4));
        // Thanksgiving week: Monday to Friday without Thursday; the next week is whole.
        assert_eq!(w, vec![(days_from_civil(2026, 11, 23), days_from_civil(2026, 11, 27)), (days_from_civil(2026, 11, 30), days_from_civil(2026, 12, 4))]);
        let s = days_from_civil(2024, 3, 4);
        let a = week_candidates("SPY", s, 512.3, 10, 7);
        assert_eq!(a, week_candidates("SPY", s, 512.3, 10, 7));
        assert_ne!(a, week_candidates("SPY", s, 512.3, 10, 8));
        assert!(a.len() >= 10 && a.len() <= 30);
        for sym in &a {
            let (e, _, k) = parse_occ("SPY", sym).unwrap();
            assert!(e > s && e <= s + 50 && is_session(e), "{sym}");
            assert!(k / 512.3 > 0.83 && k / 512.3 < 1.07, "{sym}");
        }
    }

    #[test]
    fn implied_vol_inverts_the_price() {
        for (call, k) in [(true, 105.0), (false, 95.0), (true, 90.0)] {
            let p = bs_price(call, 100.0, k, 0.2, 0.04, 0.01, 0.23);
            let v = implied_vol(call, 100.0, k, 0.2, 0.04, 0.01, p).unwrap();
            assert!((v - 0.23).abs() < 1e-9, "{v}");
        }
        // A price above the upper bound and a price below intrinsic have no implied vol.
        assert!(implied_vol(true, 100.0, 90.0, 0.2, 0.04, 0.0, 5.0).is_none());
        assert!(implied_vol(true, 100.0, 90.0, 0.2, 0.04, 0.0, 120.0).is_none());
    }

    #[test]
    fn compare_counts_each_drop_reason_and_prices_the_rest() {
        let day = days_from_civil(2024, 3, 4);
        let exp = day + 7;
        let vol = VolSnapshot { atm: 0.15, short: 0.12, rate: 0.05, div: 0.0104, scale: 0.95 };
        let o = opts();
        let sym = occ_symbol("SPY", exp, true, 510.0);
        // A priced pair: the bar equals the model mid, so the gap is zero.
        let q = SyntheticPricer::quote(true, 510.0, exp, day, CLOSE_MINUTE, 512.0, &vol);
        let ok = compare("SPY", &bar(&sym, day, q.mid, 500.0), &o, 512.0, &vol).unwrap();
        assert!(ok.model - ok.bar == 0.0 && ok.dte == 7 && ok.call);
        assert!(ok.iv_gap.unwrap().abs() < 1e-6);
        assert_eq!(compare("SPY", &bar(&sym, day, 5.0, 3.0), &o, 512.0, &vol), Err(Drop::ThinVolume));
        assert_eq!(compare("SPY", &bar(&sym, day, 0.05, 300.0), &o, 512.0, &vol), Err(Drop::LowPrice));
        // Intrinsic value is 2.0 for the 510 call at spot 512: a close of 1.0 is stale.
        assert_eq!(compare("SPY", &bar(&sym, day, 1.0, 300.0), &o, 512.0, &vol), Err(Drop::BelowIntrinsic));
        // Out of range: expiry on the bar day (0 days), K/S 0.8, and 60 days.
        assert_eq!(compare("SPY", &bar(&sym, exp, 3.0, 300.0), &o, 512.0, &vol), Err(Drop::OutsideRange));
        let far = occ_symbol("SPY", exp, false, 410.0);
        assert_eq!(compare("SPY", &bar(&far, day, 3.0, 300.0), &o, 512.0, &vol), Err(Drop::OutsideRange));
        let long = occ_symbol("SPY", day + 60, true, 510.0);
        assert_eq!(compare("SPY", &bar(&long, day, 20.0, 300.0), &o, 512.0, &vol), Err(Drop::OutsideRange));
        assert_eq!(compare("SPY", &bar("XYZ", day, 3.0, 300.0), &o, 512.0, &vol), Err(Drop::BadSymbol));
    }

    #[test]
    fn row_statistics_have_fixed_answers() {
        let p = |model: f64, bar: f64, iv: Option<f64>| Pair { date: 0, call: true, money: 1.0, dte: 5, bar, model, bid: model - 0.01, ask: model + 0.01, iv_gap: iv };
        let (a, b, c) = (p(1.1, 1.0, Some(1.0)), p(2.0, 2.5, Some(-1.0)), p(3.3, 3.0, None));
        let s = row_stats(&[&a, &b, &c]);
        assert_eq!(s.n, 3);
        // percents: +10, -20, +10 -> mean 0, median 10
        assert!((s.pct_mean - 0.0).abs() < 1e-9 && (s.pct_median - 10.0).abs() < 1e-9);
        // dollars: +0.1, -0.5, +0.3 -> mean -0.0333.., |.| mean 0.3
        assert!((s.usd_mean + 0.1 / 3.0).abs() < 1e-9 && (s.usd_abs_mean - 0.3).abs() < 1e-9);
        assert_eq!((s.iv_n, s.iv_mean), (2, 0.0));
        assert_eq!(s.in_spread_pct, 0.0);
        assert_eq!(row_stats(&[]).n, 0);
        let text = format_rows(&[a, b, c], &[]);
        assert!(text.contains("ALL") && text.contains("call K/S 0.98-1.02") && text.contains("put  1-2 days"), "{text}");
    }

    #[test]
    fn no_trade_days_are_counted_for_each_contract() {
        let mon = days_from_civil(2024, 3, 4);
        let (e1, e2) = (mon + 4, mon + 11);
        let s1 = occ_symbol("SPY", e1, true, 510.0);
        let s2 = occ_symbol("SPY", e2, false, 500.0);
        let s3 = occ_symbol("SPY", e2, true, 520.0);
        let sample: Vec<Sampled> = [&s1, &s2, &s3].iter().map(|s| Sampled { symbol: s.to_string(), sample: mon, window_end: mon + 4 }).collect();
        // s1: bars on Mon and Wed of 5 sessions -> 3 no-trade days; s2: one bar -> 4; s3: none.
        let bars = vec![bar(&s1, mon, 1.0, 20.0), bar(&s1, mon + 2, 1.0, 20.0), bar(&s2, mon + 1, 1.0, 20.0)];
        let (with, without, sessions, days, counts) = no_trade_days(&sample, &bars, "SPY");
        assert_eq!((with, without, sessions, days), (2, 1, 10, 3));
        assert_eq!(counts, vec![3, 4]);
    }

    #[test]
    fn the_cache_files_are_read_back_and_a_repeated_row_counts_once() {
        let dir = std::env::temp_dir().join(format!("fa_pricecheck_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let (sp, bp) = paths(&dir, "SPY");
        append(&bp, "symbol,date,close,volume", &["SPY240301C00500000,2024-03-01,1.5,30".into(), "SPY240301C00500000,2024-03-01,1.5,30".into()]).unwrap();
        append(&sp, "symbol,sample_date,window_end", &["SPY240301C00500000,2024-02-26,2024-03-01".into()]).unwrap();
        assert_eq!(read_bars(&bp).len(), 1);
        assert_eq!(read_sample(&sp)[0].sample, days_from_civil(2024, 2, 26));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
