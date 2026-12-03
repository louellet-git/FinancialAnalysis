//! `fa universe exchange-sample`: a seeded sample of 10-K cover pages, to measure how many have an exchange named in the
//! inline XBRL tag `dei:SecurityExchangeName`, by the prefix of the file number (`001-` the class is registered on an
//! exchange, any other prefix not).
//!
//! The points file is a CSV with the header `cik,start_year,f,accession,file_number,primary_document`. The rows are sorted by
//! CIK and filing date before the draw, so the draw does not depend on the order of the file. One request for each drawn
//! point (the 10-K primary document, paced SEC client), saved gzip under `<store>/_cik/<CIK10>/10k/<accession>.htm.gz`;
//! a file on disk is not asked again. A 404 is recorded (`<accession>.404.json`) and the point is not counted.

use super::universe_facts::{cik_dir, gzip, read_gz_or_text, save_atomic, today, Answer, Runner, SecFetcher};
use crate::dcf::nprandom::Pcg64;
use crate::dcf::wf_power::wilson;
use mapcheck::http::Client;
use std::path::{Path, PathBuf};
use std::time::Duration;

const PAUSE: f64 = 0.25;
const BACKOFF_SECONDS: u64 = 300;

#[derive(Debug, Clone, PartialEq)]
pub struct Point {
    pub cik: u64,
    pub start_year: i32,
    pub f: String,
    pub accession: String,
    pub file_number: String,
    pub doc: String,
}

pub fn parse_points(text: &str) -> Result<Vec<Point>, String> {
    let mut out = Vec::new();
    let mut header = false;
    for (n, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if !header {
            header = true;
            if line != "cik,start_year,f,accession,file_number,primary_document" {
                return Err(format!("line {}: the header must be cik,start_year,f,accession,file_number,primary_document", n + 1));
            }
            continue;
        }
        let c: Vec<&str> = line.split(',').map(str::trim).collect();
        let bad = || format!("line {}: bad row '{line}'", n + 1);
        if c.len() < 6 {
            return Err(bad());
        }
        out.push(Point { cik: c[0].parse().map_err(|_| bad())?, start_year: c[1].parse().map_err(|_| bad())?, f: c[2].to_string(), accession: c[3].to_string(), file_number: c[4].to_string(), doc: c[5].to_string() });
    }
    Ok(out)
}

/// Group 1: the file number starts with "001-". Group 0: any other (000-, empty).
pub fn group_of(p: &Point) -> usize {
    usize::from(p.file_number.starts_with("001-"))
}

/// K points of each group by a seeded shuffle (Fisher-Yates on the PCG64 of the seed) of the rows sorted by CIK, then f, then
/// accession. Returns the points of group 0 and then of group 1.
pub fn draw(points: &[Point], seed: u64, k: usize) -> [Vec<Point>; 2] {
    let mut sorted = points.to_vec();
    sorted.sort_by(|a, b| (a.cik, &a.f, &a.accession).cmp(&(b.cik, &b.f, &b.accession)));
    let mut out = [Vec::new(), Vec::new()];
    for (g, slot) in out.iter_mut().enumerate() {
        let mut v: Vec<Point> = sorted.iter().filter(|p| group_of(p) == g).cloned().collect();
        let mut rng = Pcg64::new(seed);
        for i in (1..v.len()).rev() {
            let j = rng.bounded(i as u64).unwrap_or(0) as usize;
            v.swap(i, j);
        }
        v.truncate(k);
        *slot = v;
    }
    out
}

/// The inline XBRL facts `ix:nonNumeric` of one name in a document, in document order: (contextRef, text value). The value is the text of
/// the element with the inner tags removed, `&amp;` and no-break spaces resolved, trimmed. A self-closed element has no value and is left out.
pub fn facts_of(html: &str, name: &str) -> Vec<(String, String)> {
    let low = html.to_ascii_lowercase();
    let needle = name.to_ascii_lowercase();
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(i) = low[from..].find(&needle) {
        let at = from + i;
        from = at + 1;
        // the name must be in an ix:nonNumeric opening tag: its "<" comes before, with no ">" between
        let Some(open) = low[..at].rfind('<') else { continue };
        if low[open..at].contains('>') || !low[open..].starts_with("<ix:nonnumeric") {
            continue;
        }
        // the name must be the value of the name attribute (not, for example, a part of another name)
        let before = low[open..at].trim_end();
        let quote = match before.chars().last() {
            Some(q @ ('"' | '\'')) if before[..before.len() - 1].trim_end().ends_with("name=") => q,
            _ => continue,
        };
        // the whole value: the closing quote follows the name
        if !low[at + needle.len()..].starts_with(quote) {
            continue;
        }
        let Some(gt) = low[at..].find('>') else { continue };
        let body_start = at + gt + 1;
        if low[at..at + gt].ends_with('/') {
            continue;
        }
        let Some(end) = low[body_start..].find("</ix:nonnumeric") else { continue };
        let tag = &html[open..body_start];
        let ctx = attr(tag, "contextref").unwrap_or_default();
        let mut text = String::new();
        let mut in_tag = false;
        for ch in html[body_start..body_start + end].chars() {
            match ch {
                '<' => in_tag = true,
                '>' => in_tag = false,
                c if !in_tag => text.push(c),
                _ => {}
            }
        }
        let v = text.replace("&amp;", "&").replace("&#160;", " ").replace("&nbsp;", " ").replace('\u{a0}', " ");
        let v = v.split_whitespace().collect::<Vec<_>>().join(" ");
        out.push((ctx, v));
    }
    out
}

/// The value of an attribute in an opening tag (the name matched without case).
fn attr(tag: &str, name: &str) -> Option<String> {
    let low = tag.to_ascii_lowercase();
    let mut from = 0;
    while let Some(i) = low[from..].find(name) {
        let at = from + i;
        from = at + 1;
        let ok_before = at == 0 || low.as_bytes()[at - 1].is_ascii_whitespace();
        let rest = low[at + name.len()..].trim_start();
        if !ok_before || !rest.starts_with('=') {
            continue;
        }
        let rest_raw = tag[tag.len() - rest.len() + 1..].trim_start();
        let q = rest_raw.chars().next()?;
        if q != '"' && q != '\'' {
            return None;
        }
        let body = &rest_raw[1..];
        return body.find(q).map(|e| body[..e].to_string());
    }
    None
}

fn is_named(v: &str) -> bool {
    !v.is_empty() && !v.eq_ignore_ascii_case("none")
}

/// The exchange of a 10-K document: the first non-empty value, other than NONE, of an inline XBRL fact
/// `dei:SecurityExchangeName`. `None`: no tag, an empty value or NONE.
pub fn exchange_of(html: &str) -> Option<String> {
    facts_of(html, "dei:SecurityExchangeName").into_iter().map(|(_, v)| v).find(|v| is_named(v))
}

/// One class of security on the 10-K cover: the title (`dei:Security12bTitle`) and the exchange (`dei:SecurityExchangeName`) of the same
/// context. The facts of one context are paired in document order; an exchange with no title of its context has the title "".
#[derive(Debug, Clone, PartialEq)]
pub struct Class {
    pub title: String,
    pub exchange: Option<String>,
}

pub fn classes_of(html: &str) -> Vec<Class> {
    let titles = facts_of(html, "dei:Security12bTitle");
    let mut exch = facts_of(html, "dei:SecurityExchangeName");
    let mut out = Vec::new();
    for (ctx, title) in titles {
        let e = exch.iter().position(|(c, _)| *c == ctx).map(|i| exch.remove(i).1);
        out.push(Class { title, exchange: e.filter(|v| is_named(v)) });
    }
    for (_, v) in exch {
        out.push(Class { title: String::new(), exchange: Some(v).filter(|v| is_named(v)) });
    }
    out
}

/// The title of a class, normalised for the title test (design v6, amendment 7, "The exact test of a title", item 1): HTML entities
/// decoded, a no-break space as a space, lower case, one space between words.
pub fn normalise_title(title: &str) -> String {
    let mut out = String::new();
    let mut rest = title;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        let tail = &rest[i..];
        let decoded = tail.find(';').filter(|&e| e <= 10).and_then(|e| {
            let name = &tail[1..e];
            let ch = match name {
                "amp" => Some('&'),
                "lt" => Some('<'),
                "gt" => Some('>'),
                "quot" => Some('"'),
                "apos" => Some('\''),
                "nbsp" => Some(' '),
                _ if name.starts_with("#x") || name.starts_with("#X") => u32::from_str_radix(&name[2..], 16).ok().and_then(char::from_u32),
                _ if name.starts_with('#') => name[1..].parse::<u32>().ok().and_then(char::from_u32),
                _ => None,
            };
            ch.map(|c| (c, e + 1))
        });
        match decoded {
            Some((c, len)) => {
                out.push(c);
                rest = &tail[len..];
            }
            None => {
                out.push('&');
                rest = &tail[1..];
            }
        }
    }
    out.push_str(rest);
    out.replace('\u{a0}', " ").to_lowercase().split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The first security word of a title (item 2): `Some(true)` an equity word, `Some(false)` "depositary", `None` another word or no word.
/// Words match only as whole words or their plurals; "ordinary share(s)", "capital stock" and "beneficial interest" as whole-word phrases.
#[derive(Debug, Clone, Copy, PartialEq)]
enum First {
    Equity,
    Depositary,
    Other,
    NoWord,
}

fn first_word(norm: &str) -> First {
    let w: Vec<&str> = norm.split(|c: char| !c.is_alphanumeric()).filter(|x| !x.is_empty()).collect();
    for i in 0..w.len() {
        let next = w.get(i + 1).copied().unwrap_or("");
        let found = match w[i] {
            "common" | "share" | "shares" | "stock" => Some(First::Equity),
            "ordinary" if matches!(next, "share" | "shares") => Some(First::Equity),
            "capital" if next == "stock" => Some(First::Equity),
            "beneficial" if next == "interest" => Some(First::Equity),
            "depositary" => Some(First::Depositary),
            "note" | "notes" | "debenture" | "debentures" | "bond" | "bonds" | "preferred" | "preference" | "warrant" | "warrants" | "right"
            | "rights" | "unit" | "units" => Some(First::Other),
            _ => None,
        };
        if let Some(f) = found {
            return f;
        }
    }
    First::NoWord
}

/// The title test of the check of amendment 7 (design v6, "The exact test of a title", items 1 to 5): the first security word decides. An
/// equity word first: the title counts, unless it contains "common stock purchase" or "ordinary share purchase". "depositary" first: it counts
/// only if it contains "ordinary share" or "common" and not "preferred" or "preference". Any other first word, or none: it does not count.
/// A known limit (the design): a company name that is one of the other words ("preferred bank common stock") is decided wrongly.
pub fn is_common_equity(title: &str) -> bool {
    let t = normalise_title(title);
    match first_word(&t) {
        First::Equity => !t.contains("common stock purchase") && !t.contains("ordinary share purchase"),
        First::Depositary => (t.contains("ordinary share") || t.contains("common")) && !t.contains("preferred") && !t.contains("preference"),
        First::Other | First::NoWord => false,
    }
}

/// The decision for one 10-K (the check of amendment 7): an exchange is named for at least one class with a common-equity title.
pub fn names_common_equity(classes: &[Class]) -> bool {
    classes.iter().any(|c| c.exchange.is_some() && is_common_equity(&c.title))
}

pub fn doc_path(store: &Path, p: &Point) -> PathBuf {
    cik_dir(store, p.cik).join("10k").join(format!("{}.htm.gz", p.accession))
}
fn none_path(store: &Path, p: &Point) -> PathBuf {
    cik_dir(store, p.cik).join("10k").join(format!("{}.404.json", p.accession))
}
pub fn doc_url(p: &Point) -> String {
    format!("https://www.sec.gov/Archives/edgar/data/{}/{}/{}", p.cik, p.accession.replace('-', ""), p.doc)
}

/// The requests that the drawn points still need.
pub fn planned(store: &Path, drawn: &[Vec<Point>; 2]) -> usize {
    drawn.iter().flatten().filter(|p| !doc_path(store, p).is_file() && !none_path(store, p).is_file()).count()
}

/// Counts for each group: [with an exchange, none]; points without a document are left out and counted in `missing`.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Table {
    pub cells: [[usize; 2]; 2],
    pub missing: usize,
}

pub fn tabulate(store: &Path, drawn: &[Vec<Point>; 2]) -> Table {
    let mut t = Table::default();
    for (g, v) in drawn.iter().enumerate() {
        for p in v {
            match read_gz_or_text(&doc_path(store, p)) {
                Some(h) => t.cells[g][usize::from(exchange_of(&h).is_none())] += 1,
                None => t.missing += 1,
            }
        }
    }
    t
}

pub fn page(t: &Table, seed: u64, k: usize, requests: usize, date: &str) -> String {
    let mut s = format!("# Exchange named on the 10-K cover, by file number prefix\n\nseed {seed}; K {k} for each group; requests {requests}; date {date}; points without a document {}.\n\n", t.missing);
    s.push_str("| file number | exchange named | none | n | share with an exchange | Wilson 95% interval |\n|---|---:|---:|---:|---:|---|\n");
    for (g, name) in [(1usize, "001-"), (0, "000- or none")] {
        let (a, b) = (t.cells[g][0], t.cells[g][1]);
        let n = a + b;
        if n == 0 {
            s.push_str(&format!("| {name} | 0 | 0 | 0 | n/a | n/a |\n"));
        } else {
            let (lo, hi) = wilson(a, n);
            s.push_str(&format!("| {name} | {a} | {b} | {n} | {:.1}% | {:.1}% to {:.1}% |\n", 100.0 * a as f64 / n as f64, 100.0 * lo, 100.0 * hi));
        }
    }
    s
}

/// The draw of a run: with `common_equity` (the check of amendment 7) the other group is empty, so it is not fetched. The 001- group is the
/// same draw in both cases (each group has its own shuffle from the seed).
pub fn draw_for(points: &[Point], seed: u64, k: usize, common_equity: bool) -> [Vec<Point>; 2] {
    let mut d = draw(points, seed, k);
    if common_equity {
        d[0].clear();
    }
    d
}

/// One drawn point of the check of amendment 7: its classes (`None`: no document on disk).
pub struct CheckRow {
    pub point: Point,
    pub classes: Option<Vec<Class>>,
}

pub fn check_rows(store: &Path, drawn: &[Point]) -> Vec<CheckRow> {
    drawn.iter().map(|p| CheckRow { point: p.clone(), classes: read_gz_or_text(&doc_path(store, p)).map(|h| classes_of(&h)) }).collect()
}

/// The sentence that the design fixes for the page of the check.
pub const CHECK_SENTENCE: &str = "The check is on filers of 2021 to 2023; the rule applies to the cuts 2012 to 2015.";

/// The page of the check of amendment 7: the count, the share with its Wilson 95% interval, the decision (80% of the points with a
/// document, so 80 of 100), the fixed sentence, and the title and exchange of each class of each point.
pub fn page_common_equity(rows: &[CheckRow], seed: u64, k: usize, requests: usize, date: &str) -> String {
    let with_doc: Vec<&CheckRow> = rows.iter().filter(|r| r.classes.is_some()).collect();
    let n = with_doc.len();
    let named = with_doc.iter().filter(|r| r.classes.as_deref().is_some_and(names_common_equity)).count();
    let line = (n * 4).div_ceil(5); // 80% of n, rounded up: 80 of 100
    let mut s = format!(
        "# The check of amendment 7: the common equity named on the 10-K cover (group 001-)\n\nseed {seed}; K {k}; drawn {}; requests {requests}; date {date}; points without a document {}.\n\n",
        rows.len(),
        rows.len() - n
    );
    s.push_str("| points with a document | common equity named | not named | share named | Wilson 95% interval | line (80%) | rule 1 |\n|---:|---:|---:|---:|---|---:|---|\n");
    if n == 0 {
        s.push_str("| 0 | 0 | 0 | n/a | n/a | n/a | no decision |\n");
    } else {
        let (lo, hi) = wilson(named, n);
        let rule = if named >= line { "adopted" } else { "not adopted: option (a) applies" };
        s.push_str(&format!("| {n} | {named} | {} | {:.1}% | {:.1}% to {:.1}% | {line} | {rule} |\n", n - named, 100.0 * named as f64 / n as f64, 100.0 * lo, 100.0 * hi));
    }
    s.push_str(&format!("\n{CHECK_SENTENCE}\n\n"));
    s.push_str("## Each point\n\nA class counts by the title test of the design (amendment 7, \"The exact test of a title\"; `is_common_equity`): the first security word decides (an equity word: common, ordinary share, capital stock, beneficial interest, share(s), stock; unless \"common stock purchase\" or \"ordinary share purchase\"; \"depositary\": only with \"ordinary share\" or \"common\" and without \"preferred\" or \"preference\"; any other word or none: no). \"(no title)\": an exchange with no title in its context; \"-\": no exchange or NONE.\n\n");
    s.push_str("| CIK | f | accession | classes: title [exchange] (counts: c) | common equity named |\n|---|---|---|---|---|\n");
    for r in rows {
        let p = &r.point;
        let (cls, dec) = match &r.classes {
            None => ("no document".to_string(), "not counted"),
            Some(v) if v.is_empty() => ("no tag".to_string(), "no"),
            Some(v) => (
                v.iter()
                    .map(|c| {
                        let t = if c.title.is_empty() { "(no title)".to_string() } else { c.title.replace('|', "/") };
                        format!("{t} [{}]{}", c.exchange.as_deref().unwrap_or("-"), if is_common_equity(&c.title) { " (c)" } else { "" })
                    })
                    .collect::<Vec<_>>()
                    .join("; "),
                if names_common_equity(v) { "yes" } else { "no" },
            ),
        };
        s.push_str(&format!("| {} | {} | {} | {cls} | {dec} |\n", p.cik, p.f, p.accession));
    }
    s
}

pub struct Args {
    pub points: PathBuf,
    pub seed: u64,
    pub k: usize,
    pub store: PathBuf,
    pub dry_run: bool,
    pub out: Option<PathBuf>,
    pub max: usize,
    /// `--common-equity`: the check of amendment 7. Group 001- only (the other group is not drawn and not fetched), the common-equity
    /// rule (`names_common_equity`), and the page with the title and exchange of each point.
    pub common_equity: bool,
}

pub fn parse_args(rest: &[String]) -> Result<Args, String> {
    let (mut points, mut seed, mut k, mut store, mut dry_run, mut out, mut max) = (None, None, None, None, false, None, 400usize);
    let mut common_equity = false;
    let mut it = rest.iter();
    while let Some(x) = it.next() {
        let mut val = |n: &str| it.next().cloned().ok_or(format!("{n} needs a value"));
        match x.as_str() {
            "--points" => points = Some(PathBuf::from(val("--points")?)),
            "--seed" => seed = Some(val("--seed")?.parse().map_err(|e| format!("--seed: {e}"))?),
            "--per-group" => k = Some(val("--per-group")?.parse().map_err(|e| format!("--per-group: {e}"))?),
            "--store" => store = Some(PathBuf::from(val("--store")?)),
            "--out" => out = Some(PathBuf::from(val("--out")?)),
            "--max-requests" => max = val("--max-requests")?.parse().map_err(|e| format!("--max-requests: {e}"))?,
            "--dry-run" => dry_run = true,
            "--common-equity" => common_equity = true,
            o => return Err(format!("unknown option '{o}'; see fa universe --help")),
        }
    }
    Ok(Args {
        points: points.ok_or("--points FILE is needed")?,
        seed: seed.ok_or("--seed N is needed")?,
        k: k.ok_or("--per-group K is needed")?,
        store: store.ok_or("--store DIR is needed")?,
        dry_run,
        out,
        max,
        common_equity,
    })
}

/// Ask the documents that are not on disk. Returns the stats of the run.
pub fn fetch<F: super::universe_facts::Fetcher>(runner: &mut Runner<'_, F>, store: &Path, drawn: &[Vec<Point>; 2]) -> Result<(), String> {
    for p in drawn.iter().flatten() {
        if doc_path(store, p).is_file() || none_path(store, p).is_file() {
            continue;
        }
        let url = doc_url(p);
        match runner.ask(&url) {
            Answer::Body(b) => save_atomic(&doc_path(store, p), &gzip(&b)?)?,
            Answer::NotFound => save_atomic(&none_path(store, p), format!("{{\"status\":404,\"url\":\"{url}\",\"date\":\"{}\"}}\n", today()).as_bytes())?,
            Answer::Skip => {}
            Answer::Stop => return Ok(()),
        }
    }
    Ok(())
}

pub fn run(rest: &[String]) -> Result<i32, String> {
    let a = parse_args(rest)?;
    let text = std::fs::read_to_string(&a.points).map_err(|e| format!("{}: {e}", a.points.display()))?;
    let points = parse_points(&text)?;
    let drawn = draw_for(&points, a.seed, a.k, a.common_equity);
    let n_planned = planned(&a.store, &drawn);
    println!("points {} (group 001-: {}, other: {}); seed {}; K {}; drawn {} + {}", points.len(), points.iter().filter(|p| group_of(p) == 1).count(), points.iter().filter(|p| group_of(p) == 0).count(), a.seed, a.k, drawn[1].len(), drawn[0].len());
    println!("planned requests: {n_planned} (documents not on disk)");
    if a.dry_run {
        return Ok(0);
    }
    super::universe_cli::check_cap(n_planned, a.max, false)?;
    let mut requests = 0;
    let mut stopped = None;
    if n_planned > 0 {
        let mut client = SecFetcher(Client::sec(PAUSE)?);
        let mut runner = Runner::new(&mut client, Some(a.max), Duration::from_secs(BACKOFF_SECONDS));
        fetch(&mut runner, &a.store, &drawn)?;
        requests = runner.stats.made;
        stopped = runner.stats.stopped.clone();
    }
    let text = if a.common_equity {
        let rows = check_rows(&a.store, &drawn[1]);
        page_common_equity(&rows, a.seed, a.k, requests, &today())
    } else {
        page(&tabulate(&a.store, &drawn), a.seed, a.k, requests, &today())
    };
    print!("{text}");
    if let Some(out) = &a.out {
        super::universe_cli::save(out, text.as_bytes())?;
        println!("wrote {}", out.display());
    }
    if let Some(why) = stopped {
        println!("STOPPED: {why}. Run the same command again to resume.");
        return Ok(2);
    }
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::universe_facts::{Fail, Fetcher};

    fn pt(cik: u64, f: &str, fnum: &str) -> Point {
        Point { cik, start_year: 2020, f: f.into(), accession: format!("0000000{cik}-20-000001"), file_number: fnum.into(), doc: "a10k.htm".into() }
    }
    fn points() -> Vec<Point> {
        let mut v = Vec::new();
        for c in 1..=12u64 {
            v.push(pt(c, "2020-02-01", if c % 2 == 0 { "001-12345" } else { "000-12345" }));
        }
        v.push(pt(20, "2020-03-01", ""));
        v
    }

    struct Fake {
        log: Vec<String>,
        body: Vec<u8>,
    }
    impl Fetcher for Fake {
        fn get(&mut self, url: &str) -> Result<Vec<u8>, Fail> {
            self.log.push(url.to_string());
            Ok(self.body.clone())
        }
    }

    #[test]
    fn the_draw_is_the_same_for_two_file_orders() {
        let a = points();
        let mut b = a.clone();
        b.reverse();
        let (da, db) = (draw(&a, 7, 3), draw(&b, 7, 3));
        assert_eq!(da, db);
        assert_eq!((da[0].len(), da[1].len()), (3, 3));
        assert!(da[1].iter().all(|p| group_of(p) == 1) && da[0].iter().all(|p| group_of(p) == 0));
        assert_ne!(draw(&a, 8, 3), da);
        // K larger than the group: all of the group
        assert_eq!(draw(&a, 7, 100)[1].len(), 6);
        assert_eq!(draw(&a, 7, 100)[0].len(), 7);
    }

    #[test]
    fn the_tag_gives_the_exchange_and_no_tag_gives_none() {
        let with = r#"<html><ix:nonNumeric contextRef="c" name="dei:SecurityExchangeName" format="ixt-sec:exchnameen" id="f1"><span>NYSE</span></ix:nonNumeric></html>"#;
        assert_eq!(exchange_of(with).as_deref(), Some("NYSE"));
        assert_eq!(exchange_of("<html>New York Stock Exchange, no tag</html>"), None);
        let none = r#"<ix:nonNumeric name="dei:SecurityExchangeName">NONE</ix:nonNumeric>"#;
        assert_eq!(exchange_of(none), None);
        let empty = r#"<ix:nonNumeric name="dei:SecurityExchangeName"> </ix:nonNumeric>"#;
        assert_eq!(exchange_of(empty), None);
        // a first empty tag, then a second with a value
        let two = format!("{empty}{with}");
        assert_eq!(exchange_of(&two).as_deref(), Some("NYSE"));
        // the tag name in plain text is not a tag
        assert_eq!(exchange_of("see dei:SecurityExchangeName here"), None);
    }

    #[test]
    fn the_classes_pair_the_title_and_the_exchange_of_one_context() {
        let html = r#"<div><ix:nonNumeric contextRef="c1" name="dei:Security12bTitle" id="a">Common Stock, $0.01 par value</ix:nonNumeric>
<ix:nonNumeric name="dei:TradingSymbol" contextRef="c1">XYZ</ix:nonNumeric>
<ix:nonNumeric contextRef="c1" name="dei:SecurityExchangeName" format="ixt-sec:exchnameen"><span>NYSE</span></ix:nonNumeric>
<ix:nonNumeric contextRef='c2' name='dei:Security12bTitle'>5.25%&#160;Notes due&nbsp;2030</ix:nonNumeric>
<ix:nonNumeric contextRef='c2' name='dei:SecurityExchangeName'>NYSE</ix:nonNumeric>
<ix:nonNumeric contextRef="c3" name="dei:Security12bTitle">Warrants</ix:nonNumeric>
<ix:nonNumeric contextRef="c3" name="dei:SecurityExchangeName">NONE</ix:nonNumeric>
<ix:nonNumeric contextRef="c4" name="dei:SecurityExchangeName">NASDAQ</ix:nonNumeric>
<ix:nonNumeric contextRef="c1" name="dei:Security12bTitleX">not this one</ix:nonNumeric></div>"#;
        let c = classes_of(html);
        let want = |t: &str, e: Option<&str>| Class { title: t.to_string(), exchange: e.map(str::to_string) };
        assert_eq!(
            c,
            vec![want("Common Stock, $0.01 par value", Some("NYSE")), want("5.25% Notes due 2030", Some("NYSE")), want("Warrants", None), want("", Some("NASDAQ"))]
        );
        // the first named exchange of the document is unchanged
        assert_eq!(exchange_of(html).as_deref(), Some("NYSE"));
        assert!(classes_of("<html>no tags</html>").is_empty());
    }

    #[test]
    fn the_common_equity_rule_counts_common_stock_and_not_notes_or_a_missing_tag() {
        // the fixed-answer tests of the design text (amendment 7, "The exact test of a title")
        for t in [
            "$1.00 par value common stock",
            "common, $1.00 par value",
            "class a common",
            "evergy, inc. common stock",
            "american depositary shares, each representing two ordinary shares",
            "common stock and associated preferred stock purchase rights",
            "community bancorp common stock",
            "united rentals, inc. common stock",
        ] {
            assert!(is_common_equity(t), "{t}");
        }
        for t in [
            "common stock purchase warrants",
            "warrants to purchase common stock",
            "units, each consisting of one share of class a common stock and one-half of one warrant",
            "depositary shares, each representing 1/1000th of a share of 6.0% series a preferred stock",
            "5.25% senior notes due 2030",
            "none",
        ] {
            assert!(!is_common_equity(t), "{t}");
        }
        // more: case, entities, no-break space, plurals and whole words, the other words
        for t in ["Common Stock, $0.01 par value per share", "Class&#160;A Common&nbsp;Stock", "Class A Shares", "Ordinary Shares, nominal value", "Shares of beneficial interest", "Capital Stock", "Common Units"] {
            assert!(is_common_equity(t), "{t}");
        }
        for t in ["Series B Preferred Stock", "Rights", "7.00% Debentures due 2029", "4.5% Bonds due 2031", "Preference Shares", "Floating Rate Senior Notes due 2026", "", "N/A", "Guarantee"] {
            assert!(!is_common_equity(t), "{t}");
        }
        // the depositary rule: "common" with "preferred" does not count
        assert!(!is_common_equity("depositary shares, each representing 1/40th of a share of preferred stock convertible into common stock"));
        assert!(is_common_equity("depositary shares representing common shares"));
        // the known limit of the design: a company name that is one of the other words
        assert!(!is_common_equity("preferred bank common stock"));
        assert_eq!(normalise_title("  Class&#x41;&amp;B\u{a0}Common   STOCK "), "classa&b common stock");
        let cls = |t: &str, e: Option<&str>| Class { title: t.to_string(), exchange: e.map(str::to_string) };
        // a cover with only notes on an exchange: not named; common stock on an exchange: named; no tag: not named
        assert!(!names_common_equity(&[cls("5.25% Notes due 2030", Some("NYSE"))]));
        assert!(names_common_equity(&[cls("5.25% Notes due 2030", Some("NYSE")), cls("Common Stock", Some("NYSE"))]));
        assert!(!names_common_equity(&[cls("Common Stock", None)]));
        assert!(!names_common_equity(&[]));
        assert!(!names_common_equity(&classes_of("<html>no tag</html>")));
    }

    #[test]
    fn the_check_page_has_the_count_the_decision_the_sentence_and_each_title() {
        let p = |c: u64| pt(c, "2022-02-01", "001-1");
        let cls = |t: &str, e: Option<&str>| Class { title: t.to_string(), exchange: e.map(str::to_string) };
        let mut rows: Vec<CheckRow> = (0..80).map(|c| CheckRow { point: p(c), classes: Some(vec![cls("Common Stock", Some("NYSE"))]) }).collect();
        rows.extend((80..100).map(|c| CheckRow { point: p(c), classes: Some(vec![cls("4.5% Notes due 2031", Some("NYSE"))]) }));
        rows.push(CheckRow { point: p(100), classes: None });
        let text = page_common_equity(&rows, 17, 100, 101, "2026-12-03");
        assert!(text.contains("| 100 | 80 | 20 | 80.0% | 71.1% to 86.7% | 80 | adopted |"), "{text}");
        assert!(text.contains(CHECK_SENTENCE) && text.contains("seed 17") && text.contains("points without a document 1"));
        assert!(text.contains("| 4.5% Notes due 2031 [NYSE] | no |") && text.contains("| Common Stock [NYSE] (c) | yes |") && text.contains("| no document | not counted |"));
        // 79 of 100: not adopted
        rows[0].classes = Some(vec![]);
        let text = page_common_equity(&rows, 17, 100, 101, "2026-12-03");
        assert!(text.contains("| 100 | 79 | 21 | 79.0% |") && text.contains("| 80 | not adopted: option (a) applies |") && text.contains("| no tag | no |"), "{text}");
        // the option reads the 001- group only
        let a = parse_args(&["--points".into(), "p.csv".into(), "--seed".into(), "17".into(), "--per-group".into(), "100".into(), "--store".into(), "s".into(), "--common-equity".into()]).unwrap();
        assert!(a.common_equity);
        let both = draw_for(&points(), 17, 3, false);
        let only = draw_for(&points(), 17, 3, true);
        assert_eq!((both[0].len(), both[1].len(), only[0].len()), (3, 3, 0));
        assert_eq!(only[1], both[1]);
        let store = std::env::temp_dir().join(format!("fa-uexch-ce-{}", std::process::id()));
        assert_eq!(planned(&store, &only), 3);
    }

    #[test]
    fn a_document_on_disk_is_not_asked_again_and_the_table_has_fixed_counts() {
        let store = std::env::temp_dir().join(format!("fa-uexch-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&store);
        let drawn = draw(&points(), 7, 2);
        assert_eq!(planned(&store, &drawn), 4);
        let body = br#"<ix:nonNumeric name="dei:SecurityExchangeName">NASDAQ</ix:nonNumeric>"#.to_vec();
        let mut f = Fake { log: Vec::new(), body };
        let mut r = Runner::new(&mut f, None, Duration::ZERO);
        fetch(&mut r, &store, &drawn).unwrap();
        assert_eq!(f.log.len(), 4);
        assert!(f.log[0].starts_with("https://www.sec.gov/Archives/edgar/data/"));
        assert!(!f.log[0].contains("0000000") || !f.log[0].split('/').nth(7).unwrap_or("").contains('-'));
        let t = tabulate(&store, &drawn);
        assert_eq!(t.cells, [[2, 0], [2, 0]]);
        assert_eq!(planned(&store, &drawn), 0);
        let mut g = Fake { log: Vec::new(), body: Vec::new() };
        let mut r2 = Runner::new(&mut g, None, Duration::ZERO);
        fetch(&mut r2, &store, &drawn).unwrap();
        assert!(g.log.is_empty());
        let text = page(&t, 7, 2, 4, "2026-12-03");
        assert!(text.contains("| 001- | 2 | 0 | 2 | 100.0% |") && text.contains("seed 7"));
        // the page names the interval method
        assert!(text.contains("| Wilson 95% interval |"), "{text}");
        let _ = std::fs::remove_dir_all(&store);
    }

    #[test]
    fn the_points_file_is_parsed_and_the_header_checked() {
        let t = "cik,start_year,f,accession,file_number,primary_document\n5,2021,2021-02-01,0000000005-21-000009,001-1,x.htm\n6,2021,2021-02-02,0000000006-21-000009,,y.htm\n";
        let v = parse_points(t).unwrap();
        assert_eq!((v.len(), group_of(&v[0]), group_of(&v[1])), (2, 1, 0));
        assert!(parse_points("a,b\n1,2\n").is_err());
        let a = parse_args(&["--points".into(), "p.csv".into(), "--seed".into(), "7".into(), "--per-group".into(), "3".into(), "--store".into(), "s".into(), "--dry-run".into()]).unwrap();
        assert!(a.dry_run && a.seed == 7 && a.k == 3);
    }
}
