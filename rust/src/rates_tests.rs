//! Tests of `rates`, `bonds` and `verdict_rates`. No test uses the network or Python.
//!
//! `parity_with_python`: the expected values in `tests/fixtures/rates/expected.json` come from
//! the Python code (`financial_analysis/rates.py`, `bonds.py`, `scripts/verdict.py`), run on the
//! same input files before the Rust code was written. The Treasury files, the New York Fed
//! files and the BLS file are real saved answers. The FRED series (`fred.json`) are made up:
//! this container gets no answer from FRED. The ICE and Moody's cases of the Python code left with
//! the ICE and Moody's series (their terms do not permit a stored copy): the cost of debt tests are below.

use crate::bonds::{latest, rating_bucket};
use crate::dcf::model::ModelSpec;
use crate::rates::*;
use serde_json::{json, Value};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::rc::Rc;

fn fixture_dir() -> PathBuf {
    PathBuf::from(format!("{}/tests/fixtures/rates", env!("CARGO_MANIFEST_DIR")))
}

fn read(name: &str) -> String {
    let p = fixture_dir().join(name);
    std::fs::read_to_string(&p).unwrap_or_else(|e| panic!("{}: {e}", p.display()))
}

/// The saved answers, found by the URL; every URL is logged.
struct FixtureNet {
    fred: Value,
    log: Rc<RefCell<Vec<String>>>,
}

impl FixtureNet {
    fn new() -> (FixtureNet, Rc<RefCell<Vec<String>>>) {
        let log = Rc::new(RefCell::new(Vec::new()));
        (FixtureNet { fred: serde_json::from_str(&read("fred.json")).unwrap(), log: log.clone() }, log)
    }
}

impl Net for FixtureNet {
    fn get(&mut self, url: &str) -> Res<String> {
        self.log.borrow_mut().push(url.to_string());
        if url.contains("daily-treasury-rate-archives") {
            let kind = if url.contains("par-real-yield") { "real" } else { "nominal" };
            let year = url.strip_suffix(".csv").map(|u| &u[u.len() - 4..]).unwrap_or("");
            let p = fixture_dir().join(format!("treasury_{kind}_{year}.csv"));
            return std::fs::read_to_string(&p).map_err(|_| format!("HTTP 404 for {url}"));
        }
        if url.contains("newyorkfed") {
            let rate = url.split("/rates/").nth(1).and_then(|r| r.split('/').nth(1)).unwrap_or("");
            return Ok(read(&format!("nyfed_{rate}.json")));
        }
        if url.contains("fredgraph") {
            let sid = url.split("id=").nth(1).and_then(|r| r.split('&').next()).unwrap_or("");
            return self.fred.get(sid).and_then(|v| v.as_str()).map(str::to_string).ok_or_else(|| format!("HTTP 404 for {url}"));
        }
        Err(format!("unexpected url {url}"))
    }
    fn post_json(&mut self, url: &str, _body: &str) -> Res<String> {
        self.log.borrow_mut().push(format!("POST {url}"));
        Ok(read("bls_cpi.json"))
    }
}

/// A fake that answers from a function.
type Answer = Box<dyn FnMut(&str) -> Res<String>>;
struct FnNet(Answer, Rc<RefCell<usize>>);

impl Net for FnNet {
    fn get(&mut self, url: &str) -> Res<String> {
        *self.1.borrow_mut() += 1;
        (self.0)(url)
    }
    fn post_json(&mut self, url: &str, _body: &str) -> Res<String> {
        *self.1.borrow_mut() += 1;
        (self.0)(url)
    }
}

fn tmp(name: &str) -> PathBuf {
    let p = std::env::temp_dir().join(format!("fa-rates-test-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&p);
    p
}

const TODAY: &str = "2026-11-19";

fn day(s: &str) -> Option<i64> {
    Some(mapcheck::dates::parse(s).unwrap())
}

fn fixture_rates(name: &str) -> (Rates, Rc<RefCell<Vec<String>>>) {
    let (net, log) = FixtureNet::new();
    let cache = tmp(name);
    // The HQM curve comes from the Treasury files in the cache (not from the net): a fixture file with the same numbers as `fred.json`.
    let hqm = crate::hqm::dir(&cache);
    std::fs::create_dir_all(&hqm).unwrap();
    std::fs::write(hqm.join("hqm_24_28.xls"), std::fs::read(fixture_dir().join("treasury_hqm").join("hqm_24_28.xls")).unwrap()).unwrap();
    (Rates::with_net(cache, Box::new(net), day(TODAY).unwrap()), log)
}

// ---------------------------------------------------------------------------
// Parity with the Python output
// ---------------------------------------------------------------------------

fn close(a: &Value, b: &Value, path: &str, bad: &mut Vec<String>) {
    match (a, b) {
        (Value::Object(x), Value::Object(y)) => {
            for k in x.keys().chain(y.keys()) {
                match (x.get(k), y.get(k)) {
                    (Some(u), Some(v)) => close(u, v, &format!("{path}/{k}"), bad),
                    (u, v) => bad.push(format!("{path}/{k}: rust {u:?} python {v:?}")),
                }
            }
        }
        (Value::Array(x), Value::Array(y)) => {
            if x.len() != y.len() {
                bad.push(format!("{path}: length rust {} python {}", x.len(), y.len()));
            } else {
                for (i, (u, v)) in x.iter().zip(y).enumerate() {
                    close(u, v, &format!("{path}[{i}]"), bad);
                }
            }
        }
        (Value::Number(x), Value::Number(y)) => {
            let (x, y) = (x.as_f64().unwrap(), y.as_f64().unwrap());
            if (x - y).abs() > 1e-9 * y.abs().max(1.0) {
                bad.push(format!("{path}: rust {x:?} python {y:?}"));
            }
        }
        _ => {
            if a != b {
                bad.push(format!("{path}: rust {a} python {b}"));
            }
        }
    }
}

fn s(a: &Value, k: &str) -> Option<String> {
    a.get(k).and_then(|v| v.as_str()).map(str::to_string)
}

fn b(a: &Value, k: &str) -> bool {
    a.get(k).and_then(|v| v.as_bool()).unwrap_or(false)
}

fn to_v<T: serde::Serialize>(r: Res<T>) -> Res<Value> {
    r.map(|v| serde_json::to_value(v).unwrap())
}

fn date_map(r: Res<BTreeMap<i64, f64>>) -> Res<Value> {
    r.map(|m| Value::Object(m.into_iter().map(|(d, v)| (mapcheck::dates::format(d), json!(v))).collect()))
}

fn run_case(kind: &str, a: &Value, rates: &mut Rates) -> Res<Value> {
    let on = match s(a, "on") {
        Some(t) => day(&t),
        None => None,
    };
    let tenor = s(a, "tenor").unwrap_or_else(|| "10Y".into());
    let real = b(a, "real");
    match kind {
        "rates_yield" => to_v(rates.treasury_yield(&tenor, on, real)),
        "rates_curve" => to_v(rates.curve(on, real)),
        "rates_history" => date_map(rates.treasury_history(&tenor, day(&s(a, "start").unwrap()), s(a, "end").and_then(|e| day(&e)), real)),
        "rates_nyfed" => to_v(rates.nyfed_rate(&s(a, "rate").unwrap_or_else(|| "SOFR".into()), on)),
        "rates_inflation" => to_v(rates.inflation_snapshot(on)),
        "rates_snapshot" => rates.snapshot(on).map(|snap| {
            let mut v = serde_json::to_value(snap).unwrap();
            // Python gave no `real` field for the two curves; the Rust type has it.
            for c in ["nominal_curve", "real_curve"] {
                v[c].as_object_mut().unwrap().remove("real");
            }
            v
        }),
        "rates_fred" => date_map(rates.fred_series(&s(a, "series").unwrap(), s(a, "start").and_then(|t| day(&t)), !b(a, "raw"))),
        "rates_check" => to_v(rates.check(a["days"].as_i64().unwrap())),
        "bonds_hqm" => to_v(rates.hqm_curve(on)),
        "verdict" => {
            let repo = PathBuf::from(format!("{}/..", env!("CARGO_MANIFEST_DIR")));
            let ticker = s(a, "ticker").unwrap();
            let mut spec = ModelSpec::load(&repo, &ticker).map_err(|e| e.0)?.ok_or("no model")?;
            let rf_date = s(a, "rf_date").unwrap();
            let (sp, ctx) = crate::verdict_rates::rates_context(&spec, rates, &rf_date, s(a, "base_date").as_deref())?;
            spec = sp;
            let mut credit = None;
            if let Some(r) = s(a, "rating") {
                let (sp, c) = crate::verdict_rates::credit_context(&spec, rates, &r, &rf_date, ctx.rf.value)?;
                spec = sp;
                credit = Some(c);
            }
            let v = crate::dcf::cli::verdict_for_spec(
                &spec,
                &ticker,
                a["price"].as_f64().unwrap(),
                a["sims"].as_u64().unwrap() as u32,
                a["seed"].as_i64().unwrap(),
                Some(ctx),
                credit,
            )
            .map_err(|e| e.0)?;
            Ok(serde_json::to_value(v).unwrap())
        }
        other => panic!("unknown case kind {other}"),
    }
}

#[test]
fn parity_with_python() {
    let exp: Value = serde_json::from_str(&read("expected.json")).unwrap();
    assert_eq!(exp["today"], TODAY);
    let mut bad = Vec::new();
    let mut n_ok = 0;
    for c in exp["cases"].as_array().unwrap() {
        let name = c["name"].as_str().unwrap();
        let (mut rates, _) = fixture_rates(name);
        let got = run_case(c["kind"].as_str().unwrap(), &c["args"], &mut rates);
        match (got, c.get("expect"), c.get("error")) {
            (Ok(v), Some(e), None) => {
                let mut local = Vec::new();
                close(&v, e, name, &mut local);
                bad.extend(local);
                n_ok += 1;
            }
            (Err(m), None, Some(e)) => {
                // Python prints the text of a KeyError inside quotes
                let want = e["message"].as_str().unwrap();
                let want = want.strip_prefix('"').and_then(|w| w.strip_suffix('"')).unwrap_or(want);
                if m != want {
                    bad.push(format!("{name}: error rust '{m}' python '{want}'"));
                }
            }
            (got, e, err) => bad.push(format!("{name}: rust {got:?}, python expect {e:?} error {err:?}")),
        }
        let _ = std::fs::remove_dir_all(tmp(name));
    }
    assert!(bad.is_empty(), "{} differences:\n{}", bad.len(), bad.iter().take(25).cloned().collect::<Vec<_>>().join("\n"));
    assert!(n_ok >= 24, "too few cases compared: {n_ok}");
}

// ---------------------------------------------------------------------------
// Parsers (the tests of tests/test_rates.py)
// ---------------------------------------------------------------------------

const NOMINAL_2004: &str = "Date,\"1 Mo\",\"3 Mo\",\"6 Mo\",\"1 Yr\",\"2 Yr\",\"3 Yr\",\"5 Yr\",\"7 Yr\",\"10 Yr\",\"20 Yr\"\n\
12/31/2004,1.89,2.22,2.59,2.75,3.08,3.25,3.63,3.94,4.24,4.85\n";
const REAL: &str = "Date,\"5 YR\",\"7 YR\",\"10 YR\",\"20 YR\",\"30 YR\"\n11/18/2026,2.66,2.76,2.88,3.12,3.25\n";

#[test]
fn tenor_headers_are_normalized() {
    for (h, e) in [("1 Mo", "1M"), ("1.5 Month", "1.5M"), ("4 Mo", "4M"), ("1 Yr", "1Y"), ("10 Yr", "10Y"), ("10 YR", "10Y"), (" 30 Yr ", "30Y")] {
        assert_eq!(normalize_tenor(h).unwrap(), e, "{h}");
    }
    assert!(normalize_tenor("LT COMPOSITE").is_err());
}

#[test]
fn treasury_csv_gives_decimals_and_skips_blank_cells() {
    let c = parse_treasury_csv(&read("treasury_nominal_2026.csv")).unwrap();
    let jan2 = &c[&day("2026-01-02").unwrap()];
    assert_eq!(jan2["10Y"], 0.0419);
    assert_eq!(jan2["1.5M"], 0.0371);
    let old = &parse_treasury_csv(NOMINAL_2004).unwrap()[&day("2004-12-31").unwrap()];
    assert!(!old.contains_key("30Y") && !old.contains_key("2M"));
    assert_eq!(old["20Y"], 0.0485);
    // a byte order mark and the real curve
    let r = &parse_treasury_csv(&format!("\u{feff}{REAL}")).unwrap()[&day("2026-11-18").unwrap()];
    assert_eq!(r.len(), 5);
    assert_eq!((r["5Y"], r["30Y"]), (0.0266, 0.0325));
    assert!(parse_treasury_csv("<html>maintenance</html>").is_err());
}

#[test]
fn csv_lines_with_quotes() {
    assert_eq!(split_csv_line("Date,\"1 Mo\",\"a,b\",\"say \"\"x\"\"\""), vec!["Date", "1 Mo", "a,b", "say \"x\""]);
}

#[test]
fn nyfed_effr_has_the_target_range() {
    let rows = parse_nyfed_json(
        r#"{ "refRates": [ { "effectiveDate": "2026-11-17", "type": "EFFR", "percentRate": 3.88, "targetRateFrom": 3.75, "targetRateTo": 4.00 },
                           { "effectiveDate": "2026-11-16", "type": "EFFR", "percentRate": 3.87, "targetRateFrom": 3.75, "targetRateTo": 4.00 } ] }"#,
    )
    .unwrap();
    assert_eq!(rows.iter().map(|r| r.day).collect::<Vec<_>>(), vec![day("2026-11-16").unwrap(), day("2026-11-17").unwrap()]);
    assert_eq!((rows[1].value, rows[1].target_from, rows[1].target_to), (0.0388, Some(0.0375), Some(0.04)));
}

#[test]
fn fred_csv_skips_blanks_and_dots() {
    let t = "observation_date,DGS10\n2026-11-10,4.98\n2026-11-11,\n2026-11-12,5.10\n2026-11-13,.\n";
    let s = parse_fred_csv(t, true).unwrap();
    assert_eq!(s.len(), 2);
    assert_eq!((s[&day("2026-11-10").unwrap()], s[&day("2026-11-12").unwrap()]), (0.0498, 0.051));
    let raw = parse_fred_csv("observation_date,CPIAUCNS\n2026-10-01,337.511\n", false).unwrap();
    assert_eq!(raw[&day("2026-10-01").unwrap()], 337.511);
}

fn bls(rows: &[(&str, &str, &str)], status: &str) -> String {
    let data: Vec<Value> = rows.iter().map(|(y, p, v)| json!({"year": y, "period": p, "value": v})).collect();
    json!({"status": status, "message": [], "Results": {"series": [
        {"seriesID": "CUUR0000SA0", "data": data}, {"seriesID": "CUUR0000SA0L1E", "data": data}]}})
    .to_string()
}

#[test]
fn bls_skips_the_annual_average_and_missing_months() {
    let t = bls(&[("2026", "M10", "337.511"), ("2026", "M09", "336.940"), ("2025", "M13", "321.943"), ("2025", "M10", "-"), ("2025", "M09", "324.800")], "REQUEST_SUCCEEDED");
    let s = &parse_bls_json(&t).unwrap()["CUUR0000SA0"];
    assert_eq!(s.keys().copied().collect::<Vec<_>>(), vec![day("2025-09-01").unwrap(), day("2026-09-01").unwrap(), day("2026-10-01").unwrap()]);
    let e = parse_bls_json(&bls(&[], "REQUEST_NOT_PROCESSED")).unwrap_err();
    assert!(e.contains("BLS request failed"), "{e}");
}

#[test]
fn cpi_steps_back_over_a_gap_and_says_so() {
    let t = bls(&[("2026", "M10", "337.511"), ("2026", "M09", "336.940"), ("2025", "M13", "321.943"), ("2025", "M10", "-"), ("2025", "M09", "324.800")], "REQUEST_SUCCEEDED");
    let net = FnNet(Box::new(move |_| Ok(t.clone())), Rc::new(RefCell::new(0)));
    let mut r = Rates::with_net(tmp("cpi-gap"), Box::new(net), day(TODAY).unwrap());
    let o = r.cpi_inflation("headline", day("2026-11-18")).unwrap();
    assert_eq!(o.date, "2026-09-01");
    assert!((o.value - (336.940 / 324.800 - 1.0)).abs() < 1e-6);
    assert!(o.note.contains("Oct 2025"), "{}", o.note);
}

#[test]
fn rounding_is_that_of_python() {
    assert_eq!(round6(0.0507 - 0.0288), 0.0219);
    assert_eq!(round_dp(0.012345678, 4), 0.0123);
    assert_eq!(pct_to_decimal(" 4.17 ").unwrap(), Some(0.0417));
    assert_eq!(pct_to_decimal(".").unwrap(), None);
    assert!(pct_to_decimal("x").is_err());
}

// ---------------------------------------------------------------------------
// Cache and failures
// ---------------------------------------------------------------------------

#[test]
fn a_past_year_comes_from_the_cache_after_one_download() {
    let count = Rc::new(RefCell::new(0));
    let net = FnNet(Box::new(|_| Ok(read("treasury_nominal_2025.csv"))), count.clone());
    let mut r = Rates::with_net(tmp("past-year"), Box::new(net), day(TODAY).unwrap());
    r.load_treasury_curve(2025, false, false).unwrap();
    r.load_treasury_curve(2025, false, false).unwrap();
    assert_eq!(*count.borrow(), 1);
    assert!(r.cache.join("rates").join("treasury_nominal_2025.csv").exists());
}

#[test]
fn a_failed_download_gives_the_old_cache() {
    let dir = tmp("fallback");
    let ok = FnNet(Box::new(|_| Ok(read("treasury_nominal_2026.csv"))), Rc::new(RefCell::new(0)));
    Rates::with_net(dir.clone(), Box::new(ok), day(TODAY).unwrap()).load_treasury_curve(2026, false, false).unwrap();
    let down = FnNet(Box::new(|_| Err("down".into())), Rc::new(RefCell::new(0)));
    let curves = Rates::with_net(dir, Box::new(down), day(TODAY).unwrap()).load_treasury_curve(2026, false, true).unwrap();
    assert!(curves.contains_key(&day("2026-01-05").unwrap()));
}

#[test]
fn a_refresh_keeps_each_date_once_newest_first() {
    let dir = tmp("refresh-dup");
    let head = "Date,\"1 Mo\",\"10 Yr\"";
    let old = format!("{head}\n11/19/2026,4.10,5.00\n11/20/2026,4.11,5.01\n");
    std::fs::create_dir_all(dir.join("rates")).unwrap();
    let path = dir.join("rates").join("treasury_nominal_2026.csv");
    std::fs::write(&path, &old).unwrap();
    // The download has the last date again (same values), a changed 11/19 row, and one new date.
    let new = format!("{head}\n11/23/2026,4.12,5.02\n11/20/2026,4.11,5.01\n11/19/2026,4.10,5.05\n");
    let net = FnNet(Box::new(move |_| Ok(new.clone())), Rc::new(RefCell::new(0)));
    let mut r = Rates::with_net(dir, Box::new(net), day("2026-11-23").unwrap());
    let curves = r.load_treasury_curve(2026, false, true).unwrap();
    assert_eq!(curves.len(), 3);
    let text = std::fs::read_to_string(&path).unwrap();
    let want = format!("{head}\n11/23/2026,4.12,5.02\n11/20/2026,4.11,5.01\n11/19/2026,4.10,5.05\n");
    assert_eq!(text, want);
    // The same text again does not change the file.
    assert_eq!(merge_treasury_csv(Some(&text), &want), want);
}

#[test]
fn a_bad_answer_is_not_cached() {
    let net = FnNet(Box::new(|_| Ok("<html>maintenance</html>".into())), Rc::new(RefCell::new(0)));
    let mut r = Rates::with_net(tmp("bad-payload"), Box::new(net), day(TODAY).unwrap());
    assert!(r.load_treasury_curve(2025, false, false).is_err());
    assert!(!r.cache.join("rates").join("treasury_nominal_2025.csv").exists());
}

#[test]
fn a_refusal_is_an_error_and_is_not_retried() {
    let count = Rc::new(RefCell::new(0));
    let net = FnNet(Box::new(|u| Err(format!("HTTP 403 for {u}"))), count.clone());
    let mut r = Rates::with_net(tmp("refusal"), Box::new(net), day(TODAY).unwrap());
    let e = r.load_fred("DGS10", false).unwrap_err();
    assert!(e.contains("HTTP 403"), "{e}");
    assert_eq!(*count.borrow(), 1, "one request, no retry");
}

#[test]
fn a_missing_tenor_lists_the_available_ones() {
    let net = FnNet(Box::new(|_| Ok(NOMINAL_2004.to_string())), Rc::new(RefCell::new(0)));
    let mut r = Rates::with_net(tmp("tenor"), Box::new(net), day("2004-12-31").unwrap());
    let e = r.treasury_yield("30Y", day("2004-12-31"), false).unwrap_err();
    assert!(e.contains("30Y") && e.contains("['1M', '3M', '6M', '1Y'"), "{e}");
}

#[test]
fn a_new_day_year_end_falls_back_to_the_last_day_of_the_year_before() {
    let (mut r, log) = fixture_rates("year-end");
    let o = r.treasury_yield("10Y", day("2026-01-03"), false).unwrap();
    assert_eq!((o.date.as_str(), o.value), ("2026-01-02", 0.0419));
    let o = r.treasury_yield("10Y", day("2026-01-01"), false).unwrap();
    assert_eq!((o.date.as_str(), o.value), ("2025-12-31", 0.0418));
    assert_eq!(log.borrow().iter().filter(|u| u.contains("-2026.csv")).count(), 1, "the cache serves the second call");
}

#[test]
fn breakeven_and_5y5y_use_the_fred_formula() {
    // FRED on 2026-11-18: T10YIE 2.19, T5YIFR 2.15
    let (mut r, _) = fixture_rates("breakeven");
    let be = r.breakeven_inflation("10Y", day("2026-11-18")).unwrap();
    assert!((be.value - 0.0219).abs() < 1e-12);
    let fwd = r.forward_inflation_5y5y(day("2026-11-18")).unwrap();
    assert_eq!((fwd.value * 10_000.0).round(), 215.0);
}

// ---------------------------------------------------------------------------
// Bonds (the tests of tests/test_bonds.py)
// ---------------------------------------------------------------------------

#[test]
fn rating_buckets() {
    for (r, e) in [
        ("AAA", "AAA"), ("AA+", "AA"), ("A-", "A-"), ("BBB+", "BBB"), ("BB-", "BB"), ("B", "B"), ("CCC+", "CCC"), ("CC", "CC"), ("C", "C"),
        ("Aaa", "AAA"), ("Aa2", "AA"), ("A3", "A-"), ("Baa1", "BBB"), ("Ba3", "BB"), ("B2", "B"), ("Caa1", "CCC"), (" A- ", "A-"),
    ] {
        assert_eq!(rating_bucket(r).unwrap(), e, "{r}");
    }
    for bad in ["", "A++", "aaa", "D", "Baa4", "investment grade"] {
        assert!(rating_bucket(bad).is_err(), "{bad}");
    }
}

#[test]
fn an_old_value_is_refused() {
    let s: BTreeMap<i64, f64> = [(day("2023-11-20").unwrap(), 0.01)].into();
    assert_eq!(latest(&s, day("2023-11-24").unwrap(), 7, "x").unwrap(), (day("2023-11-20").unwrap(), 0.01));
    assert!(latest(&s, day("2023-12-01").unwrap(), 7, "x").unwrap_err().contains("more than 7 days old"));
    assert!(latest(&s, day("2020-03-23").unwrap(), 7, "x").unwrap_err().contains("data starts 2023-11-20"));
}

#[test]
fn fred_files_are_cached_and_checked_for_the_header() {
    let count = Rc::new(RefCell::new(0));
    let net = FnNet(
        Box::new(|u| {
            if u.contains("id=DBAA") {
                Ok("<html>error</html>\n".to_string())
            } else {
                Ok("observation_date,DAAA\n2026-11-16,6.20\n2026-11-17,6.18\n".to_string())
            }
        }),
        count.clone(),
    );
    let dir = tmp("fred-cache");
    let mut r = Rates::with_net(dir.clone(), Box::new(net), day(TODAY).unwrap());
    let s = r.load_fred("DAAA", false).unwrap();
    assert_eq!(s.len(), 2);
    // a second Rates (a new command) reads the file
    let net2 = FnNet(Box::new(|_| Err("no network".into())), Rc::new(RefCell::new(0)));
    let s2 = Rates::with_net(dir.clone(), Box::new(net2), day(TODAY).unwrap()).load_fred("DAAA", false).unwrap();
    assert_eq!(s, s2);
    assert_eq!(*count.borrow(), 1);
    let e = r.load_fred("DBAA", false).unwrap_err();
    assert!(e.contains("not a FRED CSV"), "{e}");
    assert!(!dir.join("bonds").join("fred_DBAA.csv").exists());
}

// The fixture months: HQM 10Y of 2026-10 is 4.45% (the file `hqm_24_28.xls` of the fixture). The UST 10Y of the 21 days of
// October 2026 in `treasury_nominal_2026.csv` has the mean 5.130952% (Python, from the same file: sum/21). The UST 10Y of
// 2026-11-18 is 5.07%. So basis = 4.45% - 5.130952% = -0.68095% (6 decimals: -0.006810) and, for the bucket A (step 0),
// kd = 5.07% - 0.681% = 4.389%.
const OCT_MEAN_UST10: f64 = 0.05131;
const BASIS_OCT: f64 = -0.00681; // 0.0445 - 0.05131

#[test]
fn the_cost_of_debt_is_the_ust_of_the_date_plus_the_basis_plus_the_step() {
    let (mut r, _) = fixture_rates("kd-steps");
    let on = day("2026-11-18");
    let b = r.hqm_basis(on).unwrap();
    assert_eq!((b.month, b.hqm, b.ust_mean, b.basis), (day("2026-10-01").unwrap(), 0.0445, OCT_MEAN_UST10, BASIS_OCT));
    // A is the HQM reference bucket: step 0. A- has its own row: +0.11 points (0.89 - 0.78).
    let a = r.corporate_yield("A", on).unwrap();
    assert!((a.value - (0.0507 + BASIS_OCT)).abs() < 1e-9, "{}", a.value);
    assert_eq!((a.date.as_str(), a.note.as_str()), ("2026-11-18", "HQM month 2026-10-01"));
    let am = r.corporate_yield("A-", on).unwrap();
    assert!((am.value - (0.0507 + BASIS_OCT + 0.0011)).abs() < 1e-9, "{}", am.value);
    assert!((r.corporate_yield("A3", on).unwrap().value - am.value).abs() < 1e-12, "Moody's A3 is the A- row");
    // BBB +0.33; Baa3 has no row of its own: the BBB row, with a note. B3 is the B- row: +4.31.
    let bbb = r.corporate_yield("BBB", on).unwrap().value;
    assert!((bbb - (0.0507 + BASIS_OCT + 0.0033)).abs() < 1e-9);
    let baa3 = r.corporate_yield("Baa3", on).unwrap();
    assert!((baa3.value - bbb).abs() < 1e-12 && baa3.note.contains("no row in the table; uses the BBB row"), "{}", baa3.note);
    assert!((r.corporate_yield("B3", on).unwrap().value - (0.0507 + BASIS_OCT + 0.0431)).abs() < 1e-9);
    assert_eq!(r.rating_step("BB+").unwrap().value, 0.006);
}

#[test]
fn the_spread_is_basis_plus_step_and_gives_the_cost_of_debt_back() {
    let (mut r, _) = fixture_rates("same-day");
    let on = day("2026-11-18");
    let o = r.spread_over_10y("A-", on).unwrap();
    assert_eq!(o.date, "2026-11-18");
    assert!((o.value - (BASIS_OCT + 0.0011)).abs() < 1e-9, "{}", o.value);
    let y = r.corporate_yield("A-", on).unwrap();
    assert!((0.0507 + o.value - y.value).abs() < 1e-9, "rf + kd_spread is the cost of debt");
    // The spread does not depend on the day inside the month: the cost of debt follows the UST close of the day.
    let o2 = r.spread_over_10y("A-", day("2026-11-17")).unwrap();
    assert_eq!(o2.value, o.value);
    assert!((r.corporate_yield("A-", day("2026-11-17")).unwrap().value - (0.051 + o.value)).abs() < 1e-9, "UST 10Y of 2026-11-17 is 5.10%");
    // Before the first Treasury day of the fixture the 10Y is missing: an error, not a guess.
    assert!(r.spread_over_10y("A-", day("2020-03-23")).is_err());
}

#[test]
fn the_cost_of_debt_does_not_use_a_month_before_it_is_published() {
    let (mut r, _) = fixture_rates("lag");
    // On 2026-10-15 the October average does not exist. The month is September: HQM 10Y 4.41% (fred.json, same numbers).
    let b = r.hqm_basis(day("2026-10-15")).unwrap();
    assert_eq!((b.month, b.hqm), (day("2026-09-01").unwrap(), 0.0441));
    // September 2026 mean UST 10Y: 4.989048% (Python, same file).
    assert!((b.ust_mean - 0.049890).abs() < 1e-9, "{}", b.ust_mean);
    // On 2026-11-05 October is still not published (rule day 2026-11-06); on 2026-11-06 it is.
    assert_eq!(r.hqm_spot(10, day("2026-11-05")).unwrap().date, "2026-09-01");
    assert_eq!(r.hqm_spot(10, day("2026-11-06")).unwrap().date, "2026-10-01");
    assert_eq!(r.hqm_curve(day("2026-10-15")).unwrap().date, "2026-09-01");
}

#[test]
fn an_old_hqm_month_is_an_error_that_names_the_command() {
    // The last HQM month of the fixture is 2026-10, ending 2026-10-31; 70 days later is 2027-01-09.
    let (mut r, _) = fixture_rates("stale");
    assert!(r.hqm_spot(10, day("2027-01-09")).is_ok());
    let e = r.hqm_spot(10, day("2027-02-01")).unwrap_err();
    assert!(e.contains("HQM 10Y") && e.contains("more than 70 days old") && e.contains("fa bonds hqm get"), "{e}");
    assert!(r.corporate_yield("ZZZ", day("2026-11-18")).unwrap_err().contains("unrecognized rating 'ZZZ'"));
}

#[test]
fn the_snapshot_has_a_step_and_a_cost_of_debt_for_each_row_and_no_ice_or_moodys() {
    let (mut r, _) = fixture_rates("snapshot");
    let s = r.credit_snapshot(day("2026-11-18")).unwrap();
    assert_eq!(s.ratings.len(), 14);
    assert_eq!(s.ratings["A"].step, 0.0);
    assert!((s.ratings["CCC"].effective_yield.value - (0.0507 + BASIS_OCT + 0.0807)).abs() < 1e-9);
    assert!(s.ratings.values().all(|q| !q.effective_yield.source.contains("ICE") && !q.effective_yield.source.contains("FRED")));
    assert_eq!(s.hqm_curve.maturities["10Y"], 0.0445);
}

#[test]
fn the_verdict_credit_context_gives_the_cost_of_debt_back() {
    // IBM model, rf date 2026-11-18, rating BBB: kd_pretax = rf 5.07% + basis -0.681% + step 0.33% = 4.719%.
    let (mut r, _) = fixture_rates("verdict-credit");
    let repo = PathBuf::from(format!("{}/..", env!("CARGO_MANIFEST_DIR")));
    let spec = ModelSpec::load(&repo, "IBM").unwrap().unwrap();
    let (spec, ctx) = crate::verdict_rates::rates_context(&spec, &mut r, "2026-11-18", None).unwrap();
    let (spec, c) = crate::verdict_rates::credit_context(&spec, &mut r, "BBB", "2026-11-18", ctx.rf.value).unwrap();
    assert_eq!((c.hqm_spot, c.ust_mean_10y, c.basis, c.step, c.index.as_str()), (0.0445, OCT_MEAN_UST10, BASIS_OCT, 0.0033, "BBB"));
    assert!((c.kd_pretax - 0.04719).abs() < 1e-9, "{}", c.kd_pretax);
    assert!((spec.driver("kd_spread").unwrap().mean - (BASIS_OCT + 0.0033)).abs() < 1e-9);
    assert!((c.kd_after_tax - c.kd_pretax * (1.0 - c.tax_rate)).abs() < 1e-6);
}

// ---------------------------------------------------------------------------
// The model changes (the tests of tests/test_verdict_rates.py)
// ---------------------------------------------------------------------------

fn small_model() -> ModelSpec {
    ModelSpec::from_toml(
        r#"
net_debt = 0.0
shares = 1.0
[[drivers]]
name = "rf"
stochastic = true
mean = 0.046
std = 0.005
dist = "truncnorm"
lo = 0.01
rationale = "old"
[[drivers]]
name = "erp"
stochastic = true
mean = 0.045
std = 0.0075
[[drivers]]
name = "kd_spread"
stochastic = false
mean = -0.001
rationale = "ladder"
[[corr]]
a = "rf"
b = "erp"
rho = -0.3
"#,
    )
    .unwrap()
}

fn obs(series: &str, d: &str, v: f64, source: &str) -> crate::RateObservation {
    crate::RateObservation { series: series.into(), date: d.into(), value: v, source: source.into(), note: String::new() }
}

#[test]
fn with_risk_free_changes_only_the_mean_and_the_rationale() {
    use crate::verdict_rates::with_risk_free;
    let m = small_model();
    let new = with_risk_free(&m, &obs("UST 10Y", "2026-11-18", 0.0507, "U.S. Treasury")).unwrap();
    let rf = new.driver("rf").unwrap();
    assert_eq!((rf.mean, rf.std, rf.lo, rf.dist.as_str()), (0.0507, 0.005, Some(0.01), "truncnorm"));
    assert!(rf.rationale.contains("2026-11-18") && rf.rationale.contains("4.60%") && rf.rationale.contains("old"), "{}", rf.rationale);
    assert_eq!(new.driver("erp").unwrap(), m.driver("erp").unwrap());
    assert_eq!(new.corr, m.corr);
    assert_eq!(m.driver("rf").unwrap().mean, 0.046, "the original model does not change");
}

#[test]
fn with_kd_spread_changes_only_the_spread() {
    use crate::verdict_rates::with_kd_spread;
    let m = small_model();
    let new = with_kd_spread(&m, &obs("A yield minus UST 10Y", "2026-11-17", 0.0067, "U.S. Treasury HQM; Damodaran")).unwrap();
    let kd = new.driver("kd_spread").unwrap();
    assert_eq!(kd.mean, 0.0067);
    assert!(kd.rationale.contains("-0.10%") && kd.rationale.contains("ladder"), "{}", kd.rationale);
    assert_eq!(m.driver("kd_spread").unwrap().mean, -0.001);
}

#[test]
fn the_observation_text_is_that_of_python() {
    let mut o = obs("UST 10Y", "2026-11-18", 0.0507, "U.S. Treasury");
    assert_eq!(obs_text(&o), "UST 10Y 5.07% on 2026-11-18 (U.S. Treasury)");
    o.note = "gap".into();
    assert_eq!(obs_text(&o), "UST 10Y 5.07% on 2026-11-18 (U.S. Treasury) [gap]");
}

#[test]
fn a_refusing_bls_source_leaves_the_cpi_out_of_the_verdict_inflation_only() {
    // the fixture answers, but the BLS source refuses (the daily limit)
    let (mut fixture, _) = FixtureNet::new();
    let net = FnNet(
        Box::new(move |url| if url.contains("bls.gov") { Err("HTTP 429 for the BLS source (daily limit)".to_string()) } else { fixture.get(url) }),
        Rc::new(RefCell::new(0)),
    );
    let mut r = Rates::with_net(tmp("bls-refuses"), Box::new(net), day(TODAY).unwrap());
    // the strict form (fa rates) is still an error
    let e = r.inflation_snapshot(day("2026-11-18")).unwrap_err();
    assert!(e.contains("429"), "{e}");
    // the form of the verdict gives the market lines and no CPI
    let i = r.inflation_snapshot_lenient(day("2026-11-18")).unwrap();
    assert!(i.cpi_12m.is_none() && i.core_cpi_12m.is_none());
    assert!(i.forward_5y5y.value > 0.0 && i.real_10y.value > 0.0);
}

// ---------------------------------------------------------------------------
// The cache-only switch
// ---------------------------------------------------------------------------

/// Run `f` with the switch on for this thread, then remove the setting.
fn with_cache_only<T>(f: impl FnOnce() -> T) -> T {
    mapcheck::http::set_cache_only_for_thread(Some(true));
    let out = f();
    mapcheck::http::set_cache_only_for_thread(None);
    out
}

#[test]
fn cache_only_sends_no_request_and_names_the_missing_file() {
    let count = Rc::new(RefCell::new(0));
    let net = FnNet(Box::new(|_| Ok(read("treasury_nominal_2025.csv"))), count.clone());
    let dir = tmp("cache-only-miss");
    let mut r = Rates::with_net(dir.clone(), Box::new(net), day(TODAY).unwrap());
    let e = with_cache_only(|| r.load_treasury_curve(2025, false, false)).unwrap_err();
    assert!(e.contains("treasury_nominal_2025.csv"), "{e}");
    assert!(e.contains("`fa sync --only rates`"), "{e}");
    assert_eq!(*count.borrow(), 0);
    assert!(!dir.join("rates").exists());
    let e = with_cache_only(|| r.load_cpi(false)).unwrap_err();
    assert!(e.contains("bls_cpi.json") && e.contains("fa sync --only rates"), "{e}");
    let e = with_cache_only(|| r.load_fred("HQMCB10YR", false)).unwrap_err();
    assert!(e.contains("fa sync --only bonds"), "{e}");
    assert_eq!(*count.borrow(), 0);
}

#[test]
fn cache_only_uses_an_old_cache_file_with_no_request() {
    let dir = tmp("cache-only-hit");
    let ok = FnNet(Box::new(|_| Ok(read("treasury_nominal_2026.csv"))), Rc::new(RefCell::new(0)));
    // The current year is "old" after 6 hours; with `refresh` true the file is not fresh by the rules of the default run.
    Rates::with_net(dir.clone(), Box::new(ok), day(TODAY).unwrap()).load_treasury_curve(2026, false, false).unwrap();
    let count = Rc::new(RefCell::new(0));
    let net = FnNet(Box::new(|_| Err("down".into())), count.clone());
    let mut r = Rates::with_net(dir, Box::new(net), day(TODAY).unwrap());
    let curves = with_cache_only(|| r.load_treasury_curve(2026, false, true)).unwrap();
    assert!(curves.contains_key(&day("2026-01-05").unwrap()));
    assert_eq!(*count.borrow(), 0);
}

#[test]
fn nyfed_refuses_with_the_switch_on() {
    let count = Rc::new(RefCell::new(0));
    let net = FnNet(Box::new(|_| Ok(read("nyfed_sofr.json"))), count.clone());
    let mut r = Rates::with_net(tmp("cache-only-nyfed"), Box::new(net), day(TODAY).unwrap());
    let e = with_cache_only(|| r.nyfed_rate("SOFR", day("2025-01-15"))).unwrap_err();
    assert!(e.contains("cache-only") && e.contains("no cache file"), "{e}");
    assert_eq!(*count.borrow(), 0);
}

#[test]
fn nyfed_warns_when_the_value_is_not_of_the_date() {
    let net = FnNet(
        Box::new(|_| Ok(r#"{"refRates":[{"effectiveDate":"2025-01-10","type":"SOFR","percentRate":4.3},{"effectiveDate":"2025-01-13","type":"SOFR","percentRate":4.31}]}"#.into())),
        Rc::new(RefCell::new(0)),
    );
    let mut r = Rates::with_net(tmp("nyfed-warn"), Box::new(net), day(TODAY).unwrap());
    // 2025-01-20 is not in the data: the value is of 2025-01-13 (7 days before), and the note says so.
    let o = r.nyfed_rate("SOFR", day("2025-01-20")).unwrap();
    assert_eq!(o.date, "2025-01-13");
    assert!(o.note.contains("no SOFR value for 2025-01-20") && o.note.contains("2025-01-13"), "{}", o.note);
    // A weekend gap (2 days) is normal: no note (the warning goes to stderr only).
    assert_eq!(r.nyfed_rate("SOFR", day("2025-01-15")).unwrap().note, "");
    // A date that is in the data has no note.
    let o = r.nyfed_rate("SOFR", day("2025-01-13")).unwrap();
    assert_eq!(o.note, "");
}

#[test]
fn treasury_archive_addresses() {
    let a = "https://home.treasury.gov/resource-center/data-chart-center/interest-rates/daily-treasury-rate-archives";
    assert_eq!(treasury_csv_url(TREASURY_NOMINAL, 2026), format!("{a}/par-yield-curve-rates-2026.csv"));
    assert_eq!(treasury_csv_url(TREASURY_NOMINAL, 2024), format!("{a}/par-yield-curve-rates-2024.csv"));
    assert_eq!(treasury_csv_url(TREASURY_NOMINAL, 2023), format!("{a}/par-yield-curve-rates-2020-2023.csv"));
    assert_eq!(treasury_csv_url(TREASURY_NOMINAL, 1995), format!("{a}/par-yield-curve-rates-1990-1999.csv"));
    assert_eq!(treasury_csv_url(TREASURY_REAL, 2003), format!("{a}/par-real-yield-curve-rates-2003-2009.csv"));
    assert_eq!(treasury_csv_url(TREASURY_REAL, 2026), format!("{a}/par-real-yield-curve-rates-2026.csv"));
    assert_eq!(treasury_csv_url(TREASURY_BILLS, 2015), format!("{a}/bill-rates-2010-2019.csv"));
}

/// A real sample of `par-yield-curve-rates-2026.csv` (read 2026-12-02), cut to three rows, and a range file with two years.
#[test]
fn treasury_archive_rows_of_one_year() {
    let head = "Date,\"1 Mo\",\"1.5 Month\",\"2 Mo\",\"3 Mo\",\"4 Mo\",\"6 Mo\",\"1 Yr\",\"2 Yr\",\"3 Yr\",\"5 Yr\",\"7 Yr\",\"10 Yr\",\"20 Yr\",\"30 Yr\"";
    let text = format!(
        "{head}\n12/01/2026,4.30,4.32,4.30,4.32,4.41,4.52,4.69,4.84,4.85,4.89,4.96,5.06,5.46,5.41\n11/30/2026,4.28,4.29,4.31,4.32,4.40,4.50,4.64,4.74,4.74,4.76,4.83,4.93,5.35,5.31\n"
    );
    let curves = parse_treasury_csv(&treasury_rows_of_year(&text, 2026)).unwrap();
    assert_eq!(curves.len(), 2);
    assert_eq!(curves.keys().next_back().copied(), day("2026-12-01"));
    let range = "Date,\"1 Mo\",\"10 Yr\"\n01/02/2023,4.0,3.7\n12/30/2022,4.1,3.9\n";
    let only = treasury_rows_of_year(range, 2022);
    assert_eq!(only.lines().count(), 2);
    assert!(only.contains("12/30/2022") && !only.contains("2023"));
}

/// The range files of the real curve (2003-2023) have a lower case header (`date,5 yr,...`), checked 2026-12-02.
#[test]
fn treasury_range_file_with_a_lower_case_header() {
    let text = "date,5 yr,7 yr,10 yr,20 yr,30 yr\n01/02/2020,-0.05,0.01,0.08,0.32,0.5\n01/03/2020,-0.1,-0.05,0.03,0.26,0.45\n";
    let curves = parse_treasury_csv(&treasury_rows_of_year(text, 2020)).unwrap();
    assert_eq!(curves.len(), 2);
    assert_eq!(curves[&day("2020-01-02").unwrap()]["5Y"], -0.0005);
}

/// The old range files have dates like `1/3/00` and no empty-column padding (checked 2026-12-02).
#[test]
fn treasury_range_file_with_two_digit_years() {
    let text = "Date,3 Mo,6 Mo,1 Yr,2 Yr,3 Yr,5 Yr,7 Yr,10 Yr,20 Yr,30 Yr\n12/29/99,5.3,5.6,5.9,6.2,6.2,6.3,6.4,6.4,6.6,6.5\n1/3/00,5.48,5.81,6.09,6.38,6.42,6.5,6.65,6.58,6.94,6.61\n";
    let nineties = treasury_rows_of_year(text, 1999);
    assert!(nineties.contains("12/29/1999,5.3"), "{nineties}");
    let curves = parse_treasury_csv(&nineties).unwrap();
    assert_eq!(curves.len(), 1);
    let y2000 = parse_treasury_csv(&treasury_rows_of_year(text, 2000)).unwrap();
    assert_eq!(y2000.keys().copied().collect::<Vec<_>>(), vec![day("2000-01-03").unwrap()]);
}

/// A file with no row of the year (a new year file with a header only) is an error: the good cache file stays.
/// The fixture `treasury_nominal_2030.csv` has the header only.
#[test]
fn treasury_file_without_a_row_of_the_year_keeps_the_cache() {
    let good = "Date,\"1 Mo\",\"10 Yr\"\n12/02/2030,3.9,5.06\n";
    let (mut r, log) = fixture_rates("header-only");
    let path = std::env::temp_dir().join(format!("fa-rates-test-{}-header-only", std::process::id())).join("rates").join("treasury_nominal_2030.csv");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, good).unwrap();
    let curves = r.load_treasury_curve(2030, false, true).unwrap();
    assert!(log.borrow().iter().any(|u| u.ends_with("par-yield-curve-rates-2030.csv")));
    assert_eq!(curves.keys().copied().collect::<Vec<_>>(), vec![day("2030-12-02").unwrap()]);
    assert_eq!(std::fs::read_to_string(&path).unwrap(), good);
    let (mut r, _) = fixture_rates("header-only-no-cache");
    let e = r.load_treasury_curve(2030, false, true).unwrap_err();
    assert!(e.contains("no row of 2030"), "{e}");
}

// The history file of `fa rates nyfed --from` (`rates_nyfed.rs`). The answers have the form of a `search.json` answer,
// with made-up values. 2026-01-06 has no row. 2026-01-02 and 2026-01-08 are outside the range.
fn nyfed_answer(kind: &str, days: &[(&str, f64)]) -> String {
    let rows: Vec<String> = days.iter().map(|(d, v)| format!(r#"{{"effectiveDate":"{d}","type":"{kind}","percentRate":{v}}}"#)).collect();
    format!(r#"{{"refRates":[{}]}}"#, rows.join(","))
}

fn nyfed_file_run(name: &str, sofr_fails: bool, out_is_a_folder: bool) -> (Res<Vec<crate::rates_nyfed::NyfedSeries>>, PathBuf, Vec<String>) {
    let urls = Rc::new(RefCell::new(Vec::new()));
    let seen = urls.clone();
    let net = FnNet(
        Box::new(move |url: &str| {
            seen.borrow_mut().push(url.to_string());
            if !url.contains("/sofr/") {
                return Ok(nyfed_answer("EFFR", &[("2026-01-08", 9.99), ("2026-01-07", 3.64), ("2026-01-05", 3.63), ("2026-01-02", 9.99)]));
            }
            if sofr_fails {
                return Err("HTTP 403".into());
            }
            Ok(nyfed_answer("SOFR", &[("2026-01-07", 3.6), ("2026-01-05", 3.65)]))
        }),
        Rc::new(RefCell::new(0)),
    );
    let dir = tmp(name);
    let mut r = Rates::with_net(dir.clone(), Box::new(net), day(TODAY).unwrap());
    let out = dir.join("rates").join("nyfed_effr_sofr.csv");
    if out_is_a_folder {
        std::fs::create_dir_all(&out).unwrap();
    }
    let res = r.write_nyfed(&crate::rates_nyfed::DEFAULT_RATES, day("2026-01-05").unwrap(), day("2026-01-07").unwrap(), &out);
    let urls = urls.borrow().clone();
    (res, out, urls)
}

#[test]
fn nyfed_file_makes_one_request_for_each_rate_and_holds_only_the_published_days_of_the_range() {
    let (res, out, urls) = nyfed_file_run("nyfed-file", false, false);
    let counts = res.unwrap();
    assert_eq!(urls.len(), 2);
    assert!(urls[0].contains("/unsecured/effr/") && urls[0].ends_with("startDate=2026-01-05&endDate=2026-01-07"), "{urls:?}");
    assert!(urls[1].contains("/secured/sofr/"));
    // The missing day has no row (not a 0 and not a filled value).
    assert_eq!(std::fs::read_to_string(&out).unwrap(), "date,rate,type\n2026-01-05,3.63,EFFR\n2026-01-05,3.65,SOFR\n2026-01-07,3.64,EFFR\n2026-01-07,3.6,SOFR\n");
    assert_eq!((counts[0].rows, counts[0].first.as_str(), counts[0].last.as_str()), (2, "2026-01-05", "2026-01-07"));
    let note = std::fs::read_to_string(crate::rates_nyfed::note_path(&out)).unwrap();
    assert!(note.contains(&urls[0]) && note.contains("SHA-256") && note.contains("Terms of Use") && note.contains("DTCC"), "{note}");
}

#[test]
fn nyfed_file_is_not_written_when_one_rate_fails() {
    let (res, out, _) = nyfed_file_run("nyfed-file-fail", true, false);
    assert!(res.unwrap_err().contains("403"));
    assert!(!out.exists() && !crate::rates_nyfed::note_path(&out).exists());
}

#[test]
fn nyfed_file_leaves_no_note_when_the_data_file_cannot_be_written() {
    // The path of the data file is a folder, so the data write fails after the note was written.
    let (res, out, _) = nyfed_file_run("nyfed-file-no-data", false, true);
    assert!(res.is_err());
    assert!(out.is_dir() && !crate::rates_nyfed::note_path(&out).exists());
}
