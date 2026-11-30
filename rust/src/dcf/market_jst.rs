//! The JST reader of `fa dcf market --jst FILE`: data, convention check, segments, predictors and outcomes.
//! Frozen design: `analysis/macro/2026-11-21-jst-design.md`, rules R-0 to R-5 and R-7. The scoring (R-6, R-8, R-9) is in
//! `market_jst_score.rs`. The US engine (`market.rs`) is not changed: this file calls its `value` and `solve_erp`.
//!
//! No JST value is in the repo. The tests use invented values and the real column names.
//! Timing: every function takes the index year Y and a lag. Lag 1 is the primary (R-2, safe variant): the price is
//! P_(Y-1), the long rate is of Y-1, the dividends end at D_(Y-2). Lag 0 is the sensitivity of R-2. The outcome is the
//! years Y+1 to Y+10 in both. No function reads a year above Y - lag for a predictor.

use super::market::{solve_erp, ERP_HI, ERP_LO, G0_MAX, G0_MIN};
use super::DcfError;
use crate::futures::mpt::{attr, shared_strings, zip_entry};
use std::collections::{BTreeMap, HashMap};

type R<T> = Result<T, DcfError>;

fn e<T>(m: impl Into<String>) -> R<T> {
    Err(DcfError(m.into()))
}

/// Long-run real growth L and the fade length N of the engine (R-3, as record R1 of the US design).
pub const L_REAL: f64 = 0.02;
pub const N_FADE: usize = 10;
/// The last year of the series (R-5.6). The last index year is this minus `HORIZON`.
pub const SERIES_END: i32 = 2020;
/// The horizon of the outcome, in years.
pub const HORIZON: i32 = 10;
/// Yearly steps of the g0 growth: g0 = (D_k / D_(k-10))^(1/10) - 1 over 11 yearly values, as the US engine (`powf(0.1)`).
/// Record R0 item 1, decided by Quality and Risk 2026-11-30. The first index year is then the first year of D + 12 (lag 1).
pub const G0_STEPS: i32 = 10;
/// P1 needs a window of at least this many years of D (R-5.1, R-3).
pub const P1_MIN_D_YEARS: i32 = 20;
/// R-0 check 1: the largest gap between eq_tr and eq_capgain + eq_div_rtn, and the largest share of years that can fail.
pub const CONVENTION_TOL: f64 = 0.0005;
pub const CONVENTION_MAX_SHARE: f64 = 0.05;
/// Root at an end of the search range: within this distance of ERP_LO or ERP_HI (R-3).
pub const ENDPOINT_EPS: f64 = 1e-9;

/// The 15 countries of the primary (section 2 of the design).
pub const COUNTRIES: [&str; 15] =
    ["Australia", "Belgium", "Denmark", "Finland", "France", "Germany", "Italy", "Japan", "Netherlands", "Norway", "Portugal", "Spain", "Sweden", "Switzerland", "UK"];

/// R-7: country, first year, last year of a span that is out of the primary (a list from history).
pub const EXCLUSIONS: [(&str, i32, i32); 6] = [
    ("Germany", 1914, 1924),
    ("Germany", 1939, 1948),
    ("Japan", 1941, 1949),
    ("Spain", 1936, 1939),
    ("Portugal", 1974, 1977),
    ("Italy", 1943, 1946),
];

/// The columns that the reader needs (section 2 of the design).
pub const COLUMNS: [&str; 8] = ["country", "year", "eq_tr", "eq_capgain", "eq_div_rtn", "bill_rate", "ltrate", "cpi"];

/// One country-year. A missing value is `None`. After `to_decimals` all rates are decimals per year.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Rec {
    pub eq_tr: Option<f64>,
    pub eq_capgain: Option<f64>,
    pub eq_div_rtn: Option<f64>,
    pub bill_rate: Option<f64>,
    pub ltrate: Option<f64>,
    pub cpi: Option<f64>,
}

/// Country name to year to record.
pub type Jst = BTreeMap<String, BTreeMap<i32, Rec>>;

// ---------------------------------------------------------------------------
// The reader
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
enum Raw {
    Text(String),
    Num(f64),
    Bool,
    Blank,
}

/// Counts of the cells of an xlsx sheet that are not plain numbers (code review m3). An error cell (`#N/A`) is read as
/// missing; a cell without a reference `r` cannot be placed and is skipped; a boolean in a column that the reader uses is
/// an error. The counts go into the report.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ReadStats {
    pub numeric_cells: usize,
    pub text_cells: usize,
    pub error_cells: usize,
    pub bool_cells: usize,
    pub no_ref_cells: usize,
}

fn num_cell(r: &Raw, file: &str, line: usize, col: &str) -> R<Option<f64>> {
    match r {
        Raw::Blank => Ok(None),
        Raw::Bool => e(format!("{file}, line {line}, column {col}: a boolean cell in a numeric column")),
        Raw::Num(x) => Ok(Some(*x)),
        Raw::Text(s) => {
            let s = s.trim();
            if s.is_empty() || s.eq_ignore_ascii_case("na") || s == "." {
                return Ok(None);
            }
            match s.parse::<f64>() {
                Ok(x) if x.is_finite() => Ok(Some(x)),
                _ => e(format!("{file}, line {line}, column {col}: '{s}' is not a number")),
            }
        }
    }
}

/// The table (header row first) to the panel. `rows` has one map from column name to cell for each line.
fn table_to_jst(header: &[String], rows: Vec<Vec<Raw>>, file: &str) -> R<Jst> {
    let mut at = [0usize; 8];
    for (k, name) in COLUMNS.iter().enumerate() {
        at[k] = header.iter().position(|h| h == name).ok_or_else(|| DcfError(format!("{file}: the header has no column '{name}'")))?;
    }
    let mut out = Jst::new();
    for (i, row) in rows.iter().enumerate() {
        let ln = i + 2;
        let get = |k: usize| row.get(at[k]).cloned().unwrap_or(Raw::Blank);
        let country = match get(0) {
            Raw::Text(s) if !s.trim().is_empty() => s.trim().to_string(),
            Raw::Blank => continue,
            _ => return e(format!("{file}, line {ln}: the country is not text")),
        };
        let year = match num_cell(&get(1), file, ln, "year")? {
            Some(y) if y.fract() == 0.0 && (1000.0..3000.0).contains(&y) => y as i32,
            _ => return e(format!("{file}, line {ln}: bad year")),
        };
        let c = |k: usize| num_cell(&get(k), file, ln, COLUMNS[k]);
        let rec = Rec { eq_tr: c(2)?, eq_capgain: c(3)?, eq_div_rtn: c(4)?, bill_rate: c(5)?, ltrate: c(6)?, cpi: c(7)? };
        if out.entry(country.clone()).or_default().insert(year, rec).is_some() {
            return e(format!("{file}, line {ln}: {country} {year} twice"));
        }
    }
    if out.is_empty() {
        return e(format!("{file}: no data rows"));
    }
    Ok(out)
}

/// A CSV file with the header `country,year,eq_tr,...` (more columns are allowed). A blank cell, `NA` and `.` are missing.
pub fn read_csv(text: &str, file: &str) -> R<Jst> {
    let mut lines = text.lines();
    let header: Vec<String> = lines.next().ok_or_else(|| DcfError(format!("{file}: empty file")))?.split(',').map(|s| s.trim().to_string()).collect();
    let mut quoted = None;
    let body: Vec<(usize, &str)> = lines.enumerate().filter(|(_, l)| !l.trim().is_empty()).collect();
    for (i, l) in &body {
        if l.contains('"') {
            quoted = Some(i + 2);
            break;
        }
    }
    if header.iter().any(|h| h.contains('"')) {
        quoted = Some(1);
    }
    if let Some(n) = quoted {
        return e(format!("{file}, line {n}: a quote character; quoted CSV fields are not supported"));
    }
    let rows: Vec<Vec<Raw>> = body
        .into_iter()
        .map(|(_, l)| {
            l.split(',')
                .map(|s| {
                    let s = s.trim();
                    if s.is_empty() {
                        Raw::Blank
                    } else {
                        Raw::Text(s.to_string())
                    }
                })
                .collect()
        })
        .collect();
    table_to_jst(&header, rows, file)
}

/// The column letters of a cell reference ("AB12" gives "AB") as a 0-based number.
fn col_number(reference: &str) -> Option<usize> {
    let letters: Vec<u8> = reference.bytes().take_while(|b| b.is_ascii_uppercase()).collect();
    if letters.is_empty() {
        return None;
    }
    Some(letters.iter().fold(0usize, |a, b| a * 26 + (b - b'A' + 1) as usize) - 1)
}

fn xml_unescape(s: &str) -> String {
    s.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'").replace("&amp;", "&")
}

/// The cells of one `<row>`: (column number, cell). Empty cells (`<c .../>`) are left out.
fn row_cells(row: &str, strings: &[String], st: &mut ReadStats) -> Vec<(usize, Raw)> {
    let mut out = Vec::new();
    let mut rest = row;
    while let Some(i) = rest.find("<c ") {
        let Some(te) = rest[i..].find('>').map(|x| x + i) else { break };
        let tag = &rest[i..te];
        if tag.ends_with('/') {
            rest = &rest[te + 1..];
            continue;
        }
        let close = rest[te..].find("</c>").map_or(rest.len(), |c| te + c);
        let body = &rest[te + 1..close];
        let col = attr(tag, "r").and_then(col_number);
        let v = body.find("<v>").and_then(|a| body[a + 3..].find("</v>").map(|b| &body[a + 3..a + 3 + b]));
        let kind = attr(tag, "t").unwrap_or("n");
        match kind {
            "s" | "str" | "inlineStr" => st.text_cells += 1,
            "e" => st.error_cells += 1,
            "b" => st.bool_cells += 1,
            _ => st.numeric_cells += 1,
        }
        let cell = match (kind, v) {
            ("s", Some(v)) => v.parse::<usize>().ok().and_then(|n| strings.get(n)).map_or(Raw::Blank, |s| Raw::Text(s.clone())),
            ("str", Some(v)) => Raw::Text(xml_unescape(v)),
            ("inlineStr", _) => body.find("<t").and_then(|a| body[a..].find('>').map(|g| a + g + 1)).and_then(|a| body[a..].find("</t>").map(|b| Raw::Text(xml_unescape(&body[a..a + b])))).unwrap_or(Raw::Blank),
            ("n", Some(v)) => v.parse::<f64>().map_or(Raw::Blank, Raw::Num),
            ("b", _) => Raw::Bool,
            _ => Raw::Blank,
        };
        match col {
            Some(c) => out.push((c, cell)),
            None => st.no_ref_cells += 1,
        }
        rest = &rest[close.min(rest.len())..];
        rest = rest.strip_prefix("</c>").unwrap_or(rest);
    }
    out
}

/// The name of the first sheet of a workbook.xml.
fn first_sheet_name(workbook: &str) -> Option<String> {
    let tag = workbook.split("<sheet ").nth(1)?.split('>').next()?;
    attr(tag, "name").map(xml_unescape)
}

/// An xlsx file: the sheet `sheet`, or the first sheet when `sheet` is `None`. The first row names the columns.
pub fn read_xlsx(bytes: &[u8], sheet: Option<&str>, file: &str) -> R<(Jst, ReadStats)> {
    let m = |x: String| DcfError(format!("{file}: {x}"));
    let utf8 = |b: Vec<u8>, what: &str| String::from_utf8(b).map_err(|_| DcfError(format!("{file}: {what} is not UTF-8")));
    let strings = match zip_entry(bytes, "xl/sharedStrings.xml") {
        Ok(b) => shared_strings(&utf8(b, "sharedStrings.xml")?).map_err(m)?,
        Err(_) => Vec::new(),
    };
    let workbook = utf8(zip_entry(bytes, "xl/workbook.xml").map_err(m)?, "workbook.xml")?;
    let name = match sheet {
        Some(s) => s.to_string(),
        None => first_sheet_name(&workbook).ok_or_else(|| DcfError(format!("{file}: the workbook has no sheet")))?,
    };
    let path = crate::futures::mpt::sheet_path(bytes, &name).map_err(m)?;
    let xml = utf8(zip_entry(bytes, &path).map_err(m)?, "the sheet")?;
    let data = xml.find("<sheetData>").ok_or_else(|| DcfError(format!("{file}: the sheet has no sheetData")))? + 11;
    let mut stats = ReadStats::default();
    let mut lines: Vec<Vec<Raw>> = Vec::new();
    for row in xml[data..].split("<row ").skip(1) {
        let cs = row_cells(row.split("</row>").next().unwrap_or(""), &strings, &mut stats);
        let width = cs.iter().map(|c| c.0 + 1).max().unwrap_or(0);
        let mut line = vec![Raw::Blank; width];
        for (c, v) in cs {
            line[c] = v;
        }
        lines.push(line);
    }
    let mut it = lines.into_iter();
    let header: Vec<String> = it
        .next()
        .ok_or_else(|| DcfError(format!("{file}: the sheet is empty")))?
        .into_iter()
        .map(|r| match r {
            Raw::Text(s) => s.trim().to_string(),
            _ => String::new(),
        })
        .collect();
    Ok((table_to_jst(&header, it.collect(), file)?, stats))
}

/// Read a file by its extension: `.xlsx` or CSV.
pub fn read_file(path: &str, sheet: Option<&str>) -> R<(Jst, ReadStats)> {
    if path.to_ascii_lowercase().ends_with(".xlsx") {
        let b = std::fs::read(path).map_err(|x| DcfError(format!("{path}: {x}")))?;
        read_xlsx(&b, sheet, path)
    } else {
        Ok((read_csv(&std::fs::read_to_string(path).map_err(|x| DcfError(format!("{path}: {x}")))?, path)?, ReadStats::default()))
    }
}

// ---------------------------------------------------------------------------
// R-0: the convention check
// ---------------------------------------------------------------------------

/// A required column and its presence test.
type Has = (&'static str, fn(&Rec) -> bool);

#[derive(Debug, Clone, PartialEq)]
pub struct ConventionRow {
    pub country: String,
    /// Years with eq_tr, eq_capgain and eq_div_rtn all present.
    pub checked: usize,
    pub failed: usize,
    /// The columns that a covered pair needs and that have no value in any year of the country (empty when all are there).
    pub missing: Vec<&'static str>,
    /// More than 5% of the checked years fail: the country leaves the primary.
    pub out: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Convention {
    pub rows: Vec<ConventionRow>,
    pub median_abs_bill: f64,
    pub median_abs_tr: f64,
    /// 1 when bill_rate is in decimals; 0.01 when the unit check finds percent.
    pub bill_scale: f64,
}

fn median(mut v: Vec<f64>) -> Option<f64> {
    if v.is_empty() {
        return None;
    }
    v.sort_by(|a, b| a.total_cmp(b));
    let n = v.len();
    Some(if n % 2 == 1 { v[n / 2] } else { 0.5 * (v[n / 2 - 1] + v[n / 2]) })
}

/// R-0. It reads no premium and no outcome. Check 2 (units): the median |eq_tr| must be below 1 (else an error). If the
/// median |bill_rate| is 1 or more, bill_rate is percent and the scale is 0.01 (the unit check decides, section 2).
pub fn convention_check(j: &Jst) -> R<Convention> {
    let mut rows = Vec::new();
    let (mut bills, mut trs) = (Vec::new(), Vec::new());
    for (name, years) in j {
        let (mut checked, mut failed) = (0usize, 0usize);
        for r in years.values() {
            if let Some(x) = r.bill_rate {
                bills.push(x.abs());
            }
            if let Some(x) = r.eq_tr {
                trs.push(x.abs());
            }
            if let (Some(tr), Some(cg), Some(dv)) = (r.eq_tr, r.eq_capgain, r.eq_div_rtn) {
                checked += 1;
                if (tr - (cg + dv)).abs() > CONVENTION_TOL {
                    failed += 1;
                }
            }
        }
        let out = checked > 0 && failed as f64 > CONVENTION_MAX_SHARE * checked as f64;
        let has: [Has; 6] = [
            ("eq_tr", |r| r.eq_tr.is_some()),
            ("eq_capgain", |r| r.eq_capgain.is_some()),
            ("eq_div_rtn", |r| r.eq_div_rtn.is_some()),
            ("bill_rate", |r| r.bill_rate.is_some()),
            ("ltrate", |r| r.ltrate.is_some()),
            ("cpi", |r| r.cpi.is_some()),
        ];
        let missing = has.iter().filter(|(_, f)| !years.values().any(f)).map(|(c, _)| *c).collect();
        rows.push(ConventionRow { country: name.clone(), checked, failed, missing, out });
    }
    let median_abs_bill = median(bills).ok_or_else(|| DcfError("R-0: no bill_rate value".into()))?;
    let median_abs_tr = median(trs).ok_or_else(|| DcfError("R-0: no eq_tr value".into()))?;
    if median_abs_tr >= 1.0 {
        return e(format!("R-0 unit check: the median absolute eq_tr is {median_abs_tr:.4}, not below 1; eq_tr is not in decimals"));
    }
    let bill_scale = if median_abs_bill < 1.0 { 1.0 } else { 0.01 };
    if median_abs_bill * bill_scale >= 1.0 {
        return e(format!("R-0 unit check: the median absolute bill_rate is {median_abs_bill:.4} and is not below 1 after the percent rule"));
    }
    Ok(Convention { rows, median_abs_bill, median_abs_tr, bill_scale })
}

/// All rates to decimals per year: bill_rate times the scale of the unit check, ltrate divided by 100 (section 2).
pub fn to_decimals(j: &mut Jst, bill_scale: f64) {
    for years in j.values_mut() {
        for r in years.values_mut() {
            r.bill_rate = r.bill_rate.map(|x| x * bill_scale);
            r.ltrate = r.ltrate.map(|x| x / 100.0);
        }
    }
}

// ---------------------------------------------------------------------------
// One country: segments (R-1), predictors (R-2, R-3), outcome (R-4)
// ---------------------------------------------------------------------------

/// The inputs of the predictors of one country-year.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Inputs {
    /// Real price P_p / cpi_p, p = Y - lag.
    pub price_real: f64,
    /// Real known dividend D_k / cpi_k, k = p - 1.
    pub d_real: f64,
    /// g0 clamped to [-10%, +20%]; NaN when a dividend is not positive.
    pub g0: f64,
    pub rr: f64,
    /// P1; `None` when the segment has fewer than 20 years of D.
    pub p1: Option<f64>,
    /// Both dividends of g0 are positive.
    pub positive: bool,
    /// The first year of D that the P1 growth reads (the segment's first D year), when the window has 20 years of D.
    pub p1_from: Option<i32>,
}

/// One country, prepared: segments, price index and dividends (R-1).
#[derive(Debug, Clone)]
pub struct Ctry {
    pub name: String,
    rec: BTreeMap<i32, Rec>,
    /// Year to segment number (only years with eq_capgain).
    seg: BTreeMap<i32, usize>,
    /// Price index: base 1 at the first year of a segment.
    p: BTreeMap<i32, f64>,
    /// D_Y = eq_div_rtn_Y x P_(Y-1), for Y in a segment above its first year.
    d: BTreeMap<i32, f64>,
    /// Segment number to its first year of D.
    first_d: BTreeMap<usize, i32>,
}

impl Ctry {
    pub fn new(name: &str, rec: &BTreeMap<i32, Rec>) -> Ctry {
        let (mut seg, mut p, mut d, mut first_d) = (BTreeMap::new(), BTreeMap::new(), BTreeMap::new(), BTreeMap::new());
        let mut cur: Option<(usize, i32, f64)> = None; // segment, last year, last price
        let mut next = 0usize;
        for (&y, r) in rec {
            let Some(cg) = r.eq_capgain else { continue };
            match cur {
                Some((s, ly, lp)) if ly == y - 1 => {
                    let price = lp * (1.0 + cg);
                    seg.insert(y, s);
                    p.insert(y, price);
                    if let Some(dv) = r.eq_div_rtn {
                        d.insert(y, dv * lp);
                        first_d.entry(s).or_insert(y);
                    }
                    cur = Some((s, y, price));
                }
                _ => {
                    seg.insert(y, next);
                    p.insert(y, 1.0);
                    cur = Some((next, y, 1.0));
                    next += 1;
                }
            }
        }
        Ctry { name: name.to_string(), rec: rec.clone(), seg, p, d, first_d }
    }

    fn cpi(&self, y: i32) -> Option<f64> {
        self.rec.get(&y)?.cpi
    }

    pub fn price_index(&self, y: i32) -> Option<f64> {
        self.p.get(&y).copied()
    }

    pub fn dividend(&self, y: i32) -> Option<f64> {
        self.d.get(&y).copied()
    }

    pub fn segment(&self, y: i32) -> Option<usize> {
        self.seg.get(&y).copied()
    }

    /// R-5.2 with record R0 item 1: the first index year for a lag: the later of (first year of D + 11 + lag) and (first year
    /// of cpi + 11 + lag), in the first segment. For lag 1 these are D + 12 and cpi + 12.
    pub fn first_index_year(&self, lag: i32) -> Option<i32> {
        let d0 = *self.first_d.get(&0)?;
        let c0 = *self.rec.iter().find(|(_, r)| r.cpi.is_some())?.0;
        Some((d0 + G0_STEPS + 1 + lag).max(c0 + G0_STEPS + 1 + lag))
    }

    /// The inputs at index year `y` for a lag, or `None` when an input is missing (R-5.1). It reads years up to `y - lag`
    /// only (the poison and truncation tests prove it).
    pub fn inputs(&self, y: i32, lag: i32) -> Option<Inputs> {
        self.inputs_with(y, lag, false)
    }

    /// `inputs`; with `r7` true the P1 growth window never crosses an excluded R-7 span of the country (record R0c): it
    /// starts at the first D year after the last span that ends before the engine window.
    pub fn inputs_with(&self, y: i32, lag: i32, r7: bool) -> Option<Inputs> {
        let pyear = y - lag;
        let k = pyear - 1;
        let j = k - G0_STEPS;
        let s = *self.seg.get(&pyear)?;
        let in_seg = |t: i32| self.seg.get(&t) == Some(&s);
        let (dk, dj) = (*self.d.get(&k)?, *self.d.get(&j)?);
        if !in_seg(k) || !in_seg(j) {
            return None;
        }
        let (cp, ck, cj, cb) = (self.cpi(pyear)?, self.cpi(k)?, self.cpi(j)?, self.cpi(k - 10)?);
        let lt = self.rec.get(&pyear)?.ltrate?;
        let price_real = self.p[&pyear] / cp;
        let d_real = dk / ck;
        let dj_real = dj / cj;
        let rr = lt - ((ck / cb).powf(0.1) - 1.0);
        let positive = d_real > 0.0 && dj_real > 0.0;
        let g0 = if positive { ((d_real / dj_real).powf(1.0 / G0_STEPS as f64) - 1.0).clamp(G0_MIN, G0_MAX) } else { f64::NAN };
        // P1: end-point real growth of the dividend from the first D year of the window to year k. The window starts at the
        // first D year of the segment, or (record R0c) after the last excluded span that ends before the engine window.
        let floor = if r7 { EXCLUSIONS.iter().filter(|(c, _, b)| *c == self.name && *b < k - G0_STEPS).map(|(_, _, b)| b + 1).max() } else { None };
        let p1_from = (|| {
            let first = *self.first_d.get(&s)?;
            let start = floor.map_or(first, |f| f.max(first));
            let f = (start..=k).find(|t| in_seg(*t) && self.d.contains_key(t))?;
            (k - f + 1 >= P1_MIN_D_YEARS && self.cpi(f).is_some()).then_some(f)
        })();
        let p1 = (|| {
            let f = p1_from?;
            let df_real = self.d[&f] / self.cpi(f)?;
            if df_real <= 0.0 || d_real <= 0.0 {
                return None;
            }
            let g = (d_real / df_real).powf(1.0 / (k - f) as f64) - 1.0;
            Some(d_real / price_real + g - rr)
        })();
        Some(Inputs { price_real, d_real, g0, rr, p1, positive, p1_from })
    }

    /// R-4: X(Y,10) = RT - RB, annualized real returns of years Y+1 to Y+10, deflator cpi_(Y+10) / cpi_Y. It needs eq_tr and
    /// bill_rate for each year of the window and cpi for each year from Y to Y+10 (R-5.3).
    pub fn outcome(&self, y: i32) -> Option<f64> {
        self.outcome_checked(y).ok()
    }

    /// `outcome` with the reason: `no_outcome_data` (a year is missing) or `bad_return` (an annual return at or below -1, so
    /// X is not finite or not meaningful; code review m5).
    pub fn outcome_checked(&self, y: i32) -> Result<f64, Why> {
        let (mut gt, mut gb) = (1.0f64, 1.0f64);
        let mut bad = false;
        for s in y + 1..=y + HORIZON {
            let r = self.rec.get(&s).ok_or("no_outcome_data")?;
            let (tr, bill) = (r.eq_tr.ok_or("no_outcome_data")?, r.bill_rate.ok_or("no_outcome_data")?);
            bad |= tr <= -1.0 || bill <= -1.0;
            gt *= 1.0 + tr;
            gb *= 1.0 + bill;
            self.cpi(s).ok_or("no_outcome_data")?;
        }
        let c = self.cpi(y).ok_or("no_outcome_data")? / self.cpi(y + HORIZON).ok_or("no_outcome_data")?;
        let k = 1.0 / HORIZON as f64;
        let x = (gt * c).powf(k) - (gb * c).powf(k);
        if bad || !x.is_finite() {
            return Err("bad_return");
        }
        Ok(x)
    }
}

/// The premium of a kind.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kind {
    Engine { l: f64, n: usize },
    Gordon,
    P1,
}

pub const ENGINE: Kind = Kind::Engine { l: L_REAL, n: N_FADE };

/// The reason that a premium is not there.
pub type Why = &'static str;

/// The premium of `kind` from the inputs. `Err` gives the drop reason (R-3).
pub fn premium(i: &Inputs, kind: Kind) -> Result<f64, Why> {
    let v = premium_raw(i, kind)?;
    if v.is_finite() {
        Ok(v)
    } else {
        Err("not_finite")
    }
}

fn premium_raw(i: &Inputs, kind: Kind) -> Result<f64, Why> {
    match kind {
        Kind::P1 => i.p1.ok_or("no_p1_window"),
        Kind::Gordon => {
            if !i.positive {
                return Err("no_dividend");
            }
            Ok(i.d_real * (1.0 + L_REAL) / i.price_real + L_REAL - i.rr)
        }
        Kind::Engine { l, n } => {
            if !i.positive {
                return Err("no_dividend");
            }
            let erp = solve_erp(i.d_real, i.g0, l, n, i.rr, i.price_real)?;
            if erp >= ERP_HI - ENDPOINT_EPS || erp <= ERP_LO + ENDPOINT_EPS || erp <= l - i.rr + 2.0 * ENDPOINT_EPS {
                return Err("root_at_end");
            }
            Ok(erp)
        }
    }
}

/// R-7: the pair of index year `y` touches a span of the list when the years from the oldest predictor year (p - 11, where
/// p = y - lag) to the last outcome year (y + 10) meet the span.
pub fn excluded(country: &str, y: i32, lag: i32) -> bool {
    touches(country, y - lag - G0_STEPS - 1, y + HORIZON)
}

/// The years `lo..=hi` meet a span of the R-7 list of the country.
pub fn touches(country: &str, lo: i32, hi: i32) -> bool {
    EXCLUSIONS.iter().any(|(c, a, b)| *c == country && lo <= *b && *a <= hi)
}

/// R-7 with record R0b item 14 and R0c: the pair is also out when the P1 inputs touch a span: the years from the first D year
/// that the P1 growth reads (`p1_from`, shortened at each span by `inputs_with`) to the last outcome year.
pub fn excluded_by_p1_window(country: &str, y: i32, inputs: Option<&Inputs>) -> bool {
    inputs.and_then(|i| i.p1_from).is_some_and(|f| touches(country, f, y + HORIZON))
}

/// One index year of one country.
#[derive(Debug, Clone, Copy)]
pub struct Entry {
    pub year: i32,
    pub inputs: Option<Inputs>,
    pub outcome: Option<f64>,
    /// R-7 removes the pair (the engine inputs or, by R0b item 14, the P1 inputs touch a span).
    pub excluded: bool,
    /// The pair is out only because the P1 window touches a span (the engine inputs do not).
    pub excluded_by_p1: bool,
    /// An annual return of the outcome window is at or below -1 (X not finite): the pair has no outcome, with this reason.
    pub bad_return: bool,
}

impl Entry {
    /// Inputs and outcome are there (coverage, not a value test) and R-7 does not remove the pair.
    pub fn covered(&self) -> bool {
        self.inputs.is_some() && self.outcome.is_some() && !self.excluded
    }
}

/// The entries of one country for the index years `y0..=y_last`. `apply_r7` false gives the full-sample sensitivity.
pub fn entries(c: &Ctry, y0: i32, y_last: i32, lag: i32, apply_r7: bool) -> Vec<Entry> {
    (y0..=y_last)
        .map(|y| {
            let inputs = c.inputs_with(y, lag, apply_r7);
            let eng = apply_r7 && excluded(&c.name, y, lag);
            let p1 = apply_r7 && !eng && excluded_by_p1_window(&c.name, y, inputs.as_ref());
            let o = c.outcome_checked(y);
            Entry { year: y, inputs, outcome: o.ok(), excluded: eng || p1, excluded_by_p1: p1, bad_return: o == Err("bad_return") }
        })
        .collect()
}

/// The data in a lookup of a name (used by the tests and the command).
pub fn prepare(j: &Jst, names: &[String]) -> Vec<Ctry> {
    let by: HashMap<&String, &BTreeMap<i32, Rec>> = j.iter().collect();
    names.iter().filter_map(|n| by.get(n).map(|r| Ctry::new(n, r))).collect()
}

#[cfg(test)]
#[path = "market_jst_tests.rs"]
mod tests;
