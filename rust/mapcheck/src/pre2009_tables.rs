//! The tables of the 10-K filings of fiscal years 2001 to 2008 (ticket T-20261130-m3-pre2009-sources, open part).
//!
//! `mapcheck pre2009 tfetch` gets the filings (the paced SEC client of `pre2009::Fetcher`, gzip files in the scratch
//! folder). `mapcheck pre2009 tables` reads "Selected Financial Data" and the consolidated statements, accepts a value
//! only when two filings of different fiscal years give the same number (section 1 of
//! `docs/research/sec-pre2009-tables.md`), and counts each value that it leaves out. `mapcheck pre2009 tdump` shows the
//! rows that the parser read; it refuses the test companies.

use crate::pre2009::{check_output_path, full_text_url, parse_filing_rows, parse_sample, FilingRow, Fetcher, SampleCompany};
use flate2::{read::GzDecoder, write::GzEncoder, Compression};
use regex::Regex;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// The companies on which the rules of the parser can be made (section 1 of the research page).
pub const DEVELOPMENT_CIKS: [&str; 6] = ["0000051143", "0000104599", "0000806085", "0000078003", "0000824169", "0000933136"];

pub const VARS: [&str; 7] = ["revenue", "net_income", "total_assets", "long_term_debt", "shares_diluted", "operating_cash_flow", "capex"];
const REVENUE: usize = 0;
const NET_INCOME: usize = 1;
const ASSETS: usize = 2;
const DEBT: usize = 3;
const SHARES: usize = 4;
const OCF: usize = 5;
const CAPEX: usize = 6;

/// A fiscal year of the question.
const YEARS: std::ops::RangeInclusive<i32> = 2001..=2008;

fn re(cell: &'static OnceLock<Regex>, pattern: &str) -> &'static Regex {
    cell.get_or_init(|| Regex::new(pattern).expect("pattern"))
}

macro_rules! regex {
    ($p:expr) => {{
        static C: OnceLock<Regex> = OnceLock::new();
        re(&C, $p)
    }};
}

// ---------------------------------------------------------------------------------------------- documents and lines

/// The text of a filing file: UTF-8, else the bytes of Windows-1252 (the dashes and quotes that old filings use).
pub fn decode(bytes: &[u8]) -> String {
    match std::str::from_utf8(bytes) {
        Ok(s) => s.to_string(),
        Err(_) => bytes
            .iter()
            .map(|&b| match b {
                0x91 | 0x92 => '\'',
                0x93 | 0x94 => '"',
                0x96 | 0x97 => '\u{2014}',
                b if b < 0x80 => b as char,
                0xA0 => ' ',
                b => b as char,
            })
            .collect(),
    }
}

/// The documents of a full submission text: (type, body).
pub fn documents(text: &str) -> Vec<(String, &str)> {
    let mut out = Vec::new();
    for piece in text.split("<DOCUMENT>").skip(1) {
        let kind = piece.split("<TYPE>").nth(1).and_then(|s| s.lines().next()).unwrap_or("").trim().to_uppercase();
        let body = piece.split("</DOCUMENT>").next().unwrap_or(piece);
        out.push((kind, body));
    }
    out
}

/// Is the document one that can hold the tables or the EX-27 schedule?
fn keeps(kind: &str) -> bool {
    kind.starts_with("10-K") || kind.starts_with("EX-13") || kind.starts_with("EX-27") || kind.starts_with("EX-99")
}

/// The part of a full submission that is kept on disk: the documents of `keeps`.
pub fn reduce(text: &str) -> String {
    let mut out = String::new();
    for (kind, body) in documents(text) {
        if keeps(&kind) {
            out.push_str("<DOCUMENT>");
            out.push_str(body);
            out.push_str("</DOCUMENT>\n");
        }
    }
    out
}

fn entities(s: &str) -> String {
    let s = s.replace("&nbsp;", " ").replace("&amp;", "&").replace("&mdash;", "\u{2014}").replace("&ndash;", "\u{2014}").replace("&#151;", "\u{2014}").replace("&#150;", "\u{2014}");
    regex!(r"&#(x?)([0-9a-fA-F]{1,5});|&[a-zA-Z]{2,7};")
        .replace_all(&s, |c: &regex::Captures| {
            let code = c.get(2).and_then(|m| u32::from_str_radix(m.as_str(), if &c[1] == "x" { 16 } else { 10 }).ok());
            match code {
                Some(160) => " ".to_string(),
                Some(150 | 151 | 8211 | 8212 | 8213 | 8722) => "\u{2014}".to_string(),
                Some(145 | 146 | 8216 | 8217) => "'".to_string(),
                Some(n) => char::from_u32(n).map(String::from).unwrap_or_default(),
                None => " ".to_string(),
            }
        })
        .into_owned()
}

/// The lines of one document. In an HTML document one table row is one line, with two spaces between cells; other text
/// breaks at paragraphs. In a text document a line of the file is a line.
pub fn lines_of(body: &str) -> Vec<String> {
    let html = regex!(r"(?i)<tr[\s>]").is_match(body);
    let mut out: Vec<String> = Vec::new();
    if !html {
        let no_tags = regex!(r"<[^<>\n]{0,200}>").replace_all(body, "");
        for l in entities(&no_tags).lines() {
            out.push(l.replace('\t', "    ").trim_end().to_string());
        }
        return out;
    }
    let body = regex!(r"(?is)<sup[^>]*>.{0,40}?</sup>").replace_all(body, "");
    let mut cur = String::new();
    let mut in_row = false;
    let mut last = 0;
    let flush = |cur: &mut String, out: &mut Vec<String>| {
        let line = entities(cur);
        let cells: Vec<String> = line.split('\u{1}').map(|c| c.split_whitespace().collect::<Vec<_>>().join(" ")).filter(|c| !c.is_empty()).collect();
        if !cells.is_empty() {
            out.push(cells.join("  "));
        }
        cur.clear();
    };
    for m in regex!(r"(?s)<(/?)([a-zA-Z][a-zA-Z0-9]*)[^<>]*>|<!--.*?-->").captures_iter(&body) {
        let all = m.get(0).unwrap();
        cur.push_str(&body[last..all.start()].replace(['\n', '\r'], " "));
        last = all.end();
        let close = m.get(1).is_some_and(|c| !c.as_str().is_empty());
        let Some(name) = m.get(2).map(|n| n.as_str().to_ascii_lowercase()) else { continue };
        match name.as_str() {
            "tr" => {
                flush(&mut cur, &mut out);
                in_row = !close;
            }
            "table" => {
                flush(&mut cur, &mut out);
                in_row = false;
            }
            "td" | "th" => cur.push('\u{1}'),
            "p" | "div" | "br" | "h1" | "h2" | "h3" | "h4" | "center" | "li" => {
                if in_row {
                    cur.push(' ');
                } else {
                    flush(&mut cur, &mut out);
                }
            }
            _ => {}
        }
    }
    cur.push_str(&body[last..].replace(['\n', '\r'], " "));
    flush(&mut cur, &mut out);
    out
}

// ---------------------------------------------------------------------------------------------- rows

/// One number of a row: the value as written (parentheses are negative), the decimals shown. A dash is `None`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Num {
    pub value: Option<f64>,
    pub decimals: u32,
}

fn parse_num(token: &str) -> Option<Num> {
    let t = token.trim_end_matches(['*', ',', ';']);
    if t == "\u{2014}" || t == "-" || t == "--" || t == "---" || t == "\u{2013}" || t == "\u{2014}\u{2014}" {
        return Some(Num { value: None, decimals: 0 });
    }
    let c = regex!(r"^(\()?-?((?:\d{1,3}(?:,\d{3})+|\d+)(?:\.\d+)?|\.\d+)(\))?$").captures(t)?;
    let digits = c[2].replace(',', "");
    let decimals = digits.split_once('.').map_or(0, |(_, d)| d.len() as u32);
    let mut v: f64 = digits.parse().ok()?;
    if c.get(1).is_some() || t.starts_with('-') {
        v = -v;
    }
    Some(Num { value: Some(v), decimals })
}

/// A line as a label and the numbers at its end.
pub fn split_row(line: &str) -> (String, Vec<Num>) {
    let s = regex!(r"\.(\s?\.){2,}|_{2,}|\$").replace_all(line, "  ");
    // "( 123 )" and "123  )" become "(123)": HTML puts the parentheses in their own cells.
    let s = regex!(r"\(\s+([\d.])").replace_all(&s, "($1");
    let s = regex!(r"(\d)\s+\)").replace_all(&s, "$1)");
    let tokens: Vec<&str> = s.split_whitespace().collect();
    let mut first = tokens.len();
    let mut nums: Vec<Num> = Vec::new();
    while first > 0 {
        let t = tokens[first - 1];
        match parse_num(t) {
            Some(n) => nums.push(n),
            None if t == "%" || t == ")" || t == "*" => {}
            None => break,
        }
        first -= 1;
    }
    nums.reverse();
    // the label keeps its spacing (the note column is after two spaces)
    let mut end = 0;
    for t in &tokens[..first] {
        end += s[end..].find(t).map_or(0, |p| p + t.len());
    }
    (s[..end].trim().to_string(), nums)
}

/// The fiscal years of a header line (the columns, left to right), or `None`.
pub fn header_years(line: &str) -> Option<Vec<i32>> {
    let s = regex!(r"\(\s*[0-9a-zA-Z]{1,2}\s*\)|\*").replace_all(line, " ");
    if s.len() > 260 {
        return None;
    }
    let found: Vec<(usize, usize, i32)> = regex!(r"\b(?:\d{1,2}/\d{1,2}/)?(19[89]\d|20[01]\d)\b|\b\d{1,2}/\d{1,2}/(\d\d)\b")
        .captures_iter(&s)
        .map(|c| {
            let m = c.get(0).unwrap();
            let y = match (c.get(1), c.get(2)) {
                (Some(y), _) => y.as_str().parse().unwrap(),
                (_, Some(y)) => {
                    let y: i32 = y.as_str().parse().unwrap();
                    if y > 50 {
                        1900 + y
                    } else {
                        2000 + y
                    }
                }
                _ => 0,
            };
            (m.start(), m.end(), y)
        })
        .collect();
    if found.len() < 2 {
        return None;
    }
    let step = found[1].2 - found[0].2;
    if step.abs() != 1 || found.windows(2).any(|w| w[1].2 - w[0].2 != step) {
        return None;
    }
    // Words between two years: only the words of a date header.
    let allowed = regex!(r"(?i)january|february|march|april|may|june|july|august|september|october|november|december|jan|feb|mar|apr|jun|jul|aug|sept?|oct|nov|dec|fiscal|restated|\d{1,2}|[\s,.$|:/%-]");
    let between_ok = found.windows(2).all(|w| allowed.replace_all(&s[w[0].1..w[1].0], "").len() <= 2);
    let after = allowed.replace_all(&s[found.last().unwrap().1..], "");
    if !between_ok || after.len() > 2 {
        return None;
    }
    Some(found.iter().map(|f| f.2).collect())
}

// ---------------------------------------------------------------------------------------------- tables

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Class {
    Income,
    Balance,
    CashFlow,
    Selected,
}

/// The title of a statement or of the selected financial data in a short line.
fn title_class(line: &str) -> Option<Class> {
    let l = line.to_lowercase();
    let l = l.split_whitespace().collect::<Vec<_>>().join(" ");
    if l.len() > 130 || l.contains("notes to") || l.contains("see ") || l.contains("accompanying") {
        return None;
    }
    if regex!(r"selected (consolidated )?(historical )?(financial|consolidated) (data|information)|selected financial and operating data|(five|six|ten|eleven)[- ]year (consolidated )?(financial |selected )?(summary|comparison|review|data)|(financial|selected) (summary|data).{0,20}(five|six|ten|eleven)[- ]year").is_match(&l) {
        return Some(Class::Selected);
    }
    if regex!(r"statements? of (consolidated )?cash flows?|cash flows? statements?|consolidated cash flows").is_match(&l) {
        return Some(Class::CashFlow);
    }
    if regex!(r"balance sheets?|statements? of (consolidated )?financial (condition|position)").is_match(&l) && !l.contains("off-balance") && !l.contains("off balance") {
        return Some(Class::Balance);
    }
    if regex!(r"statements? of (consolidated )?(earnings|income|operations)\b|consolidated (earnings|income|operations) statements?|consolidated statements? of").is_match(&l) && !regex!(r"equity|comprehensive income$|changes in").is_match(&l) {
        return Some(Class::Income);
    }
    None
}

/// Words of a title that show a table that is not the consolidated one.
fn refused_title(line: &str) -> bool {
    let l = line.to_lowercase();
    l.len() <= 160 && regex!(r"parent (company|only)|\(parent\)|holding company only|registrant|condensed|consolidating|guarantor|pro forma|quarterly|segment|supplemental|schedule i\b").is_match(&l)
}

/// The unit that a line names for money: 1e3, 1e6 or 1e9.
fn money_unit(line: &str) -> Option<f64> {
    let c = regex!(r"(?i)(?:\bin|\bin\s+u\.?s\.?|\$|\bdollars?|\bamounts?)\s*(?:in\s+)?(thousands?|millions?|billions?)\b|\b(thousands?|millions?|billions?)\s+of\s+(?:u\.?\s?s\.?\s+)?dollars|\(\s*\$?\s*(000)'?s?\b|\b(000)'?s?\s+omitted|\(\s*(thousands|millions|billions)\b").captures(line)?;
    let word = c.iter().skip(1).flatten().next()?.as_str().to_lowercase();
    Some(match word.as_str() {
        "million" | "millions" => 1e6,
        "billion" | "billions" => 1e9,
        _ => 1e3,
    })
}

/// The unit that a line names for share counts.
fn share_unit(line: &str) -> Option<f64> {
    let c = regex!(r"(?i)shares?\s+(?:data\s+)?(?:are\s+)?(?:in\s+)(thousands|millions)|(thousands|millions)\s+of\s+shares|shares\s*\(\s*(?:in\s+)?(thousands|millions)\s*\)").captures(line)?;
    let word = c.iter().skip(1).flatten().next()?.as_str().to_lowercase();
    Some(if word == "millions" { 1e6 } else { 1e3 })
}

/// One row of a table with the values of its columns.
#[derive(Debug, Clone)]
pub struct Row {
    pub label: String,
    /// The last row before it that had a label and no number (a section head).
    pub section: String,
    /// The label joined to the label-only line directly before it (a label over two lines).
    pub joined: Option<String>,
    pub values: Vec<Num>,
}

#[derive(Debug, Clone)]
pub struct Table {
    pub class: Class,
    pub line: usize,
    pub years: Vec<i32>,
    /// The title says "consolidated".
    pub consolidated: bool,
    /// The money unit, if the table or its title names one.
    pub unit: Option<f64>,
    pub share_unit: Option<f64>,
    pub rows: Vec<Row>,
}

/// The last table with a title: its end line, class, "consolidated", years and unit.
type LastTable = (usize, Class, bool, Vec<i32>, Option<f64>);

/// The tables of one document that have a year header and the title of a statement or of the selected data.
pub fn tables(lines: &[String]) -> Vec<Table> {
    let split: Vec<(String, Vec<Num>)> = lines.iter().map(|l| split_row(l)).collect();
    let heads: Vec<Option<Vec<i32>>> = lines.iter().map(|l| header_years(l)).collect();
    let prose = |l: &str| l.split_whitespace().count() > 14 && split_row(l).1.len() < 2 && (l.len() > 250 || l.len() > 90 && l.trim_end().ends_with('.'));
    let mut out: Vec<Table> = Vec::new();
    let mut last: Option<LastTable> = None;
    let mut i = 0;
    while i < lines.len() {
        let Some(years) = heads[i].clone() else {
            i += 1;
            continue;
        };
        // The title: the nearest title line above (at most 25 lines with text, not beyond the rows of another table),
        // else a title in the first lines under the header.
        let mut class = None;
        let mut title_at = i;
        let mut seen = 0;
        let mut data_rows = 0;
        let mut j = i + 1;
        while j > 0 && seen < 25 && data_rows < 3 {
            j -= 1;
            if lines[j].trim().is_empty() {
                continue;
            }
            seen += 1;
            if j != i && split[j].1.len() >= 2 && heads[j].is_none() {
                data_rows += 1;
            }
            if let Some(c) = title_class(&lines[j]) {
                class = Some(c);
                title_at = j;
                break;
            }
        }
        if class.is_none() {
            if let Some(c) = lines.iter().skip(i + 1).take(3).find_map(|l| title_class(l)) {
                class = Some(c);
            }
        }
        let mut consolidated = lines[title_at].to_lowercase().contains("consolidated");
        let mut untitled = class.is_none();
        let refused = (title_at.saturating_sub(3)..(i + 3).min(lines.len())).any(|k| refused_title(&lines[k]));
        // the selected data give four or more years; a shorter table under such a title is another table
        // a header that repeats the years directly after a table is a part of that table ("At end of year: ...")
        let mut inherited = None;
        if untitled {
            if let Some((end, c, cons, y, u)) = &last {
                if *y == years && i <= end + 3 {
                    class = Some(*c);
                    consolidated = *cons;
                    inherited = *u;
                    untitled = false;
                }
            }
        }
        // a table of five or more years with no title is the selected data, if it has net income and total assets
        let class = class.or((years.len() >= 5).then_some(Class::Selected));
        let Some(class) = class.filter(|c| !refused && (*c != Class::Selected || years.len() >= 4)) else {
            i += 1;
            continue;
        };
        // The units: from the title down to a few lines under the header, else the nearest phrase above.
        let near = title_at.saturating_sub(3)..(i + 8).min(lines.len());
        let unit = inherited.or_else(|| near.clone().find_map(|k| money_unit(&lines[k]))).or_else(|| (i.saturating_sub(40)..i).rev().find_map(|k| money_unit(&lines[k])));
        let sunit = near.clone().find_map(|k| share_unit(&lines[k]));
        let mut rows = Vec::new();
        let mut section = String::new();
        let mut pending = String::new();
        let mut since_data = 0;
        let mut k = i + 1;
        while k < lines.len() && k < i + 220 && since_data < 25 {
            let l = &lines[k];
            let low = l.to_lowercase();
            if heads[k].is_some() || low.contains("see notes") || low.contains("see accompanying") || low.contains("accompanying notes") || prose(l) {
                break;
            }
            // (the selected data have statement names as heads inside the table)
            if class != Class::Selected && title_class(l).is_some_and(|c| c != class) && split[k].1.is_empty() {
                break;
            }
            // a block of percentages of sales has the labels of the amounts
            if split[k].1.is_empty() && (low.contains("percentages") || low.contains("% of")) {
                break;
            }
            // quarterly data after the annual columns have the same number of columns
            if split[k].1.is_empty() && low.contains("quarter") || low.contains("1st qtr") || low.contains("first quarter") {
                break;
            }
            let (label, nums) = &split[k];
            k += 1;
            if l.trim().is_empty() {
                continue;
            }
            since_data += 1;
            if nums.is_empty() {
                if !label.is_empty() {
                    // a label can run over two lines; keep both readings
                    section = label.clone();
                    pending = label.clone();
                }
                continue;
            }
            since_data = 0;
            let joined = (!pending.is_empty()).then(|| format!("{pending} {label}"));
            pending.clear();
            rows.push(Row { label: label.clone(), section: section.clone(), joined, values: nums.clone() });
        }
        last = Some((k, class, consolidated, years.clone(), unit));
        let has = |v| rows.iter().any(|r| classify(r).is_some_and(|c| c.0 == v));
        if !untitled || class != Class::Selected || (has(NET_INCOME) && has(ASSETS)) {
            out.push(Table { class, line: i, years, consolidated, unit, share_unit: sunit, rows });
        }
        i += 1;
    }
    out
}

// ---------------------------------------------------------------------------------------------- labels

/// A label in lower case without footnote marks, leaders and the final colon.
pub fn clean_label(label: &str) -> String {
    // the note column: single capital letters ("K & L") after two spaces
    let label = regex!(r"\s{2,}[A-Z](?:(?: ?[&,] ?| and )[A-Z])*$").replace(label, "");
    let s = label.to_lowercase().replace('\u{2019}', "'");
    let s = regex!(r"\[[^\]]*\]").replace_all(&s, " ");
    let s = regex!(r"\((?:note|notes)\b[^)]*\)|\(\s*[0-9a-z]{1,2}\s*\)|\*|\bnote [a-z0-9]{1,3}$").replace_all(&s, " ");
    let s = regex!(r"\s*[-\u{2014}]+\s*").replace_all(&s, "-");
    s.split_whitespace().collect::<Vec<_>>().join(" ").trim_end_matches([':', '.', ',', '-', ' ']).to_string()
}

/// The variable of a row, with the rank of the label (0 is the best).
fn classify(row: &Row) -> Option<(usize, u8)> {
    let sec = clean_label(&row.section);
    classify_label(&clean_label(&row.label), &sec).or_else(|| classify_label(&clean_label(row.joined.as_deref()?), &sec))
}

fn classify_label(l: &str, sec: &str) -> Option<(usize, u8)> {
    let v = |i, r| Some((i, r));
    if regex!(r"^(total )(consolidated )?(net )?(revenues?|sales)$|^total (net )?revenues?, net of interest expense$|^total (net )?(sales|revenues?) and (other )?(operating )?(revenues?|income|sales)$|^total (net )?revenues? and other income$").is_match(l) {
        return v(REVENUE, 0);
    }
    if regex!(r"^(consolidated )?(net )?(revenues?|sales)$|^(net )?(sales|revenues?) and (other )?(operating )?(revenues?|sales)$|^revenues?, net( of interest expense)?$|^net sales and operating revenues$|^operating revenues$").is_match(l) {
        return v(REVENUE, 1);
    }
    if regex!(r"^net (income|earnings|loss|\(loss\))( ?\((loss|earnings|income)\))?$|^net (income|earnings) ?/ ?\(loss\)$|^net (loss|\(loss\)) (income|earnings)$").is_match(l) {
        return v(NET_INCOME, 0);
    }
    if regex!(r"^(consolidated )?total (consolidated )?assets$").is_match(l) || l == "assets, total" {
        return v(ASSETS, 0);
    }
    // the selected data of a bank name total assets "Assets"
    if l == "assets" {
        return v(ASSETS, 1);
    }
    if regex!(r"^(total )?long-term (debt|borrowings)(, net)?$|^(total )?long-term (debt|borrowings),? ?(net of|excluding|less|exclusive of)( the)? (current|amounts due within one)( portion| maturities| installments| year)?( of [a-z- ]+)?$|^long-term (debt|borrowings) and capital (lease )?(obligations|leases)(,? ?(net of|excluding|less) current (portion|maturities|installments))?$").is_match(l) {
        return v(DEBT, 0);
    }
    if regex!(r"^(net )?cash (and cash equivalents )?(flows? )?(provided|used|generated|from|\([a-z ]+\))[a-z()/ ]{0,40}\boperati(ng|ons)( activities)?$|^cash flows? from operati(ng activities|ons)$|^net cash (flows? )?(from|used in|provided by) operating activities$|^net cash from operations$").is_match(l) && !l.contains("continuing") && !l.contains("before") && !l.contains("invest") && !l.contains("financ") && !l.contains("discontinued") {
        return v(OCF, 0);
    }
    if regex!(r"^(net )?cash (flows? )?(provided|used|from|\([a-z ]+\))[a-z()/ ]{0,40}\boperating activities (of|from) continuing operations$|^(net )?cash (provided|used)[a-z()/ ]{0,30}continuing operati(ng activities|ons)$").is_match(l) && !l.contains("invest") && !l.contains("financ") {
        return v(OCF, 1);
    }
    if regex!(r"^capital (expenditures|spending|additions)( for (property|plant)[a-z, ]*)?(, net)?$|^(purchases?|acquisitions?) of (property|plant|premises|land, buildings)[a-z,& -]{0,45}$|^(additions|expenditures) (to|for) (property|plant|premises)[a-z,& -]{0,45}$|^payments for plant[a-z, ]{0,45}$|^(property|plant)(,| and| &)[a-z,& ]{0,30}(additions|expenditures|purchases)$").is_match(l) && !l.contains("proceeds") {
        return v(CAPEX, 0);
    }
    let shares_words = regex!(r"shares|share base|average number");
    let per_share = regex!(r"per (common )?share|earnings per|\beps\b|income per|loss per");
    let diluted = regex!(r"dilut");
    if diluted.is_match(l) && !regex!(r"basic|anti|effect|impact|securities|option").is_match(l) && !per_share.is_match(l) && shares_words.is_match(l) {
        return v(SHARES, 0);
    }
    if regex!(r"^(diluted|assuming (full )?dilution|on a diluted basis)$").is_match(l) && shares_words.is_match(sec) && !regex!(r"^(net )?(earnings|income|loss)").is_match(sec) {
        return v(SHARES, 1);
    }
    None
}

/// Is the row the diluted earnings per share?
fn is_diluted_eps(row: &Row) -> bool {
    let l = clean_label(&row.label);
    let sec = clean_label(&row.section);
    let per = regex!(r"per (common )?share|earnings per|\beps\b|income per|loss per");
    let both = format!("{sec} {l}");
    per.is_match(&both) && both.contains("dilut") && !l.contains("shares") && !l.contains("basic") && row.values.iter().all(|v| v.value.is_none_or(|x| x.abs() < 100.0))
}

// ---------------------------------------------------------------------------------------------- values of one filing

/// One value of one filing: the number in base units and its resolution (one step of the last digit shown).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Value1 {
    pub value: f64,
    pub step: f64,
}

/// Two values are the same number within the rounding of the two tables.
pub fn same(a: Value1, b: Value1) -> bool {
    (a.value - b.value).abs() <= (a.step + b.step) / 2.0 * 1.000001
}

/// Why a filing gives no value for a variable and a year, although it has a row for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Skip {
    NoUnit,
    Columns,
    Conflict,
}

#[derive(Debug, Default)]
pub struct FilingValues {
    pub values: BTreeMap<(usize, i32), Value1>,
    pub skipped: BTreeMap<(usize, i32), Skip>,
}

fn class_of(var: usize, class: Class) -> bool {
    class == Class::Selected
        || match var {
            REVENUE | NET_INCOME | SHARES => class == Class::Income,
            ASSETS | DEBT => class == Class::Balance,
            _ => class == Class::CashFlow,
        }
}

/// The last `n` numbers of a row. The numbers before them must be footnote marks (a small integer, no decimals).
fn columns(values: &[Num], n: usize) -> Option<Vec<Num>> {
    if values.len() < n {
        return None;
    }
    // a common-size statement: each amount is followed by its percent of sales
    if values.len() == 2 * n && n >= 2 && values.iter().skip(1).step_by(2).all(|p| p.value.is_none_or(|v| p.decimals == 1 && v.abs() <= 200.0)) && values.iter().step_by(2).all(|a| a.decimals == 0) {
        return Some(values.iter().copied().step_by(2).collect());
    }
    let (extra, cols) = values.split_at(values.len() - n);
    extra.iter().all(|x| x.decimals == 0 && x.value.is_some_and(|v| v.abs() <= 30.0)).then(|| cols.to_vec())
}

/// (variable, fiscal year) -> (tier of the table, rank of the label) -> numbers.
type Candidates = BTreeMap<(usize, i32), BTreeMap<(u8, u8), Vec<Value1>>>;

/// The truth of (variable, fiscal year): the value and the name of its source.
type Truth = BTreeMap<(usize, i32), (f64, &'static str)>;

/// Get one file of the scratch folder by address and name.
type Fetch<'a> = dyn FnMut(&str, &str) -> Result<Vec<u8>, String> + 'a;

/// The values of one filing from the tables of its documents. A statement comes before the selected data. Two
/// different numbers of the same class and label rank give no value.
pub fn filing_values(all: &[Table]) -> FilingValues {
    // (var, year) -> (tier, rank) -> values; tier 0 a consolidated statement, 1 another statement, 2 the selected data
    let mut cands: Candidates = BTreeMap::new();
    let mut fails: BTreeMap<(usize, i32), Skip> = BTreeMap::new();
    for t in all {
        let tier: u8 = if t.class == Class::Selected { 2 } else { u8::from(!t.consolidated) };
        for row in &t.rows {
            let Some((var, rank)) = classify(row) else { continue };
            // "Assets" alone is the total only in the selected data; a statement uses it as a head or for a part
            if !class_of(var, t.class) || (var == ASSETS && rank == 1 && t.class != Class::Selected) {
                continue;
            }
            let Some(cols) = columns(&row.values, t.years.len()) else {
                for y in &t.years {
                    fails.insert((var, *y), Skip::Columns);
                }
                continue;
            };
            let eps = t.rows.iter().find(|r| is_diluted_eps(r)).and_then(|r| columns(&r.values, t.years.len()));
            let income = t.rows.iter().find(|r| classify(r).is_some_and(|c| c.0 == NET_INCOME)).and_then(|r| columns(&r.values, t.years.len()));
            for (k, y) in t.years.iter().enumerate() {
                let Some(x) = cols[k].value else { continue };
                // two decimals and a small number in a money row: an amount for each share, not the amount
                if var != SHARES && cols[k].decimals == 2 && x.abs() < 100.0 {
                    continue;
                }
                let unit = if var == SHARES {
                    let by_eps = match (eps.as_ref(), income.as_ref(), t.unit) {
                        (Some(e), Some(n), Some(u)) => match (e[k].value, n[k].value) {
                            (Some(e), Some(n)) if e != 0.0 && x != 0.0 => {
                                [1.0, 1e3, 1e6].into_iter().find(|s| ((n * u) / (x * s) / e - 1.0).abs() < 0.12)
                            }
                            _ => None,
                        },
                        _ => None,
                    };
                    // eight digits or more are a count of single shares
                    by_eps.or((x.abs() >= 5e7).then_some(1.0)).or_else(|| share_unit(&row.label).or_else(|| share_unit(&row.section))).or(t.share_unit)
                } else {
                    t.unit
                };
                let Some(unit) = unit else {
                    fails.entry((var, *y)).or_insert(Skip::NoUnit);
                    continue;
                };
                let mut value = x * unit;
                if var == CAPEX {
                    value = value.abs();
                }
                // "Net loss" with no sign in any column: the amounts are losses
                if var == NET_INCOME && clean_label(&row.label) == "net loss" && cols.iter().all(|c| c.value.is_none_or(|v| v > 0.0)) {
                    value = -value;
                }
                if var == OCF && value > 0.0 {
                    let l = clean_label(&row.label);
                    if l.contains("used") && !l.contains("provided") && !l.contains("from") {
                        value = -value;
                    }
                }
                // revenue, assets, debt and shares are not negative: a negative number is a change or another row
                if matches!(var, REVENUE | ASSETS | DEBT | SHARES) && value < 0.0 {
                    continue;
                }
                // a value of 1 or 2 digits in the unit of the table is a footnote or a ratio, not an amount
                if var != DEBT && x.abs() < 10.0 && cols[k].decimals == 0 {
                    continue;
                }
                let step = unit * 10f64.powi(-(cols[k].decimals as i32));
                cands.entry((var, *y)).or_default().entry((tier, rank)).or_default().push(Value1 { value, step });
            }
        }
    }
    let mut out = FilingValues::default();
    for (key, by_class) in cands {
        let best = by_class.into_iter().next().map(|(_, v)| v).unwrap_or_default();
        let Some(first) = best.first().copied() else { continue };
        if best.iter().all(|v| same(*v, first)) {
            let finest = best.iter().copied().min_by(|a, b| a.step.total_cmp(&b.step)).unwrap_or(first);
            out.values.insert(key, finest);
        } else {
            out.skipped.insert(key, Skip::Conflict);
        }
    }
    for (key, why) in fails {
        if !out.values.contains_key(&key) {
            out.skipped.entry(key).or_insert(why);
        }
    }
    out
}

/// The lines of each document of a filing that can hold a table, in one list; an empty line between documents.
/// An exhibit 99 often holds the statements of a subsidiary or of a plan: it is read only when the report and the
/// exhibit 13 have no balance sheet.
fn filing_lines(text: &str) -> Vec<String> {
    let lines = |exhibit99: bool| {
        let mut out = Vec::new();
        for (kind, body) in documents(text) {
            if keeps(&kind) && !kind.starts_with("EX-27") && kind.starts_with("EX-99") == exhibit99 {
                out.extend(lines_of(body));
                out.push(String::new());
            }
        }
        out
    };
    let mut out = lines(false);
    if !tables(&out).iter().any(|t| t.class == Class::Balance) {
        out.extend(lines(true));
    }
    out
}

/// The tables of a full submission text (or of the reduced file).
pub fn parse_filing_text(text: &str) -> Vec<Table> {
    tables(&filing_lines(text))
}

// ---------------------------------------------------------------------------------------------- the two-filing rule

/// The state of one (variable, fiscal year) of one company.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd, Eq, Ord)]
pub enum Reason {
    Accepted,
    /// Two filings give different numbers (a restatement or a parse fault).
    Changed,
    /// One filing only gives the number.
    OneFiling,
    /// No filing gives a number; the reasons of `Skip` come first.
    Conflict,
    NoUnit,
    Columns,
    NotFound,
}

/// The rule of section 1: each filing (one for each fiscal year of report) that has the number must give the same one,
/// and two or more must have it.
pub fn decide(filings: &[FilingValues], var: usize, year: i32) -> (Reason, Option<f64>) {
    let got: Vec<Value1> = filings.iter().filter_map(|f| f.values.get(&(var, year)).copied()).collect();
    if let Some(first) = got.first() {
        if got.iter().any(|a| got.iter().any(|b| !same(*a, *b))) {
            return (Reason::Changed, None);
        }
        if got.len() < 2 {
            return (Reason::OneFiling, None);
        }
        let finest = got.iter().copied().min_by(|a, b| a.step.total_cmp(&b.step)).unwrap_or(*first);
        return (Reason::Accepted, Some(finest.value));
    }
    let why = filings.iter().filter_map(|f| f.skipped.get(&(var, year))).min();
    let r = match why {
        Some(Skip::Conflict) => Reason::Conflict,
        Some(Skip::NoUnit) => Reason::NoUnit,
        Some(Skip::Columns) => Reason::Columns,
        None => Reason::NotFound,
    };
    (r, None)
}

// ---------------------------------------------------------------------------------------------- filings of a company

/// The fiscal year of a period end: its year; an end in the first week of January belongs to the year before.
pub fn fiscal_year_of_end(end: &str) -> Option<i32> {
    let y: i32 = end.get(0..4)?.parse().ok()?;
    let early = end.get(5..7) == Some("01") && end.get(8..10).is_some_and(|d| d <= "07");
    Some(if early { y - 1 } else { y })
}

/// The fiscal year of a 10-K: from the report date, else from the filing date (January to June: the year before).
pub fn filing_year(r: &FilingRow) -> i32 {
    if let Some(y) = fiscal_year_of_end(&r.report_date) {
        return y;
    }
    let y: i32 = r.filing_date.get(0..4).and_then(|y| y.parse().ok()).unwrap_or(0);
    if r.filing_date.get(5..7).is_some_and(|m| m <= "06") {
        y - 1
    } else {
        y
    }
}

/// One 10-K for each fiscal year (the first one filed; an amendment is not a new source).
pub fn annual_by_year(rows: &[FilingRow]) -> BTreeMap<i32, FilingRow> {
    let mut sorted: Vec<&FilingRow> = rows.iter().filter(|r| matches!(r.form.as_str(), "10-K" | "10-K405" | "10-KT")).collect();
    sorted.sort_by(|a, b| a.filing_date.cmp(&b.filing_date));
    let mut out = BTreeMap::new();
    for r in sorted {
        out.entry(filing_year(r)).or_insert_with(|| r.clone());
    }
    out
}

/// The fiscal years of the 10-K filings to read for tables: 2002, 2003, 2005, 2006, 2008 and 2009, and more where the
/// company has a gap, so that each year 2001 to 2008 is in two filings if the company filed them.
pub fn table_years(have: &BTreeSet<i32>) -> BTreeSet<i32> {
    let mut chosen: BTreeSet<i32> = [2002, 2003, 2005, 2006, 2008, 2009].into_iter().filter(|y| have.contains(y)).collect();
    for y in YEARS {
        let window = y..=y + 2;
        for cand in window.clone().rev() {
            if chosen.iter().filter(|c| window.contains(*c)).count() >= 2 {
                break;
            }
            if have.contains(&cand) {
                chosen.insert(cand);
            }
        }
    }
    chosen
}

/// The rows of the company-browse Atom feed of EDGAR (one request for all 10-K filings of a company with many pages).
pub fn parse_atom(text: &str) -> Vec<FilingRow> {
    let field = |block: &str, name: &str| block.split(&format!("<{name}>")).nth(1).and_then(|s| s.split('<').next()).unwrap_or("").trim().to_string();
    text.split("<entry")
        .skip(1)
        .map(|b| FilingRow {
            accession: {
                let a = field(b, "accession-number");
                if a.is_empty() {
                    field(b, "accession-nunber")
                } else {
                    a
                }
            },
            form: field(b, "filing-type"),
            filing_date: field(b, "filing-date"),
            report_date: String::new(),
            primary_document: String::new(),
        })
        .filter(|r| !r.accession.is_empty())
        .collect()
}

/// The filing list from the files of the scratch folder; `fetch` gets a file that is not there.
fn filing_rows(cik: &str, fetch: &mut Fetch) -> Result<Vec<FilingRow>, String> {
    let main = fetch(&format!("https://data.sec.gov/submissions/CIK{cik}.json"), &format!("{cik}/submissions.json"))?;
    let json: Value = serde_json::from_slice(&main).map_err(|e| format!("CIK{cik}: {e}"))?;
    let mut rows = parse_filing_rows(&json);
    let pages: Vec<String> = json
        .pointer("/filings/files")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter(|f| f["filingTo"].as_str().unwrap_or("9999") >= "2000-01-01" && f["filingFrom"].as_str().unwrap_or("") <= "2010-12-31")
                .filter_map(|f| f["name"].as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default();
    if pages.len() > 3 {
        let url = format!("https://www.sec.gov/cgi-bin/browse-edgar?action=getcompany&CIK={cik}&type=10-K&dateb=20111231&owner=include&count=100&output=atom");
        let atom = fetch(&url, &format!("{cik}/browse_10k.xml"))?;
        rows.extend(parse_atom(&decode(&atom)));
    } else {
        for page in pages {
            let body = fetch(&format!("https://data.sec.gov/submissions/{page}"), &format!("{cik}/{page}"))?;
            let pj: Value = serde_json::from_slice(&body).map_err(|e| format!("{page}: {e}"))?;
            rows.extend(parse_filing_rows(&pj));
        }
    }
    Ok(rows)
}

fn read_cached(dir: &Path) -> impl FnMut(&str, &str) -> Result<Vec<u8>, String> + '_ {
    |_url, rel| fs::read(dir.join(rel)).map_err(|e| format!("{rel}: {e} (run tfetch first)"))
}

fn filing_path(dir: &Path, cik: &str, r: &FilingRow) -> PathBuf {
    dir.join(cik).join("tables").join(format!("{}_{}.txt.gz", r.filing_date, r.accession))
}

fn read_gz(path: &Path) -> Result<String, String> {
    let mut bytes = Vec::new();
    GzDecoder::new(fs::File::open(path).map_err(|e| format!("{}: {e}", path.display()))?).read_to_end(&mut bytes).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(decode(&bytes))
}

/// The requests of the run so far, from the request log of the folder.
fn requests_so_far(dir: &Path) -> usize {
    fs::read_to_string(dir.join("requests.log")).map(|s| s.lines().filter(|l| !l.is_empty()).count()).unwrap_or(0)
}

/// The most requests of the whole work (all runs on one folder).
const TOTAL_CAP: usize = 350;

fn fetch_command(dir: &Path, companies: &[SampleCompany], lists_only: bool, max: usize) -> Result<bool, String> {
    let used = requests_so_far(dir);
    let cap = max.min(TOTAL_CAP.saturating_sub(used));
    println!("requests in the log: {used}; cap of this run: {cap}");
    let mut fetcher = Fetcher::new(dir, 2.0)?;
    fetcher.set_cap(cap as u32);
    'companies: for co in companies {
        let rows = match filing_rows(&co.cik, &mut |url, rel| fetcher.get_cached(url, rel)) {
            Ok(r) => r,
            Err(e) => {
                eprintln!("{} {}: {e}", co.cik, co.name);
                if fetcher.stopped.is_some() {
                    break;
                }
                continue;
            }
        };
        let annual = annual_by_year(&rows);
        let have: BTreeSet<i32> = annual.keys().copied().collect();
        let mut years = table_years(&have);
        // FY1999 and FY2000: the EX-27 schedules that are the truth for those years.
        years.extend([1999, 2000].into_iter().filter(|y| have.contains(y)));
        println!("{} {}: 10-K fiscal years {:?}, read {:?}", co.cik, co.name, have, years);
        if lists_only {
            continue;
        }
        for y in years {
            let r = &annual[&y];
            let path = filing_path(dir, &co.cik, r);
            if path.exists() {
                continue;
            }
            // The full file is reduced and compressed; the raw answer is removed.
            let raw = format!("{}/raw.tmp", co.cik);
            let _ = fs::remove_file(dir.join(&raw));
            match fetcher.get_cached(&full_text_url(&co.cik, &r.accession), &raw) {
                Ok(bytes) => {
                    let kept = reduce(&decode(&bytes));
                    fs::create_dir_all(path.parent().unwrap()).map_err(|e| e.to_string())?;
                    let mut gz = GzEncoder::new(Vec::new(), Compression::best());
                    gz.write_all(kept.as_bytes()).map_err(|e| e.to_string())?;
                    fs::write(&path, gz.finish().map_err(|e| e.to_string())?).map_err(|e| format!("{}: {e}", path.display()))?;
                    let _ = fs::remove_file(dir.join(&raw));
                }
                Err(e) => eprintln!("{} {}: {e}", co.name, r.accession),
            }
            if fetcher.stopped.is_some() {
                break 'companies;
            }
        }
    }
    println!("requests in this run {} bytes {} seconds {:.1}; in the log {}", fetcher.requests, fetcher.bytes, fetcher.seconds(), requests_so_far(dir));
    if let Some(s) = &fetcher.stopped {
        println!("STOPPED: {s}");
    }
    Ok(fetcher.stopped.is_none())
}

// ---------------------------------------------------------------------------------------------- truth and report

/// XBRL (store) and EX-27 values of a company by (variable, fiscal year), with the source name.
fn truth(dir: &Path, store: Option<&Path>, co: &SampleCompany, annual: &BTreeMap<i32, FilingRow>) -> Result<Truth, String> {
    let mut out = BTreeMap::new();
    for y in [1999, 2000] {
        let Some(r) = annual.get(&y) else { continue };
        let Ok(text) = read_gz(&filing_path(dir, &co.cik, r)) else { continue };
        let schedules: Vec<crate::ex27::Ex27> = crate::ex27::parse_filing(&text).into_iter().filter(|s| s.is_annual() && !s.period_end.is_empty()).collect();
        let latest = schedules.iter().map(|s| s.period_end.clone()).max();
        let Some(s) = latest.and_then(|l| schedules.iter().find(|s| s.period_end == l)) else { continue };
        if s.multiplier_basis == "assumed 1" {
            continue;
        }
        let Some(fy) = fiscal_year_of_end(&s.period_end) else { continue };
        let f = s.fields();
        for (var, field) in [(REVENUE, &f.revenue), (NET_INCOME, &f.net_income), (ASSETS, &f.total_assets), (DEBT, &f.debt)] {
            if let Some(x) = field.as_ref().filter(|x| x.exact && x.value != 0.0) {
                out.insert((var, fy), (x.value, "EX-27"));
            }
        }
    }
    let Some(store) = store else { return Ok(out) };
    // A survivor is found by its ticker (a new holding company has a new CIK), another company by its CIK only.
    let ticker = co.ticker_2004.split_whitespace().next().filter(|_| co.kind == "survivor");
    let Some(path) = ticker.and_then(|t| crate::run::facts_path(store, t)) else { return Ok(out) };
    let facts = crate::run::read_facts(&path)?;
    let registry = crate::registry::Registry::embedded()?;
    let company = crate::mapper::map_company(&registry, &facts, 80);
    for p in &company.annual {
        let Some(fy) = fiscal_year_of_end(&p.end).filter(|y| (2007..=2009).contains(y)) else { continue };
        for (var, name) in VARS.iter().enumerate() {
            if let Some(v) = p.get(&registry, name).filter(|v| *v != 0.0) {
                out.insert((var, fy), (if var == CAPEX { v.abs() } else { v }, "XBRL"));
            }
        }
    }
    Ok(out)
}

fn report(dir: &Path, store: Option<&Path>, companies: &[SampleCompany], out_csv: Option<&str>) -> Result<bool, String> {
    let mut csv = String::from("cik,name,variable,fiscal_year,reason,value,truth,truth_source\n");
    let mut reasons: BTreeMap<(usize, Reason), u32> = BTreeMap::new();
    let mut company_years = 0u32;
    let mut cover = [0u32; 7];
    let mut fcf = 0u32;
    let mut compared: BTreeMap<&str, (u32, u32)> = BTreeMap::new();
    let mut errors: Vec<String> = Vec::new();
    println!("{:<34}{:>5}{:>8}{:>8}{:>8}{:>8}{:>8}{:>8}{:>8}{:>6}", "company", "yrs", "rev", "ni", "assets", "debt", "shares", "ocf", "capex", "fcf");
    for co in companies {
        let rows = filing_rows(&co.cik, &mut read_cached(dir))?;
        let annual = annual_by_year(&rows);
        let mut filings = Vec::new();
        let wanted = table_years(&annual.keys().copied().collect());
        for (y, r) in &annual {
            let path = filing_path(dir, &co.cik, r);
            if !path.exists() {
                if wanted.contains(y) {
                    eprintln!("{}: fiscal year {y} is not in the folder", co.name);
                }
                continue;
            }
            filings.push(filing_values(&parse_filing_text(&read_gz(&path)?)));
        }
        let truth = truth(dir, store, co, &annual)?;
        let filed: Vec<i32> = YEARS.filter(|y| annual.contains_key(y)).collect();
        company_years += filed.len() as u32;
        let mut mine = [0u32; 8];
        let years: BTreeSet<i32> = YEARS.chain([1999, 2000, 2009]).collect();
        for y in years {
            let mut ok = [false; 7];
            for var in 0..VARS.len() {
                let (reason, value) = decide(&filings, var, y);
                let t = truth.get(&(var, y));
                if filed.contains(&y) {
                    *reasons.entry((var, reason)).or_default() += 1;
                    if value.is_some() {
                        cover[var] += 1;
                        mine[var] += 1;
                        ok[var] = true;
                    }
                }
                if let (Some(v), Some((t, src))) = (value, t) {
                    let c = compared.entry(src).or_default();
                    c.0 += 1;
                    if (v - t).abs() > 0.01 * t.abs() {
                        c.1 += 1;
                        errors.push(format!("{} {} FY{y}: table {v:.0}, {src} {t:.0}", co.name, VARS[var]));
                    }
                }
                csv.push_str(&format!(
                    "{},{},{},{},{:?},{},{},{}\n",
                    co.cik,
                    co.name.replace(',', " "),
                    VARS[var],
                    y,
                    reason,
                    value.map(|v| format!("{v:.0}")).unwrap_or_default(),
                    t.map(|t| format!("{:.0}", t.0)).unwrap_or_default(),
                    t.map(|t| t.1).unwrap_or("")
                ));
            }
            if ok[OCF] && ok[CAPEX] {
                mine[7] += 1;
                fcf += 1;
            }
        }
        println!("{:<34}{:>5}{:>8}{:>8}{:>8}{:>8}{:>8}{:>8}{:>8}{:>6}", co.name.chars().take(33).collect::<String>(), filed.len(), mine[0], mine[1], mine[2], mine[3], mine[4], mine[5], mine[6], mine[7]);
    }
    println!("\ncompany-years (2001 to 2008 with a 10-K): {company_years}");
    let pct = |n: u32, d: u32| if d == 0 { 0.0 } else { 100.0 * n as f64 / d as f64 };
    println!("{:<22}{:>9}{:>9}{:>9}{:>9}{:>9}{:>9}{:>9}{:>8}", "variable", "accepted", "changed", "one", "conflict", "no unit", "columns", "none", "cover");
    for (var, name) in VARS.iter().enumerate() {
        let n = |r| reasons.get(&(var, r)).copied().unwrap_or(0);
        println!("{:<22}{:>9}{:>9}{:>9}{:>9}{:>9}{:>9}{:>9}{:>7.1}%", name, n(Reason::Accepted), n(Reason::Changed), n(Reason::OneFiling), n(Reason::Conflict), n(Reason::NoUnit), n(Reason::Columns), n(Reason::NotFound), pct(cover[var], company_years));
    }
    let t2 = cover[REVENUE] + cover[NET_INCOME] + cover[ASSETS];
    let (n, e) = compared.values().fold((0, 0), |a, c| (a.0 + c.0, a.1 + c.1));
    println!("\nT1 error: {e} of {n} compared values differ by more than 1% ({:.1}%); limit 2% and at least 50 compared", pct(e, n));
    for (src, (n, e)) in &compared {
        println!("   {src}: {e} of {n}");
    }
    println!("T2 cover of revenue, net income, total assets: {t2} of {} = {:.1}% (limit 70%)", 3 * company_years, pct(t2, 3 * company_years));
    println!("T3 cover of FCF: {fcf} of {company_years} = {:.1}% (limit 50%)", pct(fcf, company_years));
    println!("\nvalues that differ from the truth:");
    for l in &errors {
        println!("  {l}");
    }
    if let Some(out) = out_csv {
        check_output_path(Path::new(out))?;
        fs::write(out, csv).map_err(|e| format!("{out}: {e}"))?;
    }
    Ok(true)
}

/// The rows that the parser read in the saved filings of one development company.
fn dump(dir: &Path, cik: &str, year: Option<i32>, span: Option<(usize, usize)>) -> Result<bool, String> {
    if !DEVELOPMENT_CIKS.contains(&cik) {
        return Err(format!("{cik}: not a development company; the rules are not made on the test companies"));
    }
    let rows = filing_rows(cik, &mut read_cached(dir))?;
    for (y, r) in annual_by_year(&rows) {
        let path = filing_path(dir, cik, &r);
        if !path.exists() || year.is_some_and(|w| w != y) {
            continue;
        }
        let text = read_gz(&path)?;
        if let Some((from, to)) = span {
            for (i, l) in filing_lines(&text).iter().enumerate().take(to).skip(from) {
                println!("{i}: {l}");
            }
            continue;
        }
        let all = parse_filing_text(&text);
        println!("== fiscal year {y} filed {} ({} tables)", r.filing_date, all.len());
        let got = filing_values(&all);
        for (var, name) in VARS.iter().enumerate() {
            let line: Vec<String> = got.values.iter().filter(|(k, _)| k.0 == var).map(|(k, v)| format!("{}={}", k.1, v.value / 1e6)).chain(got.skipped.iter().filter(|(k, _)| k.0 == var).map(|(k, s)| format!("{}:{s:?}", k.1))).collect();
            println!("   > {name}: {}", line.join(" "));
        }
        for t in &all {
            println!("-- {:?} line {} years {:?} unit {:?} shares {:?}", t.class, t.line, t.years, t.unit, t.share_unit);
            for row in &t.rows {
                if let Some((var, rank)) = classify(row).filter(|c| class_of(c.0, t.class)) {
                    println!("   {} r{rank} [{}] {:?}", VARS[var], row.label, row.values.iter().map(|n| n.value).collect::<Vec<_>>());
                }
            }
        }
    }
    Ok(true)
}

fn arg(args: &[String], name: &str) -> Option<String> {
    args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned()
}

pub const USAGE: &str = "mapcheck pre2009 tfetch --sample F --dir D --set dev|test|all [--lists-only] [--max-requests N]   the 10-K files (SEC)
mapcheck pre2009 tables --sample F --dir D --set dev|test|all [--store DIR] [--out CSV]   values by the two-filing rule, the truth and the rules T1 to T3 (no request)
mapcheck pre2009 tdump --dir D --cik C [--year Y] [--lines A:B]   the rows that the parser read, development companies only (no request)";

/// `mapcheck pre2009 tfetch|tables|tdump`.
pub fn run(args: &[String]) -> Result<bool, String> {
    let dir = PathBuf::from(arg(args, "--dir").ok_or(USAGE)?);
    check_output_path(&dir)?;
    if args[0] == "tdump" {
        let cik = format!("{:0>10}", arg(args, "--cik").ok_or(USAGE)?);
        let span = arg(args, "--lines").and_then(|l| l.split_once(':').and_then(|(a, b)| Some((a.parse().ok()?, b.parse().ok()?))));
        return dump(&dir, &cik, arg(args, "--year").and_then(|y| y.parse().ok()), span);
    }
    let path = arg(args, "--sample").ok_or(USAGE)?;
    let sample = parse_sample(&fs::read_to_string(&path).map_err(|e| format!("{path}: {e}"))?)?;
    let dev = |c: &SampleCompany| DEVELOPMENT_CIKS.contains(&c.cik.as_str());
    let set = arg(args, "--set").ok_or(USAGE)?;
    let companies: Vec<SampleCompany> = match set.as_str() {
        "dev" => sample.into_iter().filter(|c| dev(c)).collect(),
        "test" => sample.into_iter().filter(|c| !dev(c)).collect(),
        "all" => sample,
        _ => return Err(USAGE.to_string()),
    };
    match args[0].as_str() {
        "tfetch" => {
            let max = arg(args, "--max-requests").map(|m| m.parse().map_err(|_| "--max-requests needs a number")).transpose()?.unwrap_or(TOTAL_CAP);
            fetch_command(&dir, &companies, args.iter().any(|a| a == "--lists-only"), max)
        }
        _ => report(&dir, arg(args, "--store").as_deref().map(Path::new), &companies, arg(args, "--out").as_deref()),
    }
}

#[cfg(test)]
#[path = "pre2009_tables_tests.rs"]
mod tests;
