//! The monthly factors of the Kenneth R. French data library, and the factor regression of the DCF sleeve report
//! (ticket `T-20261201-s3b-additions`). The store holds each file as a zip with one CSV entry. The reader needs no new crate:
//! it reads the zip headers and inflates with `flate2`.
//!
//! Only aggregates leave this module. No function here prints or returns a monthly series of the factors in a text. The
//! library files are in the private store; the pages show the citation and the aggregates only (decision of Quality and Risk).
//! This module is for the report only: it is not in the key of the score code (`score_key_exclude.txt`).

use std::collections::BTreeMap;
use std::io::Read;
use std::path::Path;

/// The factors of the regression, in the order of the columns of the result.
pub const FACTOR_NAMES: [&str; 6] = ["Mkt-RF", "SMB", "HML", "RMW", "CMA", "Mom"];

/// A value in percent at or below this is a missing-value code of the library (-99.99 or -999), not a return.
pub const MISSING_CODE: f64 = -99.99;

/// The Newey-West lags of the regression of the page (12 months); the page also prints the t of the intercept with `NW_LAG_SHORT`.
pub const NW_LAG: usize = 12;
pub const NW_LAG_SHORT: usize = 4;

/// The columns that the 5-factor file must have, in order.
const FIVE_COLUMNS: [&str; 6] = ["Mkt-RF", "SMB", "HML", "RMW", "CMA", "RF"];
/// The column that the momentum file must have.
const MOM_COLUMNS: [&str; 1] = ["Mom"];
/// The start of the name of each zip file (the date of the build follows).
const FIVE_PREFIX: &str = "F-F_Research_Data_5_Factors_2x3_CSV";
const MOM_PREFIX: &str = "F-F_Momentum_Factor_CSV";

fn u16_at(b: &[u8], i: usize) -> Result<usize, String> {
    b.get(i..i + 2).map(|x| u16::from_le_bytes([x[0], x[1]]) as usize).ok_or_else(|| "zip: the file is too short".to_string())
}

fn u32_at(b: &[u8], i: usize) -> Result<usize, String> {
    b.get(i..i + 4).map(|x| u32::from_le_bytes([x[0], x[1], x[2], x[3]]) as usize).ok_or_else(|| "zip: the file is too short".to_string())
}

/// The first entry of a zip: its name and its bytes. The local header gives the method (0 stored, 8 deflate), the name and the
/// compressed size. If the size is 0 there (the writer put it after the data), the central directory gives it.
pub fn unzip_first(b: &[u8]) -> Result<(String, Vec<u8>), String> {
    if u32_at(b, 0)? != 0x0403_4b50 {
        return Err("zip: no local file header at the start".into());
    }
    let (method, mut csize) = (u16_at(b, 8)?, u32_at(b, 18)?);
    let (nlen, xlen) = (u16_at(b, 26)?, u16_at(b, 28)?);
    let name = String::from_utf8_lossy(b.get(30..30 + nlen).ok_or("zip: the name is cut")?).into_owned();
    let start = 30 + nlen + xlen;
    if csize == 0 {
        csize = central_size(b)?;
    }
    let data = b.get(start..start + csize).ok_or("zip: the data is cut")?;
    match method {
        0 => Ok((name, data.to_vec())),
        8 => {
            let mut out = Vec::new();
            flate2::read::DeflateDecoder::new(data).read_to_end(&mut out).map_err(|e| format!("zip: inflate of {name}: {e}"))?;
            Ok((name, out))
        }
        m => Err(format!("zip: the method {m} of {name} is not supported (only 0 and 8)")),
    }
}

/// The compressed size of the first entry from the central directory.
fn central_size(b: &[u8]) -> Result<usize, String> {
    let eocd = (0..b.len().saturating_sub(21)).rev().find(|&i| u32_at(b, i) == Ok(0x0605_4b50)).ok_or("zip: no end of central directory")?;
    let cd = u32_at(b, eocd + 16)?;
    if u32_at(b, cd)? != 0x0201_4b50 {
        return Err("zip: no central directory entry".into());
    }
    u32_at(b, cd + 20)
}

/// The monthly table of a French CSV: the rows of the first block of rows with a 6-digit date `YYYYMM`, after the header line
/// whose columns are `expected` (the first column is empty). Each row gives the month as `YYYYMM` and the values divided by 100
/// (the file has percent). The block ends at the first line that is not such a row. A file with another header is refused. A
/// row with a missing-value code is skipped.
pub fn parse_monthly(text: &str, expected: &[&str]) -> Result<Vec<(i64, Vec<f64>)>, String> {
    parse_table(text, expected, 6, "monthly", "month", false)
}

/// The daily table of a French CSV: as `parse_monthly`, with an 8-digit date `YYYYMMDD`. A row with a missing-value code
/// is refused, because a day that is left out changes a path without a sign.
pub fn parse_daily(text: &str, expected: &[&str]) -> Result<Vec<(i64, Vec<f64>)>, String> {
    parse_table(text, expected, 8, "daily", "day", true)
}

fn parse_table(text: &str, expected: &[&str], digits: usize, table: &str, unit: &str, refuse_missing: bool) -> Result<Vec<(i64, Vec<f64>)>, String> {
    let mut lines = text.lines();
    let mut found = false;
    for l in lines.by_ref() {
        let cols: Vec<&str> = l.split(',').map(str::trim).collect();
        if cols.len() == expected.len() + 1 && cols[0].is_empty() && cols[1..] == *expected {
            found = true;
            break;
        }
    }
    if !found {
        return Err(format!("no header line with the columns {expected:?}: the file is not the expected one"));
    }
    let mut rows = Vec::new();
    for l in lines {
        let cols: Vec<&str> = l.split(',').map(str::trim).collect();
        let date = cols[0];
        if date.len() != digits || !date.bytes().all(|c| c.is_ascii_digit()) {
            break;
        }
        if cols.len() != expected.len() + 1 {
            return Err(format!("the row of {unit} {date} has {} columns, not {}", cols.len(), expected.len() + 1));
        }
        let vals: Vec<f64> = cols[1..].iter().map(|v| v.parse::<f64>().map_err(|_| format!("the row of {unit} {date} has a value that is not a number"))).collect::<Result<_, _>>()?;
        // the missing-value codes of the library (-99.99 and -999): the row has no value, so it is never read as a return
        if vals.iter().any(|v| *v <= MISSING_CODE) {
            if refuse_missing {
                return Err(format!("the row of {unit} {date} has a missing-value code"));
            }
            continue;
        }
        rows.push((date.parse::<i64>().map_err(|_| format!("bad {unit}"))?, vals.iter().map(|x| x / 100.0).collect()));
    }
    if rows.is_empty() {
        return Err(format!("the {table} table has no row"));
    }
    Ok(rows)
}

/// The newest zip of a kind in a folder: the file name starts with `prefix` and ends with `.zip`; the largest name wins (the
/// date of the build is in the name).
pub fn newest_zip(dir: &Path, prefix: &str) -> Result<std::path::PathBuf, String> {
    let mut found: Vec<std::path::PathBuf> = std::fs::read_dir(dir)
        .map_err(|e| format!("{}: {e}", dir.display()))?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with(prefix) && n.ends_with(".zip")))
        .collect();
    found.sort();
    found.pop().ok_or_else(|| format!("{}: no file {prefix}*.zip", dir.display()))
}

/// The six factors by month (`YYYYMM`), as fractions, in the order of `FACTOR_NAMES`.
#[derive(Debug, Clone)]
pub struct Factors {
    pub months: BTreeMap<i64, [f64; 6]>,
    /// The build date in the file name of the 5-factor file (for the citation).
    pub date: String,
}

fn date_of_name(path: &Path) -> String {
    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("");
    stem.rsplit('_').next().unwrap_or("").to_string()
}

fn read_table(path: &Path, expected: &[&str]) -> Result<Vec<(i64, Vec<f64>)>, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let (_, csv) = unzip_first(&bytes).map_err(|e| format!("{}: {e}", path.display()))?;
    parse_monthly(&String::from_utf8_lossy(&csv), expected).map_err(|e| format!("{}: {e}", path.display()))
}

/// Join the two tables on the month: only a month that both files have stays.
pub fn join(five: &[(i64, Vec<f64>)], mom: &[(i64, Vec<f64>)]) -> BTreeMap<i64, [f64; 6]> {
    let m: BTreeMap<i64, f64> = mom.iter().map(|(k, v)| (*k, v[0])).collect();
    five.iter().filter_map(|(k, v)| m.get(k).map(|x| (*k, [v[0], v[1], v[2], v[3], v[4], *x]))).collect()
}

/// Read the newest 5-factor file and the newest momentum file of a folder.
pub fn load_factors(dir: &Path) -> Result<Factors, String> {
    let five = newest_zip(dir, FIVE_PREFIX)?;
    let mom = newest_zip(dir, MOM_PREFIX)?;
    let months = join(&read_table(&five, &FIVE_COLUMNS)?, &read_table(&mom, &MOM_COLUMNS)?);
    if months.is_empty() {
        return Err("the two factor files have no month in common".into());
    }
    Ok(Factors { months, date: date_of_name(&five) })
}

/// The result of the regression: the first value of each vector is the intercept, then one for each regressor.
#[derive(Debug, Clone, PartialEq)]
pub struct Fit {
    pub beta: Vec<f64>,
    /// Newey-West standard errors.
    pub se: Vec<f64>,
    pub t: Vec<f64>,
    pub r2: f64,
    pub n: usize,
}

/// The inverse of a square matrix by Gauss-Jordan with row pivoting; `None` if it is singular.
fn invert(a: &[Vec<f64>]) -> Option<Vec<Vec<f64>>> {
    let k = a.len();
    let mut m: Vec<Vec<f64>> = a.iter().enumerate().map(|(i, r)| r.iter().copied().chain((0..k).map(|j| f64::from(u8::from(i == j)))).collect()).collect();
    for c in 0..k {
        let p = (c..k).max_by(|&x, &y| m[x][c].abs().total_cmp(&m[y][c].abs()))?;
        if m[p][c].abs() < 1e-12 {
            return None;
        }
        m.swap(c, p);
        let d = m[c][c];
        m[c].iter_mut().for_each(|v| *v /= d);
        for r in 0..k {
            if r != c {
                let f = m[r][c];
                if f != 0.0 {
                    let row = m[c].clone();
                    m[r].iter_mut().zip(row).for_each(|(v, w)| *v -= f * w);
                }
            }
        }
    }
    Some(m.into_iter().map(|r| r[k..].to_vec()).collect())
}

/// OLS of `y` on the rows of `x` with an intercept, with Newey-West (Bartlett) standard errors with `lag` lags and no small
/// sample correction: V = (X'X)^-1 S (X'X)^-1, S = G0 + sum over l of (1 - l / (lag + 1)) (Gl + Gl'), with
/// Gl = sum over t of x_t e_t e_(t-l) x_(t-l)'. A standard error of 0 (an exact fit) gives a t of NaN. `None` if the rows differ in
/// length, there are not more rows than coefficients, or X'X is singular.
pub fn ols_nw(y: &[f64], x: &[Vec<f64>], lag: usize) -> Option<Fit> {
    let (n, k) = (y.len(), x.first()?.len() + 1);
    if x.len() != n || n <= k || x.iter().any(|r| r.len() + 1 != k) {
        return None;
    }
    let rows: Vec<Vec<f64>> = x.iter().map(|r| std::iter::once(1.0).chain(r.iter().copied()).collect()).collect();
    let mut xtx = vec![vec![0.0; k]; k];
    let mut xty = vec![0.0; k];
    for (r, v) in rows.iter().zip(y) {
        for i in 0..k {
            xty[i] += r[i] * v;
            for j in 0..k {
                xtx[i][j] += r[i] * r[j];
            }
        }
    }
    let inv = invert(&xtx)?;
    let beta: Vec<f64> = (0..k).map(|i| (0..k).map(|j| inv[i][j] * xty[j]).sum()).collect();
    let e: Vec<f64> = rows.iter().zip(y).map(|(r, v)| v - r.iter().zip(&beta).map(|(a, b)| a * b).sum::<f64>()).collect();
    let g: Vec<Vec<f64>> = rows.iter().zip(&e).map(|(r, ei)| r.iter().map(|v| v * ei).collect()).collect();
    let mut s = vec![vec![0.0; k]; k];
    for l in 0..=lag.min(n - 1) {
        let w = if l == 0 { 1.0 } else { 1.0 - l as f64 / (lag as f64 + 1.0) };
        for t in l..n {
            for i in 0..k {
                for j in 0..k {
                    // G_l and its transpose for l > 0, G_0 once
                    let v = g[t][i] * g[t - l][j];
                    s[i][j] += w * v;
                    if l > 0 {
                        s[j][i] += w * v;
                    }
                }
            }
        }
    }
    let var_diag = |i: usize| -> f64 { (0..k).map(|a| (0..k).map(|b| inv[i][a] * s[a][b] * inv[b][i]).sum::<f64>()).sum() };
    let se: Vec<f64> = (0..k).map(|i| var_diag(i).max(0.0).sqrt()).collect();
    let t: Vec<f64> = beta.iter().zip(&se).map(|(b, s)| if *s > 1e-14 { b / s } else { f64::NAN }).collect();
    let ybar = y.iter().sum::<f64>() / n as f64;
    let sst: f64 = y.iter().map(|v| (v - ybar).powi(2)).sum();
    let sse: f64 = e.iter().map(|v| v * v).sum();
    let r2 = if sst > 0.0 { 1.0 - sse / sst } else { f64::NAN };
    Some(Fit { beta, se, t, r2, n })
}

/// The lines of the page: the regression of the monthly excess (`excess`, key `YYYYMM`) on the six factors. Only the months that
/// both have are used. The lines hold aggregates only: no monthly value.
pub fn factor_text(excess: &BTreeMap<i64, f64>, f: &Factors) -> String {
    let mut t = String::from("\nFACTOR EXPOSURE (a description; the factors are not a pass rule)\n");
    let used: Vec<(i64, f64, [f64; 6])> = excess.iter().filter_map(|(m, v)| f.months.get(m).map(|x| (*m, *v, *x))).collect();
    let (Some(first), Some(last)) = (used.first(), used.last()) else {
        t.push_str("no month of the excess is in the factor files: no regression\n");
        return t;
    };
    let ym = |m: i64| format!("{}-{:02}", m / 100, m % 100);
    let y: Vec<f64> = used.iter().map(|u| u.1).collect();
    let x: Vec<Vec<f64>> = used.iter().map(|u| u.2.to_vec()).collect();
    let Some(fit) = ols_nw(&y, &x, NW_LAG) else {
        t.push_str(&format!("{} months in the factor files: too few for a regression with 6 factors, or the factors are collinear\n", used.len()));
        return t;
    };
    let pct = |v: f64| format!("{:+.2}%", 100.0 * v);
    t.push_str(&format!(
        "monthly excess of the sleeve over the benchmark on the 5 factors of Fama and French and the momentum factor (Mkt-RF, SMB, HML, RMW, CMA, Mom), with an intercept; {} months used, {} to {} ({} months of excess in the run); Newey-West standard errors, {NW_LAG} lags, Bartlett weights\n",
        fit.n,
        ym(first.0),
        ym(last.0),
        excess.len()
    ));
    let t_short = ols_nw(&y, &x, NW_LAG_SHORT).map_or(f64::NAN, |f| f.t[0]);
    t.push_str(&format!("intercept (alpha): {} a month, {} a year (times 12), t {:.2} ({NW_LAG} lags; t {:.2} with {NW_LAG_SHORT} lags)\n", pct(fit.beta[0]), pct(12.0 * fit.beta[0]), fit.t[0], t_short));
    for (i, name) in FACTOR_NAMES.iter().enumerate() {
        // the loadings are on the excess over the equal-weight benchmark: the market loading is relative, not a beta
        let label = if i == 0 { format!("{name} (relative)") } else { name.to_string() };
        t.push_str(&format!("  {label:<18} loading {:+.3}, t {:.2}\n", fit.beta[i + 1], fit.t[i + 1]));
    }
    t.push_str(&format!("R-squared {:.3}: the share of the variance of the monthly excess that the six factors explain\n", fit.r2));
    t.push_str(&format!("source: Kenneth R. French data library, files of {}, store copy; only aggregates are printed\n", f.date));
    t
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    /// A zip with one entry, written by hand. `sizes_after`: the local header has size 0 (the central directory has it).
    fn make_zip(name: &str, data: &[u8], deflate: bool, sizes_after: bool) -> Vec<u8> {
        let body = if deflate {
            let mut e = flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::default());
            e.write_all(data).unwrap();
            e.finish().unwrap()
        } else {
            data.to_vec()
        };
        let method: u16 = if deflate { 8 } else { 0 };
        let local_size = if sizes_after { 0 } else { body.len() as u32 };
        let mut z = Vec::new();
        z.extend(0x0403_4b50u32.to_le_bytes());
        z.extend([20, 0, 0, 0]);
        z.extend(method.to_le_bytes());
        z.extend([0u8; 4]); // time, date
        z.extend(0u32.to_le_bytes()); // crc (not read)
        z.extend(local_size.to_le_bytes());
        z.extend((data.len() as u32).to_le_bytes());
        z.extend((name.len() as u16).to_le_bytes());
        z.extend(3u16.to_le_bytes()); // extra length
        z.extend(name.as_bytes());
        z.extend([9, 9, 9]);
        z.extend(&body);
        let cd = z.len() as u32;
        z.extend(0x0201_4b50u32.to_le_bytes());
        z.extend([20, 0, 20, 0, 0, 0]);
        z.extend(method.to_le_bytes());
        z.extend([0u8; 8]); // time, date, crc
        z.extend((body.len() as u32).to_le_bytes());
        z.extend((data.len() as u32).to_le_bytes());
        z.extend((name.len() as u16).to_le_bytes());
        z.extend([0u8; 16]);
        z.extend(0u32.to_le_bytes()); // local header offset
        z.extend(name.as_bytes());
        let cd_len = z.len() as u32 - cd;
        z.extend(0x0605_4b50u32.to_le_bytes());
        z.extend([0u8; 4]);
        z.extend([1, 0, 1, 0]);
        z.extend(cd_len.to_le_bytes());
        z.extend(cd.to_le_bytes());
        z.extend([0, 0]);
        z
    }

    const FIVE: &str = "prose line\n\n,Mkt-RF,SMB,HML,RMW,CMA,RF\n202001,   1.00,  -2.00,   3.00,   4.00,  -5.00,   0.50\n202002,  -1.50,   0.25,   0.00,   0.10,   0.20,   0.40\n\n Annual Factors\n,Mkt-RF,SMB,HML,RMW,CMA,RF\n2020, 5.0, 1.0, 1.0, 1.0, 1.0, 1.0\n";

    #[test]
    fn the_zip_reader_gives_the_entry_for_stored_deflated_and_late_size() {
        for (deflate, late) in [(false, false), (true, false), (true, true), (false, true)] {
            let z = make_zip("a.csv", FIVE.as_bytes(), deflate, late);
            let (name, data) = unzip_first(&z).unwrap();
            assert_eq!(name, "a.csv");
            assert_eq!(data, FIVE.as_bytes(), "deflate {deflate} late {late}");
        }
        assert!(unzip_first(b"not a zip at all, no header").is_err());
    }

    #[test]
    fn the_monthly_table_is_in_fractions_stops_at_the_blank_line_and_refuses_another_header() {
        let rows = parse_monthly(FIVE, &FIVE_COLUMNS).unwrap();
        assert_eq!(rows.len(), 2, "the annual block is not read");
        assert_eq!(rows[0].0, 202001);
        assert!(close(rows[0].1[1], -0.02) && close(rows[0].1[5], 0.005));
        assert_eq!(rows[1].0, 202002);
        let e = parse_monthly(FIVE, &MOM_COLUMNS).unwrap_err();
        assert!(e.contains("not the expected one"), "{e}");
        let swapped = FIVE.replace("SMB,HML", "HML,SMB");
        assert!(parse_monthly(&swapped, &FIVE_COLUMNS).is_err());
        let mom = parse_monthly("x\n,Mom   \n202001,  2.00\n202002, -1.00\n\n,Mom\n2020, 1\n", &MOM_COLUMNS).unwrap();
        assert_eq!(mom.len(), 2);
        assert!(close(mom[0].1[0], 0.02));
    }

    #[test]
    fn the_two_tables_are_joined_on_the_month() {
        let five = parse_monthly(FIVE, &FIVE_COLUMNS).unwrap();
        let mom = vec![(202002, vec![0.07]), (202003, vec![0.01])];
        let j = join(&five, &mom);
        assert_eq!(j.len(), 1);
        assert!(close(j[&202002][5], 0.07) && close(j[&202002][0], -0.015));
    }

    #[test]
    fn an_exact_line_gives_the_exact_coefficients_and_r_squared_1() {
        let x: Vec<Vec<f64>> = [1.0, 3.0, 2.0, 5.0, 4.0, 7.0].iter().map(|v| vec![*v]).collect();
        let y: Vec<f64> = x.iter().map(|r| 0.01 + 0.5 * r[0]).collect();
        let f = ols_nw(&y, &x, 2).unwrap();
        assert!(close(f.beta[0], 0.01) && close(f.beta[1], 0.5));
        assert!(close(f.r2, 1.0));
        assert!(f.se[1] < 1e-9);
    }

    /// x = -2..2, y = 1, 0, 2, 1, 3: a = 1.4, b = 0.5, e = 0.6, -0.9, 0.6, -0.9, 0.6, SSE 2.7, SST 5.2. X'X = diag(5, 10).
    /// Lag 0: S = diag(2.7, 4.5), V = diag(0.04 * 2.7, 0.01 * 4.5). Lag 1: G1 + G1' = diag(-4.32, -4.32) with weight 0.5, so
    /// S = diag(0.54, 2.34) (the cross term is 0), V = diag(0.0216, 0.0234).
    fn noisy() -> (Vec<f64>, Vec<Vec<f64>>) {
        (vec![1.0, 0.0, 2.0, 1.0, 3.0], [-2.0, -1.0, 0.0, 1.0, 2.0].iter().map(|v| vec![*v]).collect())
    }

    #[test]
    fn the_standard_errors_match_the_hand_calculation_for_lag_0_and_lag_1() {
        let (y, x) = noisy();
        let f0 = ols_nw(&y, &x, 0).unwrap();
        assert!(close(f0.beta[0], 1.4) && close(f0.beta[1], 0.5));
        assert!(close(f0.r2, 1.0 - 2.7 / 5.2));
        assert!(close(f0.se[0], 0.108f64.sqrt()) && close(f0.se[1], 0.045f64.sqrt()));
        assert!(close(f0.t[1], 0.5 / 0.045f64.sqrt()));
        let f1 = ols_nw(&y, &x, 1).unwrap();
        assert!(close(f1.se[0], 0.0216f64.sqrt()) && close(f1.se[1], 0.0234f64.sqrt()));
        assert_eq!(f1.n, 5);
    }

    #[test]
    fn a_regression_with_too_few_rows_or_collinear_columns_gives_none() {
        let (y, x) = noisy();
        assert!(ols_nw(&y[..2], &x[..2], 1).is_none());
        let col: Vec<Vec<f64>> = x.iter().map(|r| vec![r[0], 2.0 * r[0]]).collect();
        assert!(ols_nw(&y, &col, 1).is_none());
    }

    #[test]
    fn the_factor_text_has_aggregates_and_the_citation_and_no_monthly_value() {
        // 30 months built from a simple rule: excess = 0.001 + 0.5 * Mkt-RF + a small term
        let mut months = BTreeMap::new();
        let mut excess = BTreeMap::new();
        for i in 0..30i64 {
            let m = 202001 + i % 12 + 100 * (i / 12);
            let v = |k: f64| ((i as f64 * k).sin()) * 0.02;
            months.insert(m, [v(1.0), v(2.1), v(3.3), v(4.7), v(5.9), v(6.1)]);
            excess.insert(m, 0.001 + 0.5 * v(1.0) + 0.0005 * (i as f64 * 7.7).cos());
        }
        let f = Factors { months, date: "2026-11-30".into() };
        let t = factor_text(&excess, &f);
        assert!(t.contains("FACTOR EXPOSURE (a description; the factors are not a pass rule)"));
        assert!(t.contains("30 months used, 2020-01 to 2022-06"), "{t}");
        assert!(t.contains("Mkt-RF (relative)  loading +0.5"), "{t}");
        // MIN-5 of the gate: the t of the page is the t of NW_LAG = 12 lags, and the t with 4 lags is printed beside it
        let used_y: Vec<f64> = excess.values().copied().collect();
        let used_x: Vec<Vec<f64>> = f.months.values().map(|r| r.to_vec()).collect();
        let (f12, f4, f0) = (ols_nw(&used_y, &used_x, 12).unwrap(), ols_nw(&used_y, &used_x, 4).unwrap(), ols_nw(&used_y, &used_x, 0).unwrap());
        assert_eq!(NW_LAG, 12);
        assert!(format!("{:.2}", f12.t[0]) != format!("{:.2}", f0.t[0]), "the series must tell lag 12 from lag 0");
        assert!(t.contains(&format!("t {:.2} (12 lags; t {:.2} with 4 lags)", f12.t[0], f4.t[0])), "{t}");
        assert!(t.contains("Newey-West standard errors, 12 lags"), "{t}");
        assert!(t.contains("files of 2026-11-30, store copy; only aggregates are printed"));
        assert_eq!(t.lines().count(), 12, "{t}");
    }

    #[test]
    fn a_month_with_a_missing_value_code_is_skipped_and_not_read_as_a_return() {
        // MIN-4 of the gate: the library writes -99.99 or -999 for a missing value
        let text = "head\n,A,B\n202001,1.00,2.00\n202002,-99.99,2.00\n202003,1.00,-999\n202004,-50.00,3.00\n\n";
        let rows = parse_monthly(text, &["A", "B"]).unwrap();
        assert_eq!(rows.iter().map(|r| r.0).collect::<Vec<_>>(), [202001, 202004]);
        assert!(close(rows[1].1[0], -0.5) && close(rows[1].1[1], 0.03));
    }

    #[test]
    fn the_newest_file_of_a_kind_is_the_largest_name() {
        let dir = std::env::temp_dir().join(format!("fa-french-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for n in ["F-F_Momentum_Factor_CSV_2026-10-31.zip", "F-F_Momentum_Factor_CSV_2026-11-30.zip", "F-F_Momentum_Factor_CSV_2026-11-30.meta.json", "other.zip"] {
            std::fs::write(dir.join(n), b"x").unwrap();
        }
        let p = newest_zip(&dir, MOM_PREFIX).unwrap();
        assert_eq!(p.file_name().unwrap().to_str().unwrap(), "F-F_Momentum_Factor_CSV_2026-11-30.zip");
        assert_eq!(date_of_name(&p), "2026-11-30");
        assert!(newest_zip(&dir, FIVE_PREFIX).is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn the_daily_table_has_8_digit_dates_and_ends_at_the_copyright_line() {
        let head = "made by CMPT\n\n,Mkt-RF,SMB,HML,RF\n";
        let cols = ["Mkt-RF", "SMB", "HML", "RF"];
        let text = format!("{head}19930129,   0.50, 0.1, 0.2, 0.01\n19930201,  -1.00, 0.1, 0.2, 0.02\n\nCopyright 2026 Kenneth R. French\n");
        let rows = parse_daily(&text, &cols).unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!((rows[0].0, rows[1].0), (19930129, 19930201));
        assert_eq!((rows[1].1[0], rows[1].1[3]), (-0.01, 0.0002));
        let e = parse_daily(&format!("{head}19930129,-99.99,0,0,0\n"), &cols).unwrap_err();
        assert_eq!(e, "the row of day 19930129 has a missing-value code");
        assert_eq!(parse_daily(&format!("{head}199301,0,0,0,0\n"), &cols).unwrap_err(), "the daily table has no row");
    }
}
