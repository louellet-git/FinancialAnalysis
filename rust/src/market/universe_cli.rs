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
  fa universe fetch [--dir DIR] [--years 2004,2008,...] [--per-year 50] [--max-requests 400 | --all]
        the SEC full-index files of the sample years (4 a year), company_tickers_exchange.json, and the filing lists of a
        sample of filers. Cached in DIR (default data/local/_universe, never the store); a file that is there is not asked again.
        It prints the planned request count first. Above the cap (default 400) it refuses, unless --all is given.
        DIR must be outside the repo or in an ignored folder; data/raw and tracked folders are refused.
  fa universe hole [--dir DIR] [--years 2009,...,2016] [--per-year 180] [--rows FILE]
        the return hole: for the sample of filers of each year, the float date t of the 10-K cover, and the share with no float
        at t + 1 and t + 3 years, by exit reason. No request (reads the cache of `fetch`). --rows: one CSV row for each company.
  fa universe peek --cik N --acc 0001234567-12-000001 --doc NAME.htm [--dir DIR]
        ONE request: one filing document (cached in DIR/filings); prints the lines with a price per share. For a small sample.
  fa universe facts --cut-years 2011..2015 --store DIR [--dir DIR] [--index-years A..B] [--max-requests N | --all] [--plan-only | --index-only]
        the company facts and the filing lists, by CIK, of every 10-K filer (10-K, 10-K405, 10-KT) of the index files of the
        cut years (one year before to one year after) that the store has no facts for by ticker: DIR/_cik/<CIK10>/. Paced SEC
        client, resumable (a file or its 404 record is not asked again), a block (429, 403) waits once, the second stops.
        --subs-for-list FILE.csv: only the filing lists (no facts) of the CIKs of a candidate list, survivors included;
        --all-pages: every older page of a list, not only the pages of 2009 to 2020; --dry-run: print the planned requests, send none.
  fa universe exchange-sample --points FILE.csv --seed N --per-group K --store DIR [--dry-run] [--out PAGE.md] [--max-requests N] [--common-equity]
        a seeded draw of K points for the file number 001- and K for the rest; ONE request for each: the 10-K primary document
        (cached DIR/_cik/<CIK10>/10k/<accession>.htm.gz); the exchange from the tag dei:SecurityExchangeName; a 2x2 table, Wilson 95%.
        --common-equity: the check of amendment 7 (design v6): the 001- group only; an exchange counts only for a class whose
        dei:Security12bTitle names common stock, ordinary shares or a class of shares; the page lists the title of each point.
  fa universe cuts --cut-years 2011..2015 --store DIR [--dir DIR] [--out FILE.csv]
        from the facts only, no request: the CIKs of each start year (a 10-K float fact whose filing date gives the next float date).
  fa universe coverage [--dir DIR] [--cache STORE] [--years ...]
        counts by year, now/not now, what the store has, and the exit forms of the sample. No request.";

pub const DEFAULT_YEARS: [i32; 6] = [2004, 2008, 2012, 2016, 2020, 2024];
const PAUSE: f64 = 0.25;
const EXCHANGE_URL: &str = "https://www.sec.gov/files/company_tickers_exchange.json";
pub const LISTED: [&str; 3] = ["Nasdaq", "NYSE", "CBOE"];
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
    /// Parallel to `list`: period of report, accession number, primary document name (empty if absent).
    pub report: Vec<String>,
    pub acc: Vec<String>,
    pub doc: Vec<String>,
    /// Parallel to `list`: the file number of the filing (`fileNumber`: "001-..." registered under section 12, "000-..." other; empty if absent).
    pub file_no: Vec<String>,
    /// True when the filing list has older pages (`filings.files`), so `recent` may not reach back far.
    pub has_older: bool,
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
    let strs = |k: &str| -> Vec<String> { col(k).iter().map(|x| x.as_str().unwrap_or("").to_string()).collect() };
    let has_older = v["filings"]["files"].as_array().is_some_and(|a| !a.is_empty());
    let mut file_no = strs("fileNumber");
    file_no.resize(list.len(), String::new());
    Ok(Filings { last, list, exchanges, report: strs("reportDate"), acc: strs("accessionNumber"), doc: strs("primaryDocument"), file_no, has_older })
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
    use crate::trading::calendar::parse_iso;
    // The window of the items 2.01 and 1.03 starts at the last 10-K (the exit comes after it) and is `EXIT_ITEM_DAYS` long.
    // A late filing (S-8 POS, Form 25 of the buyer, a revocation) does not move it. A list with no 10-K: the old rule, 400 days before the last filing.
    let last_10k = f.list.iter().filter(|(form, _, _)| form.starts_with("10-K") && !form.contains('/') && !form.starts_with("10-KSB")).filter_map(|x| parse_iso(&x.1)).max();
    let last = parse_iso(&f.last);
    let near = |d: &str| match (parse_iso(d), last_10k, last) {
        (Some(a), Some(k), _) => exit_item_in_window(a, k),
        (Some(a), None, Some(l)) => l - a <= 400,
        _ => false,
    };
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

/// The window of an exit item (8-K 2.01 or 1.03): filed on or after the last 10-K and within 3 years of it. The exit of a
/// company comes after its last 10-K; the limit keeps an unrelated item of a company that lived on for years out.
pub const EXIT_ITEM_DAYS: i32 = 1096;

pub fn exit_item_in_window(filed: crate::trading::calendar::Date, last_10k: crate::trading::calendar::Date) -> bool {
    filed >= last_10k && filed - last_10k <= EXIT_ITEM_DAYS
}

/// A sign that the class was listed on an exchange: a Form 8-A12B, 25, 25-NSE or 15-12B.
pub fn listed_sign(f: &Filings) -> bool {
    f.list.iter().any(|(form, _, _)| matches!(form.as_str(), "8-A12B" | "8-A12B/A" | "25" | "25-NSE" | "15-12B"))
}

/// The listing state of a company on a date, from the listing forms filed on or before the date (amendment 5 of the design of version 6).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListedAt {
    /// The latest of the forms 8-A12B, 25, 25-NSE, 15-12B filed on or before the date is an 8-A12B.
    Listed,
    /// The latest of them is a 25, 25-NSE or 15-12B.
    Delisted,
    /// None of them was filed on or before the date.
    NoForm,
}

/// The listing forms by date. An 8-A12B/A is neither a start nor an end; the class of the security is not read. Forms are taken in date
/// order; two forms of one date keep the order of the file (the filing list, then its older pages), so the LAST of them in the file is the
/// latest. A form with no date is not used. `date` is `YYYY-MM-DD`.
pub fn listed_at(f: &Filings, date: &str) -> ListedAt {
    match latest_listing_form(f, date) {
        None => ListedAt::NoForm,
        Some("8-A12B") => ListedAt::Listed,
        Some(_) => ListedAt::Delisted,
    }
}

/// The latest of the forms 8-A12B, 25, 25-NSE and 15-12B filed on or before `date` (the rule of `listed_at`).
pub fn latest_listing_form<'a>(f: &'a Filings, date: &str) -> Option<&'a str> {
    let mut v: Vec<(&str, &str)> = f
        .list
        .iter()
        .filter(|(form, d, _)| !d.is_empty() && d.as_str() <= date && matches!(form.as_str(), "8-A12B" | "25" | "25-NSE" | "15-12B"))
        .map(|(form, d, _)| (form.as_str(), d.as_str()))
        .collect();
    v.sort_by(|a, b| a.1.cmp(b.1)); // stable: the order of the file is kept for one date
    v.last().map(|(form, _)| *form)
}

/// The tie that the order of the file decides: an 8-A12B and a 25, 25-NSE or 15-12B with the SAME filing date, and that date is the latest
/// date of a listing form on or before `date` (a count only: the rule of `latest_listing_form` is not changed by it).
pub fn listing_form_tie(f: &Filings, date: &str) -> bool {
    let forms: Vec<(&str, &str)> = f
        .list
        .iter()
        .filter(|(form, d, _)| !d.is_empty() && d.as_str() <= date && matches!(form.as_str(), "8-A12B" | "25" | "25-NSE" | "15-12B"))
        .map(|(form, d, _)| (form.as_str(), d.as_str()))
        .collect();
    let Some(last) = forms.iter().map(|(_, d)| *d).max() else { return false };
    let at = |pred: &dyn Fn(&str) -> bool| forms.iter().any(|(form, d)| *d == last && pred(form));
    at(&|x| x == "8-A12B") && at(&|x| x != "8-A12B")
}

/// Which 10-K gives the file number for a company with no listing form.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TenK<'a> {
    /// The 10-K filed on this date (the 10-K of f).
    At(&'a str),
    /// The latest 10-K filed on or before this date (the table population: 31 December of the cut year).
    LatestOnOrBefore(&'a str),
}

/// How a company is in or out at a date (amendment 6): the branch of the rule.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Branch {
    /// In: the latest listing form is an 8-A12B.
    Form,
    /// In: no listing form on or before the date, and the 10-K has a file number that starts "001-".
    FileNumber,
    /// In (amendment 7, rule 1): the latest listing form is a 25, 25-NSE or 15-12B, and the 10-K has a file number that starts "001-".
    DelistedFileNumber,
    /// Out: the latest listing form is a 25, 25-NSE or 15-12B, and the 10-K has no "001-" file number (amendment 7).
    Delisted,
    /// Out: no listing form, and the 10-K has a "000-" file number, another one, or none (or there is no such 10-K).
    NoFormNo001,
    /// Out: no filing list in the store.
    #[default]
    NoList,
}

impl Branch {
    pub fn listed(self) -> bool {
        matches!(self, Branch::Form | Branch::FileNumber | Branch::DelistedFileNumber)
    }
}

/// The file number of the 10-K that `which` names (`None`: no such 10-K, or no number). The forms are those of `exit_of` (10-K, 10-K405,
/// 10-KT; no amendment, no 10-KSB). For one date the LAST in the file wins.
pub fn tenk_file_number<'a>(f: &'a Filings, which: TenK) -> Option<&'a str> {
    tenk_index(f, which).and_then(|i| f.file_no.get(i)).map(String::as_str).filter(|n| !n.is_empty())
}

/// The index in `f.list` of the 10-K that `which` names (10-K, 10-K405, 10-KT; no amendment, no 10-KSB). For one date the LAST in the file wins.
pub fn tenk_index(f: &Filings, which: TenK) -> Option<usize> {
    let tenk = |form: &str| form.starts_with("10-K") && !form.contains('/') && !form.starts_with("10-KSB");
    let mut best: Option<(&str, usize)> = None;
    for (i, (form, d, _)) in f.list.iter().enumerate() {
        let ok = match which {
            TenK::At(x) => !d.is_empty() && d == x,
            TenK::LatestOnOrBefore(x) => !d.is_empty() && d.as_str() <= x,
        };
        if tenk(form) && ok && best.is_none_or(|(bd, _)| d.as_str() >= bd) {
            best = Some((d.as_str(), i));
        }
    }
    best.map(|(_, i)| i)
}

/// The listing rule of the universe at `date` (amendment 5, then amendment 6 for a company with no listing form). `f`: the filing list
/// (`None`: none in the store). No ticker folder and no exchange of today is read.
pub fn listing_at(f: Option<&Filings>, date: &str, which: TenK) -> Branch {
    let Some(f) = f else { return Branch::NoList };
    match listed_at(f, date) {
        ListedAt::Listed => Branch::Form,
        ListedAt::Delisted => {
            if tenk_file_number(f, which).is_some_and(|n| n.starts_with(FILE_NO_SECTION_12)) {
                Branch::DelistedFileNumber
            } else {
                Branch::Delisted
            }
        }
        ListedAt::NoForm => {
            if tenk_file_number(f, which).is_some_and(|n| n.starts_with(FILE_NO_SECTION_12)) {
                Branch::FileNumber
            } else {
                Branch::NoFormNo001
            }
        }
    }
}

/// The file number prefix of a company registered under section 12 (a class on an exchange): "001-".
pub const FILE_NO_SECTION_12: &str = "001-";

/// A sign of more than one class on or before `date`: an 8-A12B/A, or a second 8-A12B (a count only).
pub fn more_than_one_class(f: &Filings, date: &str) -> bool {
    let on = |form: &str| f.list.iter().filter(|(x, d, _)| x == form && !d.is_empty() && d.as_str() <= date).count();
    on("8-A12B/A") >= 1 || on("8-A12B") >= 2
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

pub(super) fn index_path(dir: &Path, y: i32, q: u32) -> PathBuf {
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

pub(super) fn sub_path(dir: &Path, cik: u64) -> PathBuf {
    dir.join("submissions").join(format!("CIK{cik:010}.json"))
}

pub(super) fn save(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
    }
    std::fs::write(path, bytes).map_err(|e| format!("{}: {e}", path.display()))
}

pub const DEFAULT_MAX_REQUESTS: usize = 400;

/// Refuse a path in the data cache (`data/raw`) or in a tracked folder of the repo. A path outside the repo, or an
/// ignored path of the repo (for example `data/local`), is allowed.
pub fn check_dir(path: &Path) -> Result<(), String> {
    let abs = if path.is_absolute() { path.to_path_buf() } else { std::env::current_dir().map_err(|e| e.to_string())?.join(path) };
    let mut tail: Vec<std::ffi::OsString> = Vec::new();
    let mut base = abs.as_path();
    while !base.exists() {
        match (base.file_name(), base.parent()) {
            (Some(n), Some(p)) => {
                tail.push(n.to_os_string());
                base = p;
            }
            _ => break,
        }
    }
    let mut full = base.canonicalize().unwrap_or_else(|_| base.to_path_buf());
    for part in tail.iter().rev() {
        if part == ".." {
            full.pop();
        } else if part != "." {
            full.push(part);
        }
    }
    let mut probe = full.as_path();
    while !probe.is_dir() {
        match probe.parent() {
            Some(p) => probe = p,
            None => return Ok(()),
        }
    }
    let git = |dir: &Path, args: &[&str]| std::process::Command::new("git").arg("-C").arg(dir).args(args).output();
    let root = match git(probe, &["rev-parse", "--show-toplevel"]) {
        Ok(o) if o.status.success() => PathBuf::from(String::from_utf8_lossy(&o.stdout).trim()),
        _ => return Ok(()),
    };
    let root = root.canonicalize().unwrap_or(root);
    let Ok(rel) = full.strip_prefix(&root) else { return Ok(()) };
    if rel.starts_with("data/raw") {
        return Err(format!("--dir {}: this is the data cache (data/raw); use a folder outside the repo or data/local", path.display()));
    }
    let ignored = git(&root, &["check-ignore", "-q", "--", &rel.to_string_lossy()]).map(|o| o.status.success()).unwrap_or(false);
    if !ignored {
        return Err(format!("--dir {}: this path is in the repo and not ignored by git (a tracked folder); use a folder outside the repo or data/local", path.display()));
    }
    Ok(())
}

/// The requests that `fetch` plans: the files not yet in `dir`. A year with no complete set of index files counts
/// `per_year` filing lists (the sample is not known before the indexes are read).
pub fn planned_requests(dir: &Path, years: &[i32], per_year: usize) -> usize {
    let mut n = usize::from(!dir.join("company_tickers_exchange.json").is_file());
    let mut want = BTreeSet::new();
    let mut unknown = 0;
    for &y in years {
        for q in 1..=4 {
            if !index_path(dir, y, q).is_file() {
                n += 1;
            }
        }
        if (1..=4).all(|q| index_path(dir, y, q).is_file()) {
            if let Some((k, q, _)) = year_filers(dir, y) {
                let both: BTreeSet<u64> = k.intersection(&q).copied().collect();
                want.extend(sample(&both, per_year));
                continue;
            }
        }
        unknown += per_year;
    }
    n + want.iter().filter(|c| !sub_path(dir, **c).is_file()).count() + unknown
}

/// The cap: `--all` has none; else `max`. Refuse when the plan is above the cap.
pub fn check_cap(planned: usize, max: usize, all: bool) -> Result<(), String> {
    println!("planned requests: {planned} (cap {})", if all { "none (--all)".to_string() } else { max.to_string() });
    if !all && planned > max {
        return Err(format!("{planned} requests are planned and the cap is {max}: refused. Use --all to run all, or --max-requests N"));
    }
    Ok(())
}

/// The 10-K and 10-Q filers of a year (the M1 set) from the cached index files.
pub fn filers_of_year_for_hole(dir: &Path, y: i32) -> Option<BTreeSet<u64>> {
    let (k, q, _) = year_filers(dir, y)?;
    Some(k.intersection(&q).copied().collect())
}

fn fetch(dir: &Path, years: &[i32], per_year: usize, max: usize, all: bool) -> Result<i32, String> {
    check_dir(dir)?;
    check_cap(planned_requests(dir, years, per_year), max, all)?;
    let mut c = Client::sec(PAUSE)?;
    let mut n = 0;
    let mut get = |c: &mut Client, url: &str, path: &Path| -> Result<(), String> {
        if path.is_file() {
            return Ok(());
        }
        if !all && n >= max {
            return Err(format!("request cap of {max} reached; use --all or a higher --max-requests to go on"));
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
    if cmd == "exchange-sample" {
        return super::universe_exchange::run(rest);
    }
    if matches!(cmd, "facts" | "cuts") {
        return super::universe_facts::run(repo, cmd, rest);
    }
    let (mut dir, mut cache, mut years, mut per) = (None, repo.join("data").join("raw"), DEFAULT_YEARS.to_vec(), 50usize);
    let (mut max, mut all) = (DEFAULT_MAX_REQUESTS, false);
    let (mut rows, mut cik, mut acc, mut docn): (Option<PathBuf>, Option<String>, Option<String>, Option<String>) = (None, None, None, None);
    let mut it = rest.iter();
    while let Some(a) = it.next() {
        let mut val = |n: &str| it.next().cloned().ok_or(format!("{n} needs a value"));
        match a.as_str() {
            "--dir" => dir = Some(PathBuf::from(val("--dir")?)),
            "--cache" => cache = PathBuf::from(val("--cache")?),
            "--years" => years = val("--years")?.split(',').map(|y| y.trim().parse::<i32>().map_err(|e| format!("--years: {e}"))).collect::<Result<_, _>>()?,
            "--max-requests" => max = val("--max-requests")?.parse().map_err(|e| format!("--max-requests: {e}"))?,
            "--all" => all = true,
            "--rows" => rows = Some(PathBuf::from(val("--rows")?)),
            "--cik" => cik = Some(val("--cik")?),
            "--acc" => acc = Some(val("--acc")?),
            "--doc" => docn = Some(val("--doc")?),
            "--per-year" => per = val("--per-year")?.parse().map_err(|e| format!("--per-year: {e}"))?,
            o => return Err(format!("unknown option '{o}'; see fa universe --help")),
        }
    }
    let dir = dir_of(repo, dir);
    match cmd {
        "fetch" => fetch(&dir, &years, per, max, all),
        "coverage" => coverage(&dir, &cache, &years, per),
        "hole" => super::universe_hole::run_hole(&dir, &years, per, rows.as_deref()),
        "peek" => super::universe_hole::run_peek(&dir, cik.as_deref(), acc.as_deref(), docn.as_deref()),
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
    fn dir_check_refuses_the_cache_and_tracked_folders() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        assert!(check_dir(&root.join("data/raw/_universe")).is_err());
        assert!(check_dir(&root.join("rust/src")).is_err());
        assert!(check_dir(&root.join("docs/new-folder")).is_err());
        assert!(check_dir(&root.join("data/local/_universe")).is_ok());
        assert!(check_dir(&std::env::temp_dir().join("fa-universe-ok")).is_ok());
    }

    #[test]
    fn cap_refuses_a_large_plan_unless_all() {
        assert!(check_cap(400, 400, false).is_ok());
        assert!(check_cap(401, 400, false).unwrap_err().contains("--all"));
        assert!(check_cap(5000, 400, true).is_ok());
        // The default plan (6 years, 50 filers each, nothing cached) is 1 + 24 + 300.
        let dir = std::env::temp_dir().join(format!("fa-universe-plan-{}", std::process::id()));
        assert_eq!(planned_requests(&dir, &DEFAULT_YEARS, 50), 325);
        assert_eq!(planned_requests(&dir, &DEFAULT_YEARS, 80), 1 + 24 + 480);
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
        Filings { last: list.iter().map(|x| x.1.clone()).max().unwrap(), list, ..Default::default() }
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
        // A late filing does not move the window: a 2.01 then an S-8 POS and a Form 25 years later is a merger; a 1.03 then REVOKED is a failure.
        let late = filings(&[("10-K", "2010-03-01", ""), ("8-K", "2010-09-01", "2.01,9.01"), ("S-8 POS", "2013-05-01", ""), ("25", "2016-01-10", "")]);
        assert_eq!(exit_of(&late), Exit::Acquired);
        let rev = filings(&[("10-K", "2010-03-01", ""), ("8-K", "2010-09-01", "1.03"), ("REVOKED", "2016-01-10", "")]);
        assert_eq!(exit_of(&rev), Exit::Failed);
        // An item more than 3 years after the last 10-K is not the exit.
        assert_eq!(exit_of(&filings(&[("10-K", "2010-03-01", ""), ("8-K", "2014-03-02", "2.01"), ("25", "2014-04-01", "")])), Exit::Delisted);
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

    /// A filing list with file numbers: `(form, date, file number)`.
    fn with_numbers(rows: &[(&str, &str, &str)]) -> Filings {
        let list: Vec<_> = rows.iter().map(|r| (r.0.to_string(), r.1.to_string(), String::new())).collect();
        Filings { last: list.iter().map(|x| x.1.clone()).max().unwrap(), list, file_no: rows.iter().map(|r| r.2.to_string()).collect(), ..Default::default() }
    }

    const F: &str = "2017-02-20";

    #[test]
    fn the_dated_listing_rule_has_fixed_answers() {
        let at = |rows: &[(&str, &str, &str)]| listed_at(&with_numbers(rows), F);
        // an 8-A12B before f: listed; on the day of f: listed (on or before)
        assert_eq!(at(&[("8-A12B", "2010-01-01", "")]), ListedAt::Listed);
        assert_eq!(at(&[("8-A12B", F, "")]), ListedAt::Listed);
        // an 8-A12B after f only: no form at f
        assert_eq!(at(&[("10-K", "2016-02-20", ""), ("8-A12B", "2018-05-01", "")]), ListedAt::NoForm);
        assert_eq!(at(&[("8-A12B", "2017-02-21", "")]), ListedAt::NoForm);
        // a 25 between the 8-A12B and f: delisted
        assert_eq!(at(&[("8-A12B", "2005-01-01", ""), ("25", "2010-06-01", "")]), ListedAt::Delisted);
        assert_eq!(at(&[("8-A12B", "2005-01-01", ""), ("25-NSE", "2010-06-01", "")]), ListedAt::Delisted);
        // a 15-12B after f: still listed at f
        assert_eq!(at(&[("8-A12B", "2005-01-01", ""), ("15-12B", "2018-01-01", "")]), ListedAt::Listed);
        // a new 8-A12B after the 25: listed again (the latest decides, in date order, not in file order)
        assert_eq!(at(&[("8-A12B", "2012-01-01", ""), ("25", "2008-01-01", ""), ("8-A12B", "2003-01-01", "")]), ListedAt::Listed);
        // an 8-A12B/A alone is neither a start nor an end
        assert_eq!(at(&[("8-A12B/A", "2010-01-01", "")]), ListedAt::NoForm);
        assert_eq!(at(&[("8-A12B", "2005-01-01", ""), ("8-A12B/A", "2010-01-01", "")]), ListedAt::Listed);
        // a form with no date is not used
        assert_eq!(at(&[("8-A12B", "", "")]), ListedAt::NoForm);
        // ties: two forms of one date keep the order of the file, the last of them is the latest
        assert_eq!(at(&[("8-A12B", "2010-01-01", ""), ("25", "2010-01-01", "")]), ListedAt::Delisted);
        assert_eq!(at(&[("25", "2010-01-01", ""), ("8-A12B", "2010-01-01", "")]), ListedAt::Listed);
    }

    #[test]
    fn the_001_branch_decides_a_company_with_no_listing_form_and_a_missing_list_is_out() {
        let rule = |rows: &[(&str, &str, &str)]| listing_at(Some(&with_numbers(rows)), F, TenK::At(F));
        // no listing form, the 10-K of f has a 001- number: in
        assert_eq!(rule(&[("10-K", F, "001-00123")]), Branch::FileNumber);
        // no listing form, a 000- number, an empty number, or no 10-K at f: out
        assert_eq!(rule(&[("10-K", F, "000-00123")]), Branch::NoFormNo001);
        assert_eq!(rule(&[("10-K", F, "")]), Branch::NoFormNo001);
        assert_eq!(rule(&[("10-K", "2016-02-20", "001-00123")]), Branch::NoFormNo001);
        assert_eq!(rule(&[("10-K/A", F, "001-00123")]), Branch::NoFormNo001);
        // a listing form decides first, whatever the number
        assert_eq!(rule(&[("8-A12B", "2010-01-01", "000-1"), ("10-K", F, "000-00123")]), Branch::Form);
        assert_eq!(rule(&[("25", "2010-01-01", ""), ("10-K", F, "001-00123")]), Branch::DelistedFileNumber);
        // a ticker folder of today is no sign: a list with no form and no 001- number is out; no list is out
        assert_eq!(rule(&[("10-Q", "2016-11-01", "")]), Branch::NoFormNo001);
        assert_eq!(listing_at(None, F, TenK::At(F)), Branch::NoList);
        assert!(!Branch::NoList.listed() && !Branch::NoFormNo001.listed() && !Branch::Delisted.listed() && Branch::Form.listed() && Branch::FileNumber.listed() && Branch::DelistedFileNumber.listed());
        // the table population: the latest 10-K on or before 31 December of the cut year
        let f = with_numbers(&[("10-K", "2011-03-01", "001-1"), ("10-K", "2012-03-01", "000-1"), ("10-K", "2013-03-01", "001-1")]);
        assert_eq!(listing_at(Some(&f), "2011-12-31", TenK::LatestOnOrBefore("2011-12-31")), Branch::FileNumber);
        assert_eq!(listing_at(Some(&f), "2012-12-31", TenK::LatestOnOrBefore("2012-12-31")), Branch::NoFormNo001);
        assert_eq!(listing_at(Some(&f), "2010-12-31", TenK::LatestOnOrBefore("2010-12-31")), Branch::NoFormNo001);
    }

    /// Amendment 7, rule 1: the latest listing form by f is a 25-type form: in with a 001- number on the 10-K of f, else out.
    #[test]
    fn amendment_7_rule_1_lists_a_25_type_form_with_a_001_number_on_the_10k_of_f() {
        let rule = |rows: &[(&str, &str, &str)]| listing_at(Some(&with_numbers(rows)), F, TenK::At(F));
        for end in ["25", "25-NSE", "15-12B"] {
            assert_eq!(rule(&[(end, "2010-01-01", ""), ("10-K", F, "001-00123")]), Branch::DelistedFileNumber, "{end}");
            assert!(Branch::DelistedFileNumber.listed());
            // a 000- number, an empty number, no 10-K at f, a 10-K of another day, an amendment: out
            assert_eq!(rule(&[(end, "2010-01-01", ""), ("10-K", F, "000-00123")]), Branch::Delisted, "{end}");
            assert_eq!(rule(&[(end, "2010-01-01", ""), ("10-K", F, "")]), Branch::Delisted, "{end}");
            assert_eq!(rule(&[(end, "2010-01-01", "")]), Branch::Delisted, "{end}");
            assert_eq!(rule(&[(end, "2010-01-01", ""), ("10-K", "2016-02-20", "001-00123")]), Branch::Delisted, "{end}");
            assert_eq!(rule(&[(end, "2010-01-01", ""), ("10-K/A", F, "001-00123")]), Branch::Delisted, "{end}");
        }
        // an 8-A12B after the 25: the form branch, whatever the number
        assert_eq!(rule(&[("25", "2010-01-01", ""), ("8-A12B", "2012-01-01", ""), ("10-K", F, "000-1")]), Branch::Form);
        // the same-day tie stays: the last in the file decides
        assert_eq!(rule(&[("8-A12B", "2010-01-01", ""), ("25", "2010-01-01", ""), ("10-K", F, "001-1")]), Branch::DelistedFileNumber);
        assert_eq!(rule(&[("25", "2010-01-01", ""), ("8-A12B", "2010-01-01", ""), ("10-K", F, "000-1")]), Branch::Form);
        // the table population: the latest 10-K on or before 31 December of the cut year
        let f = with_numbers(&[("25", "2010-01-01", ""), ("10-K", "2011-03-01", "001-1"), ("10-K", "2012-03-01", "000-1")]);
        let at = |d: &str| listing_at(Some(&f), d, TenK::LatestOnOrBefore(d));
        assert_eq!((at("2011-12-31"), at("2012-12-31"), at("2010-12-31")), (Branch::DelistedFileNumber, Branch::Delisted, Branch::Delisted));
    }

    #[test]
    fn a_second_8a12b_or_an_8a12ba_is_a_sign_of_more_than_one_class_on_or_before_the_date() {
        let f = with_numbers(&[("8-A12B", "2005-01-01", ""), ("8-A12B/A", "2006-01-01", "")]);
        assert!(more_than_one_class(&f, F) && !more_than_one_class(&f, "2005-06-01"));
        let g = with_numbers(&[("8-A12B", "2005-01-01", ""), ("8-A12B", "2018-01-01", "")]);
        assert!(!more_than_one_class(&g, F) && more_than_one_class(&g, "2018-01-01"));
    }
}
