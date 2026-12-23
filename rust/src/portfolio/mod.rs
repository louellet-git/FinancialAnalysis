//! `fa portfolio backtest`: one portfolio backtester. A strategy gives target weights on each rebalance date; the engine
//! holds the positions, marks them to the close each day, charges a cost in basis points on each traded value, keeps
//! the cash, and compares the result with SPY. No order goes to a broker.
//!
//! Point in time: a strategy gets a [`View`] of the rebalance date `D`. The view has the prices of the days BEFORE `D`
//! only; it refuses a read of `D` or a later day. The engine trades at the close of `D`. A strategy with other data
//! (the SEC facts) must keep to the filing dates itself (`strategies::ValueRank` does).
//!
//! Limits: the price files are adjusted for splits, not for dividends (price returns, for the portfolio and for SPY);
//! the ticker lists are today's lists (survivorship, the result is too good); a ticker that stops trading keeps its last
//! price in the portfolio (no failure loss); no tax, no short sale, no leverage, no market impact.

pub mod calibrate;
pub mod cli;
pub mod french;
pub mod harness;
pub mod panel;
pub mod risk;
pub mod run_records;
pub mod sleeve_report;
pub mod strategies;
pub mod trades;
pub mod walkforward;

use std::collections::BTreeMap;

/// A price series: `(day, close)` in date order. The day is the day number of `mapcheck::dates`.
pub type Series = Vec<(i64, f64)>;

/// A close older than this many days is not a price to trade at.
pub const STALE_DAYS: i64 = 10;

/// The closes of all tickers.
#[derive(Debug, Default, Clone)]
pub struct Prices(pub BTreeMap<String, Series>);

impl Prices {
    pub fn from_raw(raw: &BTreeMap<String, Vec<(String, f64)>>) -> Prices {
        Prices(raw.iter().map(|(t, s)| (t.clone(), crate::dcf::auto_returns::days_of(s))).collect())
    }

    /// The last close on or before `day`.
    pub fn asof(&self, ticker: &str, day: i64) -> Option<(i64, f64)> {
        let s = self.0.get(ticker)?;
        let i = s.partition_point(|(d, _)| *d <= day);
        i.checked_sub(1).map(|k| s[k])
    }
}

/// What a strategy sees on the rebalance date: the prices before that date.
pub struct View<'a> {
    date: i64,
    prices: &'a Prices,
}

impl<'a> View<'a> {
    pub fn new(date: i64, prices: &'a Prices) -> View<'a> {
        View { date, prices }
    }

    /// The rebalance date. The engine trades at the close of this day.
    pub fn date(&self) -> i64 {
        self.date
    }

    /// The closes of a ticker on the days before the rebalance date.
    pub fn closes(&self, ticker: &str) -> &'a [(i64, f64)] {
        match self.prices.0.get(ticker) {
            Some(s) => &s[..s.partition_point(|(d, _)| *d < self.date)],
            None => &[],
        }
    }

    /// The last close before the rebalance date.
    pub fn last_close(&self, ticker: &str) -> Option<(i64, f64)> {
        self.closes(ticker).last().copied()
    }

    /// The last close on or before `day`. An error if `day` is the rebalance date or later: the strategy would read the future.
    pub fn close_asof(&self, ticker: &str, day: i64) -> Result<Option<(i64, f64)>, String> {
        if day >= self.date {
            return Err(format!("look-ahead: the strategy reads {} on the rebalance date {}", mapcheck::dates::format(day), mapcheck::dates::format(self.date)));
        }
        Ok(self.closes(ticker).iter().rev().find(|(d, _)| *d <= day).copied())
    }
}

/// A strategy: target weights (ticker, weight) for a rebalance date. A weight is 0 or more; the sum is 1 or less
/// (the rest is cash).
pub trait Strategy: Sync {
    fn name(&self) -> &str;
    fn weights(&self, view: &View, universe: &[String]) -> Result<Vec<(String, f64)>, String>;
    /// The number of scored tickers at each rebalance so far (a strategy that scores gives it; the others give none).
    fn scored_counts(&self) -> Vec<usize> {
        Vec::new()
    }
    /// The signal of a ticker on the rebalance date (the number that ranked it) and the accession number of the filing of the
    /// facts that it used (empty if none). Used for the trade list only: it never changes a weight.
    fn signal(&self, _view: &View, _ticker: &str) -> Option<(f64, String)> {
        None
    }
    /// `true`: no trade on this date. The engine keeps each held position as it is (no sale, no purchase, no return to the
    /// target weight, no cost) and does not ask for weights. A rule that refuses a date (the data check of the DCF sleeve) uses it.
    fn keep_positions(&self, _view: &View) -> bool {
        false
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Rebalance {
    Monthly,
    Quarterly,
    /// The Friday of each week, or the last trading day of the week if Friday is not one.
    Weekly,
    /// The first trading day on or after the 20th of March, May, August and November (the dates of the DCF paper sleeve).
    Sleeve,
}

#[derive(Debug, Clone)]
pub struct Config {
    pub start: i64,
    pub end: i64,
    pub rebalance: Rebalance,
    pub cost_bp: f64,
}

/// The week of a day number (weeks start on Monday; day 0 is Thursday 1970-01-01).
fn week_of(day: i64) -> i64 {
    (day + 3).div_euclid(7)
}

/// The first day of each new month (or quarter) of the calendar, from `start` to `end` (the first day counts). For
/// `Weekly`: the last trading day of each week, which is the Friday if it is a trading day; a day counts if it is a Friday
/// or the next trading day of the calendar is in a later week (the last day of the data, if it is not a Friday, does not count).
pub fn rebalance_days(cal: &[i64], start: i64, end: i64, r: Rebalance) -> Vec<i64> {
    let mut out = Vec::new();
    if r == Rebalance::Weekly {
        let days: Vec<i64> = cal.iter().copied().filter(|d| *d >= start && *d <= end).collect();
        for (i, &d) in days.iter().enumerate() {
            let friday = (d + 3).rem_euclid(7) == 4;
            if friday || days.get(i + 1).is_some_and(|n| week_of(*n) != week_of(d)) {
                out.push(d);
            }
        }
        return out;
    }
    let mut last = String::new();
    // the sleeve day is the first trading day on or after the 20th of the whole calendar: a start inside the month does not make a new one
    let window = |d: &i64| if r == Rebalance::Sleeve { true } else { *d >= start && *d <= end };
    for &d in cal.iter().filter(|d| window(d)) {
        let t = mapcheck::dates::format(d);
        let (y, m) = (&t[..4], t[5..7].parse::<u32>().unwrap_or(1));
        if r == Rebalance::Sleeve && (![3, 5, 8, 11].contains(&m) || t[8..10].parse::<u32>().unwrap_or(0) < 20) {
            continue;
        }
        let key = match r {
            Rebalance::Sleeve => format!("{y}-{m:02}"),
            Rebalance::Monthly => format!("{y}-{m:02}"),
            Rebalance::Quarterly => format!("{y}-Q{}", (m - 1) / 3),
            Rebalance::Weekly => unreachable!("handled above"),
        };
        if key != last {
            if d >= start && d <= end {
                out.push(d);
            }
            last = key;
        }
    }
    out
}

/// The figures of a net asset value series (the value before the first day is 1).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Perf {
    pub total: f64,
    pub annual: f64,
    pub vol: f64,
    pub max_drawdown: f64,
}

pub fn perf(nav: &[f64], days: &[i64]) -> Perf {
    let nan = f64::NAN;
    if nav.is_empty() || nav.len() != days.len() {
        return Perf { total: nan, annual: nan, vol: nan, max_drawdown: nan };
    }
    let total = nav[nav.len() - 1] - 1.0;
    let span = (days[days.len() - 1] - days[0]) as f64;
    let annual = if span > 0.0 && nav[nav.len() - 1] > 0.0 { nav[nav.len() - 1].powf(365.25 / span) - 1.0 } else { nan };
    // The daily returns start at index 1: the move from the start value 1 to nav[0] is the entry cost, not a return.
    let rets: Vec<f64> = nav.windows(2).map(|w| w[1] / w[0] - 1.0).collect();
    let vol = if rets.len() > 1 {
        let m = rets.iter().sum::<f64>() / rets.len() as f64;
        (rets.iter().map(|r| (r - m).powi(2)).sum::<f64>() / (rets.len() as f64 - 1.0)).sqrt() * 252f64.sqrt()
    } else {
        nan
    };
    let (mut peak, mut dd) = (1.0f64, 0.0f64);
    for v in nav {
        peak = peak.max(*v);
        dd = dd.min(v / peak - 1.0);
    }
    Perf { total, annual, vol, max_drawdown: dd }
}

/// One line of text for a name and its figures.
pub fn perf_line(name: &str, p: &Perf) -> String {
    format!("{name:<12} total {:+.1}%, annual {:+.2}%, volatility {:.1}%, max drawdown {:.1}%", 100.0 * p.total, 100.0 * p.annual, 100.0 * p.vol, 100.0 * p.max_drawdown)
}

/// One change of a position on a rebalance date.
#[derive(Debug, Clone, PartialEq)]
pub struct Trade {
    pub date: i64,
    pub ticker: String,
    pub buy: bool,
    /// The share of the portfolio value before the trade and after it (after the cost).
    pub before: f64,
    pub after: f64,
    /// The close of the day (NaN if the ticker has none).
    pub price: f64,
    pub signal: Option<(f64, String)>,
}

/// The signal of a ticker: name, value, filing accession.
pub type Signal = (String, f64, String);

#[derive(Debug, Clone)]
pub struct Report {
    pub strategy: String,
    pub dates: Vec<i64>,
    /// The value of the portfolio at each close, after the trades of the day (start value 1).
    pub nav: Vec<f64>,
    /// SPY bought at the close of the first rebalance date, without cost.
    pub bench: Vec<f64>,
    pub rebalances: usize,
    /// The sum over the rebalances of (traded value / value of the portfolio) / 2; the start counts.
    pub turnover_total: f64,
    /// The costs, in units of the start value.
    pub cost_total: f64,
    /// Target weights dropped because the ticker had no fresh close.
    pub skipped: usize,
    /// Positions sold at a close older than `STALE_DAYS` (the ticker stopped trading; no failure loss in the price).
    pub stale_sales: usize,
    /// Days of the series with no position (all cash), after the first position.
    pub cash_days: usize,
    /// The number of scored tickers at each rebalance (empty if the strategy gives none).
    pub scored: Vec<usize>,
    /// The target weights that the strategy gave on each rebalance day, in date order.
    pub targets: Vec<(i64, Vec<(String, f64)>)>,
    /// The changes of the positions, in date order and then ticker order.
    pub trades: Vec<Trade>,
    /// The value held in positions at each close of `dates` (nav less cash, in units of the start value).
    pub invested: Vec<f64>,
    /// The weights after the trades of each rebalance day (the share of the portfolio value after the cost), in date order.
    pub holdings: Vec<(i64, Vec<(String, f64)>)>,
    /// The signal of each ticker of the universe that has one, on each rebalance day (the poison check compares them).
    pub signals: Vec<(i64, Vec<Signal>)>,
    pub fund: Perf,
    pub bench_perf: Perf,
}

impl Report {
    pub fn years(&self) -> f64 {
        match (self.dates.first(), self.dates.last()) {
            (Some(a), Some(b)) => (b - a) as f64 / 365.25,
            _ => f64::NAN,
        }
    }
}

fn check_weights(w: &[(String, f64)], prices: &Prices) -> Result<(), String> {
    let mut sum = 0.0;
    let mut seen = std::collections::BTreeSet::new();
    for (t, x) in w {
        if !seen.insert(t.as_str()) {
            return Err(format!("weight of {t} twice"));
        }
        if !x.is_finite() || *x < 0.0 {
            return Err(format!("weight of {t} is {x}: a weight is 0 or more"));
        }
        if !prices.0.contains_key(t) {
            return Err(format!("weight for {t}: no price series"));
        }
        sum += x;
    }
    if sum > 1.0 + 1e-9 {
        return Err(format!("the weights sum to {sum}: 1 or less"));
    }
    Ok(())
}

/// Run a strategy. The calendar is the SPY trading days; `prices` must hold a "SPY" series.
pub fn run(prices: &Prices, universe: &[String], strat: &dyn Strategy, cfg: &Config) -> Result<Report, String> {
    run_mode(prices, universe, strat, cfg, false)
}

/// As [`run`]. With `hold` (no rebalance): at each rebalance day a ticker that is held and is still in the targets keeps its
/// shares (no trade); a ticker that leaves the targets is sold at that close; a new ticker is bought with its target weight
/// times the value of the portfolio of that day after the sales, scaled down together if the cash is not enough. The cost is
/// on the traded value only and comes out of the cash.
pub fn run_mode(prices: &Prices, universe: &[String], strat: &dyn Strategy, cfg: &Config, hold: bool) -> Result<Report, String> {
    let spy = prices.0.get("SPY").ok_or("no SPY price series (the calendar and the benchmark)")?;
    let cal: Vec<i64> = spy.iter().map(|x| x.0).filter(|d| *d >= cfg.start && *d <= cfg.end).collect();
    let rdays = rebalance_days(&cal, cfg.start, cfg.end, cfg.rebalance);
    let first = *rdays.first().ok_or("no trading day between the start and the end")?;
    let rate = cfg.cost_bp / 1e4;
    let mut shares: BTreeMap<String, f64> = BTreeMap::new();
    let mut cash = 1.0f64;
    let (mut ri, mut turnover_total, mut cost_total, mut skipped, mut stale_sales) = (0usize, 0.0f64, 0.0f64, 0usize, 0usize);
    let (mut dates, mut nav, mut bench) = (Vec::new(), Vec::new(), Vec::new());
    let mut cash_days = 0usize;
    let (mut targets, mut trades, mut holdings) = (Vec::new(), Vec::new(), Vec::new());
    let (mut invested, mut signals) = (Vec::new(), Vec::new());
    // The series starts on the first rebalance date with a position: a strategy with no data yet holds cash, and that
    // time is not in the result (it would be flat, and SPY would run alone).
    let mut spy_first = f64::NAN;
    let marked = |shares: &BTreeMap<String, f64>, cash: f64, d: i64| -> f64 { cash + shares.iter().map(|(t, s)| s * prices.asof(t, d).map_or(0.0, |x| x.1)).sum::<f64>() };
    for &d in cal.iter().filter(|d| **d >= first) {
        if rdays.get(ri) == Some(&d) {
            ri += 1;
            let keep = strat.keep_positions(&View::new(d, prices));
            // a date with no trade: the held names are the targets, and the hold branch below keeps their shares
            let w = if keep { shares.keys().map(|t| (t.clone(), 1.0 / shares.len() as f64)).collect() } else { strat.weights(&View::new(d, prices), universe)? };
            check_weights(&w, prices)?;
            targets.push((d, w.clone()));
            let day_signals: Vec<Signal> = universe.iter().filter_map(|t| strat.signal(&View::new(d, prices), t).map(|(x, a)| (t.clone(), x, a))).collect();
            if !day_signals.is_empty() {
                signals.push((d, day_signals));
            }
            let v = marked(&shares, cash, d);
            let mut target: BTreeMap<String, (f64, f64)> = BTreeMap::new();
            for (t, x) in w.iter().filter(|(_, x)| *x > 0.0) {
                match prices.asof(t, d) {
                    Some((pd, p)) if d - pd <= STALE_DAYS => {
                        target.insert(t.clone(), (*x, p));
                    }
                    _ => skipped += 1,
                }
            }
            let cur: BTreeMap<String, f64> = shares.iter().map(|(t, s)| (t.clone(), s * prices.asof(t, d).map_or(0.0, |x| x.1))).collect();
            stale_sales += cur.iter().filter(|(t, v)| **v > 0.0 && !target.contains_key(*t) && prices.asof(t, d).is_some_and(|(pd, _)| d - pd > STALE_DAYS)).count();
            let mut traded = 0.0;
            let mut new_shares = BTreeMap::new();
            let mut target_sum = 0.0;
            let mut moves = Vec::new();
            if hold || keep {
                // sales first: each held ticker that is not in the targets (or has no fresh close) is sold at this close
                let mut sold = 0.0;
                for (t, s) in &shares {
                    if target.contains_key(t) {
                        new_shares.insert(t.clone(), *s);
                        target_sum += cur[t];
                    } else {
                        sold += cur[t];
                        moves.push((t.clone(), cur[t], 0.0));
                    }
                }
                let after_sales = v - rate * sold; // the value of the portfolio after the sales
                let cash_now = cash + sold * (1.0 - rate);
                let wanted: Vec<(&String, f64)> = target.iter().filter(|(t, _)| !shares.contains_key(*t)).map(|(t, x)| (t, x.0 * after_sales)).collect();
                let need: f64 = wanted.iter().map(|x| x.1).sum::<f64>() * (1.0 + rate);
                let k = if need > cash_now && need > 0.0 { (cash_now / need).max(0.0) } else { 1.0 };
                for (t, w) in wanted {
                    let bv = w * k;
                    if bv > 0.0 {
                        moves.push((t.clone(), 0.0, bv));
                        new_shares.insert(t.clone(), bv / target[t].1);
                        target_sum += bv;
                        traded += bv;
                    }
                }
                traded += sold;
            } else {
                let names: Vec<&String> = cur.keys().chain(target.keys().filter(|t| !cur.contains_key(*t))).collect();
                // The cost comes out of the portfolio: the targets use the value less the cost of the first estimate.
                let cost0 = rate * names.iter().map(|t| (target.get(*t).map_or(0.0, |x| x.0 * v) - cur.get(*t).copied().unwrap_or(0.0)).abs()).sum::<f64>();
                let scale = (v - cost0).max(0.0);
                for t in names {
                    let tv = target.get(t).map_or(0.0, |x| x.0 * scale);
                    moves.push((t.clone(), cur.get(t).copied().unwrap_or(0.0), tv));
                    traded += (tv - cur.get(t).copied().unwrap_or(0.0)).abs();
                    if tv > 0.0 {
                        new_shares.insert(t.clone(), tv / target[t].1);
                        target_sum += tv;
                    }
                }
            }
            let cost = rate * traded;
            moves.sort_by(|a, b| a.0.cmp(&b.0));
            let (view, after_value) = (View::new(d, prices), v - cost);
            for (t, cv, tv) in moves {
                let (before, after) = (if v > 0.0 { cv / v } else { 0.0 }, if after_value > 0.0 { tv / after_value } else { 0.0 });
                if (after - before).abs() > 1e-9 {
                    let price = prices.asof(&t, d).map_or(f64::NAN, |x| x.1);
                    let signal = strat.signal(&view, &t);
                    trades.push(Trade { date: d, ticker: t, buy: after > before, before, after, price, signal });
                }
            }
            cash = v - target_sum - cost;
            holdings.push((d, new_shares.iter().map(|(t, s)| (t.clone(), if after_value > 0.0 { s * prices.asof(t, d).map_or(0.0, |x| x.1) / after_value } else { 0.0 })).collect::<Vec<_>>()));
            shares = new_shares;
            cost_total += cost;
            if v > 0.0 {
                turnover_total += traded / v / 2.0;
            }
            if spy_first.is_nan() && !shares.is_empty() {
                spy_first = prices.asof("SPY", d).map_or(f64::NAN, |x| x.1);
            }
        }
        if spy_first.is_nan() {
            cash = 1.0;
            cost_total = 0.0;
            turnover_total = 0.0;
            continue;
        }
        dates.push(d);
        cash_days += usize::from(shares.is_empty());
        invested.push(marked(&shares, 0.0, d));
        nav.push(marked(&shares, cash, d));
        bench.push(prices.asof("SPY", d).map_or(f64::NAN, |x| x.1) / spy_first);
    }
    if dates.is_empty() {
        return Err("the strategy held no position on any rebalance date".into());
    }
    let (fund, bench_perf) = (perf(&nav, &dates), perf(&bench, &dates));
    Ok(Report { strategy: strat.name().to_string(), dates, nav, bench, rebalances: rdays.len(), turnover_total, cost_total, skipped, stale_sales, cash_days, scored: strat.scored_counts(), targets, trades, invested, holdings, signals, fund, bench_perf })
}

#[cfg(test)]
#[path = "portfolio_tests.rs"]
mod tests;
