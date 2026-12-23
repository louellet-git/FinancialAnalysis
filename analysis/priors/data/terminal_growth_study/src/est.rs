//! The estimator of section 3 of the design: weights by the inverse of the chance to survive, base-year effects, the two
//! slopes, and the cluster bootstrap. No input and no output.

use financial_analysis::ratemodels::rng::Rng;
use rayon::prelude::*;

/// The long-run level of the predictor: d = m - L.
pub const L: f64 = 0.04;
/// The floor of the chance to survive in the weights.
pub const P_FLOOR: f64 = 0.05;
pub const BOOT_REPS: usize = 10_000;
pub const BOOT_SEED: u64 = 7;

/// One company at one base year.
#[derive(Clone, Debug)]
pub struct Obs {
    /// Cluster: the two-digit SIC code, or one cluster for a company with no code.
    pub cluster: usize,
    pub base: i32,
    /// d = m - L.
    pub d: f64,
    /// ln of the revenue of the base year.
    pub ln_rev: f64,
    /// The outcome of the block, or `None` (no outcome).
    pub y: Option<f64>,
}

/// How the estimate treats a company with no outcome.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Weights {
    /// The inverse of the chance to have an outcome (primary).
    Inverse,
    /// Each observation with an outcome has the weight 1.
    One,
}

/// Solve `a x = b` (Gauss with pivot). `None`: singular.
fn solve(mut a: Vec<Vec<f64>>, mut b: Vec<f64>) -> Option<Vec<f64>> {
    let n = b.len();
    for c in 0..n {
        let p = (c..n).max_by(|&i, &j| a[i][c].abs().total_cmp(&a[j][c].abs()))?;
        if a[p][c].abs() < 1e-12 {
            return None;
        }
        a.swap(c, p);
        b.swap(c, p);
        for r in c + 1..n {
            let f = a[r][c] / a[c][c];
            for k in c..n {
                a[r][k] -= f * a[c][k];
            }
            b[r] -= f * b[c];
        }
    }
    let mut x = vec![0.0; n];
    for r in (0..n).rev() {
        let s: f64 = (r + 1..n).map(|k| a[r][k] * x[k]).sum();
        x[r] = (b[r] - s) / a[r][r];
    }
    Some(x)
}

fn bases(o: &[Obs]) -> Vec<i32> {
    let mut b: Vec<i32> = o.iter().map(|x| x.base).collect();
    b.sort_unstable();
    b.dedup();
    b
}

/// The logit of "has an outcome" on base-year effects, min(d,0), max(d,0) and ln revenue; the chance of each observation.
fn chances(o: &[Obs], mult: &[f64], bs: &[i32]) -> Option<Vec<f64>> {
    let k = bs.len() + 3;
    let total: f64 = mult.iter().sum();
    let centre: f64 = o.iter().zip(mult).map(|(x, m)| m * x.ln_rev).sum::<f64>() / total;
    let row = |x: &Obs| {
        let mut r = vec![0.0; k];
        r[bs.iter().position(|b| *b == x.base).expect("base")] = 1.0;
        r[bs.len()] = x.d.min(0.0) * 10.0;
        r[bs.len() + 1] = x.d.max(0.0) * 10.0;
        r[bs.len() + 2] = x.ln_rev - centre;
        r
    };
    let rows: Vec<Vec<f64>> = o.iter().map(row).collect();
    // all have an outcome: the chance is 1
    if o.iter().zip(mult).all(|(x, m)| *m == 0.0 || x.y.is_some()) {
        return Some(vec![1.0; o.len()]);
    }
    let mut beta = vec![0.0; k];
    let p_of = |beta: &[f64], r: &[f64]| 1.0 / (1.0 + (-r.iter().zip(beta).map(|(a, b)| a * b).sum::<f64>()).exp());
    for _ in 0..50 {
        let mut h = vec![vec![0.0; k]; k];
        let mut g = vec![0.0; k];
        for ((x, r), m) in o.iter().zip(&rows).zip(mult) {
            if *m == 0.0 {
                continue;
            }
            let p = p_of(&beta, r);
            let e = if x.y.is_some() { 1.0 } else { 0.0 } - p;
            let v = m * p * (1.0 - p);
            for i in 0..k {
                g[i] += m * e * r[i];
                for j in 0..k {
                    h[i][j] += v * r[i] * r[j];
                }
            }
        }
        for (i, row) in h.iter_mut().enumerate() {
            row[i] += 1e-8;
        }
        let step = solve(h, g)?;
        for i in 0..k {
            beta[i] += step[i].clamp(-5.0, 5.0);
        }
        if step.iter().all(|s| s.abs() < 1e-9) {
            break;
        }
    }
    Some(rows.iter().map(|r| p_of(&beta, r)).collect())
}

/// The coefficients: (base-year effects, w_low, w_high). `mult`: how many times each observation is in the sample.
pub struct Fit {
    pub base_effects: Vec<f64>,
    pub w_low: f64,
    pub w_high: f64,
}

pub fn fit(o: &[Obs], mult: &[f64], weights: Weights) -> Option<Fit> {
    let bs = bases(o);
    let k = bs.len() + 2;
    let p = match weights {
        Weights::Inverse => chances(o, mult, &bs)?,
        Weights::One => vec![1.0; o.len()],
    };
    let mut a = vec![vec![0.0; k]; k];
    let mut g = vec![0.0; k];
    let mut r = vec![0.0; k];
    for ((x, m), p) in o.iter().zip(mult).zip(&p) {
        let Some(y) = x.y else { continue };
        if *m == 0.0 {
            continue;
        }
        let w = m / p.max(P_FLOOR);
        r.iter_mut().for_each(|v| *v = 0.0);
        r[bs.iter().position(|b| *b == x.base).expect("base")] = 1.0;
        r[bs.len()] = x.d.min(0.0);
        r[bs.len() + 1] = x.d.max(0.0);
        for i in 0..k {
            g[i] += w * r[i] * y;
            for j in 0..k {
                a[i][j] += w * r[i] * r[j];
            }
        }
    }
    let c = solve(a, g)?;
    Some(Fit { base_effects: c[..bs.len()].to_vec(), w_low: c[bs.len()], w_high: c[bs.len() + 1] })
}

/// The multiplicities of one bootstrap sample of the clusters.
pub fn draw(o: &[Obs], seed: u64, rep: u64) -> Vec<f64> {
    let g = o.iter().map(|x| x.cluster).max().map_or(0, |m| m + 1);
    let mut rng = Rng::for_path(seed, rep);
    let mut n = vec![0.0; g];
    for _ in 0..g {
        n[((rng.uniform() * g as f64) as usize).min(g - 1)] += 1.0;
    }
    o.iter().map(|x| n[x.cluster]).collect()
}

pub fn sd(v: &[f64]) -> f64 {
    let m = v.iter().sum::<f64>() / v.len() as f64;
    (v.iter().map(|x| (x - m) * (x - m)).sum::<f64>() / (v.len() - 1) as f64).sqrt()
}

/// The bootstrap standard error of w_low, and the number of samples with no solution. The clusters are numbered 0..G with
/// no hole.
pub fn boot_se(o: &[Obs], weights: Weights, reps: usize, seed: u64) -> (f64, usize) {
    let v: Vec<Option<f64>> = (0..reps as u64).into_par_iter().map(|j| fit(o, &draw(o, seed, j), weights).map(|f| f.w_low)).collect();
    let ok: Vec<f64> = v.iter().filter_map(|x| *x).filter(|x| x.is_finite()).collect();
    (sd(&ok), reps - ok.len())
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// A made sample with a known answer: the sample size, the noise and the spreads of section 3 of the design (residual 9%,
    /// spread of min(d, 0) near 3%), 60 industries with a common shock and a common part of d, and about 30% of the companies
    /// with no outcome, more of them among the low and the small ones.
    pub fn made(w_low: f64, w_high: f64, seed: u64) -> Vec<Obs> {
        let mut rng = Rng::for_path(1234, seed);
        let sectors: Vec<(f64, f64)> = (0..60).map(|_| (0.02 * rng.normal(), 0.015 * rng.normal())).collect();
        (0..1250)
            .map(|_| {
                // uneven industry sizes
                let s = ((rng.uniform().powi(2) * 60.0) as usize).min(59);
                let d = 0.01 + sectors[s].1 + 0.045 * rng.normal();
                let ln_rev = (1e9f64).ln() + 1.3 * rng.normal().abs();
                let y = 0.03 + w_low * d.min(0.0) + w_high * d.max(0.0) + sectors[s].0 + 0.09 * rng.normal();
                let z = 0.9 + 12.0 * d.min(0.0) + 0.45 * (ln_rev - (1e9f64).ln() - 1.0);
                let keep = rng.uniform() < 1.0 / (1.0 + (-z).exp());
                Obs { cluster: s, base: 2016, d, ln_rev, y: keep.then_some(y) }
            })
            .collect()
    }

    #[test]
    fn the_estimator_gives_the_known_weight_back_and_its_error_is_the_spread() {
        for (wl, wh) in [(1.0, 1.0), (0.5, 0.5), (0.0, 0.0), (1.0, 0.0), (0.0, 1.0)] {
            let samples = 500u64;
            let (mut w, mut h, mut se, mut kept) = (vec![], vec![], vec![], 0usize);
            for s in 0..samples {
                let o = made(wl, wh, s);
                let one = vec![1.0; o.len()];
                let f = fit(&o, &one, Weights::Inverse).unwrap();
                w.push(f.w_low);
                h.push(f.w_high);
                se.push(boot_se(&o, Weights::Inverse, 400, BOOT_SEED).0);
                kept += o.iter().filter(|x| x.y.is_some()).count();
            }
            let mean = |v: &[f64]| v.iter().sum::<f64>() / v.len() as f64;
            let (mw, sw, ms) = (mean(&w), sd(&w), mean(&se));
            let cover = w.iter().zip(&se).filter(|(w, s)| (**w - wl).abs() <= 1.96 * **s).count() as f64 / samples as f64;
            println!("true w_low {wl} w_high {wh}: mean {mw:.4} spread {sw:.4} mean bootstrap se {ms:.4} ratio {:.3} cover95 {cover:.3}; w_high mean {:.4}; kept {:.3}; first sample {:.3} +/- {:.3}", ms / sw, mean(&h), kept as f64 / (samples as f64 * 1250.0), w[0], se[0]);
            assert!((mw - wl).abs() < 4.0 * sw / (samples as f64).sqrt(), "w_low");
            assert!((mean(&h) - wh).abs() < 4.0 * sd(&h) / (samples as f64).sqrt(), "w_high");
            assert!((ms / sw - 1.0).abs() < 0.12, "se");
            assert!(cover > 0.91 && cover < 0.98, "cover");
            assert!((w[0] - wl).abs() < 3.0 * se[0]);
        }
    }

    #[test]
    fn with_no_noise_the_weight_is_exact_and_companies_that_disappear_do_not_change_it() {
        for wl in [0.0, 0.5, 1.0] {
            let mut o = made(wl, 0.3, 3);
            for x in &mut o {
                if x.y.is_some() {
                    x.y = Some(0.03 + wl * x.d.min(0.0) + 0.3 * x.d.max(0.0));
                }
            }
            let one = vec![1.0; o.len()];
            for weights in [Weights::Inverse, Weights::One] {
                let f = fit(&o, &one, weights).unwrap();
                assert!((f.w_low - wl).abs() < 1e-9 && (f.w_high - 0.3).abs() < 1e-9 && (f.base_effects[0] - 0.03).abs() < 1e-9);
            }
        }
    }
}
