//! `fa macro option-bars`: the Alpaca daily option bars of GLD and URA contracts for each month end from 2024-02 (design page
//! `2026-12-06-e7-macro-model-design.md`, "Alpaca contract choice"; R1, section 4, item 6). Ticket `T-20261214-e7-loaders`.
//!
//! For each month the command takes the last close of the month (stock bar, raw price), lists the calls and puts (active and
//! expired) with an expiry 1 to `MAX_DAYS` days after it and a strike near the close, and reads their daily bars of that month.
//! The answer goes into the LOCAL session cache only: `<cache>/<T>/option_bars/<YYYY-MM>.json`. The bars are Alpaca "Content":
//! no copy in git, in the data store or on a page; a page shows results only (`docs/DATA-SOURCES.md`, "Historical option
//! data"). Our plan gives the indicative feed: each value is "indicative", not an exchange trade.
//!
//! Only market data is read (stock bars, option bars, the contract list). No order endpoint is called. One request each
//! `PAUSE` seconds (60 a minute or less).
//!
//! The table applies the contract choice of the page and measures what exists. It does not invert a price.
//!
//! The contract list is the list of TODAY: it holds expiries that were listed after the month end (Monday to Thursday weeklies).
//! So the table gives the choice two ways: among the expiries with a bar on or before the month-end day (they existed then; the
//! main column) and among all listed expiries. A listed expiry with no trade in the whole month is in the second only.

use super::CmdError;
use crate::market::alpaca::{self, Client, Keys};
use crate::market::option_history::{contract_from_info, ALPACA_BARS_PER_REQUEST};
use crate::market::price_cache;
use mapcheck::dates;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

pub const PAUSE: f64 = 1.05;
pub const FIRST_MONTH: &str = "2024-02";
/// Calendar days: the two expiries of the page are the last up to `TARGET_DAYS` and the first after it.
pub const TARGET_DAYS: i64 = 30;
pub const MAX_DAYS: i64 = 75;
pub const MONEY_LO: f64 = 0.9;
pub const MONEY_HI: f64 = 1.1;
/// The cache close replaces the Alpaca close only when the two agree this closely (a split-adjusted file must not move a
/// strike choice: the strikes are not adjusted).
pub const CLOSE_AGREE: f64 = 0.03;
pub const FEED_NOTE: &str = "Alpaca historical option bars, feed of our plan: indicative (not OPRA)";

pub const USAGE: &str = "\
fa macro option-bars [GLD URA ...] [--from YYYY-MM] [--to YYYY-MM] [--cache DIR] [--refresh]
  Alpaca daily option bars for each month end (default: GLD and URA from 2024-02 to the last complete month): the calls and puts
  with an expiry 1 to 75 days after the last close of the month and a strike 0.9 to 1.1 times that close, with their bars of the
  month. Writes <cache>/<T>/option_bars/<month>.json (local session cache; never commit it or copy it to the store); a month file
  that exists is read and not asked again. Needs APCA_API_KEY_ID and APCA_API_SECRET_KEY. Market data only; 60 requests a minute
  or less. The table gives, for the contract choice of the design page (at the last expiry up to 30 days and the first after 30
  days, the call and the put nearest the close), how many of the 4 legs have volume above 0 on the month-end day: among the
  expiries with a bar by that day (seen), and among all expiries of the list of today (listed; it holds expiries that were
  listed later). The close of the choice is the one of <cache>/<T>/prices.json (official close) when it has the day; else the
  Alpaca IEX close (marked iex).";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DayBar {
    pub date: String,
    pub close: f64,
    pub volume: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Item {
    pub symbol: String,
    pub expiry: String,
    pub call: bool,
    pub strike: f64,
    pub bars: Vec<DayBar>,
}

/// One month end of one underlying, as it goes into the cache.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MonthData {
    pub underlying: String,
    pub month: String,
    /// The last day of the month with a stock bar, and its raw close (US dollars).
    pub day: String,
    pub spot: f64,
    pub feed: String,
    pub read_time: String,
    pub contracts: Vec<Item>,
}

/// One leg of the contract choice of the page.
#[derive(Debug, Clone, PartialEq)]
pub struct Leg {
    pub days: i64,
    pub strike: f64,
    pub call: bool,
    /// The volume of the month-end bar; `None` when the contract has no bar on that day.
    pub volume: Option<f64>,
}

impl Leg {
    /// The rule of the page: a contract counts only if its bar has volume above 0 on that day.
    pub fn counts(&self) -> bool {
        self.volume.is_some_and(|v| v > 0.0)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MonthStat {
    pub month: String,
    pub day: String,
    /// The close that picks the strikes, and where it is from ("cache" or "iex").
    pub spot: f64,
    pub spot_source: &'static str,
    pub listed: usize,
    /// Contracts with volume above 0 on the month-end day.
    pub traded_day: usize,
    /// Contracts with volume above 0 on any day of the month.
    pub traded_month: usize,
    /// The call and the put of the two expiries (up to 4; fewer when an expiry or a type is missing), among the expiries with
    /// a bar on or before the month-end day.
    pub legs: Vec<Leg>,
    /// The same among all listed expiries.
    pub legs_listed: Vec<Leg>,
}

/// `official` is the close of the month-end day in the price cache, when it has one. It picks the strikes (the free stock feed
/// is one exchange, so its last trade can differ from the official close).
pub fn month_stat(m: &MonthData, official: Option<f64>) -> Result<MonthStat, String> {
    let (spot, spot_source) = match official {
        Some(x) if x > 0.0 && (x / m.spot - 1.0).abs() < CLOSE_AGREE => (x, "cache"),
        _ => (m.spot, "iex"),
    };
    let day = dates::parse(&m.day).ok_or_else(|| format!("bad day '{}'", m.day))?;
    let days_to = |c: &Item| dates::parse(&c.expiry).map(|e| e - day).ok_or_else(|| format!("{}: bad expiry '{}'", c.symbol, c.expiry));
    let mut expiries: BTreeMap<i64, Vec<&Item>> = BTreeMap::new();
    for c in &m.contracts {
        expiries.entry(days_to(c)?).or_default().push(c);
    }
    let choose = |seen_only: bool| {
        let existed = |list: &Vec<&Item>| !seen_only || list.iter().any(|c| c.bars.iter().any(|b| b.date <= m.day));
        let before = expiries.range(..=TARGET_DAYS).rev().find(|(_, l)| existed(l));
        let after = expiries.range(TARGET_DAYS + 1..).find(|(_, l)| existed(l));
        let mut legs = Vec::new();
        for (days, list) in before.into_iter().chain(after) {
            for call in [true, false] {
                // The strike nearest to the close; a tie takes the lower strike.
                let nearest = list.iter().filter(|c| c.call == call).min_by(|a, b| (a.strike - spot).abs().total_cmp(&(b.strike - spot).abs()).then(a.strike.total_cmp(&b.strike)));
                if let Some(c) = nearest {
                    legs.push(Leg { days: *days, strike: c.strike, call, volume: c.bars.iter().find(|b| b.date == m.day).map(|b| b.volume) });
                }
            }
        }
        legs
    };
    Ok(MonthStat {
        month: m.month.clone(),
        day: m.day.clone(),
        spot,
        spot_source,
        listed: m.contracts.len(),
        traded_day: m.contracts.iter().filter(|c| c.bars.iter().any(|b| b.date == m.day && b.volume > 0.0)).count(),
        traded_month: m.contracts.iter().filter(|c| c.bars.iter().any(|b| b.volume > 0.0)).count(),
        legs: choose(true),
        legs_listed: choose(false),
    })
}

/// The months from `a` to `b` ("YYYY-MM"), both included.
pub fn months(a: &str, b: &str) -> Result<Vec<String>, String> {
    let index = |m: &str| -> Result<i64, String> {
        let bad = || format!("bad month '{m}' (YYYY-MM)");
        let (y, mo) = m.split_once('-').ok_or_else(bad)?;
        let (yn, mn) = (y.parse::<i64>().map_err(|_| bad())?, mo.parse::<i64>().map_err(|_| bad())?);
        if y.len() == 4 && mo.len() == 2 && (1..=12).contains(&mn) {
            Ok(yn * 12 + mn - 1)
        } else {
            Err(bad())
        }
    };
    Ok((index(a)?..=index(b)?).map(|i| format!("{:04}-{:02}", i / 12, i % 12 + 1)).collect())
}

/// The last (day, close) of each month of the daily closes.
pub fn month_ends(closes: &BTreeMap<String, f64>) -> BTreeMap<String, (String, f64)> {
    closes.iter().filter(|(d, _)| d.len() == 10).map(|(d, c)| (d[..7].to_string(), (d.clone(), *c))).collect()
}

/// Read one month end of one underlying: the contract list (calls and puts, active and expired: 4 lists) and the bars.
pub fn read_month(client: &Client, underlying: &str, month: &str, day: &str, spot: f64, read_time: &str) -> Result<MonthData, String> {
    let d = dates::parse(day).ok_or_else(|| format!("bad day '{day}'"))?;
    let (from, to) = (dates::format(d + 1), dates::format(d + MAX_DAYS));
    let mut list = BTreeMap::new();
    for status in ["active", "inactive"] {
        for call in [true, false] {
            let found = client.contracts_of_type(underlying, status, &from, &to, spot * MONEY_LO, spot * MONEY_HI, call).map_err(|e| format!("{underlying} {month}: the contract list: {e}"))?;
            // An adjusted contract has another root and is left out.
            for c in found.iter().filter_map(|c| contract_from_info(underlying, c)) {
                list.insert(c.symbol.clone(), c);
            }
        }
    }
    let symbols: Vec<String> = list.keys().cloned().collect();
    let mut bars: BTreeMap<String, Vec<DayBar>> = BTreeMap::new();
    for chunk in symbols.chunks(ALPACA_BARS_PER_REQUEST) {
        let got = client.option_bars(chunk, &format!("{month}-01"), day).map_err(|e| format!("{underlying} {month}: the option bars: {e}"))?;
        for (s, v) in got {
            bars.insert(s, v.into_iter().map(|b| DayBar { date: alpaca::ny_day(b.utc).0, close: b.c, volume: b.v }).collect());
        }
    }
    let contracts = list.into_values().map(|c| Item { bars: bars.remove(&c.symbol).unwrap_or_default(), symbol: c.symbol, expiry: c.expiry, call: c.call, strike: c.strike }).collect();
    Ok(MonthData { underlying: underlying.to_string(), month: month.to_string(), day: day.to_string(), spot, feed: FEED_NOTE.to_string(), read_time: read_time.to_string(), contracts })
}

pub fn file_of(cache: &Path, underlying: &str, month: &str) -> PathBuf {
    cache.join(underlying).join("option_bars").join(format!("{month}.json"))
}

/// Each file has Alpaca prices, so git must not take one (`live_closes::refuse_price_file`).
fn refuse_git(cache: &Path, symbols: &[String], months: &[String]) -> Result<(), String> {
    symbols.iter().flat_map(|t| months.iter().map(move |m| file_of(cache, t, m))).try_for_each(|f| crate::market::live_closes::refuse_price_file(&f))
}

fn median(mut v: Vec<usize>) -> usize {
    v.sort_unstable();
    v.get(v.len() / 2).copied().unwrap_or(0)
}

fn counted(legs: &[Leg]) -> usize {
    legs.iter().filter(|l| l.counts()).count()
}

/// The table and the summary of one underlying. `missing` are the months with no stock bar.
pub fn report(underlying: &str, stats: &[MonthStat], missing: &[String]) -> String {
    let mut s = format!("{underlying}: {FEED_NOTE}\nmonth    day          close from  listed traded_day traded_month seen_legs listed_legs (seen: days C/P strike volume)\n");
    for m in stats {
        let legs: Vec<String> = m.legs.iter().map(|l| format!("{}d {}{} {}", l.days, if l.call { "C" } else { "P" }, l.strike, l.volume.map_or("-".to_string(), |v| format!("{v:.0}")))).collect();
        let _ = writeln!(s, "{:<8} {:<10} {:>7.2} {:<5} {:>6} {:>10} {:>12} {:>7}/{} {:>9}/{}  [{}]", m.month, m.day, m.spot, m.spot_source, m.listed, m.traded_day, m.traded_month, counted(&m.legs), m.legs.len(), counted(&m.legs_listed), m.legs_listed.len(), legs.join(", "));
    }
    let with_bars: Vec<&MonthStat> = stats.iter().filter(|m| m.traded_month > 0).collect();
    let _ = writeln!(s, "{underlying} summary: {} months read, {} missing (no stock bar{})", stats.len(), missing.len(), if missing.is_empty() { String::new() } else { format!(": {}", missing.join(" ")) });
    let _ = writeln!(s, "{underlying} first month with a traded contract {}, last {}, {} months with a traded contract", with_bars.first().map_or("-", |m| m.month.as_str()), with_bars.last().map_or("-", |m| m.month.as_str()), with_bars.len());
    let count = |f: &dyn Fn(&MonthStat) -> bool| stats.iter().filter(|m| f(m)).count();
    for (label, pick) in [("seen", (|m: &MonthStat| counted(&m.legs)) as fn(&MonthStat) -> usize), ("listed", |m| counted(&m.legs_listed))] {
        let none: Vec<&str> = stats.iter().filter(|m| pick(m) == 0).map(|m| m.month.as_str()).collect();
        let _ = writeln!(s, "{underlying} month-end legs with volume above 0 ({label} expiries): all 4 in {} months, 1 to 3 in {}, none in {} (the page drops a month with none){}", count(&|m| pick(m) == 4), count(&|m| (1..4).contains(&pick(m))), none.len(), if none.is_empty() { String::new() } else { format!(": {}", none.join(" ")) });
    }
    let _ = writeln!(s, "{underlying} median per month: {} contracts listed, {} traded on the month-end day, {} traded in the month", median(stats.iter().map(|m| m.listed).collect()), median(stats.iter().map(|m| m.traded_day).collect()), median(stats.iter().map(|m| m.traded_month).collect()));
    s
}

/// The last calendar day of a month "YYYY-MM".
fn last_day(month: &str) -> Result<String, String> {
    let day28 = dates::parse(&format!("{month}-28")).ok_or_else(|| format!("bad month '{month}'"))?;
    // Day 28 plus 4 days is in the next month, for each month.
    let next = dates::format(day28 + 4);
    let first = dates::parse(&format!("{}-01", &next[..7])).ok_or("bad date")?;
    Ok(dates::format(first - 1))
}

/// The month before the month of `today`.
fn last_complete_month(today: i64) -> String {
    let first = dates::parse(&format!("{}-01", &dates::format(today)[..7])).unwrap_or(today);
    dates::format(first - 1)[..7].to_string()
}

struct Args {
    symbols: Vec<String>,
    from: String,
    to: String,
    cache: PathBuf,
    refresh: bool,
}

fn parse_args(repo: &Path, args: &[String]) -> Result<Args, String> {
    let mut a = Args { symbols: Vec::new(), from: FIRST_MONTH.into(), to: last_complete_month(dates::today()), cache: repo.join("data").join("raw"), refresh: false };
    let mut it = args.iter();
    while let Some(x) = it.next() {
        match x.as_str() {
            "--refresh" => a.refresh = true,
            "--from" | "--to" | "--cache" => {
                let v = it.next().filter(|v| !v.starts_with("--")).ok_or_else(|| format!("{x} needs a value"))?;
                match x.as_str() {
                    "--from" => a.from = v.clone(),
                    "--to" => a.to = v.clone(),
                    _ => a.cache = if PathBuf::from(v).is_absolute() { PathBuf::from(v) } else { repo.join(v) },
                }
            }
            o if o.starts_with('-') => return Err(format!("unknown argument '{o}'")),
            o if !o.is_empty() && o.chars().all(|c| c.is_ascii_alphabetic()) => a.symbols.push(o.to_uppercase()),
            o => return Err(format!("bad symbol '{o}'")),
        }
    }
    if a.symbols.is_empty() {
        a.symbols = vec!["GLD".into(), "URA".into()];
    }
    if a.from.as_str() < FIRST_MONTH {
        return Err(format!("--from {}: Alpaca gives option data from {FIRST_MONTH}", a.from));
    }
    if months(&a.from, &a.to)?.is_empty() {
        return Err("--to is before --from".into());
    }
    Ok(a)
}

pub fn command(repo: &Path, args: &[String]) -> Result<i32, CmdError> {
    use CmdError::{Data, Usage};
    if args.iter().any(|x| x == "-h" || x == "--help") {
        println!("{USAGE}");
        return Ok(0);
    }
    let a = parse_args(repo, args).map_err(Usage)?;
    let all = months(&a.from, &a.to).map_err(Usage)?;
    refuse_git(&a.cache, &a.symbols, &all).map_err(Data)?;
    let keys = Keys::read(repo).ok_or_else(|| Data(format!("set {} and {} (environment or .env)", alpaca::KEY_ID_ENV, alpaca::SECRET_ENV)))?;
    let client = {
        let k = keys.clone();
        Client::new(
            keys,
            Box::new(move |url| {
                let headers = [("APCA-API-KEY-ID", k.id.as_str()), ("APCA-API-SECRET-KEY", k.secret.as_str())];
                crate::hostnet::get_api(url, &headers, PAUSE).map_err(|e| k.scrub(&e))
            }),
        )
    };
    let today = dates::format(dates::today());
    let read_time = crate::market::options::utc_stamp(crate::portfolio::harness::now_secs()).0;
    let feed = alpaca::feed_from_env();
    for t in &a.symbols {
        let symbol = [t.clone()];
        let end = last_day(&a.to).map_err(Usage)?;
        let q = alpaca::StockQuery { symbols: &symbol, timeframe: "1Day", start: &format!("{}-01", a.from), to: &end, today: &today, adjustment: "raw", feed: &feed };
        let bars = client.stock_bars(&q).map_err(|e| Data(format!("{t}: the stock bars: {e}")))?;
        let closes: BTreeMap<String, f64> = bars.get(t).map(|v| v.iter().map(|b| (alpaca::ny_day(b.utc).0, b.c)).collect()).unwrap_or_default();
        let ends = month_ends(&closes);
        let official: BTreeMap<String, f64> = price_cache::history(&a.cache, t).map(|v| v.into_iter().map(|r| (r.date, r.close)).collect()).unwrap_or_default();
        let (mut stats, mut missing, mut kept) = (Vec::new(), Vec::new(), 0);
        for month in &all {
            let Some((day, spot)) = ends.get(month) else {
                missing.push(month.clone());
                continue;
            };
            let file = file_of(&a.cache, t, month);
            let cached = (!a.refresh).then(|| std::fs::read_to_string(&file).ok()).flatten().and_then(|x| serde_json::from_str::<MonthData>(&x).ok());
            let data = match cached {
                Some(d) => {
                    kept += 1;
                    d
                }
                None => {
                    let d = read_month(&client, t, month, day, *spot, &read_time).map_err(Data)?;
                    let text = serde_json::to_string(&d).map_err(|e| Data(e.to_string()))?;
                    crate::market::write_atomic(&file, &text).map_err(Data)?;
                    d
                }
            };
            eprintln!("fa: {t} {month}: {} contracts ({} requests so far)", data.contracts.len(), client.requests());
            stats.push(month_stat(&data, official.get(&data.day).copied()).map_err(Data)?);
        }
        print!("{}", report(t, &stats, &missing));
        eprintln!("fa: {t}: {kept} month files read from the cache; files in {} (local session cache: no copy to git or the store)", a.cache.join(t).join("option_bars").display());
    }
    eprintln!("fa: read time {read_time}; {} requests to Alpaca (market data only)", client.requests());
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::market::price_source::Get;
    use std::cell::RefCell;
    use std::rc::Rc;

    fn item(symbol: &str, expiry: &str, call: bool, strike: f64, bars: &[(&str, f64)]) -> Item {
        Item { symbol: symbol.into(), expiry: expiry.into(), call, strike, bars: bars.iter().map(|(d, v)| DayBar { date: d.to_string(), close: 1.0, volume: *v }).collect() }
    }

    fn data(contracts: Vec<Item>) -> MonthData {
        MonthData { underlying: "URA".into(), month: "2024-02".into(), day: "2024-02-29".into(), spot: 30.4, feed: FEED_NOTE.into(), read_time: "t".into(), contracts }
    }

    #[test]
    fn no_option_bar_goes_into_a_clone_of_the_store() {
        let d = std::env::temp_dir().join(format!("fa_option_bars_git_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let (symbols, all) = (["URA".to_string()], ["2024-02".to_string()]);
        assert!(refuse_git(&d, &symbols, &all).is_ok(), "a cache with no git is permitted");
        assert!(std::process::Command::new("git").args(["init", "-q"]).arg(&d).status().unwrap().success());
        assert!(refuse_git(&d, &symbols, &all).unwrap_err().contains("git can take this file"));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn the_legs_are_the_two_expiries_around_30_days_and_volume_zero_does_not_count() {
        let d = "2024-02-29";
        // 15 days (2024-03-15) is the last expiry up to 30 days; 50 days (2024-04-19) is the first after.
        let m = data(vec![
            item("a", "2024-03-08", true, 30.0, &[(d, 9.0)]),
            item("b", "2024-03-15", true, 30.0, &[(d, 12.0)]),
            item("c", "2024-03-15", true, 31.0, &[(d, 5.0)]),
            item("d", "2024-03-15", false, 30.0, &[(d, 0.0)]),
            item("e", "2024-04-19", true, 30.0, &[("2024-02-27", 4.0)]),
            item("f", "2024-04-19", false, 31.0, &[(d, 2.0)]),
            item("g", "2024-05-03", false, 30.0, &[]),
        ]);
        let s = month_stat(&m, None).unwrap();
        assert_eq!((s.spot, s.spot_source), (30.4, "iex"));
        // A cache close of 30.6 moves the 15-day call from 30 to 31; a split-adjusted close (half) is not used.
        assert_eq!(month_stat(&m, Some(30.6)).unwrap().legs[0].strike, 31.0);
        assert_eq!(month_stat(&m, Some(15.2)).unwrap().spot_source, "iex");
        assert_eq!((s.listed, s.traded_day, s.traded_month), (7, 4, 5));
        let legs: Vec<(i64, bool, f64, Option<f64>, bool)> = s.legs.iter().map(|l| (l.days, l.call, l.strike, l.volume, l.counts())).collect();
        assert_eq!(legs, [(15, true, 30.0, Some(12.0), true), (15, false, 30.0, Some(0.0), false), (50, true, 30.0, None, false), (50, false, 31.0, Some(2.0), true)]);
        assert_eq!(s.legs_listed, s.legs);
        // An expiry at 35 days with no bar (listed after the month end): the listed choice takes it, the seen choice does not.
        let mut later = m.clone();
        later.contracts.push(item("h", "2024-04-04", true, 30.0, &[]));
        let t = month_stat(&later, None).unwrap();
        assert_eq!(t.legs.iter().map(|l| l.days).collect::<Vec<_>>(), [15, 15, 50, 50]);
        assert_eq!(t.legs_listed.iter().map(|l| l.days).collect::<Vec<_>>(), [15, 15, 35]);
        let text = report("URA", &[s], &["2024-03".to_string()]);
        assert!(text.contains("2/4"), "{text}");
        assert!(text.contains("1 months read, 1 missing (no stock bar: 2024-03)"), "{text}");
        assert!(text.contains("(seen expiries): all 4 in 0 months, 1 to 3 in 1, none in 0"), "{text}");
    }

    #[test]
    fn months_and_month_ends_skip_nothing() {
        assert_eq!(months("2024-11", "2025-02").unwrap(), ["2024-11", "2024-12", "2025-01", "2025-02"]);
        assert!(months("2024-13", "2025-01").is_err());
        let c: BTreeMap<String, f64> = [("2024-02-28", 30.0), ("2024-02-29", 30.4), ("2024-04-30", 29.0)].into_iter().map(|(d, v)| (d.to_string(), v)).collect();
        let e = month_ends(&c);
        assert_eq!(e["2024-02"], ("2024-02-29".to_string(), 30.4));
        // 2024-03 has no bar: it is not in the map, and the command names it as missing.
        assert!(!e.contains_key("2024-03"));
        assert_eq!(last_complete_month(dates::parse("2026-12-22").unwrap()), "2026-11");
        assert_eq!(last_complete_month(dates::parse("2027-01-01").unwrap()), "2026-12");
        assert_eq!((last_day("2024-02").unwrap(), last_day("2026-12").unwrap()), ("2024-02-29".to_string(), "2026-12-31".to_string()));
    }

    #[test]
    fn a_month_reads_calls_and_puts_from_the_two_read_paths() {
        let seen: Rc<RefCell<Vec<String>>> = Rc::default();
        let s = seen.clone();
        // Replies in the documented shape; the values are made up. The strike is in US dollars, the OCC symbol holds it x 1000.
        let get: Get = Box::new(move |u| {
            s.borrow_mut().push(u.to_string());
            let body = if u.contains("/v2/options/contracts") {
                match (u.contains("status=inactive"), u.contains("type=put")) {
                    (true, false) => r#"{"option_contracts":[{"symbol":"URA240315C00030000","expiration_date":"2024-03-15","type":"call","strike_price":"30"}],"next_page_token":null}"#,
                    (true, true) => r#"{"option_contracts":[{"symbol":"URA240315P00030000","expiration_date":"2024-03-15","type":"put","strike_price":"30"},{"symbol":"URA1240315P00030000","expiration_date":"2024-03-15","type":"put","strike_price":"30"}],"next_page_token":null}"#,
                    _ => r#"{"option_contracts":[],"next_page_token":null}"#,
                }
            } else {
                r#"{"bars":{"URA240315C00030000":[{"t":"2024-02-29T05:00:00Z","o":1.0,"h":1.2,"l":0.9,"c":1.1,"v":7}]},"next_page_token":null}"#
            };
            Ok(body.as_bytes().to_vec())
        });
        let client = Client::new(Keys { id: "test-id".into(), secret: "test-secret".into() }, get);
        let m = read_month(&client, "URA", "2024-02", "2024-02-29", 30.4, "t").unwrap();
        // The adjusted root URA1 is left out; the put has no bar.
        assert_eq!(m.contracts.len(), 2);
        assert_eq!(m.contracts[0].bars, [DayBar { date: "2024-02-29".into(), close: 1.1, volume: 7.0 }]);
        assert!(m.contracts[1].bars.is_empty() && !m.contracts[1].call && m.contracts[1].strike == 30.0);
        let urls = seen.borrow();
        assert_eq!(urls.len(), 5, "4 contract lists and 1 bar request");
        // Each address is one of the two read paths (the contract list, the option bars), so nothing else is called. The hosts
        // are pinned and tested in `market/alpaca.rs`.
        assert!(urls.iter().all(|u| (u.contains("/v2/options/contracts?") || u.contains("/v1beta1/options/bars?")) && !u.contains("test-secret")), "{urls:?}");
        assert!(urls[0].contains("expiration_date_gte=2024-03-01&expiration_date_lte=2024-05-14") && urls[0].contains("strike_price_gte=27.36&strike_price_lte=33.44"), "{}", urls[0]);
        assert!(urls[4].contains("start=2024-02-01&end=2024-02-29"), "{}", urls[4]);
        // The cache form reads back.
        let text = serde_json::to_string(&m).unwrap();
        assert_eq!(serde_json::from_str::<MonthData>(&text).unwrap(), m);
    }

    #[test]
    fn a_start_before_the_data_or_a_bad_flag_is_refused_before_any_request() {
        let repo = Path::new("/nonexistent");
        let v = |a: &[&str]| a.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        assert!(parse_args(repo, &v(&["--from", "2024-01"])).is_err());
        assert!(parse_args(repo, &v(&["--bogus"])).is_err());
        assert!(parse_args(repo, &v(&["../x"])).is_err());
        let a = parse_args(repo, &v(&["ura", "--to", "2024-03"])).unwrap();
        assert_eq!((a.symbols, a.from.as_str(), a.to.as_str()), (vec!["URA".to_string()], "2024-02", "2024-03"));
    }
}
