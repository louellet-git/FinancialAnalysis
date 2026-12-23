//! Research tools for company data before 2009 (ticket T-20261130-m3-pre2009-sources).
//!
//! The tools read the SEC EDGAR archive with the paced SEC client and keep every file in one scratch folder
//! (never in the repo, never in the data store). A request log records each request. A block (HTTP 403 or 429)
//! or two connection failures in a row stop the run: the code never tries again after a block.

use crate::http::{Client, HttpError};
use serde_json::Value;
use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::Instant;

/// One company of the sample file (`universe/pre2009_sample.csv`).
#[derive(Debug, Clone, PartialEq)]
pub struct SampleCompany {
    pub name: String,
    pub cik: String,
    /// `survivor`, `removed` (member of the S&P 500 on 2004-04-02, removed later) or `never` (never a member).
    pub kind: String,
    pub ticker_2004: String,
    pub note: String,
}

/// Read the sample file: the header `name,cik,kind,ticker_2004,note`; `#` starts a comment line.
pub fn parse_sample(text: &str) -> Result<Vec<SampleCompany>, String> {
    let mut out = Vec::new();
    for (i, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with("name,") {
            continue;
        }
        let parts: Vec<&str> = line.splitn(5, ',').collect();
        if parts.len() < 4 || !parts[1].chars().all(|c| c.is_ascii_digit()) || parts[1].is_empty() {
            return Err(format!("sample line {}: need name,cik,kind,ticker_2004,note", i + 1));
        }
        if !["survivor", "removed", "never"].contains(&parts[2]) {
            return Err(format!("sample line {}: kind '{}' is not survivor, removed or never", i + 1, parts[2]));
        }
        out.push(SampleCompany {
            name: parts[0].to_string(),
            cik: format!("{:0>10}", parts[1]),
            kind: parts[2].to_string(),
            ticker_2004: parts[3].to_string(),
            note: parts.get(4).unwrap_or(&"").to_string(),
        });
    }
    Ok(out)
}

/// One filing of the SEC filing list.
#[derive(Debug, Clone, PartialEq)]
pub struct FilingRow {
    pub accession: String,
    pub form: String,
    pub filing_date: String,
    pub report_date: String,
    pub primary_document: String,
}

/// The filings of a submissions JSON (the `recent` part) or of an older page (arrays at the top).
pub fn parse_filing_rows(json: &Value) -> Vec<FilingRow> {
    let block = json.pointer("/filings/recent").unwrap_or(json);
    let col = |name: &str| -> Vec<String> {
        block.get(name).and_then(Value::as_array).map(|a| a.iter().map(|v| v.as_str().unwrap_or("").to_string()).collect()).unwrap_or_default()
    };
    let (acc, form, fd, rd, doc) = (col("accessionNumber"), col("form"), col("filingDate"), col("reportDate"), col("primaryDocument"));
    (0..acc.len())
        .map(|i| FilingRow {
            accession: acc[i].clone(),
            form: form.get(i).cloned().unwrap_or_default(),
            filing_date: fd.get(i).cloned().unwrap_or_default(),
            report_date: rd.get(i).cloned().unwrap_or_default(),
            primary_document: doc.get(i).cloned().unwrap_or_default(),
        })
        .collect()
}

/// The names of the older pages of a submissions JSON (`filings.files[].name`).
pub fn older_pages(json: &Value) -> Vec<String> {
    json.pointer("/filings/files")
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(|f| f.get("name").and_then(Value::as_str).map(str::to_string)).collect())
        .unwrap_or_default()
}

/// The annual reports (10-K and 10-K405, not an amendment) filed from `from` to `to` (YYYY-MM-DD), oldest first.
pub fn annual_filings(rows: &[FilingRow], from: &str, to: &str) -> Vec<FilingRow> {
    let mut out: Vec<FilingRow> = rows
        .iter()
        .filter(|r| matches!(r.form.as_str(), "10-K" | "10-K405") && r.filing_date.as_str() >= from && r.filing_date.as_str() <= to)
        .cloned()
        .collect();
    out.sort_by(|a, b| a.filing_date.cmp(&b.filing_date));
    out
}

/// The address of the full submission text of a filing (all documents in one file).
pub fn full_text_url(cik: &str, accession: &str) -> String {
    format!("https://www.sec.gov/Archives/edgar/data/{}/{}.txt", cik.trim_start_matches('0'), accession)
}

/// The address of one file of a filing folder.
pub fn document_url(cik: &str, accession: &str, name: &str) -> String {
    format!("https://www.sec.gov/Archives/edgar/data/{}/{}/{}", cik.trim_start_matches('0'), accession.replace('-', ""), name)
}

/// The paced client with a cache folder, a request log and the stop rules.
pub struct Fetcher {
    client: Client,
    dir: PathBuf,
    pub requests: u32,
    pub bytes: u64,
    failures_in_a_row: u32,
    status_errors_in_a_row: u32,
    pub stopped: Option<String>,
    started: Instant,
}

impl Fetcher {
    /// `delay` is the pause between two requests in seconds (the SEC limit is 10 requests a second: 0.1 s).
    pub fn new(dir: &Path, delay: f64) -> Result<Fetcher, String> {
        fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        Ok(Fetcher { client: Client::sec(delay)?, dir: dir.to_path_buf(), requests: 0, bytes: 0, failures_in_a_row: 0, status_errors_in_a_row: 0, stopped: None, started: Instant::now() })
    }

    /// Set the most HTTP requests of this run (a redirect hop counts as a request).
    pub fn set_cap(&mut self, cap: u32) {
        self.client.set_limit(Some(cap));
    }

    pub fn seconds(&self) -> f64 {
        self.started.elapsed().as_secs_f64()
    }

    fn log(&self, line: &str) {
        if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(self.dir.join("requests.log")) {
            let _ = writeln!(f, "{line}");
        }
    }

    /// The file `rel` of the scratch folder; a file in the folder costs no request. After a block the run is stopped.
    pub fn get_cached(&mut self, url: &str, rel: &str) -> Result<Vec<u8>, String> {
        let path = self.dir.join(rel);
        if let Ok(bytes) = fs::read(&path) {
            return Ok(bytes);
        }
        if let Some(reason) = &self.stopped {
            return Err(format!("run stopped: {reason}"));
        }
        let t = Instant::now();
        let result = self.client.get(url);
        self.requests = self.client.sent();
        match result {
            Ok(body) => {
                self.failures_in_a_row = 0;
                self.status_errors_in_a_row = 0;
                self.bytes += body.len() as u64;
                self.log(&format!("OK {} {} bytes {:.2}s {}", self.requests, body.len(), t.elapsed().as_secs_f64(), url));
                if let Some(parent) = path.parent() {
                    fs::create_dir_all(parent).map_err(|e| e.to_string())?;
                }
                fs::write(&path, &body).map_err(|e| format!("{}: {e}", path.display()))?;
                Ok(body)
            }
            Err(HttpError::Status(code, u)) => {
                self.log(&format!("HTTP{code} {} {u}", self.requests));
                if code == 403 || code == 429 {
                    self.stopped = Some(format!("HTTP {code} (a block): no more requests in this run"));
                } else if code >= 400 {
                    self.status_errors_in_a_row += 1;
                    if self.status_errors_in_a_row >= 3 {
                        self.stopped = Some(format!("three HTTP errors of 400 or more in a row (the last: {code})"));
                    }
                }
                Err(format!("HTTP {code} for {u}"))
            }
            Err(HttpError::Transport(m)) if m.contains("request cap of this run") => {
                self.stopped = Some(format!("{m}; use --all or a higher --max-requests to go on"));
                Err(m)
            }
            Err(HttpError::Transport(m)) => {
                self.failures_in_a_row += 1;
                self.log(&format!("FAIL {} {m}", self.requests));
                if self.failures_in_a_row >= 2 {
                    self.stopped = Some("two connection failures in a row".to_string());
                }
                Err(m)
            }
        }
    }

    /// All filings of a company: the submissions JSON and its older pages.
    pub fn filing_list(&mut self, cik: &str) -> Result<Vec<FilingRow>, String> {
        let main = self.get_cached(&format!("https://data.sec.gov/submissions/CIK{cik}.json"), &format!("{cik}/submissions.json"))?;
        let json: Value = serde_json::from_slice(&main).map_err(|e| format!("CIK{cik}: {e}"))?;
        let mut rows = parse_filing_rows(&json);
        for page in older_pages(&json) {
            let body = self.get_cached(&format!("https://data.sec.gov/submissions/{page}"), &format!("{cik}/{page}"))?;
            let pj: Value = serde_json::from_slice(&body).map_err(|e| format!("{page}: {e}"))?;
            rows.extend(parse_filing_rows(&pj));
        }
        Ok(rows)
    }
}

/// The company name and the former names of a submissions JSON.
pub fn names_of(json: &Value) -> Vec<String> {
    let mut out = vec![json.get("name").and_then(Value::as_str).unwrap_or("").to_string()];
    if let Some(a) = json.get("formerNames").and_then(Value::as_array) {
        out.extend(a.iter().filter_map(|f| f.get("name").and_then(Value::as_str).map(str::to_string)));
    }
    out
}

/// The company results of the EDGAR company search page: (CIK, name). The page is HTML or an Atom feed.
pub fn parse_company_search(text: &str) -> Vec<(String, String)> {
    let re = regex::Regex::new(r"CIK=(\d{10})[^>]*>(?:\s*)([^<]+?)\s*<").unwrap();
    let mut seen = BTreeMap::new();
    // A search with one hit shows the company page: the name is in `companyName`.
    let page_name = regex::Regex::new(r#"companyName">([^<]+?)\s*<acronym"#).unwrap();
    if let (Some(n), Some(c)) = (page_name.captures(text), regex::Regex::new(r"CIK=(\d{10})").unwrap().captures(text)) {
        seen.insert(c[1].to_string(), n[1].trim().to_string());
    }
    for c in re.captures_iter(text) {
        seen.entry(c[1].to_string()).or_insert_with(|| c[2].trim().to_string());
    }
    seen.into_iter().collect()
}


/// The default cap of HTTP requests in one run of `fetch`, `list` and `companyfacts` (a redirect hop counts).
pub const DEFAULT_MAX_REQUESTS: usize = 400;

/// Refuse a folder or file that is in the data cache (`data/raw`) or in the tracked part of the repo. A path outside
/// the repo, or an ignored path of the repo (for example `data/local`), is allowed.
pub fn check_output_path(path: &Path) -> Result<(), String> {
    let abs = if path.is_absolute() { path.to_path_buf() } else { std::env::current_dir().map_err(|e| e.to_string())?.join(path) };
    // Resolve `..` and links through the nearest folder that exists.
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
    let git = |dir: &Path, args: &[&str]| std::process::Command::new("git").arg("-C").arg(dir).args(args).output();
    let mut probe = full.as_path();
    while !probe.is_dir() {
        match probe.parent() {
            Some(p) => probe = p,
            None => return Ok(()),
        }
    }
    let root = match git(probe, &["rev-parse", "--show-toplevel"]) {
        Ok(o) if o.status.success() => PathBuf::from(String::from_utf8_lossy(&o.stdout).trim()),
        _ => return Ok(()), // not in a git repo (or no git): outside the repo
    };
    let root = root.canonicalize().unwrap_or(root);
    let Ok(rel) = full.strip_prefix(&root) else { return Ok(()) };
    if rel.starts_with("data/raw") {
        return Err(format!("{}: this is the data cache (data/raw); the pre-2009 scratch folder must be outside the repo or in data/local", path.display()));
    }
    let ignored = git(&root, &["check-ignore", "-q", "--", &rel.to_string_lossy()]).map(|o| o.status.success()).unwrap_or(false);
    if !ignored {
        return Err(format!("{}: this path is in the repo and not ignored by git (a tracked folder); use a folder outside the repo or in data/local", path.display()));
    }
    Ok(())
}

/// The requests that a command needs at least, from the files that are not yet in the scratch folder. A company with no
/// cached filing list counts 1 (the older pages and the 10-K files are not known before the list is read).
pub fn planned_requests(dir: &Path, companies: &[SampleCompany], with_filings: bool) -> usize {
    let mut n = 0;
    for co in companies {
        let Ok(bytes) = fs::read(dir.join(&co.cik).join("submissions.json")) else {
            n += 1;
            continue;
        };
        let Ok(json) = serde_json::from_slice::<Value>(&bytes) else {
            n += 1;
            continue;
        };
        let mut rows = parse_filing_rows(&json);
        for page in older_pages(&json) {
            match fs::read(dir.join(&co.cik).join(&page)).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok()) {
                Some(pj) => rows.extend(parse_filing_rows(&pj)),
                None => n += 1,
            }
        }
        if with_filings {
            n += annual_filings(&rows, "1993-01-01", "2002-12-31").iter().filter(|r| !dir.join(&co.cik).join("10k").join(format!("{}_{}.txt", r.filing_date, r.accession)).exists()).count();
        }
    }
    n
}

/// The cap of one run: `--all` has none; else `--max-requests N` (default 400). The planned count is printed first.
fn request_cap(args: &[String], planned: usize) -> Result<u32, String> {
    let all = args.iter().any(|a| a == "--all");
    let max: usize = arg_value(args, "--max-requests").map(|m| m.parse().map_err(|_| "--max-requests needs a number")).transpose()?.unwrap_or(DEFAULT_MAX_REQUESTS);
    println!("planned requests: at least {planned} (cap {})", if all { "none (--all)".to_string() } else { max.to_string() });
    if !all && planned > max {
        return Err(format!("{planned} requests are planned and the cap is {max}: refused. Use --all to run all, or --max-requests N"));
    }
    Ok(if all { u32::MAX } else { max as u32 })
}

const USAGE: &str = "mapcheck pre2009 find NAME... --dir D        EDGAR company search (1 request each): the CIK of a name
mapcheck pre2009 list --sample F --dir D [--max-requests N | --all]    the filing lists of the sample companies (1+ requests each); the 10-K filings 1993-2001
mapcheck pre2009 fetch --sample F --dir D [--max N] [--max-requests N | --all]   the full submission text of each 10-K of 1993-2001 (1 request each)
mapcheck pre2009 ex27 --sample F --dir D [--out CSV]   parse the EX-27 of the saved 10-K files, check each value against the next 10-K (no request)
mapcheck pre2009 xbrl --store DIR [--sample F]   earliest fiscal year with a value in the XBRL company facts of the store (no request)
mapcheck pre2009 probe --file F   the rows of one saved 10-K that hold revenue, income, assets, debt, cash flow (no request)
mapcheck pre2009 main --sample F --dir D --cik C --years Y,Y   the full text of the 10-K filed in each year Y (part 3)";

fn arg_value(args: &[String], name: &str) -> Option<String> {
    args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned()
}

/// The command `mapcheck pre2009 ...` (network: SEC EDGAR; see `Fetcher` for the stop rules).
pub fn run(args: &[String]) -> Result<bool, String> {
    match args.first().map(String::as_str) {
        Some("xbrl") => return xbrl_command(args),
        Some("ex27") => return ex27_command(args),
        Some("probe") => return probe_command(args),
        Some("tfetch" | "tables" | "tdump") => return crate::pre2009_tables::run(args),
        _ => {}
    }
    let dir = PathBuf::from(arg_value(args, "--dir").ok_or(USAGE)?);
    check_output_path(&dir)?;
    let delay: f64 = arg_value(args, "--delay").map(|d| d.parse().map_err(|_| "--delay needs a number")).transpose()?.unwrap_or(0.25);
    let sample = || -> Result<Vec<SampleCompany>, String> {
        let path = arg_value(args, "--sample").ok_or("--sample FILE is needed")?;
        parse_sample(&fs::read_to_string(&path).map_err(|e| format!("{path}: {e}"))?)
    };
    let planned = match args.first().map(String::as_str) {
        Some("list") => Some(planned_requests(&dir, &sample()?, false)),
        Some("fetch") => Some(planned_requests(&dir, &sample()?, true)),
        Some("companyfacts") => Some(sample()?.iter().filter(|c| c.kind != "survivor" && !dir.join(&c.cik).join("companyfacts.json").exists()).count()),
        _ => None,
    };
    let cap = match planned {
        Some(p) => request_cap(args, p)?,
        None => DEFAULT_MAX_REQUESTS as u32,
    };
    let mut fetcher = Fetcher::new(&dir, delay)?;
    fetcher.set_cap(cap);
    match args.first().map(String::as_str) {
        Some("find") => {
            for name in args[1..].iter().take_while(|a| !a.starts_with("--")) {
                let url = format!("https://www.sec.gov/cgi-bin/browse-edgar?action=getcompany&company={}&type=10-K&dateb=&owner=include&count=40", name.replace(' ', "+"));
                let body = fetcher.get_cached(&url, &format!("search/{}.html", name.replace(' ', "_")))?;
                println!("== {name}");
                for (cik, n) in parse_company_search(&String::from_utf8_lossy(&body)) {
                    println!("{cik} {n}");
                }
            }
        }
        Some("list") => {
            for co in sample()? {
                let rows = fetcher.filing_list(&co.cik)?;
                let json: Value = serde_json::from_slice(&fs::read(dir.join(&co.cik).join("submissions.json")).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
                let annual = annual_filings(&rows, "1993-01-01", "2002-12-31");
                println!("{} {} [{}] filings {} annual 1993-2001 {} names {:?}", co.cik, co.name, co.kind, rows.len(), annual.len(), names_of(&json));
            }
        }
        Some("fetch") => {
            let max: usize = arg_value(args, "--max").map(|m| m.parse().map_err(|_| "--max needs a number")).transpose()?.unwrap_or(usize::MAX);
            let mut done = 0usize;
            for co in sample()? {
                let rows = fetcher.filing_list(&co.cik)?;
                for r in annual_filings(&rows, "1993-01-01", "2002-12-31") {
                    if done >= max {
                        break;
                    }
                    match fetcher.get_cached(&full_text_url(&co.cik, &r.accession), &format!("{}/10k/{}_{}.txt", co.cik, r.filing_date, r.accession)) {
                        Ok(_) => done += 1,
                        Err(e) => eprintln!("{} {}: {e}", co.name, r.accession),
                    }
                    if fetcher.stopped.is_some() {
                        break;
                    }
                }
                if fetcher.stopped.is_some() {
                    break;
                }
            }
        }
        Some("companyfacts") => {
            // Does the SEC XBRL file exist for a company that is not in the store (a removed or failed company)?
            for co in sample()?.iter().filter(|c| c.kind != "survivor") {
                let r = fetcher.get_cached(&format!("https://data.sec.gov/api/xbrl/companyfacts/CIK{}.json", co.cik), &format!("{}/companyfacts.json", co.cik));
                match r {
                    Ok(b) => {
                        let j: Value = serde_json::from_slice(&b).map_err(|e| e.to_string())?;
                        let facts = crate::facts::CompanyFacts { cik: j["cik"].clone(), entity_name: None, facts: serde_json::from_value(j["facts"].clone()).unwrap_or_default(), scale: Default::default() };
                        let registry = crate::registry::Registry::embedded()?;
                        let e = earliest_period_ends(&registry, &facts);
                        println!("{} {} [{}] XBRL file: yes; earliest {:?}", co.cik, co.name, co.kind, e);
                    }
                    Err(m) => println!("{} {} [{}] XBRL file: no ({m})", co.cik, co.name, co.kind),
                }
                if fetcher.stopped.is_some() {
                    break;
                }
            }
        }
        Some("main") => {
            let cik = format!("{:0>10}", arg_value(args, "--cik").ok_or(USAGE)?);
            let years = arg_value(args, "--years").ok_or(USAGE)?;
            let rows = fetcher.filing_list(&cik)?;
            for y in years.split(',') {
                let filings: Vec<FilingRow> = rows.iter().filter(|r| r.form == "10-K" && r.filing_date.starts_with(y.trim())).cloned().collect();
                if let Some(r) = filings.first() {
                    fetcher.get_cached(&full_text_url(&cik, &r.accession), &format!("{cik}/part3/{}_{}.txt", r.filing_date, r.accession))?;
                    println!("{cik} {} {} {}", r.filing_date, r.accession, r.primary_document);
                } else {
                    println!("{cik} no 10-K filed in {y}");
                }
            }
        }
        _ => return Err(USAGE.to_string()),
    }
    println!("requests {} bytes {} seconds {:.1}{}", fetcher.requests, fetcher.bytes, fetcher.seconds(), fetcher.stopped.as_ref().map(|s| format!(" STOPPED: {s}")).unwrap_or_default());
    Ok(fetcher.stopped.is_none())
}

/// The variable groups of the XBRL measure (the first name with a value in a period counts).
pub const XBRL_GROUPS: [(&str, &[&str]); 7] = [
    ("revenue", &["revenue", "revenue_from_contracts", "revenue_total_pre2018"]),
    ("net_income", &["net_income", "net_income_incl_nci", "net_income_to_common"]),
    ("total_assets", &["total_assets"]),
    ("debt", &["total_debt", "long_term_debt", "long_term_debt_total"]),
    ("shares", &["shares_basic", "shares_diluted", "shares_outstanding"]),
    ("op_cash_flow", &["operating_cash_flow"]),
    ("capex", &["capex", "capex_total"]),
];

/// For each group: the earliest annual period end (YYYY-MM-DD) of the company with a value, or None.
pub fn earliest_period_ends(registry: &crate::registry::Registry, facts: &crate::facts::CompanyFacts) -> Vec<Option<String>> {
    let company = crate::mapper::map_company(registry, facts, 80);
    XBRL_GROUPS
        .iter()
        .map(|(_, names)| company.annual.iter().filter(|p| names.iter().any(|n| p.get(registry, n).is_some())).map(|p| p.end.clone()).min())
        .collect()
}

/// The year of an earliest date, or `None`.
fn year_of(d: &Option<String>) -> Option<i32> {
    d.as_ref().and_then(|d| d.get(0..4)).and_then(|y| y.parse().ok())
}

/// Part 1: the earliest fiscal year of each group for each company of the store (no request).
fn xbrl_command(args: &[String]) -> Result<bool, String> {
    if let Some(out) = arg_value(args, "--out") {
        check_output_path(Path::new(&out))?;
    }
    use rayon::prelude::*;
    let store = PathBuf::from(arg_value(args, "--store").ok_or("--store DIR is needed")?);
    let registry = crate::registry::Registry::embedded()?;
    let mut tickers: Vec<String> = fs::read_dir(&store)
        .map_err(|e| e.to_string())?
        .filter_map(|e| e.ok())
        .map(|e| e.file_name().to_string_lossy().to_string())
        .filter(|n| crate::run::facts_path(&store, n).is_some())
        .collect();
    tickers.sort();
    let rows: Vec<(String, String, Vec<Option<String>>)> = tickers
        .par_iter()
        .filter_map(|t| {
            let facts = crate::run::read_facts(&crate::run::facts_path(&store, t)?).ok()?;
            let cik = facts.cik.as_u64().map(|c| format!("{c:010}")).or_else(|| facts.cik.as_str().map(|c| format!("{:0>10}", c))).unwrap_or_default();
            Some((t.clone(), cik, earliest_period_ends(&registry, &facts)))
        })
        .collect();
    let mut csv = format!("ticker,cik,{}\n", XBRL_GROUPS.iter().map(|g| g.0).collect::<Vec<_>>().join(","));
    for (t, c, e) in &rows {
        csv.push_str(&format!("{t},{c},{}\n", e.iter().map(|d| d.clone().unwrap_or_default()).collect::<Vec<_>>().join(",")));
    }
    if let Some(out) = arg_value(args, "--out") {
        fs::write(&out, &csv).map_err(|e| format!("{out}: {e}"))?;
    }
    // A sample survivor is found by CIK, or by its 2004 ticker (a new holding company has a new CIK: XOM).
    let sample_companies = match arg_value(args, "--sample") {
        Some(path) => parse_sample(&fs::read_to_string(&path).map_err(|e| format!("{path}: {e}"))?)?,
        None => Vec::new(),
    };
    let sample_ciks: Vec<String> = rows
        .iter()
        .filter(|r| sample_companies.iter().any(|c| c.cik == r.1 || (c.kind == "survivor" && c.ticker_2004.split_whitespace().next() == Some(r.0.as_str()))))
        .map(|r| r.1.clone())
        .collect();
    println!("companies with company facts in the store: {}", rows.len());
    for (scope, filter) in [("all store companies", false), ("sample companies in the store", true)] {
        let set: Vec<&(String, String, Vec<Option<String>>)> = rows.iter().filter(|r| !filter || sample_ciks.contains(&r.1)).collect();
        println!("\n== {scope}: {} companies. Earliest fiscal year with a value (count of companies, cumulative: first year <= Y)", set.len());
        println!("{:<14}{:>7}{:>7}{:>7}{:>7}{:>7}{:>7}{:>7}", "group", "<=2005", "<=2006", "<=2007", "<=2008", "<=2009", "<=2010", "none");
        let mut all_groups: Vec<Option<i32>> = vec![Some(0); set.len()];
        for (g, (name, _)) in XBRL_GROUPS.iter().enumerate() {
            let years: Vec<Option<i32>> = set.iter().map(|r| year_of(&r.2[g])).collect();
            let n = |y: i32| years.iter().filter(|v| v.is_some_and(|v| v <= y)).count();
            println!("{:<14}{:>7}{:>7}{:>7}{:>7}{:>7}{:>7}{:>7}", name, n(2005), n(2006), n(2007), n(2008), n(2009), n(2010), years.iter().filter(|v| v.is_none()).count());
            for (a, y) in all_groups.iter_mut().zip(&years) {
                *a = match (*a, y) {
                    (Some(x), Some(y)) => Some(x.max(*y)),
                    _ => None,
                };
            }
        }
        let n = |y: i32| all_groups.iter().filter(|v| v.is_some_and(|v| v <= y)).count();
        println!("{:<14}{:>7}{:>7}{:>7}{:>7}{:>7}{:>7}{:>7}", "all 7 groups", n(2005), n(2006), n(2007), n(2008), n(2009), n(2010), all_groups.iter().filter(|v| v.is_none()).count());
    }
    if filter_print(args) {
        println!("\nsample companies in the store (earliest period end of each group):");
        for r in rows.iter().filter(|r| sample_ciks.contains(&r.1)) {
            println!("{:<6} {} {}", r.0, r.1, r.2.iter().map(|d| d.clone().unwrap_or_else(|| "-".into())).collect::<Vec<_>>().join(" "));
        }
    }
    Ok(true)
}

fn filter_print(args: &[String]) -> bool {
    args.iter().any(|a| a == "--sample")
}

/// The numbers of a text window (commas removed). A number with a decimal part is kept as it is.
fn numbers_in(window: &str) -> Vec<f64> {
    let re = regex::Regex::new(r"\d[\d,]*(?:\.\d+)?").unwrap();
    re.find_iter(window).filter_map(|m| m.as_str().replace(',', "").parse::<f64>().ok()).collect()
}

/// The text of a filing as lines. A document with HTML tables (`<TR>`): one table row is one line. A text document: one
/// line of the file is one line.
fn plain_lines(text: &str) -> Vec<String> {
    let table_rows = regex::Regex::new(r"(?i)</tr\s*>").unwrap();
    let text_rows = regex::Regex::new(r"(?i)<br\s*/?>|</p>|</div>").unwrap();
    let tags = regex::Regex::new(r"<[^>]{0,300}>").unwrap();
    let mut out = Vec::new();
    for doc in text.split("<DOCUMENT>") {
        let html = doc.contains("<TR") || doc.contains("<tr");
        for piece in if html { table_rows.split(doc) } else { text_rows.split(doc) } {
            let cleaned = tags.replace_all(piece, " ").replace("&nbsp;", " ").replace("&#160;", " ").replace("&amp;", "&");
            if html {
                out.push(cleaned.split_whitespace().collect::<Vec<_>>().join(" "));
            } else {
                out.extend(cleaned.lines().map(|l| l.trim().to_string()));
            }
        }
    }
    out
}

/// The phrases of a table unit: "in thousands", "$ millions", "millions of dollars", "(000s)".
fn unit_regex() -> regex::Regex {
    regex::Regex::new(r"(?i)(?:\bin\s+|\$\s*)(thousands|millions)\b|\b(thousands|millions)\s+of\s+(?:u\.?\s?s\.?\s+)?dollars|\(\$?\s*000'?s?\)").unwrap()
}

/// The unit of one match of `unit_regex`: 1e6 for millions, else 1e3.
fn unit_of(c: &regex::Captures) -> f64 {
    match c.get(1).or(c.get(2)).map(|m| m.as_str().to_lowercase()) {
        Some(u) if u == "millions" => 1e6,
        _ => 1e3,
    }
}

/// The unit that the nearest phrase before line `i` names ("in thousands", "in millions", "000s"): 1e3 or 1e6.
/// None if no phrase is within 120 lines.
pub fn unit_before(lines: &[String], i: usize) -> Option<f64> {
    let re = unit_regex();
    let from = i.saturating_sub(120);
    (from..=i.min(lines.len().saturating_sub(1))).rev().find_map(|j| {
        re.captures_iter(&lines[j]).last().map(|c| unit_of(&c))
    })
}

/// The unit that most phrases of the filing name ("in thousands" or "in millions"); 1 if the filing has none.
pub fn dominant_unit(lines: &[String]) -> f64 {
    let re = unit_regex();
    let (mut k, mut m) = (0, 0);
    for l in lines {
        for c in re.captures_iter(l) {
            if unit_of(&c) == 1e6 {
                m += 1;
            } else {
                k += 1;
            }
        }
    }
    if k == 0 && m == 0 {
        1.0
    } else if m > k {
        1e6
    } else {
        1e3
    }
}

/// Does a line with the label (and the next line) hold a number equal to `value` dollars, within the rounding of the
/// table unit and of the multiplier of the schedule? The table unit is the nearest phrase "in thousands" or "in
/// millions" before the line; with no phrase the unit is the dominant unit of the filing (`dominant_unit`). A number with another unit does not count:
/// this finds a wrong multiplier.
pub fn confirmed_in(lines: &[String], label: &regex::Regex, value: f64, multiplier: f64) -> bool {
    let default_unit = dominant_unit(lines);
    let target = value.abs();
    for (i, l) in lines.iter().enumerate() {
        if !label.is_match(l) {
            continue;
        }
        let unit = unit_before(lines, i).unwrap_or(default_unit);
        let window = format!("{} {}", l, lines.get(i + 1).map(String::as_str).unwrap_or(""));
        for tok in numbers_in(&window) {
            if tok >= if unit == 1.0 { 1000.0 } else { 100.0 } && (tok * unit - target).abs() <= unit.max(multiplier) / 2.0 {
                return true;
            }
        }
    }
    false
}

/// The best relative difference between `value` (shares) and a number on a labelled line (units 1, 1,000, 1,000,000).
pub fn nearest_share_count(lines: &[String], label: &regex::Regex, value: f64) -> Option<f64> {
    let mut best: Option<f64> = None;
    for (i, l) in lines.iter().enumerate() {
        if !label.is_match(l) {
            continue;
        }
        let window = format!("{} {}", l, lines.get(i + 1).map(String::as_str).unwrap_or(""));
        for tok in numbers_in(&window) {
            for unit in [1.0, 1e3, 1e6] {
                let rel = (tok * unit - value).abs() / value;
                if tok >= 100.0 && best.is_none_or(|b| rel < b) {
                    best = Some(rel);
                }
            }
        }
    }
    best
}

/// One checked value: the value in dollars, whether it is exact, and the result of the overlap check.
#[derive(Debug, Clone)]
struct Checked {
    value: Option<f64>,
    exact: bool,
    /// `ok` (the value is in the next 10-K, within rounding), `no` (not found), or `n/a: reason` (cannot be checked).
    check: String,
}

fn check_field(f: &Option<crate::ex27::Field>, lines: Option<&[String]>, label: &str, multiplier: f64) -> Checked {
    let Some(f) = f else { return Checked { value: None, exact: true, check: "n/a: no tag".into() } };
    if f.value == 0.0 {
        return Checked { value: Some(f.value), exact: f.exact, check: "n/a: zero cannot be checked".into() };
    }
    let Some(lines) = lines else { return Checked { value: Some(f.value), exact: f.exact, check: "n/a: no later 10-K".into() } };
    if label.is_empty() {
        return Checked { value: Some(f.value), exact: f.exact, check: "n/a: no label to find".into() };
    }
    let re = regex::Regex::new(label).unwrap();
    let ok = confirmed_in(lines, &re, f.value, multiplier);
    Checked { value: Some(f.value), exact: f.exact, check: if ok { "ok".into() } else { "no".into() } }
}

/// Part 2: parse the EX-27 of each saved 10-K, check each value against the next 10-K of the company, print the tables.
fn ex27_command(args: &[String]) -> Result<bool, String> {
    let dir = PathBuf::from(arg_value(args, "--dir").ok_or("--dir D is needed")?);
    check_output_path(&dir)?;
    if let Some(out) = arg_value(args, "--out") {
        check_output_path(Path::new(&out))?;
    }
    let path = arg_value(args, "--sample").ok_or("--sample FILE is needed")?;
    let sample = parse_sample(&fs::read_to_string(&path).map_err(|e| format!("{path}: {e}"))?)?;
    let mut csv = String::from("cik,name,kind,filing_date,period_end,article,multiplier_basis,revenue,revenue_exact,revenue_check,net_income,net_income_check,total_assets,total_assets_check,debt,debt_check,eps_basic,shares_implied,shares_check\n");
    // (fiscal year) -> counts: schedules, then ok counts per field and usable counts
    let mut by_year: BTreeMap<i32, [u32; 12]> = BTreeMap::new();
    let mut by_kind: BTreeMap<String, [u32; 12]> = BTreeMap::new();
    let mut misses: Vec<String> = Vec::new();
    let mut per_company = String::new();
    let share_label = regex::Regex::new(r"(?i)shares|weighted\s+average").unwrap();
    for co in &sample {
        let folder = dir.join(&co.cik).join("10k");
        let mut files: Vec<PathBuf> = fs::read_dir(&folder).map(|d| d.filter_map(|e| e.ok()).map(|e| e.path()).collect()).unwrap_or_default();
        files.sort();
        let texts: Vec<String> = files.iter().map(|f| String::from_utf8_lossy(&fs::read(f).unwrap_or_default()).to_string()).collect();
        let mut years: Vec<i32> = Vec::new();
        for (i, text) in texts.iter().enumerate() {
            let name = files[i].file_name().unwrap().to_string_lossy().to_string();
            let filing_date = name.get(0..10).unwrap_or("").to_string();
            let schedules: Vec<crate::ex27::Ex27> = crate::ex27::parse_filing(text).into_iter().filter(|s| s.is_annual() && !s.period_end.is_empty()).collect();
            let latest = schedules.iter().map(|s| s.period_end.clone()).max();
            // the first column of the latest year (the consolidated column of a company with tracking stock)
            let Some(sch) = latest.and_then(|l| schedules.iter().find(|s| s.period_end == l)) else {
                continue;
            };
            // the next annual report: the next file at least 200 days later (not an amended or repeated filing)
            let days = |d: &str| crate::dates::parse(d).unwrap_or(0);
            let next_index = (i + 1..texts.len()).find(|&j| {
                let d = files[j].file_name().unwrap().to_string_lossy().to_string();
                days(d.get(0..10).unwrap_or("")) - days(&filing_date) >= 200
            });
            let next = next_index.map(|j| plain_lines(&texts[j]));
            let nl = next.as_deref();
            let f = sch.fields();
            let m = sch.multiplier;
            let rev_label = match sch.article.as_str() {
                "5" => r"(?i)\b(revenues?|sales)\b",
                "9" => r"(?i)total\s+interest\s+income",
                "UT" => r"(?i)operating\s+revenues?",
                _ => "",
            };
            let rev = check_field(&f.revenue, nl, rev_label, m);
            let ni = check_field(&f.net_income, nl, r"(?i)net\s+(income|earnings|loss|\(loss\))", m);
            let ta = check_field(&f.total_assets, nl, r"(?i)total\s+assets", m);
            let debt = check_field(&f.debt, nl, r"(?i)long[- ]term\s+(debt|borrowings|obligations)|notes\s+payable|senior\s+(notes|debt)", m);
            // shares: an approximation, checked within 5 percent against a line with "shares"
            let (sh_val, sh_check) = match (&f.shares_implied, nl) {
                (Some(sh), Some(lines)) => {
                    match nearest_share_count(lines, &share_label, sh.value) {
                        Some(rel) if rel <= 0.05 => (Some(sh.value), format!("ok ({:.1}%)", rel * 100.0)),
                        _ => (Some(sh.value), "no".to_string()),
                    }
                }
                (Some(sh), None) => (Some(sh.value), "n/a: no later 10-K".to_string()),
                (None, _) => (None, "n/a: no tag".to_string()),
            };
            let fy: i32 = sch.period_end[0..4].parse().unwrap_or(0);
            years.push(fy);
            let fmt = |v: Option<f64>| v.map(|v| format!("{v:.0}")).unwrap_or_default();
            csv.push_str(&format!(
                "{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{}\n",
                co.cik, co.name.replace(',', " "), co.kind, filing_date, sch.period_end, sch.article, sch.multiplier_basis,
                fmt(rev.value), rev.exact, rev.check, fmt(ni.value), ni.check, fmt(ta.value), ta.check, fmt(debt.value), debt.check,
                f.eps_basic.as_ref().map(|e| e.value.to_string()).unwrap_or_default(), fmt(sh_val), sh_check
            ));
            // usable: the multiplier is known, the overlap check is ok; revenue is split exact / approximation
            let known = sch.multiplier_basis != "assumed 1";
            let ok = |c: &Checked| known && c.check == "ok";
            let counts = [
                1,
                ok(&rev) as u32 * rev.exact as u32,
                ok(&rev) as u32 * (!rev.exact) as u32,
                ok(&ni) as u32,
                ok(&ta) as u32,
                ok(&debt) as u32,
                (known && sh_check.starts_with("ok")) as u32,
                // checkable (a later 10-K exists and a label exists): the no-count for each field
                (rev.check == "no" || rev.check == "ok") as u32,
                (ni.check == "no" || ni.check == "ok") as u32,
                (ta.check == "no" || ta.check == "ok") as u32,
                (debt.check == "no" || debt.check == "ok") as u32,
                (!known) as u32,
            ];
            for key in [by_year.entry(fy).or_default(), by_kind.entry(co.kind.clone()).or_default()] {
                for (k, c) in key.iter_mut().zip(counts) {
                    *k += c;
                }
            }
            if ni.check == "no" && misses.len() < 12 {
                misses.push(format!("{} FY{} net income {:?} not found in the next 10-K", co.name, fy, ni.value));
            }
        }
        per_company.push_str(&format!(
            "{:<42} {:<8} annual 10-K {:>2}, with EX-27 {:>2}, fiscal years {}\n",
            co.name, co.kind, texts.len(), years.len(), if years.is_empty() { "-".into() } else { format!("{}-{}", years.iter().min().unwrap(), years.iter().max().unwrap()) }
        ));
    }
    if let Some(out) = arg_value(args, "--out") {
        fs::write(&out, &csv).map_err(|e| format!("{out}: {e}"))?;
    }
    println!("{per_company}");
    let head = "schedules rev(exact) rev(approx) net_inc tot_assets debt shares(approx) | checkable: rev ni ta debt | multiplier_unknown";
    println!("by fiscal year (counts of values that the next 10-K confirms)\n{head}");
    for (y, c) in &by_year {
        println!("FY{y}  {:>3} {:>3} {:>3} {:>3} {:>3} {:>3} {:>3} | {:>3} {:>3} {:>3} {:>3} | {}", c[0], c[1], c[2], c[3], c[4], c[5], c[6], c[7], c[8], c[9], c[10], c[11]);
    }
    println!("\nby kind\n{head}");
    for (k, c) in &by_kind {
        println!("{k:<9} {:>3} {:>3} {:>3} {:>3} {:>3} {:>3} {:>3} | {:>3} {:>3} {:>3} {:>3} | {}", c[0], c[1], c[2], c[3], c[4], c[5], c[6], c[7], c[8], c[9], c[10], c[11]);
    }
    println!("\nexamples of a net income that was not found:");
    for m in misses {
        println!("  {m}");
    }
    Ok(true)
}

/// The items of the probe of part 3: a name and the pattern of a table row label (at the start of the row).
pub const PROBE_ITEMS: [(&str, &str); 8] = [
    ("revenue", r"(?i)^(total\s+)?(net\s+)?(revenues?|sales)\b"),
    ("net income", r"(?i)^net\s+(income|earnings)\b"),
    ("total assets", r"(?i)^total\s+assets\b"),
    ("total liabilities and equity", r"(?i)^total\s+liabilities\s+and\s+(stockholders|shareholders|equity)"),
    ("long-term debt", r"(?i)^(long[- ]term\s+(debt|borrowings)|senior\s+notes)"),
    ("operating cash flow", r"(?i)^net\s+cash\s+(provided|from|used|flows?).{0,40}operating"),
    ("capex", r"(?i)^(capital\s+expenditures|purchases?\s+of\s+property|payments?\s+for\s+(plant|property)|additions\s+to\s+property|property\s+(and|,)\s+equipment\s+purchases)"),
    ("shares", r"(?i)^(weighted[- ]average|average)\s+(number\s+of\s+)?(common\s+)?shares"),
];

/// Part 3: for one saved 10-K, the first rows with a label of `PROBE_ITEMS` and two or more numbers (no more than 3 for each item).
fn probe_command(args: &[String]) -> Result<bool, String> {
    let file = arg_value(args, "--file").ok_or("--file F is needed")?;
    let text = String::from_utf8_lossy(&fs::read(&file).map_err(|e| format!("{file}: {e}"))?).to_string();
    let lines = plain_lines(&text);
    let html = text.contains("<TR") || text.contains("<tr");
    println!("{file}: {} bytes, tables in HTML: {}, document types: {}", text.len(), html, regex::Regex::new(r"<TYPE>([A-Z0-9.\-]+)").unwrap().captures_iter(&text).map(|c| c[1].to_string()).collect::<Vec<_>>().join(" "));
    println!("dominant unit: {}", dominant_unit(&lines));
    for (name, pattern) in PROBE_ITEMS {
        let re = regex::Regex::new(pattern).unwrap();
        let mut shown = 0;
        println!("-- {name}");
        for (i, l) in lines.iter().enumerate() {
            if re.is_match(l) && numbers_in(l).len() >= 2 && shown < 3 {
                println!("   [{}] unit {:?}: {}", i, unit_before(&lines, i), l.chars().take(170).collect::<String>());
                shown += 1;
            }
        }
        if shown == 0 {
            println!("   (no row)");
        }
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;


    fn lines(text: &str) -> Vec<String> {
        plain_lines(text)
    }

    #[test]
    fn html_rows_are_joined_and_text_rows_stay() {
        let html = "<DOCUMENT><TABLE><TR><TD>Net\nincome</TD><TD>$</TD><TD>10,418</TD><TD>9,492</TD></TR></TABLE>";
        let l = lines(html);
        assert!(l.iter().any(|x| x == "Net income $ 10,418 9,492"), "{l:?}");
        let text = "<DOCUMENT>(in thousands)\nNet earnings......  1,234  1,100\n";
        let l = lines(text);
        assert!(l.contains(&"Net earnings......  1,234  1,100".to_string()));
    }

    #[test]
    fn table_unit_and_scale_check() {
        let l = lines("<DOCUMENT>(In thousands, except per share)\nTotal assets   114,346,117   100,000,000\n");
        let label = regex::Regex::new(r"(?i)total\s+assets").unwrap();
        assert_eq!(unit_before(&l, 1), Some(1e3));
        // the schedule says 114,346,117,000 dollars (right scale): confirmed
        assert!(confirmed_in(&l, &label, 114_346_117_000.0, 1000.0));
        // the schedule has multiplier 1 (a wrong multiplier): the same digits, a different scale, not confirmed
        assert!(!confirmed_in(&l, &label, 114_346_117.0, 1.0));
        // millions are read as millions
        let m = lines("<DOCUMENT>($ in millions)\nNet income $ 6,093 $ 5,429\n");
        let ni = regex::Regex::new(r"(?i)net\s+income").unwrap();
        assert!(confirmed_in(&m, &ni, 6_093_000_000.0, 1_000_000.0));
        assert!(!confirmed_in(&m, &ni, 6_093_000.0, 1_000.0));
        assert_eq!(dominant_unit(&m), 1e6);
    }

    #[test]
    fn share_count_check_is_relative() {
        let l = lines("<DOCUMENT>Weighted average shares   1,433,935   1,500,000\n");
        let re = regex::Regex::new(r"(?i)shares").unwrap();
        let rel = nearest_share_count(&l, &re, 1_433_935_221.0).unwrap();
        assert!(rel < 0.001);
    }

    #[test]
    fn sample_file_is_read() {
        let text = "# c\nname,cik,kind,ticker_2004,note\nIBM,51143,survivor,IBM,x, with comma\nLehman,806085,removed,LEH,\n";
        let s = parse_sample(text).unwrap();
        assert_eq!(s.len(), 2);
        assert_eq!(s[0].cik, "0000051143");
        assert_eq!(s[0].note, "x, with comma");
        assert!(parse_sample("a,12x,removed,T,").is_err());
        assert!(parse_sample("a,12,other,T,").is_err());
    }

    #[test]
    fn filings_are_selected_by_form_and_date() {
        let json: Value = serde_json::json!({"filings":{"recent":{
            "accessionNumber":["0000051143-01-000001","0000051143-97-000002","0000051143-98-000003","0000051143-98-000004"],
            "form":["10-K405","10-K","10-K/A","10-Q"],
            "filingDate":["2001-03-20","1997-03-25","1998-05-01","1998-05-10"],
            "reportDate":["2000-12-31","1996-12-31","","1998-03-31"],
            "primaryDocument":["a.txt","b.txt","c.txt","d.txt"]},
            "files":[{"name":"CIK0000051143-submissions-001.json"}]}});
        let rows = parse_filing_rows(&json);
        assert_eq!(rows.len(), 4);
        let a = annual_filings(&rows, "1993-01-01", "2002-12-31");
        assert_eq!(a.iter().map(|r| r.filing_date.as_str()).collect::<Vec<_>>(), ["1997-03-25", "2001-03-20"]);
        assert_eq!(older_pages(&json), ["CIK0000051143-submissions-001.json"]);
    }

    #[test]
    fn output_paths_in_the_repo_are_refused() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..");
        // The data cache and a tracked folder are refused (the folder need not exist).
        assert!(check_output_path(&root.join("data/raw/pre2009")).is_err());
        assert!(check_output_path(&root.join("data/raw")).is_err());
        assert!(check_output_path(&root.join("rust/mapcheck/src")).is_err());
        assert!(check_output_path(&root.join("docs/new-folder/out.csv")).is_err());
        assert!(check_output_path(&root.join("rust/mapcheck/../mapcheck/src/x")).is_err());
        // An ignored folder and a folder outside the repo are allowed.
        assert!(check_output_path(&root.join("data/local/pre2009")).is_ok());
        assert!(check_output_path(&std::env::temp_dir().join("mapcheck-pre2009-ok")).is_ok());
    }

    #[test]
    fn the_cap_refuses_a_large_plan_unless_all() {
        let args = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<String>>();
        assert_eq!(request_cap(&args(&[]), 400).unwrap(), 400);
        assert!(request_cap(&args(&[]), 401).unwrap_err().contains("--all"));
        assert_eq!(request_cap(&args(&["--max-requests", "50"]), 50).unwrap(), 50);
        assert!(request_cap(&args(&["--max-requests", "50"]), 51).is_err());
        assert_eq!(request_cap(&args(&["--all"]), 7000).unwrap(), u32::MAX);
        assert!(request_cap(&args(&["--max-requests", "x"]), 1).is_err());
    }

    #[test]
    fn planned_requests_count_the_files_not_in_the_folder() {
        let dir = std::env::temp_dir().join(format!("mapcheck-plan-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("0000000001")).unwrap();
        let cos = vec![
            SampleCompany { cik: "0000000001".into(), name: "A".into(), kind: "survivor".into(), ticker_2004: String::new(), note: String::new() },
            SampleCompany { cik: "0000000002".into(), name: "B".into(), kind: "failed".into(), ticker_2004: String::new(), note: String::new() },
        ];
        // A has no list yet, B has none: one request each.
        assert_eq!(planned_requests(&dir, &cos, true), 2);
        let list = r#"{"filings":{"recent":{"form":["10-K","10-K"],"filingDate":["1998-03-01","1999-03-01"],"accessionNumber":["0000000001-98-000001","0000000001-99-000001"],"primaryDocument":["a.txt","b.txt"],"reportDate":["1997-12-31","1998-12-31"]},"files":[]}}"#;
        fs::write(dir.join("0000000001").join("submissions.json"), list).unwrap();
        assert_eq!(planned_requests(&dir, &cos, false), 1);
        assert_eq!(planned_requests(&dir, &cos, true), 3, "two 10-K files and the list of B");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn urls_are_built() {
        assert_eq!(full_text_url("0000051143", "0000051143-97-000002"), "https://www.sec.gov/Archives/edgar/data/51143/0000051143-97-000002.txt");
        assert_eq!(document_url("0000051143", "0000051143-97-000002", "a.htm"), "https://www.sec.gov/Archives/edgar/data/51143/000005114397000002/a.htm");
    }

    #[test]
    fn company_search_rows() {
        let html = r#"<a href="/cgi-bin/browse-edgar?action=getcompany&amp;CIK=0000806085&amp;type=10-K">LEHMAN BROTHERS HOLDINGS INC</a>"#;
        assert_eq!(parse_company_search(html), [("0000806085".to_string(), "LEHMAN BROTHERS HOLDINGS INC".to_string())]);
    }
}
