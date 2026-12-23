//! Step 1 (the strength gate) and step 2 of the design.

use crate::data::{growth_of, load, row_of, Company, Tables};
use crate::est::{self, Obs, Weights, BOOT_SEED, L};
use financial_analysis::dcf::blind::guard_scored_years;
use std::collections::{BTreeMap, HashMap};
use std::path::Path;

/// The blocks: the first and the last year after the base year.
pub const B3: (i32, i32) = (7, 9);
/// The base years of each block (section 3).
const BLOCKS: [((i32, i32), &[i32]); 3] = [((1, 3), &[2016, 2019, 2022]), ((4, 6), &[2016, 2019]), (B3, &[2016])];

/// The guard of the blind years. It runs before the first read of the store.
pub fn guard(base: i32) -> Result<(), String> {
    guard_scored_years("terminal growth study", Some(base), Some(base)).map_err(|e| e.0)
}

/// The mean growth of the years of a block: each year is necessary.
pub fn block(c: &Company, base: i32, b: (i32, i32)) -> Option<f64> {
    let v: Vec<f64> = (b.0..=b.1).map_while(|k| growth_of(&c.rows, base + k)).collect();
    (v.len() == (b.1 - b.0 + 1) as usize).then(|| v.iter().sum::<f64>() / v.len() as f64)
}

/// The clusters 0..G: the two-digit SIC code; a company with no code is its own cluster.
pub fn clusters<'a>(companies: impl Iterator<Item = &'a Company>) -> HashMap<String, usize> {
    let mut keys: Vec<(String, String)> = companies.map(|c| (c.id.clone(), c.sic.map_or_else(|| format!("own:{}", c.id), |s| format!("sic:{:02}", s / 100)))).collect();
    keys.sort();
    let mut names: Vec<&String> = keys.iter().map(|k| &k.1).collect();
    names.sort();
    names.dedup();
    keys.iter().map(|(id, k)| (id.clone(), names.binary_search(&k).expect("key"))).collect()
}

pub fn obs(companies: &[&Company], base: i32, cl: &HashMap<String, usize>, y: impl Fn(&Company) -> Option<f64>) -> Vec<Obs> {
    companies.iter().map(|c| Obs { cluster: cl[&c.id], base, d: c.m - L, ln_rev: c.revenue.ln(), y: y(c) }).collect()
}

/// Cluster numbers with no hole (a sample that left some companies out).
pub fn renumber(o: &mut [Obs]) {
    let mut map = BTreeMap::new();
    for x in o.iter_mut() {
        let n = map.len();
        x.cluster = *map.entry(x.cluster).or_insert(n);
    }
}

/// Step 1. The text has the standard error and counts only. No estimate, no mean of growth, no sign.
pub fn step1(store: &Path, t: &Tables, reps: usize) -> Result<String, String> {
    guard(2016)?;
    let l = load(store, 2016, 4, t);
    let all: Vec<&Company> = l.companies.iter().collect();
    let cl = clusters(all.iter().copied());
    let o = obs(&all, 2016, &cl, |c| block(c, 2016, B3));
    let mut out = String::from("STEP 1, the strength gate (base year 2016, years 7 to 9, primary sample)\n");
    let count = |f: &dyn Fn(&Company) -> bool| {
        let n = |folder: &str| all.iter().filter(|c| c.folder == folder && f(c)).count();
        (n("ticker"), n("_cik"))
    };
    for (name, f) in [
        ("companies", Box::new(|_: &Company| true) as Box<dyn Fn(&Company) -> bool>),
        ("with m below 4%", Box::new(|c: &Company| c.m < L)),
        ("with an outcome at years 7 to 9", Box::new(|c: &Company| block(c, 2016, B3).is_some())),
        ("below 4% and with an outcome", Box::new(|c: &Company| c.m < L && block(c, 2016, B3).is_some())),
        ("with no SIC code", Box::new(|c: &Company| c.sic.is_none())),
    ] {
        let (a, b) = count(&*f);
        out += &format!("  {name}: {} (ticker folders {a}, _cik {b})\n", a + b);
    }
    out += &format!("  clusters (two-digit SIC): {}\n", cl.values().max().map_or(0, |m| m + 1));
    for ((folder, why), n) in &l.dropped {
        out += &format!("  left out, {folder}, {why}: {n}\n");
    }
    let (se, failed) = est::boot_se(&o, Weights::Inverse, reps, BOOT_SEED);
    out += &format!("  bootstrap samples {reps}, seed {BOOT_SEED}, with no solution {failed}\n");
    out += &format!("STANDARD ERROR of w_low, years 7 to 9: {se:.4}\n");
    out += &format!("Gate 0.18: {}\n", if se > 0.18 { "not decided by data" } else { "passes" });
    Ok(out)
}

// ---------------------------------------------------------------------------------------------
// Step 2. It runs only with --step2.
// ---------------------------------------------------------------------------------------------

/// The last growth of a company at or before `base + 9`, after `base - 1`, less the mean growth of the sample in that year.
fn last_excess(c: &Company, base: i32, means: &HashMap<i32, f64>) -> Option<f64> {
    (base..=base + 9).rev().find_map(|y| growth_of(&c.rows, y).map(|g| g - means[&y]))
}

fn year_means(companies: &[&Company], base: i32) -> HashMap<i32, f64> {
    (base..=base + 9)
        .map(|y| {
            let v: Vec<f64> = companies.iter().filter_map(|c| growth_of(&c.rows, y)).collect();
            (y, v.iter().sum::<f64>() / v.len().max(1) as f64)
        })
        .collect()
}

pub fn row_text(name: &str, o: &[Obs], weights: Weights, reps: usize) -> String {
    let one = vec![1.0; o.len()];
    let Some(f) = est::fit(o, &one, weights) else { return format!("  {name}: no solution\n") };
    let v: Vec<(f64, f64)> = (0..reps as u64).filter_map(|j| est::fit(o, &est::draw(o, BOOT_SEED, j), weights).map(|f| (f.w_low, f.w_high))).collect();
    let se = est::sd(&v.iter().map(|x| x.0).collect::<Vec<_>>());
    let seh = est::sd(&v.iter().map(|x| x.1).collect::<Vec<_>>());
    let (lo, hi) = (f.w_low - 1.96 * se, f.w_low + 1.96 * se);
    let class = if f.w_low > 1.0 || (lo <= 1.0 && hi >= 1.0) {
        "keep (a)"
    } else if f.w_low < 0.0 || (lo <= 0.0 && hi >= 0.0) {
        "(b)"
    } else {
        "(d)"
    };
    format!("  {name}: w_low {:.3} se {se:.3} interval [{lo:.3}, {hi:.3}] -> {class}; w_high {:.3} se {seh:.3}; observations {} with outcome {}\n", f.w_low, f.w_high, o.len(), o.iter().filter(|x| x.y.is_some()).count())
}

pub fn step2(store: &Path, t: &Tables, reps: usize) -> Result<String, String> {
    for b in [2016, 2019, 2022, 2011] {
        guard(b)?;
    }
    let loads: BTreeMap<i32, Vec<Company>> = [2016, 2019, 2022].into_iter().map(|b| (b, load(store, b, 4, t).companies)).collect();
    let all: Vec<&Company> = loads[&2016].iter().collect();
    let cl = clusters(loads.values().flatten());
    let mut out = String::from("STEP 2 (years 7 to 9, base year 2016)\n");
    let primary = obs(&all, 2016, &cl, |c| block(c, 2016, B3));
    let mut prim = primary.clone();
    renumber(&mut prim);
    // the same numbers of the clusters as step 1
    out += &row_text("primary (inverse weights)", &primary_like_step1(&all), Weights::Inverse, reps);
    out += &row_text("survivors only", &prim, Weights::One, reps);
    // gone companies: the missing years are filled
    let means = year_means(&all, 2016);
    let keep = obs(&all, 2016, &cl, |c| {
        block(c, 2016, B3).or_else(|| {
            let e = last_excess(c, 2016, &means)?;
            Some((7..=9).map(|k| growth_of(&c.rows, 2016 + k).unwrap_or(means[&(2016 + k)] + e)).sum::<f64>() / 3.0)
        })
    });
    out += &row_text("a gone company keeps its last excess growth", &keep, Weights::One, reps);
    let at_l = est::fit(&prim, &vec![1.0; prim.len()], Weights::One).ok_or("no solution")?.base_effects[0];
    let group = obs(&all, 2016, &cl, |c| Some((7..=9).map(|k| growth_of(&c.rows, 2016 + k).unwrap_or(at_l)).sum::<f64>() / 3.0));
    out += &row_text("a gone company grows as the group at L", &group, Weights::One, reps);
    let mut organic = obs(&all, 2016, &cl, |c| {
        block(c, 2016, B3)?;
        let v: Vec<f64> = (7..=9).filter_map(|k| row_of(&c.rows, 2016 + k).and_then(|r| r.growth_organic())).collect();
        (!v.is_empty()).then(|| v.iter().sum::<f64>() / v.len() as f64)
    });
    renumber(&mut organic);
    out += &row_text("without the jumps that an acquisition made", &organic, Weights::Inverse, reps);
    let small_deals: Vec<&Company> = all.iter().copied().filter(|c| !c.rows.iter().any(|r| (2012..=2025).contains(&r.year) && r.acquisitions.is_some_and(|a| a > 0.05 * r.revenue))).collect();
    let mut o = obs(&small_deals, 2016, &cl, |c| block(c, 2016, B3));
    renumber(&mut o);
    out += &row_text("without companies with acquisitions above 5% in a year", &o, Weights::Inverse, reps);
    let no_oil: Vec<&Company> = all.iter().copied().filter(|c| !c.sic.is_some_and(|s| s / 100 == 13 || s / 100 == 29)).collect();
    let mut o = obs(&no_oil, 2016, &cl, |c| block(c, 2016, B3));
    renumber(&mut o);
    out += &row_text("without SIC 13 and 29", &o, Weights::Inverse, reps);

    out += "All blocks (inverse weights, base-year effects)\n";
    let mut ws = Vec::new();
    let mut samples = Vec::new();
    for (b, bases) in BLOCKS {
        let mut o: Vec<Obs> = bases.iter().flat_map(|base| obs(&loads[base].iter().collect::<Vec<_>>(), *base, &cl, |c| block(c, *base, b))).collect();
        // one numbering for the blocks: the same bootstrap sample of the clusters in each block
        let f = est::fit(&o, &vec![1.0; o.len()], Weights::Inverse).ok_or("no solution")?;
        ws.push(f.w_low);
        samples.push(o.clone());
        renumber(&mut o);
        out += &row_text(&format!("years {} to {}, base years {bases:?}", b.0, b.1), &o, Weights::Inverse, reps);
        for (name, below) in [("below", true), ("at or above", false)] {
            let mut by_year: BTreeMap<i32, Vec<f64>> = BTreeMap::new();
            for base in bases {
                for c in loads[base].iter().filter(|c| (c.m < L) == below) {
                    for k in b.0..=b.1 {
                        if let Some(g) = growth_of(&c.rows, base + k) {
                            by_year.entry(base + k).or_default().push(g);
                        }
                    }
                }
            }
            let text: Vec<String> = by_year.iter().map(|(y, v)| format!("{y} {:.4}", v.iter().sum::<f64>() / v.len() as f64)).collect();
            out += &format!("    mean growth, {name} 4%: {}\n", text.join(", "));
        }
    }
    // w(h) = A rho^h on h = 2, 5, 8
    let curve = |w: &[f64]| -> Option<(f64, f64)> {
        if w.iter().any(|x| *x <= 0.0) {
            return None;
        }
        let y: Vec<f64> = w.iter().map(|x| x.ln()).collect();
        let slope = (y[2] - y[0]) / 6.0;
        Some(((y.iter().sum::<f64>() / 3.0 - slope * 5.0).exp(), slope.exp()))
    };
    let mut at: [Vec<f64>; 3] = Default::default();
    let mut none = 0;
    for j in 0..reps as u64 {
        // one draw of the clusters for the three blocks
        let g = cl.values().max().map_or(0, |m| m + 1);
        let mult_all = est::draw(&(0..g).map(|c| Obs { cluster: c, base: 0, d: 0.0, ln_rev: 0.0, y: None }).collect::<Vec<_>>(), BOOT_SEED, j);
        let w: Vec<f64> = samples.iter().filter_map(|o| est::fit(o, &o.iter().map(|x| mult_all[x.cluster]).collect::<Vec<_>>(), Weights::Inverse).map(|f| f.w_low)).collect();
        match (w.len() == 3).then(|| curve(&w)).flatten() {
            Some((a, r)) => {
                for (i, h) in [11, 20, 30].into_iter().enumerate() {
                    at[i].push(a * r.powi(h));
                }
            }
            None => none += 1,
        }
    }
    match curve(&ws) {
        Some((a, r)) => {
            out += &format!("Curve w(h) = A rho^h: A {a:.3}, rho {r:.3}; samples with a weight at or below 0 (no curve): {none} of {reps}\n");
            for (i, h) in [11, 20, 30].into_iter().enumerate() {
                at[i].sort_by(f64::total_cmp);
                let q = |p: f64| at[i].get(((at[i].len() as f64 - 1.0) * p).round() as usize).copied().unwrap_or(f64::NAN);
                out += &format!("  w({h}) = {:.3}, 2.5% to 97.5% {:.3} to {:.3}\n", a * r.powi(h), q(0.025), q(0.975));
            }
        }
        None => out += "Curve: a weight is at or below 0, no curve\n",
    }
    // base year 2011: a report only (3 growth values)
    let l11 = load(store, 2011, 3, t).companies;
    let a11: Vec<&Company> = l11.iter().collect();
    let cl11 = clusters(a11.iter().copied());
    out += "Base year 2011 (report only, 3 growth values)\n";
    for b in [(1, 3), (4, 6), (7, 9), (10, 14)] {
        out += &row_text(&format!("years {} to {}", b.0, b.1), &obs(&a11, 2011, &cl11, |c| block(c, 2011, b)), Weights::Inverse, reps);
    }
    Ok(out)
}

/// The observations of step 1: the clusters of the 2016 sample only, so that the standard error of the primary row is the
/// number of step 1.
fn primary_like_step1(all: &[&Company]) -> Vec<Obs> {
    let cl = clusters(all.iter().copied());
    obs(all, 2016, &cl, |c| block(c, 2016, B3))
}
