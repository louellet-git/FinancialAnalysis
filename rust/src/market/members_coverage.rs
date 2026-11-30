//! `fa members coverage`: how much of the point-in-time S&P 500 universe the store can serve today.
//! It measures only. It reads the local members file and looks at the files of the store (no network, no write).
//!
//! A member-day is a weekday (Monday to Friday, holidays not removed) on which a ticker is a member.
//! "Facts" means that the store folder of the ticker has a company-facts file. "Prices" means that the date is inside
//! the first and the last date of the price file of the folder. Both are what a backtest could use today.

use super::members_cli::{local_dir, read_rows, valid_date};
use crate::trading::calendar::{civil_from_days, iso, parse_iso, weekday};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};

/// What the store has for one ticker.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Info {
    pub folder: bool,
    pub facts: bool,
    pub cik: Option<u64>,
    pub price_first: Option<String>,
    pub price_last: Option<String>,
    pub dividends: bool,
}

/// One row for each distinct ticker of the window.
#[derive(Clone, Debug)]
pub struct Row {
    pub ticker: String,
    pub first: String,
    pub last: String,
    pub spells: usize,
    pub removed: bool,
    pub info: Info,
    pub ambiguous: bool,
}

/// Member-days of one year: all, with facts, with prices, with both.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Year {
    pub days: u64,
    pub facts: u64,
    pub prices: u64,
    pub both: u64,
}

pub struct Report {
    pub rows: Vec<Row>,
    pub years: BTreeMap<i32, Year>,
    pub today_date: String,
}

/// The CIK in the first bytes of a company-facts file (`{"cik":320193,...`), gz or plain.
fn cik_of_facts(path: &Path) -> Option<u64> {
    use std::io::Read;
    let f = std::fs::File::open(path).ok()?;
    let mut buf = [0u8; 64];
    let n = if path.extension().is_some_and(|e| e == "gz") {
        flate2::read::GzDecoder::new(f).read(&mut buf).ok()?
    } else {
        let mut f = f;
        f.read(&mut buf).ok()?
    };
    let s = String::from_utf8_lossy(&buf[..n]);
    let rest = s.split("\"cik\":").nth(1)?;
    rest.trim_start().chars().take_while(char::is_ascii_digit).collect::<String>().parse().ok()
}

/// The ticker to CIK map of the store file `_sec/company_tickers.json` (empty if the file is missing).
pub fn sec_map(cache: &Path) -> HashMap<String, u64> {
    let mut m = HashMap::new();
    let Ok(text) = std::fs::read_to_string(cache.join("_sec").join("company_tickers.json")) else { return m };
    let Ok(v) = serde_json::from_str::<serde_json::Value>(&text) else { return m };
    if let Some(o) = v.as_object() {
        for e in o.values() {
            if let (Some(t), Some(c)) = (e["ticker"].as_str(), e["cik_str"].as_u64()) {
                m.entry(t.to_uppercase().replace('.', "-")).or_insert(c);
            }
        }
    }
    m
}

/// Look at the store folder of one ticker. No network.
pub fn inspect(cache: &Path, ticker: &str, map: &HashMap<String, u64>) -> Info {
    let dir = cache.join(ticker);
    if !dir.is_dir() {
        return Info { cik: map.get(ticker).copied(), ..Info::default() };
    }
    let facts_path = ["company_facts.json.gz", "company_facts.json"].iter().map(|f| dir.join(f)).find(|p| p.is_file());
    let cik = map.get(ticker).copied().or_else(|| facts_path.as_deref().and_then(cik_of_facts));
    let (mut pf, mut pl) = (None, None);
    if let Ok(t) = std::fs::read_to_string(dir.join("prices.meta.json")) {
        if let Ok(v) = serde_json::from_str::<serde_json::Value>(&t) {
            pf = v["first_date"].as_str().map(String::from);
            pl = v["last_date"].as_str().map(String::from);
        }
    }
    let dividends = ["dividends.json", "distributions.json"].iter().any(|f| dir.join(f).is_file());
    Info { folder: true, facts: facts_path.is_some(), cik, price_first: pf, price_last: pl, dividends }
}

/// Count the spells (runs of rows in which the ticker is a member) of each ticker, and first and last member row date.
fn spans(rows: &[(String, Vec<String>)], from: &str, to: &str) -> BTreeMap<String, (String, String, usize)> {
    let mut out: BTreeMap<String, (String, String, usize)> = BTreeMap::new();
    let mut prev: BTreeSet<&str> = BTreeSet::new();
    for (i, (d, names)) in rows.iter().enumerate() {
        // a row covers [d, next row date); skip rows that end before `from` or start after `to`
        let end = rows.get(i + 1).map(|r| r.0.as_str());
        if d.as_str() > to || end.is_some_and(|e| e <= from) {
            continue;
        }
        let now: BTreeSet<&str> = names.iter().map(String::as_str).collect();
        for t in &now {
            let e = out.entry(t.to_string()).or_insert((d.clone(), d.clone(), 0));
            e.1 = d.clone();
            if !prev.contains(t) {
                e.2 += 1;
            }
        }
        prev = now;
    }
    out
}

/// The whole measurement. `lookup` gives the store facts of a ticker (a fake in the tests).
pub fn analyze(rows: &[(String, Vec<String>)], from: &str, to: &str, lookup: &dyn Fn(&str) -> Info) -> Result<Report, String> {
    let (fd, td) = (parse_iso(from).ok_or("bad --from")?, parse_iso(to).ok_or("bad --to")?);
    if fd > td {
        return Err("--from is after --to".into());
    }
    let today = rows[rows.len() - 1].clone();
    let today_set: BTreeSet<&str> = today.1.iter().map(String::as_str).collect();
    let sp = spans(rows, from, to);
    let mut infos: HashMap<String, Info> = HashMap::new();
    let mut out = Vec::new();
    for (t, (first, last, spells)) in &sp {
        let info = lookup(t);
        let removed = !today_set.contains(t.as_str());
        // A removed ticker that resolves today may belong to another company now; two spells may be two companies.
        let resolves = info.folder || info.cik.is_some();
        let ambiguous = removed && (resolves || *spells > 1);
        infos.insert(t.clone(), info.clone());
        out.push(Row { ticker: t.clone(), first: first.clone(), last: last.clone(), spells: *spells, removed, info, ambiguous });
    }
    // member-days: each weekday of the window
    let mut years: BTreeMap<i32, Year> = BTreeMap::new();
    let mut ri = 0usize;
    for day in fd..=td {
        if weekday(day) >= 5 {
            continue;
        }
        let ds = iso(day);
        while ri + 1 < rows.len() && rows[ri + 1].0 <= ds {
            ri += 1;
        }
        if rows[ri].0 > ds {
            continue; // before the first row
        }
        let y = years.entry(civil_from_days(day).0).or_default();
        for t in &rows[ri].1 {
            let i = &infos[t];
            let facts = i.facts;
            let prices = matches!((&i.price_first, &i.price_last), (Some(a), Some(b)) if a.as_str() <= ds.as_str() && ds.as_str() <= b.as_str());
            y.days += 1;
            y.facts += facts as u64;
            y.prices += prices as u64;
            y.both += (facts && prices) as u64;
        }
    }
    Ok(Report { rows: out, years, today_date: today.0 })
}

fn pct(a: u64, b: u64) -> String {
    if b == 0 {
        "-".into()
    } else {
        format!("{:.1}%", 100.0 * a as f64 / b as f64)
    }
}

/// The text report.
pub fn render(r: &Report, from: &str, to: &str, store_has_sec_map: bool) -> String {
    let mut s = String::new();
    let total = r.rows.len();
    let today: Vec<&Row> = r.rows.iter().filter(|x| !x.removed).collect();
    let removed: Vec<&Row> = r.rows.iter().filter(|x| x.removed).collect();
    s += &format!("members coverage: window {from} to {to}; today's list = the last row of the file ({})\n", r.today_date);
    s += &format!("distinct members in the window: {total}; in today's list: {}; removed (member in the window, not in today's list): {}\n\n", today.len(), removed.len());
    s += &format!("{:<34}{:>10}{:>10}\n", "in the store", "today", "removed");
    let line = |name: &str, f: &dyn Fn(&Row) -> bool| format!("{:<34}{:>10}{:>10}\n", name, today.iter().filter(|x| f(x)).count(), removed.iter().filter(|x| f(x)).count());
    s += &line("tickers", &|_| true);
    s += &line("(a) a store folder", &|x| x.info.folder);
    s += &line("(b) SEC company facts", &|x| x.info.facts);
    s += &line("(c) CIK known with no network", &|x| x.info.cik.is_some());
    s += &line("(d) daily prices", &|x| x.info.price_first.is_some());
    s += &line("(e) dividends", &|x| x.info.dividends);
    s += &line("    facts and prices", &|x| x.info.facts && x.info.price_first.is_some());
    if !store_has_sec_map {
        s += "(c) the store has no _sec/company_tickers.json: CIK needs the SEC name history\n";
    } else {
        s += "(c) from _sec/company_tickers.json (today's tickers only) or the cik of a facts file; a removed name that is not there needs the SEC name history\n";
    }
    let firsts: Vec<&str> = r.rows.iter().filter_map(|x| x.info.price_first.as_deref()).collect();
    let lasts: Vec<&str> = r.rows.iter().filter_map(|x| x.info.price_last.as_deref()).collect();
    if let (Some(a), Some(b), Some(c), Some(d)) = (firsts.iter().min(), firsts.iter().max(), lasts.iter().min(), lasts.iter().max()) {
        s += &format!("(d) price first date: {a} to {b}; price last date: {c} to {d}\n");
    }
    if r.rows.iter().all(|x| !x.info.dividends) {
        s += "(e) the store has no dividend file for any member (only URA/distributions.json, a fund)\n";
    }
    s += "\nticker traps\n";
    let classes = r.rows.iter().filter(|x| x.ticker.contains('-')).count();
    let multi = r.rows.iter().filter(|x| x.spells > 1).count();
    let amb: Vec<&&Row> = removed.iter().filter(|x| x.ambiguous).collect();
    let unresolved = removed.iter().filter(|x| !x.info.folder && x.info.cik.is_none()).count();
    let reuse = removed.iter().filter(|x| x.info.folder || x.info.cik.is_some()).count();
    let renamed_gone = today.iter().filter(|x| !x.info.folder).count();
    s += &format!("  class shares (ticker with a dash): {classes}\n");
    s += &format!("  tickers with two or more spells (out, then in again; may be two companies): {multi}\n");
    s += &format!("  removed tickers that resolve today (folder or CIK; may be another company now): {reuse}\n");
    s += &format!("  removed tickers that resolve to nothing (delisted or renamed; need the SEC name history): {unresolved}\n");
    s += &format!("  removed tickers that are ambiguous (resolve today, or two spells): {} of {}\n", amb.len(), removed.len());
    s += &format!("  today's members with no store folder (a renamed ticker, or not downloaded): {renamed_gone}\n");
    for t in ["FB", "META", "GOOG", "GOOGL", "BRK-B"] {
        if let Some(x) = r.rows.iter().find(|x| x.ticker == t) {
            s += &format!("  {t}: member {} to {}, {} spell(s), folder {}\n", x.first, x.last, x.spells, if x.info.folder { "yes" } else { "no" });
        }
    }
    s += "\nshare of member-days (weekdays) with data on that date\n";
    s += &format!("{:<6}{:>12}{:>9}{:>9}{:>9}\n", "year", "member-days", "facts", "prices", "both");
    let (mut a, mut b, mut c, mut d) = (0, 0, 0, 0);
    for (y, v) in &r.years {
        s += &format!("{:<6}{:>12}{:>9}{:>9}{:>9}\n", y, v.days, pct(v.facts, v.days), pct(v.prices, v.days), pct(v.both, v.days));
        a += v.days;
        b += v.facts;
        c += v.prices;
        d += v.both;
    }
    s += &format!("{:<6}{:>12}{:>9}{:>9}{:>9}\n", "all", a, pct(b, a), pct(c, a), pct(d, a));
    s
}

fn yn(b: bool) -> &'static str {
    if b { "yes" } else { "no" }
}

/// One row for each member ticker.
pub fn csv(r: &Report) -> String {
    let mut s = String::from("ticker,first_member_date,last_member_date,removed,has_folder,has_facts,cik_known,price_first,price_last,ambiguous\n");
    for x in &r.rows {
        s += &format!(
            "{},{},{},{},{},{},{},{},{},{}\n",
            x.ticker, x.first, x.last, yn(x.removed), yn(x.info.folder), yn(x.info.facts), yn(x.info.cik.is_some()),
            x.info.price_first.as_deref().unwrap_or(""), x.info.price_last.as_deref().unwrap_or(""), yn(x.ambiguous)
        );
    }
    s
}

pub fn run(repo: &Path, args: &[String]) -> Result<i32, String> {
    run_with(repo, args, &read_rows)
}

/// `run` with the reader of the members file as a parameter (a test gives a fixture: the real file has a pinned hash).
type RowReader<'a> = &'a dyn Fn(&Path) -> Result<Vec<(String, Vec<String>)>, String>;

fn run_with(repo: &Path, args: &[String], read: RowReader) -> Result<i32, String> {
    let (mut cache, mut mdir, mut from, mut to, mut csv_path) = (repo.join("data").join("raw"), local_dir(repo), "2004-04-02".to_string(), None, None::<PathBuf>);
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let mut val = |n: &str| it.next().cloned().ok_or(format!("{n} needs a value"));
        match a.as_str() {
            "--cache" => cache = PathBuf::from(val("--cache")?),
            "--members-dir" => mdir = PathBuf::from(val("--members-dir")?),
            "--from" => from = val("--from")?,
            "--to" => to = Some(val("--to")?),
            "--csv" => csv_path = Some(PathBuf::from(val("--csv")?)),
            other => return Err(format!("unknown option '{other}'; see fa members --help")),
        }
    }
    let rows = read(&mdir)?;
    let to = to.unwrap_or_else(|| rows[rows.len() - 1].0.clone());
    if !valid_date(&from) || !valid_date(&to) {
        return Err("--from and --to must be dates YYYY-MM-DD".into());
    }
    if to > rows[rows.len() - 1].0 {
        return Err(format!("--to {to} is after the last row of the member history ({}); survivor-bias risk", rows[rows.len() - 1].0));
    }
    let map = sec_map(&cache);
    let rep = analyze(&rows, &from, &to, &|t| inspect(&cache, t, &map))?;
    print!("{}", render(&rep, &from, &to, !map.is_empty()));
    if let Some(p) = csv_path {
        super::write_atomic(&p, &csv(&rep))?;
        println!("\ncsv: {} ({} rows)", p.display(), rep.rows.len());
    }
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows() -> Vec<(String, Vec<String>)> {
        // AAA stays; BBB leaves on 2020-01-08 (removed, has a folder); CCC is in 2020-01-01 to 2020-01-07, back 2020-01-15 (two spells); DDD joins 2020-01-08.
        let r = |d: &str, n: &[&str]| (d.to_string(), n.iter().map(|x| x.to_string()).collect::<Vec<_>>());
        vec![r("2020-01-01", &["AAA", "BBB", "CCC"]), r("2020-01-08", &["AAA", "DDD"]), r("2020-01-15", &["AAA", "CCC", "DDD"])]
    }

    fn fake(t: &str) -> Info {
        match t {
            "AAA" => Info { folder: true, facts: true, cik: Some(1), price_first: Some("2020-01-01".into()), price_last: Some("2020-01-31".into()), dividends: false },
            "BBB" => Info { folder: true, facts: false, cik: Some(2), price_first: Some("2020-01-06".into()), price_last: Some("2020-01-10".into()), dividends: false },
            "CCC" => Info::default(),
            _ => Info { folder: true, facts: true, cik: None, price_first: None, price_last: None, dividends: false },
        }
    }

    #[test]
    fn counts_and_traps() {
        let rep = analyze(&rows(), "2020-01-01", "2020-01-17", &fake).unwrap();
        assert_eq!(rep.rows.len(), 4);
        let get = |t: &str| rep.rows.iter().find(|x| x.ticker == t).unwrap().clone();
        assert!(!get("AAA").removed && !get("CCC").removed && !get("DDD").removed);
        assert!(get("BBB").removed);
        assert_eq!(get("CCC").spells, 2);
        assert_eq!(get("AAA").spells, 1);
        // BBB is removed and resolves today (folder): ambiguous. A kept ticker is never ambiguous.
        assert!(get("BBB").ambiguous && !get("CCC").ambiguous);
        assert_eq!((get("BBB").first.as_str(), get("BBB").last.as_str()), ("2020-01-01", "2020-01-01"));
        assert_eq!(get("DDD").first, "2020-01-08");
    }

    #[test]
    fn member_days_by_year() {
        let rep = analyze(&rows(), "2020-01-01", "2020-01-17", &fake).unwrap();
        // weekdays 01-01..01-17: 13 days. Rows: 01-01..01-07 (5 weekdays, 3 names), 01-08..01-14 (5 weekdays, 2 names), 01-15..01-17 (3 weekdays, 3 names)
        let y = rep.years[&2020];
        assert_eq!(y.days, 5 * 3 + 5 * 2 + 3 * 3);
        // facts: AAA all days (13), DDD 01-08..01-17 (8) -> 21
        assert_eq!(y.facts, 21);
        // prices: AAA 13; BBB 01-06,01-07 -> 2 (weekdays inside its price span and its member days 01-01..01-07)
        assert_eq!(y.prices, 15);
        // both: AAA 13 only
        assert_eq!(y.both, 13);
        // a window that starts later drops the early days
        let late = analyze(&rows(), "2020-01-15", "2020-01-17", &fake).unwrap();
        assert_eq!(late.years[&2020].days, 9);
        assert_eq!(late.rows.len(), 3); // BBB is not in the window
    }

    #[test]
    fn csv_and_text() {
        let rep = analyze(&rows(), "2020-01-01", "2020-01-17", &fake).unwrap();
        let c = csv(&rep);
        assert!(c.starts_with("ticker,first_member_date,last_member_date,removed,has_folder,has_facts,cik_known,price_first,price_last,ambiguous\n"));
        assert!(c.contains("BBB,2020-01-01,2020-01-01,yes,yes,no,yes,2020-01-06,2020-01-10,yes\n"));
        assert!(c.contains("CCC,2020-01-01,2020-01-15,no,no,no,no,,,no\n"));
        let t = render(&rep, "2020-01-01", "2020-01-17", true);
        assert!(t.contains("distinct members in the window: 4; in today's list: 3; removed (member in the window, not in today's list): 1"));
        assert!(t.contains("2020"));
    }

    /// The command makes no request: with the cache-only switch on (the thread form of `FA_CACHE_ONLY=1`; the variable
    /// itself is read once per process) it still succeeds on a fixture, and a client refuses at once.
    #[test]
    fn coverage_makes_no_request_with_cache_only() {
        mapcheck::http::set_cache_only_for_thread(Some(true));
        let dir = std::env::temp_dir().join(format!("fa-cov-nonet-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("AAA")).unwrap();
        std::fs::write(dir.join("AAA/company_facts.json"), "{\"cik\":1,\"entityName\":\"A\"}").unwrap();
        let args: Vec<String> = ["--cache", dir.to_str().unwrap(), "--from", "2020-01-01"].iter().map(|s| s.to_string()).collect();
        let r = run_with(&dir, &args, &|_| Ok(rows()));
        let probe = mapcheck::http::Client::new("test-agent", 0.0).get("https://www.sec.gov/files/x.json");
        // `fa universe coverage` on a fixture folder (an exchange file, no index file).
        let udir = dir.join("_universe");
        std::fs::create_dir_all(&udir).unwrap();
        std::fs::write(udir.join("company_tickers_exchange.json"), r#"{"fields":["cik","name","ticker","exchange"],"data":[[1,"A","A","Nasdaq"]]}"#).unwrap();
        let u = crate::market::universe_cli::run(&dir, &["coverage".into(), "--dir".into(), udir.to_str().unwrap().into(), "--cache".into(), dir.to_str().unwrap().into(), "--years".into(), "2004".into()]);
        mapcheck::http::set_cache_only_for_thread(None);
        let _ = std::fs::remove_dir_all(&dir);
        assert!(matches!(r, Ok(0)), "{r:?}");
        assert!(matches!(u, Ok(0)), "{u:?}");
        assert!(probe.unwrap_err().to_string().contains("cache-only is on"), "the switch is on in this test");
    }

    #[test]
    fn inspect_reads_files() {
        let dir = std::env::temp_dir().join(format!("fa-cov-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("XYZ")).unwrap();
        std::fs::write(dir.join("XYZ/company_facts.json"), "{\"cik\":777,\"entityName\":\"X\"}").unwrap();
        std::fs::write(dir.join("XYZ/prices.meta.json"), "{\"first_date\":\"2016-11-18\",\"last_date\":\"2026-11-20\"}").unwrap();
        let i = inspect(&dir, "XYZ", &HashMap::new());
        assert!(i.folder && i.facts && !i.dividends);
        assert_eq!(i.cik, Some(777)); // from the facts file, no map
        assert_eq!(i.price_first.as_deref(), Some("2016-11-18"));
        let none = inspect(&dir, "NOPE", &HashMap::from([("NOPE".to_string(), 5)]));
        assert!(!none.folder && none.cik == Some(5));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
