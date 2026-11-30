//! `fa universe`: how big the universe "every SEC filer with a listed common stock, on each date" is, and how much of it
//! the store covers. A measurement on sample years, not a bulk download.
//!
//! `fetch` asks the SEC for: the quarterly `full-index/YYYY/QTRn/form.gz` files of the sample years (4 a year), the file
//! `company_tickers_exchange.json` (1 request), and the filing list `submissions/CIK##########.json` of a small sample of
//! filers (cached, a trimmed copy). All go through the paced SEC client with the honest User-Agent. Nothing goes into
//! the store: the default folder is `data/local/_universe` (git-ignored).
//! `coverage` reads those files and the store. No request.
//!
//! Proxy for "had a listed common stock": the filer files a 10-K and a 10-Q in the year (this removes asset-backed
//! trusts, which file no 10-Q). The SEC has no free list of past listings, so the sample checks a second sign: a Form
//! 8-A12B, 25, 25-NSE or 15-12B (a class registered on, or removed from, an exchange) or a listed ticker now.

use mapcheck::http::Client;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};

pub const USAGE: &str = "\
fa universe - the universe of SEC filers with a listed common stock, by year (a measurement on sample years)

USAGE:
  fa universe fetch [--dir DIR] [--years 2004,2008,...] [--per-year 50]
        the SEC full-index files of the sample years (4 a year), company_tickers_exchange.json, and the filing lists of a
        sample of filers. Cached in DIR (default data/local/_universe, never the store); a file that is there is not asked again.
  fa universe coverage [--dir DIR] [--cache STORE] [--years ...]
        counts by year, now/not now, what the store has, and the exit forms of the sample. No request.";

pub const DEFAULT_YEARS: [i32; 6] = [2004, 2008, 2012, 2016, 2020, 2024];
const PAUSE: f64 = 0.25;
const EXCHANGE_URL: &str = "https://www.sec.gov/files/company_tickers_exchange.json";
const LISTED: [&str; 3] = ["Nasdaq", "NYSE", "CBOE"];
const LIVE_PRICE_FROM: &str = "2026-11-19";

fn dir_of(repo: &Path, a: Option<PathBuf>) -> PathBuf {
    a.unwrap_or_else(|| super::members_cli::local_dir(repo).join("_universe"))
}

/// The lines of a form index as (form, cik, date). The columns are fixed width, but company names hold spaces: read from the right.
pub fn parse_form_index(text: &str) -> Vec<(String, u64, String)> {
    let mut out = Vec::new();
    for line in text.lines() {
        let t: Vec<&str> = line.split_whitespace().collect();
        if t.len() < 5 {
            continue;
        }
        let (file, date, cik) = (t[t.len() - 1], t[t.len() - 2], t[t.len() - 3]);
        if !file.starts_with("edgar/data/") || date.len() != 10 {
            continue;
        }
        if let Ok(c) = cik.parse::<u64>() {
            out.push((t[0].to_string(), c, date.to_string()));
        }
    }
    out
}

/// The 10-K filers and the 10-Q filers of the index lines (a 10-K405, 10-KT or 10-K/A counts as a 10-K; 10-Q/A as a 10-Q).
pub fn filers(lines: &[(String, u64, String)]) -> (BTreeSet<u64>, BTreeSet<u64>) {
    let (mut k, mut q) = (BTreeSet::new(), BTreeSet::new());
    for (f, c, _) in lines {
        if f.starts_with("10-K") && !f.starts_with("10-KSB") {
            k.insert(*c);
        } else if f.starts_with("10-Q") && !f.starts_with("10-QSB") {
            q.insert(*c);
        }
    }
    (k, q)
}

/// The CIKs with a listed ticker now (Nasdaq, NYSE, CBOE) and with an OTC ticker, from `company_tickers_exchange.json`.
pub fn parse_exchange(text: &str) -> Result<(BTreeSet<u64>, BTreeSet<u64>), String> {
    let v: serde_json::Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
    let data = v["data"].as_array().ok_or("no data array")?;
    let (mut listed, mut otc) = (BTreeSet::new(), BTreeSet::new());
    for r in data {
        let (Some(c), Some(x)) = (r[0].as_u64(), r[3].as_str()) else { continue };
        if LISTED.contains(&x) {
            listed.insert(c);
        } else if x == "OTC" {
            otc.insert(c);
        }
    }
    Ok((listed, otc))
}

/// What a filing list shows (trimmed copy of `filings.recent`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Filings {
    pub last: String,
    pub list: Vec<(String, String, String)>, // form, date, items
    pub exchanges: Vec<String>,
}

pub fn parse_submissions(text: &str) -> Result<Filings, String> {
    let v: serde_json::Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
    let r = &v["filings"]["recent"];
    let col = |k: &str| r[k].as_array().cloned().unwrap_or_default();
    let (forms, dates, items) = (col("form"), col("filingDate"), col("items"));
    let mut list = Vec::new();
    for (i, f) in forms.iter().enumerate() {
        list.push((f.as_str().unwrap_or("").to_string(), dates.get(i).and_then(|x| x.as_str()).unwrap_or("").to_string(), items.get(i).and_then(|x| x.as_str()).unwrap_or("").to_string()));
    }
    let last = list.iter().map(|x| x.1.clone()).max().unwrap_or_default();
    let exchanges = v["exchanges"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
    Ok(Filings { last, list, exchanges })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Exit {
    Acquired,
    Failed,
    Delisted,
    Deregistered,
    NoExitForm,
}

/// The exit reason by program. The forms: 8-K item 2.01 (completed acquisition) near the end, 8-K item 1.03 (bankruptcy),
/// Form 25 / 25-NSE (delisting), Form 15 (deregistration). A Form 25 followed by a year of filings is a move to a
/// different market (or a voluntary delisting), counted as NoExitForm for the "exit" and named by `moved_market`.
pub fn exit_of(f: &Filings) -> Exit {
    let near = |d: &str| d.len() == 10 && f.last.len() == 10 && crate::trading::calendar::parse_iso(d).zip(crate::trading::calendar::parse_iso(&f.last)).is_some_and(|(a, b)| b - a <= 400);
    let has_item = |i: &str| f.list.iter().any(|(form, d, it)| form.starts_with("8-K") && it.split(',').any(|x| x.trim() == i) && near(d));
    if has_item("2.01") {
        Exit::Acquired
    } else if has_item("1.03") {
        Exit::Failed
    } else if f.list.iter().any(|(form, _, _)| form == "25" || form == "25-NSE") {
        Exit::Delisted
    } else if f.list.iter().any(|(form, _, _)| form.starts_with("15-") || form == "15F-12B" || form == "15F-12G") {
        Exit::Deregistered
    } else {
        Exit::NoExitForm
    }
}

/// A sign that the class was listed on an exchange: a Form 8-A12B, 25, 25-NSE or 15-12B.
pub fn listed_sign(f: &Filings) -> bool {
    f.list.iter().any(|(form, _, _)| matches!(form.as_str(), "8-A12B" | "8-A12B/A" | "25" | "25-NSE" | "15-12B"))
}

/// Every k-th CIK of the sorted set, n of them.
pub fn sample(set: &BTreeSet<u64>, n: usize) -> Vec<u64> {
    if set.len() <= n || n == 0 {
        return set.iter().copied().collect();
    }
    let k = set.len() as f64 / n as f64;
    let v: Vec<u64> = set.iter().copied().collect();
    (0..n).map(|i| v[(i as f64 * k) as usize]).collect()
}

fn read_index(path: &Path) -> Option<String> {
    use std::io::Read;
    let bytes = std::fs::read(path).ok()?;
    if bytes.starts_with(&[0x1f, 0x8b]) {
        let mut s = String::new();
        flate2::read::GzDecoder::new(&bytes[..]).read_to_string(&mut s).ok()?;
        Some(s)
    } else {
        String::from_utf8(bytes).ok()
    }
}

fn index_path(dir: &Path, y: i32, q: u32) -> PathBuf {
    dir.join("full-index").join(format!("{y}_QTR{q}_form.gz"))
}

/// The 10-K and 10-Q filer sets of a year from the cached index files (None if no quarter is cached).
pub fn year_filers(dir: &Path, y: i32) -> Option<(BTreeSet<u64>, BTreeSet<u64>, usize)> {
    let (mut k, mut q, mut n) = (BTreeSet::new(), BTreeSet::new(), 0);
    for qt in 1..=4 {
        if let Some(t) = read_index(&index_path(dir, y, qt)) {
            let (a, b) = filers(&parse_form_index(&t));
            k.extend(a);
            q.extend(b);
            n += 1;
        }
    }
    (n > 0).then_some((k, q, n))
}

fn sub_path(dir: &Path, cik: u64) -> PathBuf {
    dir.join("submissions").join(format!("CIK{cik:010}.json"))
}

fn save(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
    }
    std::fs::write(path, bytes).map_err(|e| format!("{}: {e}", path.display()))
}

fn fetch(dir: &Path, years: &[i32], per_year: usize) -> Result<i32, String> {
    let mut c = Client::sec(PAUSE)?;
    let mut n = 0;
    let mut get = |c: &mut Client, url: &str, path: &Path| -> Result<(), String> {
        if path.is_file() {
            return Ok(());
        }
        eprintln!("fa: universe: GET {url}");
        let b = c.get(url).map_err(|e| format!("{e}; stopped (the host is not asked again in this run)"))?;
        n += 1;
        save(path, &b)
    };
    get(&mut c, EXCHANGE_URL, &dir.join("company_tickers_exchange.json"))?;
    for &y in years {
        for q in 1..=4 {
            get(&mut c, &format!("https://www.sec.gov/Archives/edgar/full-index/{y}/QTR{q}/form.gz"), &index_path(dir, y, q))?;
        }
    }
    let mut want = BTreeSet::new();
    for &y in years {
        if let Some((k, q, _)) = year_filers(dir, y) {
            let both: BTreeSet<u64> = k.intersection(&q).copied().collect();
            want.extend(sample(&both, per_year));
        }
    }
    for cik in want {
        get(&mut c, &format!("https://data.sec.gov/submissions/CIK{cik:010}.json"), &sub_path(dir, cik))?;
    }
    println!("universe: {n} requests; files in {}", dir.display());
    Ok(0)
}

/// CIKs of the store folders with company facts, and the CIKs with a price file that ends on a recent day.
fn store_ciks(cache: &Path) -> (BTreeSet<u64>, BTreeSet<u64>) {
    let map = super::members_coverage::sec_map(cache);
    let (mut facts, mut live) = (BTreeSet::new(), BTreeSet::new());
    let Ok(rd) = std::fs::read_dir(cache) else { return (facts, live) };
    for e in rd.flatten() {
        let t = e.file_name().to_string_lossy().to_string();
        if t.starts_with('_') || t.starts_with('.') || !e.path().is_dir() {
            continue;
        }
        let i = super::members_coverage::inspect(cache, &t, &map);
        if let (true, Some(c)) = (i.facts, i.cik) {
            facts.insert(c);
            if i.price_last.as_deref().is_some_and(|d| d >= LIVE_PRICE_FROM) {
                live.insert(c);
            }
        }
    }
    (facts, live)
}

fn pct(a: usize, b: usize) -> String {
    if b == 0 { "-".into() } else { format!("{:.0}%", 100.0 * a as f64 / b as f64) }
}

fn coverage(dir: &Path, cache: &Path, years: &[i32], per: usize) -> Result<i32, String> {
    let ex = std::fs::read_to_string(dir.join("company_tickers_exchange.json")).map_err(|_| "no company_tickers_exchange.json; run `fa universe fetch` first".to_string())?;
    let (listed, otc) = parse_exchange(&ex)?;
    let (facts, live) = store_ciks(cache);
    println!("universe: filers with a 10-K and a 10-Q in the year (the proxy for a listed common stock; sample years, index files of the cache)");
    println!("now = a Nasdaq, NYSE or CBOE ticker in company_tickers_exchange.json today ({} CIKs); otc-now = an OTC ticker ({}); gone = no ticker today", listed.len(), otc.len());
    println!("store: {} CIKs with company facts; {} of them with a price file that ends on or after {LIVE_PRICE_FROM}\n", facts.len(), live.len());
    println!("{:<6}{:>8}{:>8}{:>8}{:>8}{:>10}{:>10}{:>10}", "year", "filers", "now", "otc-now", "gone", "facts", "prices", "facts%");
    let mut sampled: Vec<(i32, BTreeSet<u64>)> = Vec::new();
    for &y in years {
        let Some((k, q, nq)) = year_filers(dir, y) else {
            println!("{y:<6} no index file in the cache");
            continue;
        };
        let both: BTreeSet<u64> = k.intersection(&q).copied().collect();
        let now = both.iter().filter(|c| listed.contains(c)).count();
        let o = both.iter().filter(|c| !listed.contains(c) && otc.contains(c)).count();
        let f = both.iter().filter(|c| facts.contains(c)).count();
        let p = both.iter().filter(|c| live.contains(c)).count();
        println!("{y:<6}{:>8}{:>8}{:>8}{:>8}{:>10}{:>10}{:>10}{}", both.len(), now, o, both.len() - now - o, f, p, pct(f, both.len()), if nq < 4 { format!("  ({nq} of 4 quarters)") } else { String::new() });
        sampled.push((y, both));
    }
    println!("\nthe store has no dividend file for any company (URA is a fund) and prices only from 2016-11 for live names; a gone name has no facts and no prices in the store.");
    // the sample
    let mut subs: HashMap<u64, Filings> = HashMap::new();
    for (_, set) in &sampled {
        for c in &sample(set, per) {
            if let Ok(t) = std::fs::read_to_string(sub_path(dir, *c)) {
                if let Ok(f) = parse_submissions(&t) {
                    subs.insert(*c, f);
                }
            }
        }
    }
    println!("\nsample of filing lists: {per} filers a year (every k-th CIK of the year's filers); {} distinct filers read", subs.len());
    let mut est: Vec<(i32, f64, f64)> = Vec::new();
    println!("{:<6}{:>8}  {:>22}  {:>24}  exit forms of the gone filers (acquired / failed / delisted / dereg / none)", "year", "sample", "listed sign (now/gone)", "sample gone with 25 or 15");
    for (y, set) in &sampled {
        let s: Vec<(u64, &Filings)> = sample(set, per).iter().filter_map(|c| subs.get(c).map(|f| (*c, f))).collect();
        if s.is_empty() {
            continue;
        }
        let (now, gone): (Vec<_>, Vec<_>) = s.iter().partition(|(c, _)| listed.contains(c));
        let sign = |v: &Vec<&(u64, &Filings)>| v.iter().filter(|(c, f)| listed.contains(c) || listed_sign(f)).count();
        let mut ex: BTreeMap<Exit, usize> = BTreeMap::new();
        for (_, f) in &gone {
            *ex.entry(exit_of(f)).or_default() += 1;
        }
        let g = |e: Exit| ex.get(&e).copied().unwrap_or(0);
        let gone_signed = gone.iter().filter(|(_, f)| listed_sign(f)).count();
        if !gone.is_empty() {
            let (n_now, n_gone) = (set.iter().filter(|c| listed.contains(c)).count() as f64, set.iter().filter(|c| !listed.contains(c)).count() as f64);
            est.push((*y, n_now, n_gone * gone_signed as f64 / gone.len() as f64));
        }
        println!(
            "{y:<6}{:>8}  {:>10} / {:<9}  {:>24}  {} / {} / {} / {} / {}   (gone: {})",
            s.len(), format!("{}/{}", now.iter().filter(|(c, f)| listed.contains(c) || listed_sign(f)).count(), now.len()), format!("{}/{}", sign(&gone.iter().collect()), gone.len()),
            format!("{}/{}", gone_signed, gone.len()), g(Exit::Acquired), g(Exit::Failed), g(Exit::Delisted), g(Exit::Deregistered), g(Exit::NoExitForm), gone.len()
        );
    }
    println!("\nestimate of filers with a listed common stock (proxy): now + gone x (share of the sample with a listed sign). The share is a floor: a listing before 1996 may show no 8-A12B.");
    for (y, a, b) in est {
        println!("  {y}: exists now {a:.0}, does not exist now about {b:.0}, together about {:.0}", a + b);
    }
    Ok(0)
}

pub fn run(repo: &Path, args: &[String]) -> Result<i32, String> {
    let (cmd, rest) = match args.split_first() {
        None => {
            println!("{USAGE}");
            return Ok(0);
        }
        Some((c, r)) => (c.as_str(), r),
    };
    if matches!(cmd, "-h" | "--help" | "help") {
        println!("{USAGE}");
        return Ok(0);
    }
    let (mut dir, mut cache, mut years, mut per) = (None, repo.join("data").join("raw"), DEFAULT_YEARS.to_vec(), 50usize);
    let mut it = rest.iter();
    while let Some(a) = it.next() {
        let mut val = |n: &str| it.next().cloned().ok_or(format!("{n} needs a value"));
        match a.as_str() {
            "--dir" => dir = Some(PathBuf::from(val("--dir")?)),
            "--cache" => cache = PathBuf::from(val("--cache")?),
            "--years" => years = val("--years")?.split(',').map(|y| y.trim().parse::<i32>().map_err(|e| format!("--years: {e}"))).collect::<Result<_, _>>()?,
            "--per-year" => per = val("--per-year")?.parse().map_err(|e| format!("--per-year: {e}"))?,
            o => return Err(format!("unknown option '{o}'; see fa universe --help")),
        }
    }
    let dir = dir_of(repo, dir);
    match cmd {
        "fetch" => fetch(&dir, &years, per),
        "coverage" => coverage(&dir, &cache, &years, per),
        o => Err(format!("unknown universe command '{o}'; see fa universe --help")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const INDEX: &str = "Description:           Master Index of EDGAR Dissemination Feed by Form Type\n\nForm Type   Company Name                                                  CIK         Date Filed  File Name\n---------------------------------------------------------------------------------------------------------------------------------------------\n10-K        ACME CORP INC                                                 111         2004-03-01  edgar/data/111/0001-04-000001.txt\n10-K405     OLD CO                                                        222         2004-03-02  edgar/data/222/0001-04-000002.txt\n10-Q        ACME CORP INC                                                 111         2004-05-01  edgar/data/111/0001-04-000003.txt\n10-K        TRUST 2004-A                                                  333         2004-03-05  edgar/data/333/0001-04-000004.txt\n8-K         ACME CORP INC                                                 111         2004-05-09  edgar/data/111/0001-04-000005.txt\n";

    #[test]
    fn index_reading() {
        let l = parse_form_index(INDEX);
        assert_eq!(l.len(), 5);
        assert_eq!(l[0], ("10-K".to_string(), 111, "2004-03-01".to_string()));
        let (k, q) = filers(&l);
        assert_eq!(k.iter().copied().collect::<Vec<_>>(), [111, 222, 333]);
        assert_eq!(q.iter().copied().collect::<Vec<_>>(), [111]);
    }

    #[test]
    fn exchange_file() {
        let t = r#"{"fields":["cik","name","ticker","exchange"],"data":[[1,"A","A","Nasdaq"],[2,"B","B","OTC"],[3,"C","C","NYSE"],[4,"D","D",null]]}"#;
        let (l, o) = parse_exchange(t).unwrap();
        assert_eq!(l.into_iter().collect::<Vec<_>>(), [1, 3]);
        assert_eq!(o.into_iter().collect::<Vec<_>>(), [2]);
    }

    fn filings(rows: &[(&str, &str, &str)]) -> Filings {
        let list: Vec<_> = rows.iter().map(|r| (r.0.to_string(), r.1.to_string(), r.2.to_string())).collect();
        Filings { last: list.iter().map(|x| x.1.clone()).max().unwrap(), list, exchanges: vec![] }
    }

    #[test]
    fn exit_reasons() {
        let acq = filings(&[("10-K", "2015-03-01", ""), ("8-K", "2015-06-01", "2.01,9.01"), ("25-NSE", "2015-06-05", ""), ("15-12B", "2015-06-15", "")]);
        assert_eq!(exit_of(&acq), Exit::Acquired);
        let bk = filings(&[("10-K", "2015-03-01", ""), ("8-K", "2015-06-01", "1.03"), ("25", "2015-07-01", "")]);
        assert_eq!(exit_of(&bk), Exit::Failed);
        assert_eq!(exit_of(&filings(&[("10-K", "2015-03-01", ""), ("25", "2015-07-01", "")])), Exit::Delisted);
        assert_eq!(exit_of(&filings(&[("10-K", "2015-03-01", ""), ("15-15D", "2015-07-01", "")])), Exit::Deregistered);
        assert_eq!(exit_of(&filings(&[("10-K", "2015-03-01", "")])), Exit::NoExitForm);
        // an acquisition item far before the last filing is not the exit
        let old = filings(&[("8-K", "2005-01-01", "2.01"), ("10-K", "2015-03-01", "")]);
        assert_eq!(exit_of(&old), Exit::NoExitForm);
        assert!(listed_sign(&acq) && !listed_sign(&old));
    }

    #[test]
    fn submissions_and_sample() {
        let t = r#"{"exchanges":["NYSE"],"filings":{"recent":{"form":["10-K","25"],"filingDate":["2010-03-01","2011-01-02"],"items":["",""]}}}"#;
        let f = parse_submissions(t).unwrap();
        assert_eq!(f.last, "2011-01-02");
        assert_eq!(f.exchanges, ["NYSE"]);
        assert_eq!(f.list.len(), 2);
        let set: BTreeSet<u64> = (1..=100).collect();
        assert_eq!(sample(&set, 10), [1, 11, 21, 31, 41, 51, 61, 71, 81, 91]);
        assert_eq!(sample(&set, 200).len(), 100);
    }
}
