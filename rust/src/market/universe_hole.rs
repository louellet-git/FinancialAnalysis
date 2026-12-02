//! `fa universe hole` and `fa universe peek`: the "return hole" of a point-in-time test that uses the float of the 10-K cover
//! as a price proxy. The float date t of a 10-K is the end of the second fiscal quarter, that is the period of report
//! minus 6 months. A company that leaves after its last 10-K has no float at the end of a later window, so its last
//! return is not observed. `hole` counts these company-years in a sample of filers and the exit reason from the filing list.
//! No price, no signal, no model run. `peek` reads one filing document (one request) for the sample of "what a filing gives".

use super::universe_cli::{exit_item_in_window, filers_of_year_for_hole, listed_sign, parse_exchange, parse_submissions, sample, sub_path, Exit, Filings};
use crate::trading::calendar::{civil_from_days, days_from_civil, iso, parse_iso, Date};
use std::collections::BTreeMap;
use std::path::Path;

/// The window half width in days around t + k years.
pub const TOL_DAYS: i32 = 45;
/// A filing list with a last filing on or after this date is a company that still files.
const STILL_FILING: &str = "2026-06-01";

fn days_in_month(y: i32, m: u32) -> u32 {
    let (ny, nm) = if m == 12 { (y + 1, 1) } else { (y, m + 1) };
    (days_from_civil(ny, nm, 1) - days_from_civil(y, m, 1)) as u32
}

/// Add months. A month end stays a month end (30 June minus 6 months is 31 December).
pub fn add_months(d: Date, n: i32) -> Date {
    let (y, m, day) = civil_from_days(d);
    let was_end = day == days_in_month(y, m);
    let t = y * 12 + (m as i32 - 1) + n;
    let (ny, nm) = (t.div_euclid(12), t.rem_euclid(12) as u32 + 1);
    let dim = days_in_month(ny, nm);
    days_from_civil(ny, nm, if was_end { dim } else { day.min(dim) })
}

/// A 10-K (10-K, 10-K405, 10-KT; not an amendment, not a 10-KSB) with its filing date and float date.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tenk {
    pub filed: Date,
    pub float: Date,
    pub idx: usize,
}

pub fn tenks(f: &Filings) -> Vec<Tenk> {
    let mut v = Vec::new();
    for (i, (form, filed, _)) in f.list.iter().enumerate() {
        if !form.starts_with("10-K") || form.contains('/') || form.starts_with("10-KSB") {
            continue;
        }
        let (Some(fd), Some(rp)) = (parse_iso(filed), f.report.get(i).and_then(|r| parse_iso(r))) else { continue };
        v.push(Tenk { filed: fd, float: add_months(rp, -6), idx: i });
    }
    v.sort_by_key(|t| t.float);
    v
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cls {
    /// A 10-K with a float date in the cut year.
    Float,
    /// No such 10-K, but the company filed something on or after the predicted float date (it was alive, it left before the 10-K).
    NoPoint,
    /// No such 10-K and no filing after the predicted float date: it left before t.
    NotAlive,
    /// No 10-K before the cut year (a new filer): the fiscal year end is not known.
    New,
    /// The filing list has older pages and `recent` does not reach the start of the cut year.
    ShortList,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Win {
    /// A float date within 45 days of t + k years.
    Has,
    /// No float there and no later float: the company left (or stopped the 10-K).
    Left,
    /// No float there, but a later float exists (a late or missed 10-K).
    Gap,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Point {
    pub cls: Cls,
    pub t0: Option<Date>,
    pub last_float: Option<Date>,
    pub last_filed: Option<Date>,
    pub w1: Option<Win>,
    pub w3: Option<Win>,
    pub exit: Option<ExitInfo>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ExitInfo {
    pub kind: Exit,
    pub date: Option<Date>,
    pub idx: Option<usize>,
    pub still_filing: bool,
    /// The SEC revoked the registration (form type REVOKED) after the last 10-K.
    pub revoked: bool,
}

fn window(tk: &[Tenk], t0: Date, k: i32) -> Win {
    let target = add_months(t0, 12 * k);
    if tk.iter().any(|t| (t.float - target).abs() <= TOL_DAYS) {
        Win::Has
    } else if tk.iter().any(|t| t.float > target + TOL_DAYS) {
        Win::Gap
    } else {
        Win::Left
    }
}

/// The exit reason after the last 10-K (filed on `since`). The forms: 8-K item 2.01 (the latest one), 8-K item 1.03
/// (the latest), Form 25 / 25-NSE (the first), Form 15 (the first), all filed on or after `since`; 2.01 and 1.03 also within
/// 3 years of `since` (`exit_item_in_window`, the rule of `exit_of`). A late filing does not move the window.
pub fn exit_after(f: &Filings, since: Date) -> ExitInfo {
    let still_filing = f.last.as_str() >= STILL_FILING;
    let revoked = f.list.iter().any(|(form, dt, _)| form == "REVOKED" && parse_iso(dt).is_some_and(|x| x >= since));
    let rows: Vec<(usize, &str, Date, &str)> = f.list.iter().enumerate().filter_map(|(i, (form, d, it))| parse_iso(d).filter(|x| *x >= since).map(|x| (i, form.as_str(), x, it.as_str()))).collect();
    let item = |want: &str| rows.iter().filter(|(_, form, d, it)| form.starts_with("8-K") && it.split(',').any(|x| x.trim() == want) && exit_item_in_window(*d, since)).max_by_key(|r| r.2);
    let first = |pred: &dyn Fn(&str) -> bool| rows.iter().filter(|(_, form, _, _)| pred(form)).min_by_key(|r| r.2);
    if let Some(r) = item("2.01") {
        ExitInfo { kind: Exit::Acquired, date: Some(r.2), idx: Some(r.0), still_filing, revoked }
    } else if let Some(r) = item("1.03") {
        ExitInfo { kind: Exit::Failed, date: Some(r.2), idx: Some(r.0), still_filing, revoked }
    } else if let Some(r) = first(&|x| x == "25" || x == "25-NSE") {
        ExitInfo { kind: Exit::Delisted, date: Some(r.2), idx: Some(r.0), still_filing, revoked }
    } else if let Some(r) = first(&|x| x.starts_with("15-") || x == "15F-12B" || x == "15F-12G") {
        ExitInfo { kind: Exit::Deregistered, date: Some(r.2), idx: Some(r.0), still_filing, revoked }
    } else {
        ExitInfo { kind: Exit::NoExitForm, date: None, idx: None, still_filing, revoked }
    }
}

/// Classify a filer for the cut year `y`: the float date t is in the calendar year `y`.
pub fn classify(f: &Filings, y: i32) -> Point {
    let empty = |cls| Point { cls, t0: None, last_float: None, last_filed: None, w1: None, w3: None, exit: None };
    let (jan1, dec31) = (days_from_civil(y, 1, 1), days_from_civil(y, 12, 31));
    let first_filed = f.list.iter().filter_map(|x| parse_iso(&x.1)).min();
    if f.has_older && first_filed.is_none_or(|d| d > jan1) {
        return empty(Cls::ShortList);
    }
    let tk = tenks(f);
    let last_tk = tk.iter().max_by_key(|t| t.filed).copied();
    let base = |cls, t0| Point {
        cls,
        t0,
        last_float: tk.iter().map(|t| t.float).max(),
        last_filed: last_tk.map(|t| t.filed),
        w1: None,
        w3: None,
        exit: last_tk.map(|t| exit_after(f, t.filed)),
    };
    if let Some(t) = tk.iter().find(|t| t.float >= jan1 && t.float <= dec31) {
        let mut p = base(Cls::Float, Some(t.float));
        p.w1 = Some(window(&tk, t.float, 1));
        p.w3 = Some(window(&tk, t.float, 3));
        return p;
    }
    let Some(prev) = tk.iter().filter(|t| t.float < jan1).max_by_key(|t| t.float) else { return empty(Cls::New) };
    let (py, _, _) = civil_from_days(prev.float);
    let predicted = add_months(prev.float, 12 * (y - py));
    let alive = parse_iso(&f.last).is_some_and(|l| l >= predicted);
    base(if alive { Cls::NoPoint } else { Cls::NotAlive }, None)
}

/// Strip tags and entities of a filing document; keep the words.
pub fn strip_tags(html: &str) -> String {
    let (mut out, mut in_tag) = (String::with_capacity(html.len() / 2), false);
    for c in html.chars() {
        match c {
            '<' => {
                in_tag = true;
                out.push(' ');
            }
            '>' => in_tag = false,
            _ if !in_tag => out.push(c),
            _ => {}
        }
    }
    let out = out.replace("&nbsp;", " ").replace("&#160;", " ").replace("&amp;", "&").replace("&#8217;", "'").replace("&#8220;", "\"").replace("&#8221;", "\"");
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Up to `max` snippets (`width` chars before and after) around the first words of the key list found in the text.
pub fn snippets(text: &str, keys: &[&str], width: usize, max: usize) -> Vec<String> {
    let lower = text.to_lowercase();
    let mut spots: Vec<usize> = Vec::new();
    for k in keys {
        let mut from = 0;
        while let Some(p) = lower[from..].find(k) {
            let at = from + p;
            if spots.iter().all(|s| s.abs_diff(at) > width) {
                spots.push(at);
            }
            from = at + k.len();
            if spots.len() >= max * 3 {
                break;
            }
        }
    }
    spots.sort();
    spots.truncate(max);
    spots
        .into_iter()
        .map(|s| {
            let a = text.char_indices().map(|c| c.0).filter(|i| *i + width >= s).next().unwrap_or(0);
            let b = text.char_indices().map(|c| c.0).find(|i| *i >= s + width).unwrap_or(text.len());
            text[a..b].to_string()
        })
        .collect()
}

struct Row {
    year: i32,
    cik: u64,
    p: Point,
    now: bool,
    sign: bool,
    f: Filings,
}

fn d(x: Option<Date>) -> String {
    x.map(iso).unwrap_or_default()
}

fn reason(e: &ExitInfo) -> &'static str {
    match e.kind {
        Exit::Acquired => "merger",
        Exit::Failed => "failure",
        Exit::Delisted => "form25",
        Exit::Deregistered => "form15",
        Exit::NoExitForm if e.revoked => "revoked",
        Exit::NoExitForm => "unknown",
    }
}

const REASONS: [&str; 6] = ["merger", "failure", "form25", "form15", "revoked", "unknown"];

fn months(a: Date, b: Date) -> f64 {
    (b - a) as f64 / 30.44
}

fn median(v: &mut Vec<f64>) -> f64 {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    if v.is_empty() { f64::NAN } else { v[v.len() / 2] }
}

pub fn run_hole(dir: &Path, years: &[i32], per: usize, rows_file: Option<&Path>) -> Result<i32, String> {
    let ex = std::fs::read_to_string(dir.join("company_tickers_exchange.json")).map_err(|_| "no company_tickers_exchange.json; run `fa universe fetch` first".to_string())?;
    let (listed, _) = parse_exchange(&ex)?;
    let mut rows: Vec<Row> = Vec::new();
    let mut totals: BTreeMap<i32, (usize, usize, usize, usize)> = BTreeMap::new(); // M1 filers, sample asked, sample read, listed est (x1)
    for &y in years {
        let Some(both) = filers_of_year_for_hole(dir, y) else {
            println!("{y}: no index files in the cache");
            continue;
        };
        let pick = sample(&both, per);
        let mut read = 0;
        for c in &pick {
            let Ok(t) = std::fs::read_to_string(sub_path(dir, *c)) else { continue };
            let Ok(f) = parse_submissions(&t) else { continue };
            read += 1;
            rows.push(Row { year: y, cik: *c, p: classify(&f, y), now: listed.contains(c), sign: listed.contains(c) || listed_sign(&f), f });
        }
        totals.insert(y, (both.len(), pick.len(), read, 0));
    }
    // The estimate of the listed universe of a year (the M1 rule): now + gone x (share of the sampled gone with a listed sign).
    let mut listed_est: BTreeMap<i32, f64> = BTreeMap::new();
    for (&y, &(m1, _, _, _)) in &totals {
        let ys: Vec<&Row> = rows.iter().filter(|r| r.year == y).collect();
        let both = filers_of_year_for_hole(dir, y).unwrap_or_default();
        let n_now = both.iter().filter(|c| listed.contains(c)).count() as f64;
        let gone: Vec<&&Row> = ys.iter().filter(|r| !r.now).collect();
        let signed = gone.iter().filter(|r| r.sign).count() as f64;
        listed_est.insert(y, n_now + (m1 as f64 - n_now) * if gone.is_empty() { 0.0 } else { signed / gone.len() as f64 });
    }
    println!("return hole: the cut year is the calendar year of the float date t (t = period of report of the 10-K minus 6 months)");
    println!("sample: every k-th CIK of the 10-K and 10-Q filers of the year (M1 definition), {per} a year; window = t + k years +/- {TOL_DAYS} days\n");
    println!("TABLE 1: float at t, by cut year (shares of the sample read; estimated counts = share x M1 filers of the year)");
    println!("{:<6}{:>8}{:>8}{:>7}{:>7}{:>7}{:>7}{:>16}{:>16}{:>10}", "year", "M1", "sample", "short", "new", "notalv", "float", "float est", "no-point est", "nopoint n");
    let est = |n: usize, s: usize, m1: usize| if s == 0 { 0.0 } else { n as f64 / s as f64 * m1 as f64 };
    for (&y, &(m1, _, read, _)) in &totals {
        let ys: Vec<&Row> = rows.iter().filter(|r| r.year == y).collect();
        let c = |k: Cls| ys.iter().filter(|r| r.p.cls == k).count();
        let (fl, np) = (c(Cls::Float), c(Cls::NoPoint));
        let read = read - c(Cls::ShortList);
        println!(
            "{y:<6}{m1:>8}{read:>8}{:>7}{:>7}{:>7}{:>7}{:>16}{:>16}{np:>10}",
            c(Cls::ShortList), c(Cls::New), c(Cls::NotAlive), fl,
            format!("{:.0}% = {:.0}", 100.0 * fl as f64 / read.max(1) as f64, est(fl, read, m1)),
            format!("{:.0}% = {:.0}", 100.0 * np as f64 / read.max(1) as f64, est(np, read, m1))
        );
    }
    println!("short = filing list with older pages that `recent` does not reach back (left out); new = no 10-K before the cut year (left out); notalv = no float in the year and no filing after the predicted t (left before t).");
    println!("no-point = alive after t, but no 10-K with a float at t (it left, or filed late).\n");
    let mut by_reason: BTreeMap<(i32, &str), (usize, Vec<f64>)> = BTreeMap::new();
    println!("(shares and estimated counts use the sample without the 'short' rows: they are assumed to behave like the others)\n");
    for k in [1, 3] {
        println!("TABLE 2 ({k} year window): of the companies with a float at t, no float at t + {k} year(s)");
        println!("{:<6}{:>8}{:>8}{:>8}{:>8}{:>9}{:>17}{:>17}  {:>9}{:>9}{:>9}{:>9}{:>9}{:>9}", "year", "float", "has", "gap", "left", "left%", "left est (all)", "left est (list.)", "merger", "failure", "form25", "form15", "revoked", "unknown");
        for (&y, &(m1, _, read, _)) in &totals {
            let read = read - rows.iter().filter(|r| r.year == y && r.p.cls == Cls::ShortList).count();
            let fl: Vec<&Row> = rows.iter().filter(|r| r.year == y && r.p.cls == Cls::Float).collect();
            let w = |r: &Row| if k == 1 { r.p.w1 } else { r.p.w3 };
            let (has, gap) = (fl.iter().filter(|r| w(r) == Some(Win::Has)).count(), fl.iter().filter(|r| w(r) == Some(Win::Gap)).count());
            let left: Vec<&&Row> = fl.iter().filter(|r| w(r) == Some(Win::Left)).collect();
            let mut rc = [0usize; 6];
            for r in &left {
                let e = r.p.exit.as_ref().expect("a float row has a 10-K");
                let i = REASONS.iter().position(|x| *x == reason(e)).unwrap();
                rc[i] += 1;
                let ent = by_reason.entry((k, REASONS[i])).or_default();
                ent.0 += 1;
                if let (Some(ed), Some(lf)) = (e.date, r.p.last_float) {
                    ent.1.push(months(lf, ed));
                }
            }
            // Listed-sign sub-sample: left share of the companies with a float and a listed sign, times the listed estimate of the year.
            let sub_all: Vec<&Row> = rows.iter().filter(|r| r.year == y && r.sign && r.p.cls != Cls::ShortList).collect();
            let sub_left = sub_all.iter().filter(|r| r.p.cls == Cls::Float && w(r) == Some(Win::Left)).count();
            let le = if sub_all.is_empty() { 0.0 } else { sub_left as f64 / sub_all.len() as f64 * listed_est[&y] };
            println!(
                "{y:<6}{:>8}{has:>8}{gap:>8}{:>8}{:>9}{:>17}{:>17}  {:>9}{:>9}{:>9}{:>9}{:>9}{:>9}",
                fl.len(), left.len(), format!("{:.0}%", 100.0 * left.len() as f64 / fl.len().max(1) as f64),
                format!("{:.0}", est(left.len(), read, m1)), format!("{le:.0}"), rc[0], rc[1], rc[2], rc[3], rc[4], rc[5]
            );
        }
        println!();
    }
    println!("left est (all) = left / sample x M1 filers of the year. left est (list.) = listed-sign share of the sample x the listed estimate of the year (M1 rule). Both count company-years with a float at t.\n");
    // The no-point group: exit reason.
    println!("TABLE 3: no-point companies (alive after t, no 10-K with a float at t): later 10-K exists, or exit reason of the last 10-K");
    println!("{:<6}{:>8}{:>12}{:>9}{:>9}{:>9}{:>9}{:>9}{:>9}", "year", "nopoint", "10-K later", "merger", "failure", "form25", "form15", "revoked", "unknown");
    for &y in totals.keys() {
        let np: Vec<&Row> = rows.iter().filter(|r| r.year == y && r.p.cls == Cls::NoPoint).collect();
        let later = np.iter().filter(|r| tenks(&r.f).iter().any(|t| t.float > days_from_civil(y, 12, 31))).count();
        let mut rc = [0usize; 6];
        for r in &np {
            if let Some(e) = &r.p.exit {
                rc[REASONS.iter().position(|x| *x == reason(e)).unwrap()] += 1;
            }
        }
        println!("{y:<6}{:>8}{later:>12}{:>9}{:>9}{:>9}{:>9}{:>9}{:>9}", np.len(), rc[0], rc[1], rc[2], rc[3], rc[4], rc[5]);
    }
    println!("(10-K later = a 10-K filed after the cut year exists, so the company did not leave at once: a late or missed 10-K.)\n");
    println!("TABLE 4: months from the last float date to the exit form (pooled over the cut years), companies that left");
    println!("{:<8}{:<9}{:>6}{:>8}{:>8}{:>8}{:>12}", "window", "reason", "n", "median", "min", "max", "still files");
    for k in [1, 3] {
        for r in REASONS {
            let (n, v) = by_reason.get(&(k, r)).cloned().unwrap_or_default();
            let mut vv = v.clone();
            let (mn, mx) = (v.iter().cloned().fold(f64::NAN, f64::min), v.iter().cloned().fold(f64::NAN, f64::max));
            let sf = rows.iter().filter(|x| x.p.cls == Cls::Float && (if k == 1 { x.p.w1 } else { x.p.w3 }) == Some(Win::Left) && x.p.exit.as_ref().is_some_and(|e| reason(e) == r && e.still_filing)).count();
            if n == 0 || v.is_empty() {
                println!("{:<8}{r:<9}{n:>6}{:>8}{:>8}{:>8}{sf:>12}", format!("+{k}y"), "-", "-", "-");
            } else {
                println!("{:<8}{r:<9}{n:>6}{:>8.1}{mn:>8.1}{mx:>8.1}{sf:>12}", format!("+{k}y"), median(&mut vv));
            }
        }
    }
    println!("(months run from the last float date, the period of report minus 6 months, to the exit form; the 10-K itself is filed about 9 months after the float date. 'still files' = the filing list has a filing on or after {STILL_FILING}: a company that stopped the 10-K and did not leave.)");
    if let Some(p) = rows_file {
        let mut s = String::from("year,cik,class,t0,last_float,last_filed,w1,w3,exit,exit_date,exit_acc,exit_doc,now,sign,still_filing,later_10k\n");
        let wn = |w: Option<Win>| match w {
            Some(Win::Has) => "has",
            Some(Win::Left) => "left",
            Some(Win::Gap) => "gap",
            None => "",
        };
        for r in &rows {
            let e = r.p.exit.as_ref();
            let (acc, doc) = e.and_then(|e| e.idx).map(|i| (r.f.acc.get(i).cloned().unwrap_or_default(), r.f.doc.get(i).cloned().unwrap_or_default())).unwrap_or_default();
            s.push_str(&format!(
                "{},{},{:?},{},{},{},{},{},{},{},{},{},{},{},{},{}\n",
                r.year, r.cik, r.p.cls, d(r.p.t0), d(r.p.last_float), d(r.p.last_filed), wn(r.p.w1), wn(r.p.w3), e.map(reason).unwrap_or(""), d(e.and_then(|e| e.date)), acc, doc, r.now, r.sign, e.is_some_and(|e| e.still_filing), tenks(&r.f).iter().any(|t| t.float > days_from_civil(r.year, 12, 31))
            ));
        }
        std::fs::write(p, s).map_err(|e| format!("{}: {e}", p.display()))?;
        println!("\nrows: {}", p.display());
    }
    Ok(0)
}

pub fn run_peek(dir: &Path, cik: Option<&str>, acc: Option<&str>, doc: Option<&str>) -> Result<i32, String> {
    let (Some(cik), Some(acc), Some(doc)) = (cik, acc, doc) else { return Err("peek needs --cik, --acc and --doc".into()) };
    if !cik.chars().all(|c| c.is_ascii_digit()) || !acc.chars().all(|c| c.is_ascii_digit() || c == '-') || doc.contains('/') || doc.contains("..") {
        return Err("peek: cik and acc are digits, doc is a file name".into());
    }
    super::universe_cli::check_dir(dir)?;
    let path = dir.join("filings").join(format!("{acc}_{doc}"));
    if !path.is_file() {
        let url = format!("https://www.sec.gov/Archives/edgar/data/{}/{}/{doc}", cik.trim_start_matches('0'), acc.replace('-', ""));
        eprintln!("fa: universe: GET {url}");
        let mut c = mapcheck::http::Client::sec(0.25)?;
        let b = c.get(&url).map_err(|e| e.to_string())?;
        super::universe_cli::save(&path, &b)?;
    }
    let text = strip_tags(&String::from_utf8_lossy(&std::fs::read(&path).map_err(|e| e.to_string())?));
    println!("{acc} {doc}: {} chars of text", text.len());
    for s in snippets(&text, &["per share", "bankruptcy", "no value", "cash consideration", "purchase price"], 220, 8) {
        println!("  ... {s} ...");
    }
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A synthetic filing list (fixed answers; the forms and items are real SEC form names).
    fn list(rows: &[(&str, &str, &str, &str)], older: bool) -> Filings {
        let list: Vec<_> = rows.iter().map(|r| (r.0.to_string(), r.1.to_string(), r.3.to_string())).collect();
        Filings {
            last: list.iter().map(|x| x.1.clone()).max().unwrap(),
            report: rows.iter().map(|r| r.2.to_string()).collect(),
            acc: rows.iter().enumerate().map(|(i, _)| format!("0000000001-12-{i:06}")).collect(),
            doc: rows.iter().map(|_| "a.htm".to_string()).collect(),
            list,
            has_older: older,
            ..Default::default()
        }
    }

    fn day(s: &str) -> Date {
        parse_iso(s).unwrap()
    }

    #[test]
    fn months_and_float_dates() {
        assert_eq!(iso(add_months(day("2011-12-31"), -6)), "2011-06-30");
        assert_eq!(iso(add_months(day("2012-06-30"), -6)), "2011-12-31");
        assert_eq!(iso(add_months(day("2011-06-30"), 12)), "2012-06-30");
        assert_eq!(iso(add_months(day("2012-02-29"), 12)), "2013-02-28");
        assert_eq!(iso(add_months(day("2011-03-31"), -6)), "2010-09-30");
    }

    #[test]
    fn a_company_bought_after_its_last_10k() {
        // Cut year 2011: float date 2011-06-30 (10-K for FY 2011-12-31, filed 2012-03). Last 10-K is FY 2012 (float 2012-06-30).
        let f = list(&[("10-K", "2011-03-01", "2010-12-31", ""), ("10-K", "2012-03-01", "2011-12-31", ""), ("10-K", "2013-03-01", "2012-12-31", ""), ("8-K", "2013-08-01", "", "2.01,9.01"), ("25-NSE", "2013-08-05", "", ""), ("15-12B", "2013-08-15", "", "")], false);
        let p = classify(&f, 2011);
        assert_eq!(p.cls, Cls::Float);
        assert_eq!(iso(p.t0.unwrap()), "2011-06-30");
        assert_eq!(p.w1, Some(Win::Has)); // float 2012-06-30
        assert_eq!(p.w3, Some(Win::Left)); // no float near 2014-06-30 and none later
        assert_eq!(iso(p.last_float.unwrap()), "2012-06-30");
        let e = p.exit.unwrap();
        assert_eq!((e.kind, iso(e.date.unwrap())), (Exit::Acquired, "2013-08-01".to_string()));
        assert_eq!(f.acc[e.idx.unwrap()], "0000000001-12-000003");
        // months from the last float date to the exit form: 2012-06-30 to 2013-08-01 is 13 months
        assert_eq!(months(p.last_float.unwrap(), e.date.unwrap()).round(), 13.0);
    }

    #[test]
    fn gap_failure_and_no_point() {
        // A missed 10-K: float 2011-06-30, none at 2012, one at 2013-06-30 and 2014-06-30: the 1-year window is a gap.
        let g = list(&[("10-K", "2012-03-01", "2011-12-31", ""), ("10-K", "2014-03-01", "2013-12-31", ""), ("10-K", "2015-03-01", "2014-12-31", "")], false);
        let p = classify(&g, 2011);
        assert_eq!((p.w1, p.w3), (Some(Win::Gap), Some(Win::Has)));
        // Failure: item 1.03 after the last 10-K.
        let b = list(&[("10-K", "2011-03-01", "2010-12-31", ""), ("10-K", "2012-03-01", "2011-12-31", ""), ("8-K", "2012-09-01", "", "1.03"), ("25", "2012-10-01", "", "")], false);
        let pb = classify(&b, 2011);
        assert_eq!((pb.w1, pb.exit.unwrap().kind), (Some(Win::Left), Exit::Failed));
        // No point: alive after t (an 8-K in 2011-09), 10-K of FY 2010 is the last; no 10-K with a float in 2011.
        let n = list(&[("10-K", "2011-03-01", "2010-12-31", ""), ("10-Q", "2011-05-01", "2011-03-31", ""), ("8-K", "2011-09-01", "", "2.01"), ("15-12G", "2011-10-01", "", "")], false);
        let pn = classify(&n, 2011);
        assert_eq!(pn.cls, Cls::NoPoint);
        assert_eq!(pn.exit.unwrap().kind, Exit::Acquired);
        // Not alive: the last filing is before the predicted t (2011-06-30).
        let a = list(&[("10-K", "2011-03-01", "2010-12-31", ""), ("10-Q", "2011-05-01", "2011-03-31", "")], false);
        assert_eq!(classify(&a, 2011).cls, Cls::NotAlive);
        // New filer, and a list that does not reach the start of the year.
        assert_eq!(classify(&list(&[("10-K", "2012-03-01", "2011-12-31", "")], false), 2011).cls, Cls::Float);
        assert_eq!(classify(&list(&[("10-Q", "2011-05-01", "2011-03-31", "")], false), 2011).cls, Cls::New);
        assert_eq!(classify(&list(&[("10-K", "2012-03-01", "2011-12-31", "")], true), 2011).cls, Cls::ShortList);
    }

    #[test]
    fn exit_rules_and_amendments() {
        // An amendment is not a 10-K; an acquisition item long before the last filing is not the exit; Form 25 before the last 10-K does not count.
        let f = list(&[("10-K", "2012-03-01", "2011-12-31", ""), ("10-K/A", "2012-09-01", "2011-12-31", ""), ("25", "2011-01-01", "", "")], false);
        assert_eq!(tenks(&f).len(), 1);
        assert_eq!(exit_after(&f, day("2012-03-01")).kind, Exit::NoExitForm);
        let g = list(&[("10-K", "2012-03-01", "2011-12-31", ""), ("15-15D", "2012-07-01", "", "")], false);
        assert_eq!(exit_after(&g, day("2012-03-01")).kind, Exit::Deregistered);
        // A late filing does not move the window (B1).
        let l = list(&[("10-K", "2010-03-01", "2009-12-31", ""), ("8-K", "2010-09-01", "", "2.01"), ("S-8 POS", "2013-05-01", "", ""), ("25", "2016-01-10", "", "")], false);
        assert_eq!(exit_after(&l, day("2010-03-01")).kind, Exit::Acquired);
        let r = list(&[("10-K", "2010-03-01", "2009-12-31", ""), ("8-K", "2010-09-01", "", "1.03"), ("REVOKED", "2016-01-10", "", "")], false);
        let e = exit_after(&r, day("2010-03-01"));
        assert_eq!((e.kind, e.revoked), (Exit::Failed, true));
    }

    #[test]
    fn text_helpers() {
        let t = strip_tags("<p>The holders will receive <b>$12.50</b> in cash&nbsp;per share of common stock.</p>");
        assert_eq!(t, "The holders will receive $12.50 in cash per share of common stock.");
        let s = snippets(&t, &["per share"], 20, 3);
        assert_eq!(s.len(), 1);
        assert!(s[0].contains("per share"));
    }
}
