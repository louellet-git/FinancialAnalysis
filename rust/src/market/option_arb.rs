//! Static no-arbitrage checks of one stored option chain, at executable prices: buy at the ask, sell at the bid.
//!
//! Pure functions, no I/O. A break at mid prices only is not a finding. A break here is a quote pair that
//! breaks a bound at executable prices; it is not a profit (no costs, no borrow, no time of the quotes, early
//! exercise). A series is one root and one expiry.
//!
//! Checks (K1 < K2 < K3 are strikes of one series and one type):
//! 1. Monotony. Call: bid C(K2) > ask C(K1). Put: bid P(K1) > ask P(K2). All strike pairs.
//! 2. Slope. Call: bid C(K1) - ask C(K2) > K2 - K1. Put: bid P(K2) - ask P(K1) > K2 - K1. All strike pairs.
//! 3. Butterfly. w = (K3 - K2) / (K3 - K1): bid X(K2) > w ask X(K1) + (1 - w) ask X(K3). Consecutive strike triples.
//! 4. Calendar (American options only). Same root, type and strike, T1 < T2: bid X(T1) > ask X(T2). All expiry pairs;
//!    the pair is counted on the series of T2.
//! 5. Parity upper bound (American options only): bid C - ask P > S - K df. S is the snapshot spot; a stock price has
//!    no bid and no ask, so the spot is a last price of the same file.
//! 6. Intrinsic (American options only): ask below the intrinsic value. The quote leaves the other checks.
//! 7. Bound (American options only): bid C > S, or bid P > K. The quote leaves the other checks.
//!
//! A quote is used when ask >= bid > 0. A quote with bid 0 (or no bid) and an ask above 0 is a buy-only quote: its
//! ask is a buy leg and it is never a sell leg. The other quotes are counted by reason in `Report::dropped`.
//!
//! A quote is marked when its Black-76 implied volatility (forward from put-call parity, mid of bid and ask) is far from
//! the median of its two neighbours on each side in the same series and type (`CheckOpts::iv_mark`). A break with a marked
//! leg is counted apart. The marker is a flag on the quote: the checks still use it.

use super::option_history::occ_root;
use super::option_iv::{forward_from_parity, forward_from_parity_blind, implied_vol};
use super::options::OptionChainSnapshot;
use crate::dcf::stats::median;
use crate::trading::calendar::parse_iso;
use std::collections::{BTreeMap, BTreeSet};

pub const CHECK_NAMES: [&str; 7] = ["monotony", "slope", "butterfly", "calendar", "parity", "intrinsic", "bound"];
/// The register id of each check, in the order of `CHECK_NAMES` (`arbitrage/register/<ID>.md`). A test reads the folder.
pub const CHECK_IDS: [&str; 7] = ["OPT-MONOTONY", "OPT-SLOPE", "OPT-BUTTERFLY", "OPT-CALENDAR", "OPT-PARITY-UPPER", "OPT-INTRINSIC", "OPT-BOUND"];
/// Index of the checks that remove a quote (intrinsic, bound).
pub const REMOVING: [usize; 2] = [5, 6];
const EPS: f64 = 1e-9;

// This list is the single source: `option_history::index_info` names (SPX, VIX) are in it (a test checks this). OEX is American and is not in it.
// The options on VIX settle on a VIX future, not on the index, so S (and the forward from the spot) is not the underlying of a VIX option: the VIX checks are untested.
/// The indexes with European options (cash settled): no calendar test, no parity bound, no intrinsic test, no bound.
pub const EUROPEAN_INDEXES: [&str; 12] = ["SPX", "SPXW", "XSP", "NDX", "NDXP", "XND", "RUT", "RUTW", "VIX", "VIXW", "DJX", "XEO"];

pub fn is_european(ticker: &str) -> bool {
    EUROPEAN_INDEXES.contains(&ticker.to_uppercase().as_str())
}

/// The size bands of the breaks, in dollars for one share: below 0.10, 0.10 to 1, 1 to 10, 10 and above.
pub const BAND_NAMES: [&str; 4] = ["below 0.10", "0.10 to 1", "1 to 10", "10 and above"];

pub fn band_of(size: f64) -> usize {
    if size < 0.10 {
        0
    } else if size < 1.0 {
        1
    } else if size < 10.0 {
        2
    } else {
        3
    }
}

#[derive(Debug, Clone, Copy)]
pub struct CheckOpts {
    /// A break below this size (USD) is not counted or listed.
    pub min_size: f64,
    /// A quote is marked when its implied volatility differs from the median of its neighbours by more than this (volatility, 0.10 = 10 points). 0 or less: no marking.
    pub iv_mark: f64,
    /// Keep only the quotes out of the money or within 1 % of the forward of their series: a call with K >= 0.99 F, a put with K <= 1.01 F (the rule of the volatility fit).
    pub otm: bool,
}

impl Default for CheckOpts {
    fn default() -> Self {
        CheckOpts { min_size: 0.0, iv_mark: 0.10, otm: false }
    }
}

/// The tick of a price: 0.01 below $3, else 0.05 (the penny pilot rule; an assumption for the ticks, not a rule of each class).
pub fn tick_of(price: f64) -> f64 {
    if price < 3.0 {
        0.01
    } else {
        0.05
    }
}

#[derive(Debug, Clone)]
struct Used {
    symbol: String,
    call: bool,
    strike: f64,
    /// 0 for a buy-only quote.
    bid: f64,
    ask: f64,
}

impl Used {
    fn buy_only(&self) -> bool {
        self.bid <= 0.0
    }
}

#[derive(Debug, Clone)]
pub struct Break {
    /// 0 to 6: index in `CHECK_NAMES`.
    pub check: usize,
    pub root: String,
    pub expiry: String,
    /// The amount by which the bound is broken, in dollars (for one share).
    pub size: f64,
    /// The size in ticks; the tick is by the highest price among the legs.
    pub ticks: f64,
    pub text: String,
    /// The contract symbols of the legs.
    pub symbols: Vec<String>,
    /// A leg is a marked quote (far from its neighbours in implied volatility).
    pub marked: bool,
    /// The earliest expiry among the legs (a calendar break has two expiries).
    pub min_expiry: String,
}

#[derive(Debug, Clone, Default)]
pub struct SeriesRow {
    pub root: String,
    pub expiry: String,
    pub days: i64,
    pub quotes_used: usize,
    pub tests: [usize; 7],
    /// Tests in `tests` that could not run: the leg that is sold has no bid (a buy-only quote). Not tested, not pass.
    pub not_tested: [usize; 7],
    pub breaks: [usize; 7],
    /// The number of distinct quotes in at least one break of the series.
    pub distinct: usize,
    /// The number of marked quotes of the series.
    pub marked: usize,
    /// The number of breaks with no marked leg.
    pub clean: usize,
    pub largest: f64,
    /// The parity forward from the mids of the strikes nearest the spot.
    pub forward: Option<f64>,
    pub rate: Option<f64>,
    /// q = r - ln(F / S) / t. An approximation for American options.
    pub implied_div: Option<f64>,
}

#[derive(Debug, Clone, Default)]
pub struct Dropped {
    /// No bid (or 0) and no ask above 0.
    pub no_bid: usize,
    pub no_ask: usize,
    pub ask_below_bid: usize,
    pub bad_symbol: usize,
    pub bad_expiry: usize,
    /// An expiry on or before the snapshot date.
    pub past_expiry: usize,
    /// An option type that is not "call" or "put".
    pub bad_type: usize,
}

impl Dropped {
    pub fn total(&self) -> usize {
        self.no_bid + self.no_ask + self.ask_below_bid + self.bad_symbol + self.bad_expiry + self.past_expiry + self.bad_type
    }
}

#[derive(Debug, Clone, Default)]
pub struct Report {
    pub rows: Vec<SeriesRow>,
    pub breaks: Vec<Break>,
    pub dropped: Dropped,
    pub quotes_total: usize,
    pub quotes_used: usize,
    /// Used quotes with bid 0 and an ask above 0 (buy legs only).
    pub buy_only: usize,
    /// Used quotes with bid = ask (flagged; the check still uses them).
    pub locked: usize,
    /// Quotes with an ask below the intrinsic value (American options): not used in the other checks.
    pub below_intrinsic: usize,
    /// Quotes with a bid above the bound (call above S, put above K): not used in the other checks.
    pub above_bound: usize,
    /// Quotes removed by the out-of-the-money filter, and the series with no forward (no filter).
    pub otm_removed: usize,
    pub otm_no_forward: usize,
    /// The marked quotes (symbols).
    pub marked: BTreeSet<String>,
    pub opts: Option<CheckOpts>,
    /// The symbols removed by the strike filter.
    pub removed: BTreeSet<String>,
    /// With the strike filter: the breaks of the run without the filter that have a removed leg (set by the caller).
    pub removed_leg_breaks: Option<usize>,
}

impl Report {
    /// The breaks of the checks 1 to 5 (not the removing checks) and their number in the four size bands.
    pub fn bands(&self, clean_only: bool) -> [usize; 4] {
        let mut n = [0; 4];
        for b in self.breaks.iter().filter(|b| !REMOVING.contains(&b.check) && !(clean_only && b.marked)) {
            n[band_of(b.size)] += 1;
        }
        n
    }
}

type StrikeMap<'a> = BTreeMap<(String, bool, u64), Vec<(&'a String, &'a Used)>>;

fn push_break(out: &mut Vec<Break>, check: usize, root: &str, expiry: &str, size: f64, legs: &[(&str, f64)], text: String) {
    let top = legs.iter().map(|l| l.1).fold(0.0, f64::max);
    out.push(Break { check, root: root.into(), expiry: expiry.into(), size, ticks: size / tick_of(top), text, symbols: legs.iter().map(|l| l.0.to_string()).collect(), marked: false, min_expiry: expiry.into() });
}

fn kind(call: bool) -> &'static str {
    if call {
        "call"
    } else {
        "put"
    }
}

/// The symbols of the quotes of one side (one type) whose implied volatility is far from the median of their neighbours:
/// up to 2 neighbours below and 2 above in the strike order, among the quotes that have an implied volatility. At least
/// 2 neighbours are needed. A quote without a bid has no mid and no volatility.
fn marked_quotes(side: &[&Used], call: bool, forward: f64, t: f64, df: f64, threshold: f64) -> Vec<String> {
    let ivs: Vec<(&Used, f64)> = side.iter().filter(|q| q.bid > 0.0).filter_map(|q| implied_vol(call, 0.5 * (q.bid + q.ask), forward, q.strike, t, df).map(|v| (*q, v))).collect();
    let mut out = Vec::new();
    for (pos, (q, iv)) in ivs.iter().enumerate() {
        let mut nb: Vec<f64> = ivs[pos.saturating_sub(2)..pos].iter().map(|x| x.1).collect();
        nb.extend(ivs[pos + 1..(pos + 3).min(ivs.len())].iter().map(|x| x.1));
        if nb.len() >= 2 && median(&nb).is_some_and(|m| (iv - m).abs() > threshold) {
            out.push(q.symbol.clone());
        }
    }
    out
}

/// Run the checks. `american`: stocks and ETFs (false for a European index such as SPX: no calendar, parity, intrinsic or bound test).
/// `rate(date, t)` gives the rate for `t` years (a flat rate or a curve); the date is the snapshot date.
pub fn check_chain(snap: &OptionChainSnapshot, american: bool, rate: &mut dyn FnMut(&str, f64) -> Result<f64, String>, opts: &CheckOpts) -> Result<Report, String> {
    let day = parse_iso(&snap.snapshot_date).ok_or_else(|| format!("bad snapshot date {}", snap.snapshot_date))?;
    let mut rep = Report { quotes_total: snap.quotes.len(), opts: Some(*opts), ..Default::default() };
    let mut series: BTreeMap<(String, String), Vec<Used>> = BTreeMap::new();
    for q in &snap.quotes {
        let root = occ_root(&q.contract_symbol);
        if root.is_empty() {
            rep.dropped.bad_symbol += 1;
            continue;
        }
        let Some(exp_day) = parse_iso(&q.expiry) else {
            rep.dropped.bad_expiry += 1;
            continue;
        };
        if exp_day <= day {
            rep.dropped.past_expiry += 1;
            continue;
        }
        if q.option_type != "call" && q.option_type != "put" {
            rep.dropped.bad_type += 1;
            continue;
        }
        let bid = q.bid.unwrap_or(0.0);
        let Some(ask) = q.ask else {
            rep.dropped.no_ask += 1;
            continue;
        };
        let no_bid = bid.is_nan() || bid <= 0.0;
        if no_bid && (ask.is_nan() || ask <= 0.0) {
            rep.dropped.no_bid += 1;
            continue;
        }
        if !no_bid && (ask.is_nan() || ask < bid) {
            rep.dropped.ask_below_bid += 1;
            continue;
        }
        if no_bid {
            rep.buy_only += 1;
        } else if bid == ask {
            rep.locked += 1;
        }
        rep.quotes_used += 1;
        series.entry((root, q.expiry.clone())).or_default().push(Used { symbol: q.contract_symbol.clone(), call: q.option_type == "call", strike: q.strike, bid: if no_bid { 0.0 } else { bid }, ask });
    }
    let mut rows: BTreeMap<(String, String), SeriesRow> = BTreeMap::new();
    let mut breaks: Vec<Break> = Vec::new();

    let mut good: BTreeMap<(String, String), Vec<Used>> = BTreeMap::new();
    let spot = snap.spot_price.filter(|s| *s > 0.0);
    for ((root, expiry), all) in &series {
        let days = parse_iso(expiry).map_or(0, |e| (e - day) as i64);
        let t = days as f64 / 365.0;
        let r = rate(&snap.snapshot_date, t.max(1.0 / 365.0))?;
        let df = (-r * t).exp();
        let mut row = SeriesRow { root: root.clone(), expiry: expiry.clone(), days, rate: Some(r), ..Default::default() };
        let filtered: Vec<Used>;
        let all: &Vec<Used> = if opts.otm {
            let mut pairs = Vec::new();
            for c in all.iter().filter(|q| q.call && !q.buy_only()) {
                if let Some(p) = all.iter().find(|q| !q.call && !q.buy_only() && q.strike == c.strike) {
                    pairs.push((c.strike, 0.5 * (c.bid + c.ask), 0.5 * (p.bid + p.ask)));
                }
            }
            let fwd = spot.and_then(|s| forward_from_parity(&pairs, s, df)).or_else(|| forward_from_parity_blind(&pairs, df));
            match fwd {
                Some(f) => {
                    filtered = all.iter().filter(|q| if q.call { q.strike >= 0.99 * f } else { q.strike <= 1.01 * f }).cloned().collect();
                    rep.otm_removed += all.len() - filtered.len();
                    rep.removed.extend(all.iter().filter(|q| !filtered.iter().any(|k| k.symbol == q.symbol)).map(|q| q.symbol.clone()));
                    &filtered
                }
                None => {
                    rep.otm_no_forward += 1;
                    all
                }
            }
        } else {
            all
        };
        // 5 intrinsic (American options): an ask below the intrinsic value. Buy at the ask and exercise at once.
        // 6 bound: a bid above S (call) or K (put): sell it. S is a last price of the file, not a bid or an ask, and the quotes
        // are not at one time. A quote of these two checks leaves the other checks.
        let mut quotes: Vec<Used> = Vec::new();
        for q in all {
            if let (true, Some(s)) = (american, spot) {
                row.tests[5] += 1;
                let intrinsic = if q.call { s - q.strike } else { q.strike - s };
                if q.ask + EPS < intrinsic {
                    rep.below_intrinsic += 1;
                    push_break(&mut breaks, 5, root, expiry, intrinsic - q.ask, &[(&q.symbol, q.ask)], format!("{}: ask {} of {} is below the intrinsic value {:.4} (S {:.2} less K, or K less S; S is a last price)", kind(q.call), q.ask, q.symbol, intrinsic, s));
                    continue;
                }
                if !q.buy_only() {
                    row.tests[6] += 1;
                    let cap = if q.call { s } else { q.strike };
                    if q.bid > cap + EPS {
                        rep.above_bound += 1;
                        push_break(&mut breaks, 6, root, expiry, q.bid - cap, &[(&q.symbol, q.bid)], format!("{}: bid {} of {} is above {:.2} ({}; S is a last price)", kind(q.call), q.bid, q.symbol, cap, if q.call { "S" } else { "K" }));
                        continue;
                    }
                }
            }
            quotes.push(q.clone());
        }
        row.quotes_used = quotes.len();
        for call in [true, false] {
            let mut side: Vec<&Used> = quotes.iter().filter(|q| q.call == call).collect();
            side.sort_by(|a, b| a.strike.total_cmp(&b.strike));
            let tag = kind(call);
            for i in 0..side.len() {
                for j in i + 1..side.len() {
                    let (a, b) = (side[i], side[j]);
                    if a.strike >= b.strike {
                        continue; // a duplicate strike
                    }
                    // 1 monotony: the lower-strike call is worth more; the higher-strike put is worth more.
                    row.tests[0] += 1;
                    let (cheap, dear) = if call { (b, a) } else { (a, b) }; // `dear` must be worth at least `cheap`
                    if cheap.buy_only() {
                        row.not_tested[0] += 1;
                    }
                    let size = cheap.bid - dear.ask;
                    if !cheap.buy_only() && size > EPS {
                        push_break(&mut breaks, 0, root, expiry, size, &[(&cheap.symbol, cheap.bid), (&dear.symbol, dear.ask)], format!("{tag}: bid {} of {} is above ask {} of {}", cheap.bid, cheap.symbol, dear.ask, dear.symbol));
                    }
                    // 2 slope: the price difference is not more than the strike difference.
                    row.tests[1] += 1;
                    let width = b.strike - a.strike;
                    let (s, l) = if call { (a, b) } else { (b, a) };
                    if s.buy_only() {
                        row.not_tested[1] += 1;
                    }
                    let size = s.bid - l.ask - width;
                    if !s.buy_only() && size > EPS {
                        push_break(&mut breaks, 1, root, expiry, size, &[(&s.symbol, s.bid), (&l.symbol, l.ask)], format!("{tag}: bid {} of {} less ask {} of {} is above the strike difference {}", s.bid, s.symbol, l.ask, l.symbol, width));
                    }
                }
            }
            // 3 butterfly on consecutive strikes
            for w3 in side.windows(3) {
                let (a, m, b) = (w3[0], w3[1], w3[2]);
                if !(a.strike < m.strike && m.strike < b.strike) {
                    continue;
                }
                row.tests[2] += 1;
                if m.buy_only() {
                    row.not_tested[2] += 1;
                }
                let w = (b.strike - m.strike) / (b.strike - a.strike);
                let bound = w * a.ask + (1.0 - w) * b.ask;
                let size = m.bid - bound;
                if !m.buy_only() && size > EPS {
                    push_break(&mut breaks, 2, root, expiry, size, &[(&m.symbol, m.bid), (&a.symbol, a.ask), (&b.symbol, b.ask)], format!("{tag}: bid {} of {} is above {:.4} = {:.4} x ask {} of {} + {:.4} x ask {} of {}", m.bid, m.symbol, bound, w, a.ask, a.symbol, 1.0 - w, b.ask, b.symbol));
                }
            }
        }
        // 4 parity upper bound, and the implied dividend (a quote with no bid has no mid: it is not in the pairs)
        let mut pairs_mid = Vec::new();
        for c in quotes.iter().filter(|q| q.call) {
            let Some(p) = quotes.iter().find(|q| !q.call && q.strike == c.strike) else { continue };
            if !(c.buy_only() || p.buy_only()) {
                pairs_mid.push((c.strike, 0.5 * (c.bid + c.ask), 0.5 * (p.bid + p.ask)));
            }
            if let (true, Some(s)) = (american, spot) {
                row.tests[4] += 1;
                if c.buy_only() {
                    row.not_tested[4] += 1;
                }
                let bound = s - c.strike * df;
                let size = c.bid - p.ask - bound;
                if !c.buy_only() && size > EPS {
                    push_break(&mut breaks, 4, root, expiry, size, &[(&c.symbol, c.bid), (&p.symbol, p.ask)], format!("bid {} of {} less ask {} of {} is above S - K df = {:.4} (S {:.2} is a last price, not a bid or ask)", c.bid, c.symbol, p.ask, p.symbol, bound, s));
                }
            }
        }
        if let Some(s) = spot {
            if let Some(f) = forward_from_parity(&pairs_mid, s, df) {
                row.forward = Some(f);
                if days > 0 {
                    row.implied_div = Some(r - (f / s).ln() / t);
                }
            }
        }
        // the marker: implied volatility against the neighbours
        if opts.iv_mark > 0.0 {
            let forward = row.forward.or_else(|| forward_from_parity_blind(&pairs_mid, df)).or(spot.map(|s| s / df));
            if let Some(f) = forward {
                for call in [true, false] {
                    let mut side: Vec<&Used> = quotes.iter().filter(|q| q.call == call).collect();
                    side.sort_by(|a, b| a.strike.total_cmp(&b.strike));
                    for sym in marked_quotes(&side, call, f, t, df, opts.iv_mark) {
                        if rep.marked.insert(sym) {
                            row.marked += 1;
                        }
                    }
                }
            }
        }
        good.insert((root.clone(), expiry.clone()), quotes);
        rows.insert((root.clone(), expiry.clone()), row);
    }

    // 3 calendar, American only
    if american {
        let mut by_strike: StrikeMap = BTreeMap::new();
        for ((root, expiry), quotes) in &good {
            for q in quotes {
                by_strike.entry((root.clone(), q.call, q.strike.to_bits())).or_default().push((expiry, q));
            }
        }
        for ((root, call, _), mut v) in by_strike {
            v.sort_by(|a, b| a.0.cmp(b.0));
            for i in 0..v.len() {
                for j in i + 1..v.len() {
                    let ((e1, q1), (e2, q2)) = (v[i], v[j]);
                    if let Some(row) = rows.get_mut(&(root.clone(), e2.clone())) {
                        row.tests[3] += 1;
                        if q1.buy_only() {
                            row.not_tested[3] += 1;
                        }
                    }
                    let size = q1.bid - q2.ask;
                    if !q1.buy_only() && size > EPS {
                        push_break(&mut breaks, 3, &root, e2, size, &[(&q1.symbol, q1.bid), (&q2.symbol, q2.ask)], format!("{}: bid {} of {} ({e1}) is above ask {} of {} ({e2})", kind(call), q1.bid, q1.symbol, q2.ask, q2.symbol));
                        if let Some(b) = breaks.last_mut() {
                            b.min_expiry = e1.clone();
                        }
                    }
                }
            }
        }
    }

    breaks.retain(|b| b.size >= opts.min_size);
    for b in breaks.iter_mut() {
        b.marked = b.symbols.iter().any(|s| rep.marked.contains(s));
    }
    breaks.sort_by(|a, b| b.size.total_cmp(&a.size));
    let mut seen: BTreeMap<(String, String), BTreeSet<&str>> = BTreeMap::new();
    for b in &breaks {
        let key = (b.root.clone(), b.expiry.clone());
        if let Some(row) = rows.get_mut(&key) {
            row.breaks[b.check] += 1;
            row.largest = row.largest.max(b.size);
            if !b.marked {
                row.clean += 1;
            }
        }
        seen.entry(key).or_default().extend(b.symbols.iter().map(String::as_str));
    }
    for (key, set) in &seen {
        if let Some(row) = rows.get_mut(key) {
            row.distinct = set.len();
        }
    }
    rep.rows = rows.into_values().collect();
    rep.rows.sort_by(|a, b| (&a.expiry, &a.root).cmp(&(&b.expiry, &b.root)));
    rep.breaks = breaks;
    Ok(rep)
}

/// The breaks of a run without the strike filter (`all`) that have a leg removed by the strike filter of the run `filtered`.
pub fn breaks_with_removed_leg(all: &Report, filtered: &Report) -> usize {
    all.breaks.iter().filter(|b| b.symbols.iter().any(|s| filtered.removed.contains(s))).count()
}

/// The result of the comparison of two days of one chain.
#[derive(Debug, Clone)]
pub struct Compare {
    pub date1: String,
    pub date2: String,
    /// The breaks of day 1 (checks 1 to 5; the removing checks 6 and 7 are listed apart) and the number of them.
    pub total: usize,
    /// Breaks whose series has an expiry on or before day 2: they cannot stay.
    pub expired: usize,
    /// The breaks of day 1 with the same check and the same legs on day 2: (break of day 1, size on day 2).
    pub stay: Vec<(Break, f64)>,
    /// The same for the removing checks (intrinsic, bound): the quote on both days.
    pub total_removing: usize,
    pub stay_removing: usize,
}

/// Which breaks of `a` (day 1) stay on `b` (day 2): the same check and the same legs. A leg is a contract symbol.
pub fn compare(a: &Report, b: &Report, date1: &str, date2: &str) -> Compare {
    let key = |x: &Break| (x.check, { let mut s = x.symbols.clone(); s.sort(); s });
    let on_b: BTreeMap<(usize, Vec<String>), f64> = b.breaks.iter().map(|x| (key(x), x.size)).collect();
    let mut c = Compare { date1: date1.into(), date2: date2.into(), total: 0, expired: 0, stay: Vec::new(), total_removing: 0, stay_removing: 0 };
    for x in &a.breaks {
        let hit = on_b.get(&key(x)).copied();
        if REMOVING.contains(&x.check) {
            c.total_removing += 1;
            c.stay_removing += hit.is_some() as usize;
            continue;
        }
        c.total += 1;
        if x.min_expiry.as_str() <= date2 {
            c.expired += 1;
        }
        if let Some(sz) = hit {
            c.stay.push((x.clone(), sz));
        }
    }
    c
}

pub fn render_compare(ticker: &str, c: &Compare, top: usize) -> String {
    let marked = c.stay.iter().filter(|(b, _)| b.marked).count();
    let mut s = format!(
        "\ncompare {ticker} {} with {}: {} breaks (checks 1 to 5) on {}; {} cannot stay (an expiry on or before {}); {} stay (same check, same legs): {} with a marked leg, {} without. Intrinsic and bound breaks: {} of {} stay.\n",
        c.date1, c.date2, c.total, c.date1, c.expired, c.date2, c.stay.len(), marked, c.stay.len() - marked, c.stay_removing, c.total_removing
    );
    let mut stay: Vec<&(Break, f64)> = c.stay.iter().collect();
    stay.sort_by(|a, b| b.0.size.total_cmp(&a.0.size));
    for (b, sz2) in stay.iter().take(top).map(|x| (&x.0, x.1)) {
        s.push_str(&format!("  {:>9.2} $ on {}, {:>9.2} $ on {}  {} {} {}{}: {}\n", b.size, c.date1, sz2, c.date2, b.root, b.expiry, CHECK_NAMES[b.check], if b.marked { " (marked leg)" } else { "" }, b.text));
    }
    s.push_str(&format!("  Day 2 ({}) is read with no size floor, so a small break of day 1 can stay.\n", c.date2));
    s.push_str("  A break that stays is more likely a quote that is kept, or a price. It is not shown to be tradable: the time of the quotes and the costs are not known.\n");
    s
}

/// The stored quotes of the legs of the `top` largest breaks. For the screen only: do not write this text to a file.
pub fn render_detail(snap: &OptionChainSnapshot, rep: &Report, top: usize) -> String {
    let quotes: BTreeMap<&str, _> = snap.quotes.iter().map(|q| (q.contract_symbol.as_str(), q)).collect();
    fn show<T: std::fmt::Display>(v: Option<T>) -> String {
        v.map_or("-".to_string(), |x| x.to_string())
    }
    let mut s = format!("\nraw quotes of the {} largest breaks (screen only; {:?} quotes: a break measures the feed, it is not an arbitrage):\n", top.min(rep.breaks.len()), snap.quote_kind.as_deref().unwrap_or("delayed"));
    for (n, b) in rep.breaks.iter().take(top).enumerate() {
        s.push_str(&format!("{}. {} {} {} size {:.2}{}\n", n + 1, CHECK_NAMES[b.check], b.root, b.expiry, b.size, if b.marked { " (marked leg)" } else { "" }));
        for q in b.symbols.iter().filter_map(|x| quotes.get(x.as_str())) {
            s.push_str(&format!("   {:<22} bid {:>9} ask {:>9} last {:>9} volume {:>8} open interest {:>8}\n", q.contract_symbol, show(q.bid), show(q.ask), show(q.last_price), show(q.volume), show(q.open_interest)));
        }
    }
    s
}

/// The text for a person: the table of the series, the largest breaks, the bands, the limits.
pub fn render(ticker: &str, snap: &OptionChainSnapshot, rep: &Report, american: bool, top: usize) -> String {
    let mut s = String::new();
    let d = &rep.dropped;
    let opts = rep.opts.unwrap_or_default();
    s.push_str(&format!(
        "options check {ticker} {}: spot {} ({}), {} quotes, {} used ({} with bid 0 and an ask above 0: buy legs only), {} dropped (no bid and no ask above 0: {}, ask missing: {}, ask below bid: {}, bad symbol: {}, bad expiry: {}, expiry on or before the snapshot date: {}, option type not call or put: {}); {} used quotes have an ask below the intrinsic value and {} have a bid above S or K: they are removed from the other checks. {} quotes are marked (implied volatility more than {:.0} points from the median of the neighbours). Size floor: {} USD. {}\n",
        snap.snapshot_date,
        snap.spot_price.map_or("none".to_string(), |x| format!("{x:.2}")),
        if american { "American options" } else { "European index: no calendar test, no parity bound, no intrinsic test, no bound test" },
        rep.quotes_total,
        rep.quotes_used,
        rep.buy_only,
        d.total(),
        d.no_bid,
        d.no_ask,
        d.ask_below_bid,
        d.bad_symbol,
        d.bad_expiry,
        d.past_expiry,
        d.bad_type,
        rep.below_intrinsic,
        rep.above_bound,
        rep.marked.len(),
        opts.iv_mark * 100.0,
        opts.min_size,
        if opts.otm {
            format!("Strike filter on ({}): only quotes out of the money or within 1 % of the forward of their series (call K >= 0.99 F, put K <= 1.01 F); {} quotes removed; {} series had no forward and were not filtered. --all-strikes turns it off.", if american { "--otm" } else { "default for a European index" }, rep.otm_removed, rep.otm_no_forward)
        } else {
            "Strike filter off: all strikes.".to_string()
        }
    ));
    match snap.source.as_deref() {
        None => s.push_str(&format!("source none, quote_kind {:?}: a file with no source field is a Cboe delayed snapshot; the file has no time of the quotes.\n\n", snap.quote_kind)),
        Some("alpaca") => s.push_str(&format!("source alpaca, feed {:?}, quote_kind {:?}: Alpaca indicative feed: modified quotes, not executable prices (#280). A break here is not a finding.\n\n", snap.feed, snap.quote_kind)),
        Some(other) => s.push_str(&format!("source {other}, feed {:?}, quote_kind {:?}: the time and the kind of the quotes must be checked before a break is a finding.\n\n", snap.feed, snap.quote_kind)),
    }
    s.push_str("Each cell is breaks/tests. int = ask below intrinsic value, bnd = bid above S or K (American options only; S is a last price, not a bid or ask; the quotes are not at one time), distinct = quotes in at least one break, marked = marked quotes, clean = breaks with no marked leg. mono = monotony, slope, bfly = butterfly, cal = calendar (counted on the later expiry), par = parity bound.\n");
    s.push_str(&format!("{:<6} {:<10} {:>4} {:>6} {:>9} {:>7} {:>9} {:>9} {:>9} {:>9} {:>9} {:>8} {:>6} {:>6} {:>9} {:>8} {:>7}\n", "root", "expiry", "days", "quotes", "int", "bnd", "mono", "slope", "bfly", "cal", "par", "distinct", "marked", "clean", "max $", "rate %", "q %"));
    for r in &rep.rows {
        let cell = |i: usize| format!("{}/{}", r.breaks[i], r.tests[i]);
        s.push_str(&format!(
            "{:<6} {:<10} {:>4} {:>6} {:>9} {:>7} {:>9} {:>9} {:>9} {:>9} {:>9} {:>8} {:>6} {:>6} {:>9.2} {:>8} {:>7}\n",
            r.root,
            r.expiry,
            r.days,
            r.quotes_used,
            cell(5),
            cell(6),
            cell(0),
            cell(1),
            cell(2),
            cell(3),
            cell(4),
            r.distinct,
            r.marked,
            r.clean,
            r.largest,
            r.rate.map_or("-".into(), |x| format!("{:.2}", x * 100.0)),
            r.implied_div.map_or("-".into(), |x| format!("{:.2}", x * 100.0)),
        ));
    }
    let removing = rep.breaks.iter().filter(|b| REMOVING.contains(&b.check)).count();
    let rest: Vec<&Break> = rep.breaks.iter().filter(|b| !REMOVING.contains(&b.check)).collect();
    let clean: Vec<&Break> = rest.iter().copied().filter(|b| !b.marked).collect();
    s.push_str(&format!(
        "\nbreaks: {} (intrinsic and bound: {removing}; checks 1 to 5 after the removal: {}, of which with a marked leg: {}, with no marked leg: {})\n",
        rep.breaks.len(),
        rest.len(),
        rest.len() - clean.len(),
        clean.len()
    ));
    if let Some(n) = rep.removed_leg_breaks {
        s.push_str(&format!("breaks with a removed leg: {n} (breaks of the run without the strike filter that have a leg removed by the filter)\n"));
    }
    let (all, cl) = (rep.bands(false), rep.bands(true));
    s.push_str("size bands of the checks 1 to 5 (USD for one share): all breaks / breaks with no marked leg\n");
    for i in 0..4 {
        s.push_str(&format!("  {:<13} {:>6} / {:>6}\n", BAND_NAMES[i], all[i], cl[i]));
    }
    s.push_str(&format!("the {} largest of the checks 1 to 5 with no marked leg:\n", top.min(clean.len())));
    for b in clean.iter().take(top) {
        s.push_str(&format!("  {:>9.2} $ {:>8.1} ticks  {} {} {}: {}\n", b.size, b.ticks, b.root, b.expiry, CHECK_NAMES[b.check], b.text));
    }
    let marked_rest: Vec<&&Break> = rest.iter().filter(|b| b.marked).collect();
    s.push_str(&format!("the {} largest of the checks 1 to 5 with a marked leg:\n", top.min(marked_rest.len())));
    for b in marked_rest.iter().take(top) {
        s.push_str(&format!("  {:>9.2} $ {:>8.1} ticks  {} {} {}: {}\n", b.size, b.ticks, b.root, b.expiry, CHECK_NAMES[b.check], b.text));
    }
    s.push_str(&format!("the {} largest intrinsic and bound breaks:\n", top.min(removing)));
    for b in rep.breaks.iter().filter(|b| REMOVING.contains(&b.check)).take(top) {
        s.push_str(&format!("  {:>9.2} $ {:>8.1} ticks  {} {} {}: {}\n", b.size, b.ticks, b.root, b.expiry, CHECK_NAMES[b.check], b.text));
    }
    s.push_str("\nNotes:\n");
    s.push_str("  Prices are executable: buy at the ask, sell at the bid. A break is not a profit: no costs, no borrow, no time of the quotes, early exercise not priced.\n");
    s.push_str("  A quote with bid 0 is a buy leg only (its ask), never a sell leg.\n");
    s.push_str("  Ticks: size / tick, tick 0.01 below $3, else 0.05, by the highest price among the legs.\n");
    s.push_str("  Monotony and slope use all strike pairs, so one bad quote makes many breaks. Butterfly uses consecutive strikes.\n");
    s.push_str("  Marked quote: Black-76 implied volatility of the mid, forward from parity, against the median of up to 2 neighbours on each side (same series and type). A marked quote is flagged and still used. An American quote deep in the money can have a distorted volatility.\n");
    s.push_str("  Parity: the stock price has no bid and no ask; S is the snapshot spot. q = r - ln(F / S) / t, F from the mids of the 3 strikes nearest the spot: an approximation for American options (early exercise and borrow are inside q).\n");
    s
}

#[cfg(test)]
#[path = "option_arb_tests.rs"]
mod tests;
