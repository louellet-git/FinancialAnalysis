//! The whole program on a made store with a known answer: facts files in ticker folders and in `_cik`.

use crate::data::{self, predictor};
use crate::est::{self, Weights};
use crate::study::{self, block, B3};
use financial_analysis::dcf::auto_pit::load_company_years;
use mapcheck::registry::Registry;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

fn table() -> PathBuf {
    PathBuf::from("/home/user/wt-tg/analysis/priors/process_priors_2026-11-19.toml")
}

/// Company facts: the fiscal years 2012.. with these revenues (calendar years), cash flow 20% and capex 5% of revenue.
fn facts(cik: usize, revenue: &[f64]) -> Value {
    let flow = |v: &dyn Fn(f64) -> f64| {
        let u: Vec<Value> = revenue
            .iter()
            .enumerate()
            .map(|(k, r)| {
                let y = 2012 + k;
                json!({"start": format!("{y}-01-01"), "end": format!("{y}-12-31"), "val": v(*r), "accn": format!("a-{y}"), "fy": y, "fp": "FY", "form": "10-K", "filed": format!("{}-02-15", y + 1)})
            })
            .collect();
        json!({"units": {"USD": u}})
    };
    let assets: Vec<Value> = revenue.iter().enumerate().map(|(k, r)| { let y = 2012 + k; json!({"end": format!("{y}-12-31"), "val": r, "accn": format!("a-{y}"), "fy": y, "fp": "FY", "form": "10-K", "filed": format!("{}-02-15", y + 1)}) }).collect();
    json!({"cik": cik, "entityName": format!("Made {cik}"), "facts": {"us-gaap": {
        "Revenues": flow(&|r| r),
        "NetCashProvidedByUsedInOperatingActivities": flow(&|r| 0.2 * r),
        "PaymentsToAcquirePropertyPlantAndEquipment": flow(&|r| 0.05 * r),
        "Assets": {"units": {"USD": assets}}}}})
}

fn write(dir: &Path, cik: usize, revenue: &[f64]) {
    std::fs::create_dir_all(dir).unwrap();
    std::fs::write(dir.join("company_facts.json"), facts(cik, revenue).to_string()).unwrap();
    std::fs::write(dir.join("submissions.json"), json!({"sic": format!("{}", 2000 + 100 * (cik % 17))}).to_string()).unwrap();
}

/// 2012 to 2016: the history. Growth `g` with a small wave.
fn history(i: usize) -> Vec<f64> {
    let g = -0.08 + 0.003 * (i % 60) as f64;
    let mut v = vec![2e9 + 1e7 * i as f64];
    for k in 0..4 {
        v.push(v[k] * (1.0 + g + 0.01 * ((i + k) % 3) as f64 - 0.01));
    }
    v
}

#[test]
fn a_made_store_gives_the_known_weight_and_a_later_fact_does_not_change_the_predictor() {
    let t = data::tables(&table());
    let registry = Registry::embedded().unwrap();
    for (w, wh) in [(1.0, 1.0), (0.5, 0.5), (0.0, 0.0)] {
        let store = std::env::temp_dir().join(format!("wstudy-made-{}-{}", std::process::id(), (w * 10.0) as u32));
        let _ = std::fs::remove_dir_all(&store);
        let mut expected = Vec::new();
        for i in 0..120usize {
            let cik = i + 1;
            let dir = if i % 2 == 0 { store.join(format!("T{i:03}")) } else { store.join("_cik").join(format!("{cik:010}")) };
            // the predictor of the history alone
            let mut rev = history(i);
            write(&dir, cik, &rev);
            let (cache, name) = (dir.parent().unwrap().to_path_buf(), dir.file_name().unwrap().to_str().unwrap().to_string());
            let (_, years) = load_company_years(&registry, &cache, &name, &[]).unwrap();
            let m = predictor(&name, &years, years.len() - 1, &t).unwrap();
            // one company in five disappears after 2019
            let gone = i % 5 == 4;
            let future = 0.03 + w * (m - 0.04f64).min(0.0) + wh * (m - 0.04f64).max(0.0);
            for y in 2017..=2025 {
                if gone && y > 2019 {
                    break;
                }
                let g = if y >= 2023 { future } else { 0.02 };
                rev.push(rev.last().unwrap() * (1.0 + g));
            }
            write(&dir, cik, &rev);
            expected.push((cik, m, gone));
            // poison: absurd facts after the base year do not change the predictor
            let mut bad = history(i);
            bad.extend((0..9).map(|k| 1e13 * (1.0 + 7.0 * (k % 2) as f64)));
            let p = std::env::temp_dir().join(format!("wstudy-poison-{}", std::process::id())).join("P");
            write(&p, cik, &bad);
            let (_, years) = load_company_years(&registry, p.parent().unwrap(), "P", &[]).unwrap();
            let b = years.iter().position(|y| y.end.starts_with("2016")).unwrap();
            assert_eq!(predictor("P", &years, b, &t).unwrap().to_bits(), m.to_bits(), "poison, company {i}");
        }
        let l = data::load(&store, 2016, 4, &t);
        assert_eq!(l.companies.len(), 120, "{:?}", l.dropped);
        for c in &l.companies {
            let (_, m, gone) = expected[c.id.parse::<usize>().unwrap() - 1];
            assert_eq!(c.m.to_bits(), m.to_bits(), "the predictor does not read a later year");
            assert_eq!(block(c, 2016, B3).is_none(), gone);
        }
        let low = l.companies.iter().filter(|c| c.m < 0.04).count();
        assert!(low > 20 && low < 100, "both sides of 4%: {low}");
        let all: Vec<&data::Company> = l.companies.iter().collect();
        let o = study::obs(&all, 2016, &study::clusters(all.iter().copied()), |c| block(c, 2016, B3));
        for weights in [Weights::Inverse, Weights::One] {
            let f = est::fit(&o, &vec![1.0; o.len()], weights).unwrap();
            assert!((f.w_low - w).abs() < 1e-6 && (f.w_high - wh).abs() < 1e-6, "w {w}: {} {}", f.w_low, f.w_high);
        }
        // step 1 prints no estimate; step 2 gives the known value in each form that has no noise
        let one = study::step1(&store, &t, 200).unwrap();
        assert!(one.contains("STANDARD ERROR") && !one.contains("w_high") && !one.contains("mean growth") && !one.contains("interval"), "{one}");
        let two = study::step2(&store, &t, 50).unwrap();
        let shown: f64 = two.split("primary (inverse weights): w_low ").nth(1).unwrap().split(' ').next().unwrap().parse().unwrap();
        assert!((shown - w).abs() < 5e-4, "{two}");
        let _ = std::fs::remove_dir_all(&store);
    }
}

#[test]
fn the_guard_refuses_a_blind_base_year() {
    for y in 2012..=2015 {
        assert!(study::guard(y).is_err());
    }
    assert!(study::guard(2016).is_ok() && study::guard(2011).is_ok());
}
