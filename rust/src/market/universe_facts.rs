//! `fa universe facts` and `fa universe cuts`: the company facts and the filing lists of every 10-K filer that can give a
//! point of the version 6 float table (the companies that left included), in the private store, keyed by CIK.
//!
//! `facts` reads the cached SEC full-index form files, takes every CIK with a 10-K (10-K, 10-K405, 10-KT; not an
//! amendment, not a 10-KSB), maps the CIKs that the store already has by ticker (`<store>/<TICKER>/company_facts.json.gz`,
//! field `cik`), and asks the SEC for the rest, one company-facts file and one filing list for each CIK:
//!   `https://data.sec.gov/api/xbrl/companyfacts/CIK##########.json`
//!   `https://data.sec.gov/submissions/CIK##########.json` (and the older pages of `filings.files` that reach 2009 to 2020)
//! into `<store>/_cik/<CIK10>/company_facts.json.gz` and `submissions.json.gz` (older pages: `submissions-NNN.json.gz`).
//! The filing list is asked only for a CIK whose facts hold a 10-K float fact that gives a start year of the cut years: a
//! company with no facts (404) or no float fact can give no point, so its exit forms are not needed.
//! An HTTP 404 on a file is a real "no such file" and is recorded (`company_facts.404.json`, `submissions.404.json`).
//! The run is resumable: a file that is there (or its 404 record) is not asked again. Pace: the SEC client, at most about
//! 4 requests a second. A block (HTTP 429 or 403) waits and tries once more; the second block of the run stops it. Two
//! failures in a row (connection or server) stop it too. No bulk file is used.
//!
//! `cuts` reads the facts only (no request, no price): for each start year Y, the CIKs with a 10-K float fact
//! (`dei:EntityPublicFloat` in a 10-K) whose filing date f gives a next float date t1 in the year Y.

use super::universe_cli::{check_cap, check_dir, index_path, parse_form_index, save};
use super::universe_hole::add_months;
use crate::trading::calendar::{iso, parse_iso};
use mapcheck::http::{Client, HttpError};
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

const PAUSE: f64 = 0.25;
/// The wait after the first block of a run.
const BACKOFF_SECONDS: u64 = 300;
const PROGRESS_EVERY: usize = 500;
/// The filing-list pages that overlap this window are fetched (10-Ks and exit forms of 2009 to 2020).
const PAGE_FROM: &str = "2009-01-01";
const PAGE_TO: &str = "2020-12-31";

// ---- the candidate rule -------------------------------------------------------------------------------------------

/// A 10-K form of the rule: 10-K, 10-K405 or 10-KT. Not an amendment (a "/"), not a 10-KSB.
pub fn is_tenk_form(form: &str) -> bool {
    matches!(form, "10-K" | "10-K405" | "10-KT")
}

/// The CIKs with a 10-K in the lines of an index.
pub fn candidates_of_lines(lines: &[(String, u64, String)]) -> BTreeSet<u64> {
    lines.iter().filter(|(f, _, _)| is_tenk_form(f)).map(|(_, c, _)| *c).collect()
}

pub(crate) fn read_gz_or_text(path: &Path) -> Option<String> {
    let bytes = std::fs::read(path).ok()?;
    if bytes.starts_with(&[0x1f, 0x8b]) {
        let mut s = String::new();
        flate2::read::GzDecoder::new(&bytes[..]).read_to_string(&mut s).ok()?;
        Some(s)
    } else {
        String::from_utf8(bytes).ok()
    }
}

/// The 10-K filers of the cached index files of the years. Returns the set and the count of quarter files read.
pub fn candidates(dir: &Path, years: &[i32]) -> (BTreeSet<u64>, usize) {
    let (mut set, mut n) = (BTreeSet::new(), 0);
    for &y in years {
        for q in 1..=4 {
            if let Some(t) = read_gz_or_text(&index_path(dir, y, q)) {
                set.extend(candidates_of_lines(&parse_form_index(&t)));
                n += 1;
            }
        }
    }
    (set, n)
}

// ---- the store ----------------------------------------------------------------------------------------------------

/// The folder of a CIK in the store: `<store>/_cik/<CIK10>`.
pub fn cik_dir(store: &Path, cik: u64) -> PathBuf {
    store.join("_cik").join(format!("{cik:010}"))
}
pub fn facts_path(store: &Path, cik: u64) -> PathBuf {
    cik_dir(store, cik).join("company_facts.json.gz")
}
pub fn facts_none_path(store: &Path, cik: u64) -> PathBuf {
    cik_dir(store, cik).join("company_facts.404.json")
}
pub fn subs_path(store: &Path, cik: u64) -> PathBuf {
    cik_dir(store, cik).join("submissions.json.gz")
}
pub fn subs_none_path(store: &Path, cik: u64) -> PathBuf {
    cik_dir(store, cik).join("submissions.404.json")
}
pub fn page_path(store: &Path, cik: u64, n: usize) -> PathBuf {
    cik_dir(store, cik).join(format!("submissions-{n:03}.json.gz"))
}

/// The CIK in the first bytes of a company-facts file (`{"cik":51143,...`).
pub fn cik_of_head(head: &str) -> Option<u64> {
    let rest = head.trim_start().strip_prefix("{\"cik\":")?;
    let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
    digits.parse().ok()
}

/// CIK to the company-facts file of the store folders by ticker. Reads the first bytes of each file only.
pub fn store_cik_map(store: &Path) -> BTreeMap<u64, PathBuf> {
    let mut map = BTreeMap::new();
    let Ok(rd) = std::fs::read_dir(store) else { return map };
    let mut dirs: Vec<PathBuf> = rd.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
    dirs.sort();
    for d in dirs {
        let name = d.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        if name.starts_with('_') || name.starts_with('.') {
            continue;
        }
        let f = d.join("company_facts.json.gz");
        let Ok(file) = std::fs::File::open(&f) else { continue };
        let mut head = vec![0u8; 80];
        let mut dec = flate2::read::GzDecoder::new(file);
        let n = dec.read(&mut head).unwrap_or(0);
        if let Some(c) = cik_of_head(&String::from_utf8_lossy(&head[..n])) {
            map.entry(c).or_insert(f);
        }
    }
    map
}

pub(crate) fn gzip(bytes: &[u8]) -> Result<Vec<u8>, String> {
    let mut e = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    e.write_all(bytes).map_err(|e| e.to_string())?;
    e.finish().map_err(|e| e.to_string())
}

/// Write a file by a temporary name and a rename, so that a stopped run leaves no half file.
pub(crate) fn save_atomic(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let tmp = path.with_extension("part");
    save(&tmp, bytes)?;
    std::fs::rename(&tmp, path).map_err(|e| format!("{}: {e}", path.display()))
}

pub(crate) fn today() -> String {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    iso((secs / 86_400) as i32)
}

fn none_record(url: &str) -> String {
    format!("{{\"status\":404,\"url\":\"{url}\",\"date\":\"{}\",\"note\":\"the SEC has no such file: no XBRL facts (or no filing list) for this CIK\"}}\n", today())
}

fn facts_url(cik: u64) -> String {
    format!("https://data.sec.gov/api/xbrl/companyfacts/CIK{cik:010}.json")
}
fn subs_url(cik: u64) -> String {
    format!("https://data.sec.gov/submissions/CIK{cik:010}.json")
}

/// The older pages of a filing list (`filings.files`) that overlap 2009 to 2020: (file name, from, to).
pub fn needed_pages(subs_json: &str) -> Vec<(String, String, String)> {
    pages_of(subs_json, false)
}

/// The older pages of a filing list. `all_pages` false: the pages that overlap 2009 to 2020. `all_pages` true (an open window):
/// those pages first, in the same order and so with the same file numbers as before, then every other page in list order.
pub fn pages_of(subs_json: &str, all_pages: bool) -> Vec<(String, String, String)> {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(subs_json) else { return Vec::new() };
    let Some(a) = v["filings"]["files"].as_array() else { return Vec::new() };
    let (mut inside, mut outside) = (Vec::new(), Vec::new());
    for p in a {
        let (Some(n), Some(f), Some(t)) = (p["name"].as_str(), p["filingFrom"].as_str(), p["filingTo"].as_str()) else { continue };
        let row = (n.to_string(), f.to_string(), t.to_string());
        if t >= PAGE_FROM && f <= PAGE_TO {
            inside.push(row);
        } else {
            outside.push(row);
        }
    }
    if all_pages {
        inside.extend(outside);
    }
    inside
}

fn has_done(a: &Path, b: &Path) -> bool {
    a.is_file() || b.is_file()
}

/// Does the facts file on disk give a point in the cut years (a 10-K float fact with t1 in a start year)?
pub fn gives_points(store: &Path, cik: u64, first: i32, last: i32) -> bool {
    let Some(t) = read_gz_or_text(&facts_path(store, cik)) else { return false };
    float_rows(&t).is_ok_and(|r| !cut_rows(cik, &r, first, last).is_empty())
}

/// The requests that the run plans for the CIKs to fetch: the facts files that are not there (sure), the filing lists of the
/// facts on disk that give a point and are not there, and the older pages that the lists on disk name. The lists of facts
/// not yet fetched are unknown until the facts are there.
pub fn planned_for(store: &Path, ciks: &[u64], first: i32, last: i32) -> usize {
    let mut n = 0;
    for &c in ciks {
        if !has_done(&facts_path(store, c), &facts_none_path(store, c)) {
            n += 1;
        } else if gives_points(store, c, first, last) && !has_done(&subs_path(store, c), &subs_none_path(store, c)) {
            n += 1;
        }
        if let Some(t) = read_gz_or_text(&subs_path(store, c)) {
            n += needed_pages(&t).iter().enumerate().filter(|(i, _)| !page_path(store, c, i + 1).is_file()).count();
        }
    }
    n
}

/// The requests of `--subs-for-list`: the filing lists that are not on disk (and have no 404 record), and the pages that the lists
/// on disk name and that are not on disk. The pages of a list not yet fetched are unknown until the list is there.
pub fn planned_subs(store: &Path, ciks: &[u64], all_pages: bool) -> usize {
    let mut n = 0;
    for &c in ciks {
        if !has_done(&subs_path(store, c), &subs_none_path(store, c)) {
            n += 1;
        }
        if let Some(t) = read_gz_or_text(&subs_path(store, c)) {
            n += pages_of(&t, all_pages).iter().enumerate().filter(|(i, _)| !page_path(store, c, i + 1).is_file()).count();
        }
    }
    n
}

// ---- the paced, resumable run -------------------------------------------------------------------------------------

#[derive(Debug)]
pub enum Fail {
    Status(u16),
    Transport(String),
}

pub trait Fetcher {
    fn get(&mut self, url: &str) -> Result<Vec<u8>, Fail>;
}

pub struct SecFetcher(pub Client);

impl Fetcher for SecFetcher {
    fn get(&mut self, url: &str) -> Result<Vec<u8>, Fail> {
        self.0.get(url).map_err(|e| match e {
            HttpError::Status(c, _) => Fail::Status(c),
            HttpError::Transport(m) => Fail::Transport(m),
        })
    }
}

#[derive(Debug, Default, Clone, PartialEq)]
pub struct Stats {
    /// Requests sent (a retry after a block counts).
    pub made: usize,
    pub ok: usize,
    pub facts_ok: usize,
    pub facts_404: usize,
    pub subs_ok: usize,
    pub subs_404: usize,
    pub pages_ok: usize,
    /// Answers 429 or 403.
    pub blocked: usize,
    /// Other failures (a connection error, a status such as 500).
    pub errors: usize,
    pub stopped: Option<String>,
}

pub enum Answer {
    Body(Vec<u8>),
    NotFound,
    /// A failure of this URL; the run goes on to the next one.
    Skip,
    /// The run stops.
    Stop,
}

pub struct Runner<'a, F: Fetcher> {
    pub fetcher: &'a mut F,
    pub stats: Stats,
    /// The most requests of this run. `None`: no cap.
    pub max: Option<usize>,
    pub backoff: Duration,
    /// Fetch every older page of a filing list, not only the pages of 2009 to 2020.
    pub all_pages: bool,
    blocks: usize,
    in_a_row: usize,
}

impl<'a, F: Fetcher> Runner<'a, F> {
    pub fn new(fetcher: &'a mut F, max: Option<usize>, backoff: Duration) -> Self {
        Runner { fetcher, stats: Stats::default(), max, backoff, all_pages: false, blocks: 0, in_a_row: 0 }
    }

    fn stop(&mut self, why: String) -> Answer {
        eprintln!("fa: universe facts: STOPPED: {why}");
        self.stats.stopped = Some(why);
        Answer::Stop
    }

    pub fn ask(&mut self, url: &str) -> Answer {
        loop {
            if self.stats.stopped.is_some() {
                return Answer::Stop;
            }
            if self.max.is_some_and(|m| self.stats.made >= m) {
                return self.stop(format!("request cap of {} reached", self.max.unwrap_or(0)));
            }
            self.stats.made += 1;
            if self.stats.made % PROGRESS_EVERY == 0 {
                let s = &self.stats;
                eprintln!(
                    "fa: universe facts: {} requests; facts {} ok / {} none; lists {} ok / {} none; pages {}; blocked {}; errors {}",
                    s.made, s.facts_ok, s.facts_404, s.subs_ok, s.subs_404, s.pages_ok, s.blocked, s.errors
                );
            }
            match self.fetcher.get(url) {
                Ok(b) => {
                    self.in_a_row = 0;
                    self.stats.ok += 1;
                    return Answer::Body(b);
                }
                Err(Fail::Status(404)) => {
                    self.in_a_row = 0;
                    return Answer::NotFound;
                }
                Err(Fail::Status(c @ (429 | 403))) => {
                    self.stats.blocked += 1;
                    self.blocks += 1;
                    if self.blocks >= 2 {
                        return self.stop(format!("the SEC answered HTTP {c} for the second time in this run; the host is not asked again"));
                    }
                    eprintln!("fa: universe facts: HTTP {c}: waiting {} s, then one more try", self.backoff.as_secs());
                    std::thread::sleep(self.backoff);
                }
                Err(e) => {
                    self.stats.errors += 1;
                    self.in_a_row += 1;
                    let what = match &e {
                        Fail::Status(c) => format!("HTTP {c}"),
                        Fail::Transport(m) => m.chars().take(160).collect(),
                    };
                    eprintln!("fa: universe facts: failed ({what})");
                    if self.in_a_row >= 2 {
                        return self.stop("two failures in a row; the host is not asked again".to_string());
                    }
                    return Answer::Skip;
                }
            }
        }
    }

    /// Fetch what is missing for each CIK. A file that is there (or its 404 record) is not asked again.
    pub fn run(&mut self, store: &Path, ciks: &[u64], first: i32, last: i32) -> Result<(), String> {
        for &c in ciks {
            if !has_done(&facts_path(store, c), &facts_none_path(store, c)) {
                let url = facts_url(c);
                match self.ask(&url) {
                    Answer::Body(b) => {
                        save_atomic(&facts_path(store, c), &gzip(&b)?)?;
                        self.stats.facts_ok += 1;
                    }
                    Answer::NotFound => {
                        save_atomic(&facts_none_path(store, c), none_record(&url).as_bytes())?;
                        self.stats.facts_404 += 1;
                    }
                    Answer::Skip => {}
                    Answer::Stop => return Ok(()),
                }
            }
            if !has_done(&subs_path(store, c), &subs_none_path(store, c)) && gives_points(store, c, first, last) {
                let url = subs_url(c);
                match self.ask(&url) {
                    Answer::Body(b) => {
                        save_atomic(&subs_path(store, c), &gzip(&b)?)?;
                        self.stats.subs_ok += 1;
                    }
                    Answer::NotFound => {
                        save_atomic(&subs_none_path(store, c), none_record(&url).as_bytes())?;
                        self.stats.subs_404 += 1;
                    }
                    Answer::Skip => {}
                    Answer::Stop => return Ok(()),
                }
            }
            if !self.fetch_pages(store, c)? {
                return Ok(());
            }
        }
        Ok(())
    }

    /// Fetch the older pages of the filing list of a CIK that are not on disk. `false`: the run stops.
    fn fetch_pages(&mut self, store: &Path, c: u64) -> Result<bool, String> {
        let Some(t) = read_gz_or_text(&subs_path(store, c)) else { return Ok(true) };
        for (i, (name, _, _)) in pages_of(&t, self.all_pages).iter().enumerate() {
            let p = page_path(store, c, i + 1);
            if p.is_file() {
                continue;
            }
            match self.ask(&format!("https://data.sec.gov/submissions/{name}")) {
                Answer::Body(b) => {
                    save_atomic(&p, &gzip(&b)?)?;
                    self.stats.pages_ok += 1;
                }
                Answer::NotFound | Answer::Skip => {}
                Answer::Stop => return Ok(false),
            }
        }
        Ok(true)
    }

    /// `--subs-for-list`: the filing list (and its pages) of each CIK; no company facts. Resumable like `run`.
    pub fn run_subs(&mut self, store: &Path, ciks: &[u64]) -> Result<(), String> {
        for &c in ciks {
            if !has_done(&subs_path(store, c), &subs_none_path(store, c)) {
                let url = subs_url(c);
                match self.ask(&url) {
                    Answer::Body(b) => {
                        save_atomic(&subs_path(store, c), &gzip(&b)?)?;
                        self.stats.subs_ok += 1;
                    }
                    Answer::NotFound => {
                        save_atomic(&subs_none_path(store, c), none_record(&url).as_bytes())?;
                        self.stats.subs_404 += 1;
                    }
                    Answer::Skip => {}
                    Answer::Stop => return Ok(()),
                }
            }
            if !self.fetch_pages(store, c)? {
                return Ok(());
            }
        }
        Ok(())
    }
}

// ---- the cuts -----------------------------------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
pub struct FloatRow {
    pub end: String,
    pub filed: String,
    pub val: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CutRow {
    pub start_year: i32,
    pub cik: u64,
    pub f: String,
    pub t0: String,
    pub t1: String,
    pub t1_rule: &'static str,
    pub float_t0: f64,
}

#[derive(Deserialize)]
struct RawFacts {
    facts: Option<RawGroups>,
}
#[derive(Deserialize)]
struct RawGroups {
    dei: Option<RawDei>,
}
#[derive(Deserialize)]
struct RawDei {
    #[serde(rename = "EntityPublicFloat")]
    float: Option<RawItem>,
}
#[derive(Deserialize)]
struct RawItem {
    units: Option<BTreeMap<String, Vec<RawRow>>>,
}
#[derive(Deserialize)]
struct RawRow {
    end: Option<String>,
    filed: Option<String>,
    form: Option<String>,
    val: Option<f64>,
}

/// The 10-K float facts of a company-facts text (USD, form 10-K, 10-K405 or 10-KT), one for each float date (the first
/// filing of that date), sorted by float date.
pub fn float_rows(facts_json: &str) -> Result<Vec<FloatRow>, String> {
    let raw: RawFacts = serde_json::from_str(facts_json).map_err(|e| e.to_string())?;
    let rows = raw.facts.and_then(|g| g.dei).and_then(|d| d.float).and_then(|i| i.units).and_then(|mut u| u.remove("USD")).unwrap_or_default();
    let mut by_end: BTreeMap<String, FloatRow> = BTreeMap::new();
    for r in rows {
        let (Some(end), Some(filed), Some(form), Some(val)) = (r.end, r.filed, r.form, r.val) else { continue };
        if !is_tenk_form(&form) {
            continue;
        }
        let row = FloatRow { end: end.clone(), filed, val };
        match by_end.get(&end) {
            Some(old) if old.filed <= row.filed => {}
            _ => {
                by_end.insert(end, row);
            }
        }
    }
    Ok(by_end.into_values().collect())
}

/// The cut rows of one company: for each 10-K float fact, the filing date f; t1 is the first float date after f in the
/// same facts, else (the next 10-K is not there) the float date t0 plus one year. A row is kept if t1 is in a start year.
pub fn cut_rows(cik: u64, rows: &[FloatRow], first: i32, last: i32) -> Vec<CutRow> {
    let mut out = Vec::new();
    for r in rows {
        let Some(f) = parse_iso(&r.filed) else { continue };
        let Some(t0) = parse_iso(&r.end) else { continue };
        let next = rows.iter().filter_map(|x| parse_iso(&x.end)).filter(|e| *e > f).min();
        let (t1, rule) = match next {
            Some(n) => (n, "next_float"),
            None => (add_months(t0, 12), "t0_plus_1y"),
        };
        let y: i32 = iso(t1)[..4].parse().unwrap_or(0);
        if (first..=last).contains(&y) {
            out.push(CutRow { start_year: y, cik, f: r.filed.clone(), t0: r.end.clone(), t1: iso(t1), t1_rule: rule, float_t0: r.val });
        }
    }
    out
}

pub fn csv_of(rows: &[CutRow]) -> String {
    let mut s = String::from("start_year,cik,f,t0,t1,t1_rule,float_t0\n");
    for r in rows {
        s.push_str(&format!("{},{},{},{},{},{},{:.0}\n", r.start_year, r.cik, r.f, r.t0, r.t1, r.t1_rule, r.float_t0));
    }
    s
}

// ---- the commands -------------------------------------------------------------------------------------------------

struct Args {
    first: i32,
    last: i32,
    store: Option<PathBuf>,
    dir: Option<PathBuf>,
    index_years: Option<(i32, i32)>,
    out: Option<PathBuf>,
    max: usize,
    all: bool,
    plan_only: bool,
    index_only: bool,
    from_store: bool,
    all_pages: bool,
    subs_for_list: Option<PathBuf>,
}

fn range(s: &str, name: &str) -> Result<(i32, i32), String> {
    let (a, b) = s.split_once("..").ok_or(format!("{name}: write it as A..B, for example 2011..2015"))?;
    let (a, b): (i32, i32) = (a.parse().map_err(|e| format!("{name}: {e}"))?, b.parse().map_err(|e| format!("{name}: {e}"))?);
    if a > b {
        return Err(format!("{name}: {a} is after {b}"));
    }
    Ok((a, b))
}

fn parse_args(rest: &[String]) -> Result<Args, String> {
    let mut a = Args { first: 2011, last: 2015, store: None, dir: None, index_years: None, out: None, max: super::universe_cli::DEFAULT_MAX_REQUESTS, all: false, plan_only: false, index_only: false, from_store: false, all_pages: false, subs_for_list: None };
    let mut it = rest.iter();
    while let Some(x) = it.next() {
        let mut val = |n: &str| it.next().cloned().ok_or(format!("{n} needs a value"));
        match x.as_str() {
            "--cut-years" => (a.first, a.last) = range(&val("--cut-years")?, "--cut-years")?,
            "--index-years" => a.index_years = Some(range(&val("--index-years")?, "--index-years")?),
            "--store" => a.store = Some(PathBuf::from(val("--store")?)),
            "--dir" => a.dir = Some(PathBuf::from(val("--dir")?)),
            "--out" => a.out = Some(PathBuf::from(val("--out")?)),
            "--max-requests" => a.max = val("--max-requests")?.parse().map_err(|e| format!("--max-requests: {e}"))?,
            "--all" => a.all = true,
            "--plan-only" | "--dry-run" => a.plan_only = true,
            "--all-pages" => a.all_pages = true,
            "--subs-for-list" => a.subs_for_list = Some(PathBuf::from(val("--subs-for-list")?)),
            "--index-only" => a.index_only = true,
            "--from-store" => a.from_store = true,
            o => return Err(format!("unknown option '{o}'; see fa universe --help")),
        }
    }
    Ok(a)
}

/// The years of the index files: a decision date f one year before the first start year to one year after the last.
fn index_years(a: &Args) -> Vec<i32> {
    let (x, y) = a.index_years.unwrap_or((a.first - 1, a.last + 1));
    (x..=y).collect()
}

pub fn run(repo: &Path, cmd: &str, rest: &[String]) -> Result<i32, String> {
    let a = parse_args(rest)?;
    let dir = a.dir.clone().unwrap_or_else(|| super::members_cli::local_dir(repo).join("_universe"));
    let store = a.store.clone().ok_or("--store DIR is needed (the private store folder)")?;
    let years = index_years(&a);
    match cmd {
        "facts" => facts(&dir, &store, &years, &a),
        "cuts" => cuts(&dir, &store, &years, &a),
        o => Err(format!("unknown universe command '{o}'")),
    }
}

/// The CIKs of the store itself: the ticker folders (`map`) and the `_cik` folders (one folder for each CIK). No index file is read.
pub fn store_ciks(store: &Path, map: &BTreeMap<u64, PathBuf>) -> BTreeSet<u64> {
    let mut set: BTreeSet<u64> = map.keys().copied().collect();
    if let Ok(rd) = std::fs::read_dir(store.join("_cik")) {
        set.extend(rd.flatten().filter_map(|e| e.file_name().to_string_lossy().parse::<u64>().ok()));
    }
    set
}

fn split_candidates(dir: &Path, store: &Path, years: &[i32]) -> (BTreeSet<u64>, usize, BTreeMap<u64, PathBuf>, Vec<u64>) {
    let (cand, nq) = candidates(dir, years);
    let map = store_cik_map(store);
    let todo: Vec<u64> = cand.iter().copied().filter(|c| !map.contains_key(c)).collect();
    (cand, nq, map, todo)
}

/// The CIKs of a candidate CSV, sorted, each once.
pub fn ciks_of_list(path: &Path) -> Result<Vec<u64>, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let pts = crate::dcf::wf_float::parse_candidates(&text).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(pts.iter().map(|p| p.cik).collect::<BTreeSet<u64>>().into_iter().collect())
}

/// `fa universe facts --subs-for-list FILE`: the filing lists of the CIKs of a candidate list (survivors included).
fn subs_for_list(store: &Path, list: &Path, a: &Args) -> Result<i32, String> {
    let ciks = ciks_of_list(list)?;
    let map = store_cik_map(store);
    let planned = planned_subs(store, &ciks, a.all_pages);
    println!("candidate list {}: {} CIKs ({} in the store by ticker)", list.display(), ciks.len(), ciks.iter().filter(|c| map.contains_key(c)).count());
    println!("filing lists to fetch: {}; pages {}", ciks.iter().filter(|&&c| !has_done(&subs_path(store, c), &subs_none_path(store, c))).count(), if a.all_pages { "all" } else { "of 2009 to 2020" });
    println!("planned requests: {planned} (lists not on disk, and the pages of the lists on disk that are not on disk; the pages of a list not yet fetched are known after it)");
    if a.plan_only {
        return Ok(0);
    }
    check_cap(planned, a.max, a.all)?;
    let mut client = SecFetcher(Client::sec(PAUSE)?);
    let mut runner = Runner::new(&mut client, (!a.all).then_some(a.max), Duration::from_secs(BACKOFF_SECONDS));
    runner.all_pages = a.all_pages;
    runner.run_subs(store, &ciks)?;
    let s = runner.stats.clone();
    println!("universe facts --subs-for-list: {} requests made; lists {} ok, {} none (404); older pages {}; blocked {}; other failures {}", s.made, s.subs_ok, s.subs_404, s.pages_ok, s.blocked, s.errors);
    match s.stopped {
        Some(why) => {
            println!("STOPPED: {why}. Run the same command again to resume.");
            Ok(2)
        }
        None => {
            println!("done: every CIK of the list has its filing list or its 404 record");
            Ok(0)
        }
    }
}

fn facts(dir: &Path, store: &Path, years: &[i32], a: &Args) -> Result<i32, String> {
    if let Some(list) = &a.subs_for_list {
        return subs_for_list(store, list, a);
    }
    check_dir(dir)?;
    let missing_index: Vec<(i32, u32)> = years.iter().flat_map(|&y| (1..=4).map(move |q| (y, q))).filter(|(y, q)| !index_path(dir, *y, *q).is_file()).collect();
    let mut index_fetch = None;
    if !missing_index.is_empty() {
        index_fetch = Some(missing_index);
    }
    let (cand, nq, map, todo) = split_candidates(dir, store, years);
    let planned_index = index_fetch.as_ref().map_or(0, |v| v.len());
    let planned = planned_index + if a.index_only { 0 } else { planned_for(store, &todo, a.first, a.last) };
    println!("index files {}..{}: {nq} cached, {planned_index} to fetch", years[0], years[years.len() - 1]);
    println!("candidate CIKs (a 10-K, 10-K405 or 10-KT in the cached index files): {}{}", cand.len(), if planned_index > 0 { " (more after the missing index files)" } else { "" });
    println!("in the store by ticker (company facts, not asked again): {}", cand.iter().filter(|c| map.contains_key(c)).count());
    println!("CIKs to fetch: {} (the facts of each; the filing list of each that has a 10-K float fact for the cut years, and its older list pages of 2009 to 2020, are known after the facts)", todo.len());
    check_cap(planned, a.max, a.all)?;
    if a.plan_only {
        return Ok(0);
    }
    let mut client = SecFetcher(Client::sec(PAUSE)?);
    if let Some(v) = index_fetch {
        for (y, q) in v {
            let url = format!("https://www.sec.gov/Archives/edgar/full-index/{y}/QTR{q}/form.gz");
            eprintln!("fa: universe facts: GET {url}");
            let b = client.get(&url).map_err(|e| format!("{e:?}"))?;
            save(&index_path(dir, y, q), &b)?;
        }
    }
    if a.index_only {
        println!("index files fetched: {planned_index}");
        return Ok(0);
    }
    // The index files may have been missing: take the candidates again.
    let (cand, _, _, todo) = split_candidates(dir, store, years);
    let record = store.join("_cik").join("RECORD.json");
    if !record.is_file() {
        let text = format!(
            "{{\"source\":\"SEC EDGAR data.sec.gov: api/xbrl/companyfacts/CIK##########.json and submissions/CIK##########.json (and the older list pages)\",\"selection\":\"every CIK with a 10-K, 10-K405 or 10-KT in the SEC full-index form files of {}..{}, that the store has no company facts for by ticker\",\"command\":\"fa universe facts --cut-years {}..{}\",\"first_run\":\"{}\",\"note\":\"one folder for each CIK; company_facts.404.json or submissions.404.json: the SEC answered 404 (no XBRL facts, a real no-facts company)\"}}\n",
            years[0], years[years.len() - 1], a.first, a.last, today()
        );
        save(&record, text.as_bytes())?;
    }
    let max = (!a.all).then_some(a.max);
    let mut runner = Runner::new(&mut client, max, Duration::from_secs(BACKOFF_SECONDS));
    runner.all_pages = a.all_pages;
    println!("candidates {}; to fetch {}; start", cand.len(), todo.len());
    runner.run(store, &todo, a.first, a.last)?;
    let s = runner.stats.clone();
    println!(
        "universe facts: {} requests made; facts {} ok, {} none (404); lists {} ok, {} none (404); older pages {}; blocked {}; other failures {}",
        s.made, s.facts_ok, s.facts_404, s.subs_ok, s.subs_404, s.pages_ok, s.blocked, s.errors
    );
    match s.stopped {
        Some(why) => {
            println!("STOPPED: {why}. Run the same command again to resume.");
            Ok(2)
        }
        None => {
            println!("done: every CIK to fetch has its files or its 404 record");
            Ok(0)
        }
    }
}

fn cuts(dir: &Path, store: &Path, years: &[i32], a: &Args) -> Result<i32, String> {
    let (cand, nq, map, _) = split_candidates(dir, store, years);
    // `--from-store`: the candidates are the CIKs of the store (ticker folders and `_cik` folders), not the index files.
    let cand = if a.from_store { store_ciks(store, &map) } else { cand };
    if a.from_store {
        println!("candidate CIKs: the store itself (no index file read): {} ({} ticker folders, {} `_cik` folders)", cand.len(), cand.iter().filter(|c| map.contains_key(c)).count(), cand.iter().filter(|c| !map.contains_key(c)).count());
    } else {
        println!("index files {}..{}: {nq} cached; candidate CIKs {}", years[0], years[years.len() - 1], cand.len());
    }
    let (mut rows, mut with_facts, mut none, mut missing, mut bad) = (Vec::new(), 0, 0, 0, 0);
    let mut from_store = 0;
    for &c in &cand {
        let path = match map.get(&c) {
            Some(p) => {
                from_store += 1;
                p.clone()
            }
            None if facts_none_path(store, c).is_file() => {
                none += 1;
                continue;
            }
            None if facts_path(store, c).is_file() => facts_path(store, c),
            None => {
                missing += 1;
                continue;
            }
        };
        let Some(text) = read_gz_or_text(&path) else {
            bad += 1;
            continue;
        };
        match float_rows(&text) {
            Ok(fr) => {
                with_facts += 1;
                rows.extend(cut_rows(c, &fr, a.first, a.last));
            }
            Err(_) => bad += 1,
        }
    }
    rows.sort_by(|x, y| (x.start_year, x.cik, &x.f).cmp(&(y.start_year, y.cik, &y.f)));
    println!("facts read {with_facts} (of them from the store by ticker {from_store}); 404 no facts {none}; not fetched yet {missing}; unreadable {bad}");
    for y in a.first..=a.last {
        let v: Vec<&CutRow> = rows.iter().filter(|r| r.start_year == y).collect();
        let ciks: BTreeSet<u64> = v.iter().map(|r| r.cik).collect();
        let fiscal = v.iter().filter(|r| r.t1_rule == "t0_plus_1y").count();
        let by_ticker = ciks.iter().filter(|c| map.contains_key(c)).count();
        println!("start year {y}: {} CIKs ({} from ticker folders, {} from `_cik` folders), {} rows ({} by the fiscal calendar, the company left)", ciks.len(), by_ticker, ciks.len() - by_ticker, v.len(), fiscal);
    }
    if let Some(out) = &a.out {
        let head = "# Candidate list BEFORE the universe rule (listed, standard template, the M1 rule): the harness applies that rule later and prints its counts per cut.\n# Public filer ids, filing dates, float dates and the float value only; no price, no return.\n# t1 = the first float date after f in the facts of the company (t1_rule next_float); else t0 + 1 year (t1_rule t0_plus_1y, the company left).\n";
        save(out, format!("{head}{}", csv_of(&rows)).as_bytes())?;
        println!("wrote {} rows to {}", rows.len(), out.display());
    }
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    const INDEX: &str = "Form Type   Company Name                                                  CIK         Date Filed  File Name\n---------------------------------------------------------------------------------------------------------------------------------------------\n10-K        ACME CORP INC                                                 111         2011-03-01  edgar/data/111/0001-11-000001.txt\n10-K405     OLD CO                                                        222         2011-03-02  edgar/data/222/0001-11-000002.txt\n10-KT       SHIFT CO                                                      333         2011-03-03  edgar/data/333/0001-11-000003.txt\n10-K/A      AMEND CO                                                      444         2011-03-04  edgar/data/444/0001-11-000004.txt\n10-KSB      SMALL CO                                                      555         2011-03-05  edgar/data/555/0001-11-000005.txt\n10-Q        QONLY CO                                                      666         2011-03-06  edgar/data/666/0001-11-000006.txt\n10-K405/A   AMEND2 CO                                                     777         2011-03-07  edgar/data/777/0001-11-000007.txt\n10-KT/A     AMEND3 CO                                                     888         2011-03-08  edgar/data/888/0001-11-000008.txt\n";

    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("fa-ufacts-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    /// A fetcher with fixed answers. The log keeps each URL asked.
    struct Fake {
        log: Vec<String>,
        answers: Vec<Result<Vec<u8>, u16>>,
        default: Result<Vec<u8>, u16>,
    }
    impl Fake {
        fn new(default: Result<Vec<u8>, u16>) -> Fake {
            Fake { log: Vec::new(), answers: Vec::new(), default }
        }
    }
    impl Fetcher for Fake {
        fn get(&mut self, url: &str) -> Result<Vec<u8>, Fail> {
            self.log.push(url.to_string());
            let a = if self.answers.is_empty() { self.default.clone() } else { self.answers.remove(0) };
            a.map_err(|c| if c == 0 { Fail::Transport("connection reset".into()) } else { Fail::Status(c) })
        }
    }

    #[test]
    fn candidate_rule_takes_10k_10k405_10kt_only() {
        let c = candidates_of_lines(&parse_form_index(INDEX));
        assert_eq!(c.into_iter().collect::<Vec<_>>(), [111, 222, 333]);
    }

    #[test]
    fn path_rule_is_keyed_by_the_ten_digit_cik() {
        let s = Path::new("/store");
        assert_eq!(facts_path(s, 51143), Path::new("/store/_cik/0000051143/company_facts.json.gz"));
        assert_eq!(subs_path(s, 5), Path::new("/store/_cik/0000000005/submissions.json.gz"));
        assert_eq!(facts_none_path(s, 5), Path::new("/store/_cik/0000000005/company_facts.404.json"));
        assert_eq!(page_path(s, 5, 2), Path::new("/store/_cik/0000000005/submissions-002.json.gz"));
        assert_eq!(cik_of_head("{\"cik\":51143,\"entityName\":\"X\""), Some(51143));
        assert_eq!(cik_of_head("{\"x\":1"), None);
    }

    /// A facts text with one 10-K float fact that gives the start year 2012.
    fn facts_with_float() -> Vec<u8> {
        br#"{"cik":1,"facts":{"dei":{"EntityPublicFloat":{"units":{"USD":[{"end":"2011-06-30","val":5.0,"form":"10-K","filed":"2011-09-01"}]}}}}}"#.to_vec()
    }
    const LIST: &str = "{\"filings\":{\"files\":[]}}";

    #[test]
    fn a_cached_file_is_not_asked_again_and_a_404_is_recorded() {
        let store = temp("cache");
        let mut f = Fake::new(Ok(LIST.as_bytes().to_vec()));
        f.answers.push(Ok(facts_with_float())); // facts of 1
        f.answers.push(Ok(LIST.as_bytes().to_vec())); // list of 1
        f.answers.push(Err(404)); // facts of 2: no XBRL facts, so no list is asked
        f.answers.push(Ok(br#"{"cik":3,"facts":{"us-gaap":{}}}"#.to_vec())); // facts of 3: no float fact, no list
        let mut r = Runner::new(&mut f, None, Duration::ZERO);
        r.run(&store, &[1, 2, 3], 2011, 2015).unwrap();
        let s = r.stats.clone();
        assert_eq!((s.made, s.facts_ok, s.facts_404, s.subs_ok), (4, 2, 1, 1));
        assert!(facts_path(&store, 1).is_file() && facts_none_path(&store, 2).is_file() && !facts_path(&store, 2).is_file());
        assert!(!subs_path(&store, 2).exists() && !subs_path(&store, 3).exists());
        let rec = std::fs::read_to_string(facts_none_path(&store, 2)).unwrap();
        assert!(rec.contains("\"status\":404") && rec.contains("CIK0000000002.json"));
        // The facts file is gzip and holds the answer.
        assert_eq!(read_gz_or_text(&facts_path(&store, 1)).unwrap().as_bytes(), &facts_with_float()[..]);
        // A second run asks nothing.
        let mut g = Fake::new(Ok(Vec::new()));
        let mut r2 = Runner::new(&mut g, None, Duration::ZERO);
        r2.run(&store, &[1, 2, 3], 2011, 2015).unwrap();
        assert!(g.log.is_empty());
        assert_eq!(planned_for(&store, &[1, 2, 3], 2011, 2015), 0);
        assert_eq!(planned_for(&store, &[4], 2011, 2015), 1);
    }

    #[test]
    fn older_pages_only_when_they_reach_2009_to_2020() {
        let subs = r#"{"filings":{"recent":{},"files":[{"name":"CIK0000000009-submissions-001.json","filingFrom":"2018-01-01","filingTo":"2021-05-01"},{"name":"CIK0000000009-submissions-002.json","filingFrom":"2001-01-01","filingTo":"2008-12-31"},{"name":"CIK0000000009-submissions-003.json","filingFrom":"2021-01-01","filingTo":"2022-01-01"}]}}"#;
        let p = needed_pages(subs);
        assert_eq!(p.len(), 1);
        assert_eq!(p[0].0, "CIK0000000009-submissions-001.json");
        let store = temp("pages");
        let mut f = Fake::new(Ok(subs.as_bytes().to_vec()));
        f.answers.push(Ok(facts_with_float()));
        let mut r = Runner::new(&mut f, None, Duration::ZERO);
        r.run(&store, &[9], 2011, 2015).unwrap();
        assert_eq!(f.log.len(), 3); // facts, list, one page
        assert!(f.log[2].ends_with("/submissions/CIK0000000009-submissions-001.json"));
        assert!(page_path(&store, 9, 1).is_file());
    }

    #[test]
    fn the_second_block_stops_the_run() {
        for code in [429u16, 403] {
            let store = temp("block");
            let mut f = Fake::new(Err(code));
            let mut r = Runner::new(&mut f, None, Duration::ZERO);
            r.run(&store, &[1, 2, 3], 2011, 2015).unwrap();
            assert_eq!(r.stats.blocked, 2);
            assert!(r.stats.stopped.is_some());
            assert_eq!(f.log.len(), 2, "no retry storm: the first try and one more");
            assert!(!facts_path(&store, 1).exists() && !facts_none_path(&store, 1).exists());
        }
        // One block, then good answers: the run goes on.
        let store = temp("block1");
        let mut f = Fake::new(Ok(LIST.as_bytes().to_vec()));
        f.answers.push(Err(429));
        f.answers.push(Ok(facts_with_float()));
        let mut r = Runner::new(&mut f, None, Duration::ZERO);
        r.run(&store, &[1], 2011, 2015).unwrap();
        assert!(r.stats.stopped.is_none());
        assert_eq!((r.stats.blocked, r.stats.facts_ok, r.stats.subs_ok, r.stats.made), (1, 1, 1, 3));
    }

    #[test]
    fn two_failures_in_a_row_stop_the_run_and_the_cap_stops_it() {
        let store = temp("fail");
        let mut f = Fake::new(Err(0));
        let mut r = Runner::new(&mut f, None, Duration::ZERO);
        r.run(&store, &[1, 2, 3], 2011, 2015).unwrap();
        let st = r.stats.clone();
        assert_eq!(f.log.len(), 2);
        assert!(st.stopped.is_some());
        // A failure, then a good answer, then a failure: no stop.
        let store = temp("fail2");
        let mut f = Fake::new(Ok(b"{}".to_vec()));
        f.answers.push(Err(500));
        f.answers.push(Ok(b"{}".to_vec()));
        f.answers.push(Err(500));
        let mut r = Runner::new(&mut f, None, Duration::ZERO);
        r.run(&store, &[1, 2, 3], 2011, 2015).unwrap();
        assert!(r.stats.stopped.is_none());
        assert_eq!((r.stats.errors, r.stats.made), (2, 3));
        // The cap.
        let store = temp("cap");
        let mut f = Fake::new(Ok(b"{}".to_vec()));
        let mut r = Runner::new(&mut f, Some(2), Duration::ZERO);
        r.run(&store, &[1, 2, 3], 2011, 2015).unwrap();
        let st = r.stats.clone();
        assert_eq!(f.log.len(), 2);
        assert!(st.stopped.unwrap().contains("cap"));
    }

    fn facts_text() -> String {
        // 10-K floats of 2010-06-30 (filed 2010-09-10), 2011-06-30 (filed 2011-09-12), 2012-06-30 (filed 2012-09-14);
        // a 10-Q row with the same float date, a 10-K/A, and a row in another unit are not used.
        r#"{"cik":7,"facts":{"dei":{"EntityPublicFloat":{"units":{"USD":[
          {"end":"2010-06-30","val":100.0,"form":"10-K","filed":"2010-09-10"},
          {"end":"2010-06-30","val":100.0,"form":"10-Q","filed":"2010-11-01"},
          {"end":"2011-06-30","val":200.0,"form":"10-K","filed":"2011-09-12"},
          {"end":"2011-06-30","val":999.0,"form":"10-K/A","filed":"2011-12-01"},
          {"end":"2012-06-30","val":300.0,"form":"10-K","filed":"2012-09-14"}],
          "EUR":[{"end":"2013-06-30","val":5.0,"form":"10-K","filed":"2013-09-01"}]}}}}}"#
            .to_string()
    }

    #[test]
    fn float_rows_and_cut_rows_have_fixed_answers() {
        let rows = float_rows(&facts_text()).unwrap();
        assert_eq!(rows.iter().map(|r| (r.end.as_str(), r.filed.as_str(), r.val)).collect::<Vec<_>>(), [("2010-06-30", "2010-09-10", 100.0), ("2011-06-30", "2011-09-12", 200.0), ("2012-06-30", "2012-09-14", 300.0)]);
        let cuts = cut_rows(7, &rows, 2011, 2015);
        // f 2010-09-10 -> next float 2011-06-30 (year 2011); f 2011-09-12 -> next float 2012-06-30 (2012);
        // f 2012-09-14 -> no next 10-K, the company left: t0 + 1 year = 2013-06-30 (2013).
        assert_eq!(cuts.iter().map(|c| (c.start_year, c.f.as_str(), c.t0.as_str(), c.t1_rule)).collect::<Vec<_>>(), [(2011, "2010-09-10", "2010-06-30", "next_float"), (2012, "2011-09-12", "2011-06-30", "next_float"), (2013, "2012-09-14", "2012-06-30", "t0_plus_1y")]);
        // A narrower range keeps one row.
        assert_eq!(cut_rows(7, &rows, 2013, 2013).len(), 1);
        assert_eq!(cut_rows(7, &rows, 2014, 2015).len(), 0);
        let csv = csv_of(&cuts);
        assert!(csv.starts_with("start_year,cik,f,t0,t1,t1_rule,float_t0\n2011,7,2010-09-10,2010-06-30,2011-06-30,next_float,100\n"));
        // A company with no float fact has no row.
        assert!(float_rows("{\"cik\":8,\"facts\":{\"us-gaap\":{}}}").unwrap().is_empty());
    }

    #[test]
    fn the_cap_refuses_a_big_plan_unless_all() {
        assert!(check_cap(11_000, 400, false).is_err());
        assert!(check_cap(11_000, 400, true).is_ok());
    }

    #[test]
    fn from_store_takes_ticker_folders_and_cik_folders_and_splits_the_origin() {
        let store = temp("fromstore");
        // a ticker folder for CIK 5 (a gzip head with the cik), two `_cik` folders (7 and 9), a stray name that is not a CIK
        let gz = |p: &Path, t: &str| {
            use std::io::Write as _;
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            let mut e = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
            e.write_all(t.as_bytes()).unwrap();
            std::fs::write(p, e.finish().unwrap()).unwrap();
        };
        gz(&store.join("AAA").join("company_facts.json.gz"), "{\"cik\":5,\"facts\":{}}");
        std::fs::create_dir_all(cik_dir(&store, 7)).unwrap();
        std::fs::create_dir_all(cik_dir(&store, 9)).unwrap();
        std::fs::create_dir_all(store.join("_cik").join("RECORD_DIR")).unwrap();
        std::fs::write(store.join("_cik").join("RECORD.json"), "{}").unwrap();
        let map = store_cik_map(&store);
        assert_eq!(store_ciks(&store, &map).into_iter().collect::<Vec<_>>(), [5, 7, 9]);
        assert_eq!(parse_args(&["--from-store".to_string()]).unwrap().from_store, true);
        assert!(!parse_args(&[]).unwrap().from_store);
        let _ = std::fs::remove_dir_all(&store);
    }

    const SUBS3: &str = r#"{"filings":{"recent":{},"files":[{"name":"CIK0000000009-submissions-001.json","filingFrom":"2018-01-01","filingTo":"2021-05-01"},{"name":"CIK0000000009-submissions-002.json","filingFrom":"1994-01-01","filingTo":"2001-12-31"},{"name":"CIK0000000009-submissions-003.json","filingFrom":"2002-01-01","filingTo":"2008-12-31"}]}}"#;

    fn put_gz(p: &Path, t: &str) {
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, gzip(t.as_bytes()).unwrap()).unwrap();
    }

    #[test]
    fn open_window_takes_the_pages_of_1994_to_2001() {
        assert_eq!(pages_of(SUBS3, false).len(), 1);
        let all = pages_of(SUBS3, true);
        let names: Vec<&str> = all.iter().map(|p| p.0.as_str()).collect();
        // the window page keeps number 1; the others follow in list order
        assert_eq!(names, ["CIK0000000009-submissions-001.json", "CIK0000000009-submissions-002.json", "CIK0000000009-submissions-003.json"]);
        assert_eq!(all[1].1, "1994-01-01");
    }

    #[test]
    fn a_survivor_gets_its_list_asked_and_no_facts_request_and_a_page_on_disk_is_kept() {
        let store = temp("subs");
        // CIK 5 is a survivor: a ticker folder holds its facts
        put_gz(&store.join("AAA").join("company_facts.json.gz"), "{\"cik\":5,\"facts\":{}}");
        assert!(store_cik_map(&store).contains_key(&5));
        let csv = "# c\nstart_year,cik,f,t0,t1,t1_rule,float_t0\n2011,5,2010-09-10,2010-06-30,2011-06-30,next_float,100\n2012,5,2011-09-10,2011-06-30,2012-06-30,next_float,100\n2012,9,2011-09-10,2011-06-30,2012-06-30,next_float,100\n";
        let list = store.join("list.csv");
        std::fs::write(&list, csv).unwrap();
        assert_eq!(ciks_of_list(&list).unwrap(), [5, 9]);
        // CIK 9: list on disk, page 1 on disk
        put_gz(&subs_path(&store, 9), SUBS3);
        put_gz(&page_path(&store, 9, 1), "{}");
        assert_eq!(planned_subs(&store, &[5, 9], true), 1 + 2);
        assert_eq!(planned_subs(&store, &[5, 9], false), 1);
        let mut f = Fake::new(Ok(LIST.as_bytes().to_vec()));
        let mut r = Runner::new(&mut f, None, Duration::ZERO);
        r.all_pages = true;
        r.run_subs(&store, &[5, 9]).unwrap();
        assert_eq!(f.log.len(), 3);
        assert_eq!(f.log[0], "https://data.sec.gov/submissions/CIK0000000005.json");
        assert!(f.log.iter().all(|u| !u.contains("companyfacts")));
        assert!(!f.log.iter().any(|u| u.ends_with("submissions-001.json")));
        assert!(subs_path(&store, 5).is_file() && page_path(&store, 9, 2).is_file() && page_path(&store, 9, 3).is_file());
        assert!(!facts_path(&store, 5).exists());
        // a second run asks nothing
        let mut g = Fake::new(Ok(Vec::new()));
        let mut r2 = Runner::new(&mut g, None, Duration::ZERO);
        r2.all_pages = true;
        r2.run_subs(&store, &[5, 9]).unwrap();
        assert!(g.log.is_empty());
        assert_eq!(planned_subs(&store, &[5, 9], true), 0);
    }

    #[test]
    fn the_cap_stops_a_subs_run() {
        let store = temp("subscap");
        let mut f = Fake::new(Ok(LIST.as_bytes().to_vec()));
        let mut r = Runner::new(&mut f, Some(2), Duration::ZERO);
        r.run_subs(&store, &[1, 2, 3, 4]).unwrap();
        let st = r.stats.clone();
        assert_eq!(f.log.len(), 2);
        assert!(st.stopped.unwrap().contains("cap"));
        assert!(subs_path(&store, 2).is_file() && !subs_path(&store, 3).exists());
        let a = parse_args(&["--subs-for-list".into(), "x.csv".into(), "--all-pages".into(), "--dry-run".into()]).unwrap();
        assert!(a.all_pages && a.plan_only && a.subs_for_list.is_some());
    }
}
