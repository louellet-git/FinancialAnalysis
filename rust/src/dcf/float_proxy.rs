//! The price proxy from the cover of the 10-K (ticket `T-20261202-sec-float-proxy`).
//!
//! A 10-K states the public float (`dei:EntityPublicFloat`): the market value of the shares of non-affiliates on the last
//! business day of the second fiscal quarter (the float date, the `end` of the fact). Divided by a share count, it gives a
//! price proxy for a company with no daily price (a company that left the market). The proxy is put on the basis of
//! the split-adjusted price files: the share count is multiplied by the splits with an ex date after the date of the count
//! (`<cache>/_corporate/splits.csv`, until the last date of the price file).
//!
//! Three share counts, because none covers all cases:
//! * (i) `dei:EntityCommonStockSharesOutstanding` of the same 10-K (same accession number; values of several classes add up);
//! * (ii-a) `us-gaap:CommonStockSharesOutstanding` with the `end` nearest to the float date, at most 120 days away;
//! * (ii-b) `us-gaap:WeightedAverageNumberOfSharesOutstandingBasic`, same rule (the shortest period when two tie).
//!
//! Only the first filing for an `end` counts (point in time; a later amendment does not change the row). Forms: 10-K, 10-K405, 10-KT.
//!
//! The SCALE FLAG uses SEC facts only, never a price. The float is sometimes in millions, or 1000 times too large, or has a
//! wrong exponent. The rules (each is cheap and has a reason):
//! * `float_huge`: the float is above 1e14 USD. No listed company has this float (the largest are near 4e12), so it is a wrong exponent.
//! * `float_units`: the float is below 1e6 USD while the count is above 1e7 shares. A float in millions or thousands looks like this.
//! * `price_range`: the raw price float / count is below 0.05 or above 25,000 USD. This catches the same errors where the float
//!   is wrong by 1000 and the count is right. The bounds are wide: the highest price of a listed share is below 10,000 (a few are above 500,000
//!   for the old Berkshire class A, which is not in the lists).
//! * `price_jump`: the split-adjusted proxy price is more than 10 times higher (or lower) than the proxy of BOTH the previous
//!   and the next year (30 times when only one neighbour exists). A true error is a spike that reverses. A true move of 10 times
//!   in one year in both directions is not possible. A neighbour that has a flag of the first three rules does not count.
//!
//! A neighbour with no clean count of the kind in question gives the price of its first other clean kind (the float is the same fact).
//!
//! What the rules do not catch: an error of less than 10 times that has no neighbour jump, and two wrong years in a row.

use crate::market::splits::{split_factor, Split};
use serde_json::Value;
use std::collections::BTreeMap;

/// The forms of an annual report with a cover float.
pub const FORMS: [&str; 3] = ["10-K", "10-K405", "10-KT"];
/// A count of (ii-a) or (ii-b) is valid when its `end` is at most this many days from the float date.
pub const SHARE_WINDOW_DAYS: i64 = 120;
pub const COUNT_NAMES: [&str; 3] = ["(i) cover", "(ii-a) outstanding", "(ii-b) weighted"];
pub const FLOAT_HUGE: f64 = 1e14;
pub const UNITS_FLOAT_BELOW: f64 = 1e6;
pub const UNITS_SHARES_ABOVE: f64 = 1e7;
pub const PRICE_MIN: f64 = 0.05;
pub const PRICE_MAX: f64 = 25_000.0;
/// The factor of `price_jump` with two neighbours, and with one neighbour.
pub const JUMP_TWO: f64 = 10.0;
pub const JUMP_ONE: f64 = 30.0;
/// A neighbour is the previous or next row when its float date is at most this many days away.
pub const NEIGHBOUR_DAYS: i64 = 800;

/// One proxy: a share count and the price from it.
#[derive(Debug, Clone, PartialEq)]
pub struct Proxy {
    pub shares: f64,
    /// The date of the count (`YYYY-MM-DD`).
    pub date: String,
    /// The filing date of the count (`YYYY-MM-DD`): the filing that gave the count. A decision at f reads the count only when this date
    /// is on or before f (`known_at`; A-205 amendment 2, finding G2 of the point-in-time review).
    pub filed: String,
    /// float / shares, as filed (no split).
    pub raw: f64,
    /// float / (shares x splits after the date of the count): the basis of the price files.
    pub price: f64,
    /// The scale flags of this count (`float_units`, `price_range`, `price_jump`).
    pub flags: Vec<&'static str>,
}

/// A company-year: one float fact.
#[derive(Debug, Clone, PartialEq)]
pub struct FloatRow {
    pub ticker: String,
    /// The float date.
    pub end: String,
    pub filed: String,
    pub form: String,
    pub float: f64,
    /// `float_huge` (no count needed).
    pub float_flags: Vec<&'static str>,
    pub proxy: [Option<Proxy>; 3],
}

impl FloatRow {
    /// The row has a scale flag for the count `k`.
    pub fn flagged(&self, k: usize) -> bool {
        !self.float_flags.is_empty() || self.proxy[k].as_ref().is_some_and(|p| !p.flags.is_empty())
    }
    pub fn day(&self) -> i64 {
        mapcheck::dates::parse(&self.end).unwrap_or(0)
    }
}

fn entries<'a>(facts: &'a Value, ns: &str, tag: &str, unit: &str) -> &'a [Value] {
    facts["facts"][ns][tag]["units"][unit].as_array().map(Vec::as_slice).unwrap_or(&[])
}

fn day_of(v: &Value, key: &str) -> Option<i64> {
    mapcheck::dates::parse(v[key].as_str()?)
}

fn positive(v: &Value) -> Option<f64> {
    v["val"].as_f64().filter(|x| x.is_finite() && *x > 0.0)
}

/// The first filing for each `end`: the entry with the smallest `filed` (the first in the list when equal).
fn first_by<'a>(list: impl Iterator<Item = &'a Value>, key: impl Fn(&Value) -> Option<String>) -> BTreeMap<String, &'a Value> {
    let mut out: BTreeMap<String, &Value> = BTreeMap::new();
    for v in list {
        let (Some(k), Some(f)) = (key(v), v["filed"].as_str()) else { continue };
        match out.get(&k) {
            Some(old) if old["filed"].as_str().unwrap_or("") <= f => {}
            _ => {
                out.insert(k, v);
            }
        }
    }
    out
}

/// The float rows of one company, flags set. `prices_last`: the last date of the price file of the ticker (a split with a later ex
/// date is not in the prices); use `9999-12-31` when the company has no price file.
pub fn rows_from_facts(ticker: &str, facts: &Value, splits: &[Split], prices_last: &str) -> Vec<FloatRow> {
    let floats = first_by(
        entries(facts, "dei", "EntityPublicFloat", "USD").iter().filter(|v| v["form"].as_str().is_some_and(|f| FORMS.contains(&f)) && positive(v).is_some()),
        |v| v["end"].as_str().filter(|e| mapcheck::dates::parse(e).is_some()).map(String::from),
    );
    let cover = entries(facts, "dei", "EntityCommonStockSharesOutstanding", "shares");
    let outstanding = first_by(entries(facts, "us-gaap", "CommonStockSharesOutstanding", "shares").iter().filter(|v| positive(v).is_some()), |v| v["end"].as_str().map(String::from));
    let weighted = first_by(
        entries(facts, "us-gaap", "WeightedAverageNumberOfSharesOutstandingBasic", "shares").iter().filter(|v| positive(v).is_some() && v["start"].is_string()),
        |v| Some(format!("{}|{}", v["start"].as_str()?, v["end"].as_str()?)),
    );
    let mut rows = vec![];
    for (end, f) in &floats {
        let Some(float) = positive(f) else { continue };
        let fday = mapcheck::dates::parse(end).unwrap();
        // (i): the facts of the same filing; distinct values add up (one for each class).
        let accn = f["accn"].as_str().unwrap_or("");
        let mut vals: Vec<f64> = vec![];
        let mut cdate = String::new();
        let mut cfiled = String::new();
        for c in cover.iter().filter(|c| c["accn"].as_str() == Some(accn) && !accn.is_empty()) {
            if let Some(x) = positive(c) {
                if !vals.contains(&x) {
                    vals.push(x);
                }
                if cdate.is_empty() {
                    cdate = c["end"].as_str().unwrap_or("").to_string();
                    cfiled = c["filed"].as_str().unwrap_or("").to_string();
                }
            }
        }
        let count_i = (!vals.is_empty() && mapcheck::dates::parse(&cdate).is_some()).then(|| (vals.iter().sum::<f64>(), cdate, cfiled));
        // (ii-a): the nearest `end`.
        let count_a = nearest(outstanding.values().copied(), fday);
        // (ii-b): the nearest `end`; the shortest period when two tie.
        let count_b = nearest(weighted.values().copied(), fday);
        let make = |c: Option<(f64, String, String)>| {
            c.map(|(shares, date, filed)| {
                let factor = split_factor(splits, ticker, &date, prices_last);
                Proxy { shares, raw: float / shares, price: float / (shares * factor), date, filed, flags: vec![] }
            })
        };
        rows.push(FloatRow {
            ticker: ticker.to_string(),
            end: end.clone(),
            filed: f["filed"].as_str().unwrap_or("").to_string(),
            form: f["form"].as_str().unwrap_or("").to_string(),
            float,
            float_flags: vec![],
            proxy: [make(count_i), make(count_a), make(count_b)],
        });
    }
    apply_flags(&mut rows);
    rows
}

/// The value with the `end` nearest to `fday` (at most `SHARE_WINDOW_DAYS`); a tie goes to the earlier `end`, then to the shorter period.
fn nearest<'a>(list: impl Iterator<Item = &'a Value>, fday: i64) -> Option<(f64, String, String)> {
    let mut best: Option<(i64, i64, i64, &Value)> = None;
    for v in list {
        let Some(end) = day_of(v, "end") else { continue };
        let dist = (end - fday).abs();
        if dist > SHARE_WINDOW_DAYS {
            continue;
        }
        let len = day_of(v, "start").map(|s| end - s).unwrap_or(0);
        let key = (dist, end, len);
        if best.as_ref().is_none_or(|b| key < (b.0, b.1, b.2)) {
            best = Some((dist, end, len, v));
        }
    }
    best.map(|(_, _, _, v)| (v["val"].as_f64().unwrap(), v["end"].as_str().unwrap().to_string(), v["filed"].as_str().unwrap_or("").to_string()))
}

/// What a decision at `f` knows of the rows of one company: the rows filed on or before `f`, and in each of them only the share counts
/// that were filed on or before `f` (a count with a later or unknown filing date is dropped, not replaced). The scale flags are NOT set
/// again here: call `apply_flags` on the result. The one place of this rule (decision side `proxy_at`, and the truncation of part P).
pub fn known_at(rows: &[FloatRow], f: &str) -> Vec<FloatRow> {
    rows.iter()
        .filter(|r| r.filed.as_str() <= f)
        .map(|r| {
            let mut x = r.clone();
            for p in x.proxy.iter_mut() {
                if p.as_ref().is_some_and(|c| c.filed.is_empty() || c.filed.as_str() > f) {
                    *p = None;
                }
            }
            x
        })
        .collect()
}

/// Set the scale flags of the rows of one company (sorted by float date). SEC facts only.
pub fn apply_flags(rows: &mut [FloatRow]) {
    rows.sort_by(|a, b| a.end.cmp(&b.end));
    for r in rows.iter_mut() {
        r.float_flags = if r.float > FLOAT_HUGE { vec!["float_huge"] } else { vec![] };
        let float = r.float;
        for p in r.proxy.iter_mut().flatten() {
            p.flags.clear();
            if float < UNITS_FLOAT_BELOW && p.shares > UNITS_SHARES_ABOVE {
                p.flags.push("float_units");
            }
            if p.raw < PRICE_MIN || p.raw > PRICE_MAX {
                p.flags.push("price_range");
            }
        }
    }
    let n = rows.len();
    for k in 0..3 {
        // the neighbour test uses only neighbours with no flag of the first rules
        // A neighbour with no clean count of the kind `k` (absent, or flagged by a first rule) gives the price of its first other kind with no flag (the float is the same fact; only the
        // count differs). Without this, a kind with no clean neighbour of its own kind stays unflagged while the other kinds of the row are flagged.
        let clean: Vec<Option<f64>> = rows
            .iter()
            .map(|r| {
                // a `price_jump` flag of an earlier pass over another kind does not make the neighbour unclean
                let ok = |j: usize| r.proxy[j].as_ref().filter(|p| p.flags.iter().all(|f| *f == "price_jump") && r.float_flags.is_empty()).map(|p| p.price);
                ok(k).or_else(|| (0..3).find_map(ok))
            })
            .collect();
        let days: Vec<i64> = rows.iter().map(|r| r.day()).collect();
        for i in 0..n {
            let Some(p) = rows[i].proxy[k].as_ref().map(|p| p.price) else { continue };
            let mut ratios = vec![];
            if i > 0 && days[i] - days[i - 1] <= NEIGHBOUR_DAYS {
                ratios.extend(clean[i - 1].map(|q| p / q));
            }
            if i + 1 < n && days[i + 1] - days[i] <= NEIGHBOUR_DAYS {
                ratios.extend(clean[i + 1].map(|q| p / q));
            }
            let big = if ratios.len() >= 2 { JUMP_TWO } else { JUMP_ONE };
            if !ratios.is_empty() && (ratios.iter().all(|r| *r > big) || ratios.iter().all(|r| *r < 1.0 / big)) {
                rows[i].proxy[k].as_mut().unwrap().flags.push("price_jump");
            }
        }
    }
}

/// The proxies of tickers, read from the cache: the rows of each ticker and the last date of its price file.
pub fn load_rows(cache: &std::path::Path, ticker: &str, splits: &[Split]) -> Option<(Vec<FloatRow>, Vec<(i64, f64)>)> {
    let facts = crate::market::splits::read_company_facts(cache, ticker)?;
    let series = super::walkforward::price_file(cache, ticker).unwrap_or_default();
    let prices = super::auto_returns::days_of(&series);
    let last = series.last().map(|(d, _)| d.get(..10).unwrap_or("9999-12-31").to_string()).unwrap_or_else(|| "9999-12-31".to_string());
    Some((rows_from_facts(ticker, &facts, splits, &last), prices))
}

/// The close on or before `day`, at most `max_gap` days before.
pub fn close_on_or_before(prices: &[(i64, f64)], day: i64, max_gap: i64) -> Option<f64> {
    let i = prices.partition_point(|(d, _)| *d <= day);
    i.checked_sub(1).map(|j| prices[j]).filter(|(d, _)| day - *d <= max_gap).map(|(_, c)| c)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn split(t: &str, d: &str, f: f64) -> Split {
        Split { ticker: t.into(), ex_date: d.into(), old_rate: 1.0, new_rate: f, factor: f, kind: "forward".into(), sec_check: String::new() }
    }

    fn facts() -> Value {
        json!({"facts": {
            "dei": {
                "EntityPublicFloat": {"units": {"USD": [
                    {"end": "2020-06-30", "val": 1000.0e6, "accn": "A1", "form": "10-K", "filed": "2021-02-10"},
                    {"end": "2020-06-30", "val": 9999.0e6, "accn": "A2", "form": "10-K/A", "filed": "2021-03-01"},
                    {"end": "2020-06-30", "val": 1111.0e6, "accn": "A3", "form": "10-K", "filed": "2021-05-01"},
                    {"end": "2020-09-30", "val": 5.0e6, "accn": "Q1", "form": "10-Q", "filed": "2020-11-01"}
                ]}},
                "EntityCommonStockSharesOutstanding": {"units": {"shares": [
                    {"end": "2021-02-01", "val": 10.0e6, "accn": "A1", "form": "10-K", "filed": "2021-02-10"},
                    {"end": "2021-04-20", "val": 11.0e6, "accn": "A3", "form": "10-K", "filed": "2021-05-01"}
                ]}}
            },
            "us-gaap": {
                "CommonStockSharesOutstanding": {"units": {"shares": [
                    {"end": "2020-06-30", "val": 9.0e6, "accn": "Q2", "form": "10-Q", "filed": "2020-08-01"},
                    {"end": "2020-12-31", "val": 9.5e6, "accn": "A1", "form": "10-K", "filed": "2021-02-10"},
                    {"end": "2019-12-31", "val": 8.0e6, "accn": "A0", "form": "10-K", "filed": "2020-02-10"}
                ]}},
                "WeightedAverageNumberOfSharesOutstandingBasic": {"units": {"shares": [
                    {"start": "2020-04-01", "end": "2020-06-30", "val": 9.1e6, "accn": "Q2", "form": "10-Q", "filed": "2020-08-01"},
                    {"start": "2020-01-01", "end": "2020-06-30", "val": 9.2e6, "accn": "Q2", "form": "10-Q", "filed": "2020-08-01"},
                    {"start": "2020-01-01", "end": "2020-12-31", "val": 9.3e6, "accn": "A1", "form": "10-K", "filed": "2021-02-10"}
                ]}}
            }
        }})
    }

    #[test]
    fn the_first_filing_for_an_end_counts_and_other_forms_do_not() {
        let rows = rows_from_facts("T", &facts(), &[], "2026-01-01");
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].float, 1000.0e6);
        assert_eq!(rows[0].filed, "2021-02-10");
        assert_eq!(rows[0].form, "10-K");
    }

    #[test]
    fn the_proxy_price_with_a_split_between_the_dates() {
        // float 1000e6, cover count 10e6 on 2021-02-01: raw price 100. A 2:1 split on 2021-06-01 (after the count): adjusted 50.
        // A 3:1 split on 2019-01-01 (before the count) does not count.
        let splits = [split("T", "2021-06-01", 2.0), split("T", "2019-01-01", 3.0), split("OTHER", "2021-06-01", 5.0)];
        let rows = rows_from_facts("T", &facts(), &splits, "2026-01-01");
        let p = rows[0].proxy[0].as_ref().unwrap();
        assert_eq!(p.date, "2021-02-01");
        assert!((p.raw - 100.0).abs() < 1e-9);
        assert!((p.price - 50.0).abs() < 1e-9);
        // a split after the last date of the price file is not in the prices: no adjustment
        let rows = rows_from_facts("T", &facts(), &splits, "2021-05-01");
        assert!((rows[0].proxy[0].as_ref().unwrap().price - 100.0).abs() < 1e-9);
    }

    #[test]
    fn the_other_counts_take_the_nearest_end_inside_the_window() {
        let rows = rows_from_facts("T", &facts(), &[], "2026-01-01");
        // (ii-a): 2020-06-30 is the float date itself (9.0e6)
        assert_eq!(rows[0].proxy[1].as_ref().unwrap().shares, 9.0e6);
        // (ii-b): two periods end on the float date: the shorter one (9.1e6) wins
        assert_eq!(rows[0].proxy[2].as_ref().unwrap().shares, 9.1e6);
        // no count within 120 days: none
        let mut f = facts();
        f["facts"]["us-gaap"]["CommonStockSharesOutstanding"]["units"]["shares"] = json!([{"end": "2021-01-01", "val": 9.0e6, "accn": "x", "form": "10-K", "filed": "2021-02-10"}]);
        assert!(rows_from_facts("T", &f, &[], "2026-01-01")[0].proxy[1].is_none());
    }

    #[test]
    fn the_cover_count_must_be_of_the_same_filing_and_classes_add_up() {
        let mut f = facts();
        f["facts"]["dei"]["EntityCommonStockSharesOutstanding"]["units"]["shares"] = json!([
            {"end": "2021-02-01", "val": 6.0e6, "accn": "A1", "form": "10-K", "filed": "2021-02-10"},
            {"end": "2021-02-01", "val": 4.0e6, "accn": "A1", "form": "10-K", "filed": "2021-02-10"},
            {"end": "2021-02-01", "val": 4.0e6, "accn": "A1", "form": "10-K", "filed": "2021-02-10"},
            {"end": "2021-02-01", "val": 99.0e6, "accn": "OTHER", "form": "10-K", "filed": "2021-02-10"}
        ]);
        assert_eq!(rows_from_facts("T", &f, &[], "2026-01-01")[0].proxy[0].as_ref().unwrap().shares, 10.0e6);
        f["facts"]["dei"]["EntityCommonStockSharesOutstanding"]["units"]["shares"] = json!([]);
        assert!(rows_from_facts("T", &f, &[], "2026-01-01")[0].proxy[0].is_none());
    }

    fn row(end: &str, float: f64, shares: f64, price: f64) -> FloatRow {
        let p = Proxy { shares, date: end.into(), filed: end.into(), raw: float / shares, price, flags: vec![] };
        FloatRow { ticker: "T".into(), end: end.into(), filed: end.into(), form: "10-K".into(), float, float_flags: vec![], proxy: [Some(p), None, None] }
    }
    fn flags(r: &FloatRow) -> Vec<&'static str> {
        let mut v = r.float_flags.clone();
        v.extend(r.proxy[0].as_ref().unwrap().flags.iter().copied());
        v
    }

    #[test]
    fn rule_float_huge() {
        let mut rows = vec![row("2020-06-30", 2.56e18, 1e8, 50.0), row("2021-06-30", 5e9, 1e8, 50.0)];
        apply_flags(&mut rows);
        assert!(rows[0].float_flags.contains(&"float_huge"));
        assert!(rows[1].float_flags.is_empty());
    }

    #[test]
    fn rule_float_units() {
        // 5e5 USD with 2e7 shares: a float in millions. 5e8 with 2e7 shares: price 25, kept.
        let mut rows = vec![row("2020-06-30", 5e5, 2e7, 0.025), row("2021-06-30", 5e8, 2e7, 25.0)];
        apply_flags(&mut rows);
        assert!(flags(&rows[0]).contains(&"float_units"));
        assert!(flags(&rows[1]).is_empty());
    }

    #[test]
    fn rule_price_range() {
        let mut rows = vec![row("2020-06-30", 1e9, 1e3, 1e6), row("2021-06-30", 1e9, 1e12, 1e-3), row("2022-06-30", 1e9, 1e6, 1000.0)];
        apply_flags(&mut rows);
        assert!(flags(&rows[0]).contains(&"price_range"));
        assert!(flags(&rows[1]).contains(&"price_range"));
        assert!(flags(&rows[2]).is_empty());
    }

    #[test]
    fn rule_price_jump() {
        // a spike that reverses: 50, 800, 52. The prices are inside the raw range, so only the neighbour rule fires
        let mut rows = vec![row("2019-06-30", 5e9, 1e8, 50.0), row("2020-06-30", 8e10, 1e8, 800.0), row("2021-06-30", 5.2e9, 1e8, 52.0), row("2022-06-30", 6e9, 1e8, 60.0)];
        apply_flags(&mut rows);
        assert!(flags(&rows[1]).contains(&"price_jump"));
        assert!(flags(&rows[0]).is_empty(), "{:?}", flags(&rows[0]));
        assert!(flags(&rows[2]).is_empty() && flags(&rows[3]).is_empty());
        // a real rise of 20x that stays: the next year is also high, so the row is kept
        let mut rows = vec![row("2019-06-30", 1e9, 1e8, 10.0), row("2020-06-30", 2e10, 1e8, 200.0), row("2021-06-30", 2.4e10, 1e8, 240.0)];
        apply_flags(&mut rows);
        assert!(flags(&rows[1]).is_empty());
        // one neighbour only: 30 times needed. 25x is kept, 40x is flagged
        let mut rows = vec![row("2019-06-30", 1e9, 1e8, 10.0), row("2020-06-30", 2.5e10, 1e8, 250.0)];
        apply_flags(&mut rows);
        assert!(flags(&rows[1]).is_empty());
        let mut rows = vec![row("2019-06-30", 1e9, 1e8, 10.0), row("2020-06-30", 4e10, 1e8, 400.0)];
        apply_flags(&mut rows);
        assert!(flags(&rows[1]).contains(&"price_jump"));
        // neighbours more than 800 days away do not count
        let mut rows = vec![row("2015-06-30", 1e9, 1e8, 10.0), row("2020-06-30", 4e10, 1e8, 400.0)];
        apply_flags(&mut rows);
        assert!(flags(&rows[1]).is_empty());
    }

    #[test]
    fn price_jump_uses_a_neighbour_of_another_count_kind_when_the_own_kind_is_absent() {
        // The structure of the finding (CIK 12239, decision side): the earlier row has the counts (i) and (ii-a) only, the row has all three,
        // and no later row is public. The price of the row is 6000 times the earlier one. Before the fix only the kinds (i) and (ii-a) were
        // flagged; (ii-b) had no neighbour of its own kind and stayed clean, and the point took its price.
        let mk = |end: &str, float: f64, shares: f64, kinds: [bool; 3]| {
            let p = |on: bool| on.then(|| Proxy { shares, date: end.into(), filed: end.into(), raw: float / shares, price: float / shares, flags: vec![] });
            FloatRow { ticker: "T".into(), end: end.into(), filed: end.into(), form: "10-K".into(), float, float_flags: vec![], proxy: [p(kinds[0]), p(kinds[1]), p(kinds[2])] }
        };
        let mut rows = vec![mk("2014-06-30", 5e7, 2.8e7, [true, true, false]), mk("2015-06-30", 2.4e10, 2.4e6, [true, true, true])];
        apply_flags(&mut rows);
        for k in 0..3 {
            assert!(rows[1].flagged(k), "kind {k}");
            assert!(rows[1].proxy[k].as_ref().unwrap().flags.contains(&"price_jump"), "kind {k}");
        }
        // a neighbour with none of the kinds clean gives no test: the row stays unflagged
        let mut rows = vec![mk("2014-06-30", 5e7, 2.8e7, [false, false, false]), mk("2015-06-30", 2.4e10, 2.4e6, [true, true, true])];
        apply_flags(&mut rows);
        assert!(!rows[1].flagged(2));
    }

    #[test]
    fn price_jump_between_two_different_counts_and_with_no_clean_neighbour_of_the_same_kind() {
        let mk = |end: &str, float: f64, shares: [Option<f64>; 3]| {
            let p = |s: Option<f64>| s.map(|s| Proxy { shares: s, date: end.into(), filed: end.into(), raw: float / s, price: float / s, flags: vec![] });
            FloatRow { ticker: "T".into(), end: end.into(), filed: end.into(), form: "10-K".into(), float, float_flags: vec![], proxy: [p(shares[0]), p(shares[1]), p(shares[2])] }
        };
        // (a) the earlier row has the kind (i) only, the row has the kind (ii-b) only: a jump between two different kinds
        let mut rows = vec![mk("2014-06-30", 5e7, [Some(2.8e7), None, None]), mk("2015-06-30", 2.4e10, [None, None, Some(2.4e6)])];
        apply_flags(&mut rows);
        assert!(rows[1].proxy[2].as_ref().unwrap().flags.contains(&"price_jump"));
        // (b) the earlier row has the kind (i) with a flag of a first rule (price_range) and the kind (ii-a) clean; the row has (i) only
        let mut rows = vec![mk("2014-06-30", 5e7, [Some(1e3), Some(2.8e7), None]), mk("2015-06-30", 2.4e10, [Some(2.4e6), None, None])];
        apply_flags(&mut rows);
        assert!(rows[0].proxy[0].as_ref().unwrap().flags.contains(&"price_range"));
        assert!(rows[1].proxy[0].as_ref().unwrap().flags.contains(&"price_jump"));
    }

    #[test]
    fn the_close_on_or_before() {
        let p = vec![(100, 1.0), (103, 2.0), (110, 3.0)];
        assert_eq!(close_on_or_before(&p, 103, 7), Some(2.0));
        assert_eq!(close_on_or_before(&p, 109, 7), Some(2.0));
        assert_eq!(close_on_or_before(&p, 111, 7), Some(3.0));
        assert_eq!(close_on_or_before(&p, 118, 7), None);
        assert_eq!(close_on_or_before(&p, 99, 7), None);
    }
}
