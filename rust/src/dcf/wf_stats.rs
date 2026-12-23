//! The statistics of the walk-forward test (`fa dcf walkforward`, design `analysis/priors/walk_forward_design_2026-11-30.md`,
//! section 4): the Newey-West t of a mean over overlapping windows, the two-way cluster t (year and company) of a slope,
//! and the shuffle of a signal inside each date. No random part except the seeded shuffle.

use super::auto_returns::ranks;

/// A mean over `n` values with its Newey-West standard error and t.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Nw {
    pub n: usize,
    pub mean: f64,
    pub se: f64,
    pub t: f64,
}

/// The mean of `x` with the Newey-West (Bartlett kernel) standard error for `lags` lags. The variance of the mean is
/// `(g0 + 2 sum_{l=1..L} (1 - l / (L + 1)) g_l) / n`, with `g_l = (1 / n) sum_t (x_t - m)(x_{t-l} - m)`. `lags` is cut at
/// `n - 1`. `None` for fewer than 3 values or a variance that is not above 0.
pub fn newey_west(x: &[f64], lags: usize) -> Option<Nw> {
    let n = x.len();
    if n < 3 || x.iter().any(|v| !v.is_finite()) {
        return None;
    }
    let nf = n as f64;
    let m = x.iter().sum::<f64>() / nf;
    let lags = lags.min(n - 1);
    let gamma = |l: usize| (l..n).map(|t| (x[t] - m) * (x[t - l] - m)).sum::<f64>() / nf;
    let long_run = gamma(0) + 2.0 * (1..=lags).map(|l| (1.0 - l as f64 / (lags as f64 + 1.0)) * gamma(l)).sum::<f64>();
    let var = long_run / nf;
    (var > 0.0).then(|| {
        let se = var.sqrt();
        Nw { n, mean: m, se, t: m / se }
    })
}

/// One observation of a pooled slope: the regressor `x`, the response `y`, and the two clusters (year and company).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Clustered {
    pub x: f64,
    pub y: f64,
    pub year: usize,
    pub company: usize,
}

/// A slope with its two-way cluster standard error and t.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Slope {
    pub n: usize,
    pub beta: f64,
    pub se: f64,
    pub t: f64,
}

/// The slope of `y` on `x` with no intercept (`x` and `y` are centred in their year by the caller), with the two-way
/// cluster variance of Cameron, Gelbach and Miller (2011): `V = [c_y sum_g S_g^2 + c_c sum_h S_h^2 - sum_i u_i^2] / (sum x^2)^2`,
/// with the score `u_i = x_i (y_i - beta x_i)`, the cluster sums `S`, and `c = G / (G - 1)` for the `G` clusters of a
/// dimension. One observation is one year and one company, so the intersection term is the sum of `u_i^2`.
/// `None` for fewer than 2 years or 2 companies, or a variance that is not above 0.
pub fn two_way_slope(obs: &[Clustered]) -> Option<Slope> {
    use std::collections::BTreeMap;
    let sxx: f64 = obs.iter().map(|o| o.x * o.x).sum();
    if obs.len() < 3 || sxx <= 0.0 {
        return None;
    }
    let beta = obs.iter().map(|o| o.x * o.y).sum::<f64>() / sxx;
    let mut by_year: BTreeMap<usize, f64> = BTreeMap::new();
    let mut by_company: BTreeMap<usize, f64> = BTreeMap::new();
    let mut inter = 0.0;
    for o in obs {
        let u = o.x * (o.y - beta * o.x);
        *by_year.entry(o.year).or_insert(0.0) += u;
        *by_company.entry(o.company).or_insert(0.0) += u;
        inter += u * u;
    }
    let (gy, gc) = (by_year.len(), by_company.len());
    if gy < 2 || gc < 2 {
        return None;
    }
    let c = |g: usize| g as f64 / (g as f64 - 1.0);
    let v = (c(gy) * by_year.values().map(|s| s * s).sum::<f64>() + c(gc) * by_company.values().map(|s| s * s).sum::<f64>() - inter) / (sxx * sxx);
    (v > 0.0).then(|| {
        let se = v.sqrt();
        Slope { n: obs.len(), beta, se, t: beta / se }
    })
}

/// The ranks of `x` as z-scores (mean 0, population variance 1). With these, the pooled slope of the ranks of the response on the
/// ranks of the regressor is the mean of the rank correlations of the years, weighted by the number of observations.
pub fn z_ranks(x: &[f64]) -> Vec<f64> {
    z_of_ranks(&ranks(x))
}

/// The second half of `z_ranks`: `r` comes from `ranks`.
pub(super) fn z_of_ranks(r: &[f64]) -> Vec<f64> {
    let n = r.len() as f64;
    let m = r.iter().sum::<f64>() / n;
    let sd = (r.iter().map(|v| (v - m).powi(2)).sum::<f64>() / n).sqrt();
    if sd > 0.0 {
        r.iter().map(|v| (v - m) / sd).collect()
    } else {
        vec![0.0; r.len()]
    }
}

/// The value at the percentile `q` (0 to 100) of a list, by linear interpolation (the list is sorted here).
pub fn percentile_of(x: &[f64], q: f64) -> f64 {
    let s = super::stats::sorted_copy(x);
    super::stats::percentile(&s, q)
}

/// Permute the values of `x` inside each group (`group[i]` is the date of item `i`) with a seeded generator. The set of values of
/// each group stays; the order changes. The stream of a group depends on the seed and on the group key only, so the result does not
/// depend on the order of the items. Uses `portfolio::strategies::shuffle_permutation`, the permutation of `--shuffle` of the panel.
pub fn shuffle_in_groups(x: &[f64], group: &[i64], seed: u64) -> Vec<f64> {
    // a stable sort: inside a group the items stay in their order
    let mut members: Vec<usize> = (0..group.len()).collect();
    members.sort_by_key(|i| group[*i]);
    let mut out = x.to_vec();
    for idx in members.chunk_by(|a, b| group[*a] == group[*b]) {
        for (k, src) in crate::portfolio::strategies::shuffle_permutation(idx.len(), seed, group[idx[0]]).into_iter().enumerate() {
            out[idx[k]] = x[idx[src]];
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn newey_west_matches_a_hand_computed_case() {
        // x = 1,2,3,4; mean 2.5; deviations -1.5 -0.5 0.5 1.5
        // g0 = 5 / 4 = 1.25; g1 = (0.75 - 0.25 + 0.75) / 4 = 0.3125
        // one lag, weight 1 - 1/2: long run = 1.25 + 2 * 0.5 * 0.3125 = 1.5625; var of the mean = 1.5625 / 4; se = 0.625; t = 4
        let r = newey_west(&[1.0, 2.0, 3.0, 4.0], 1).unwrap();
        assert!((r.mean - 2.5).abs() < 1e-12);
        assert!((r.se - 0.625).abs() < 1e-12, "{r:?}");
        assert!((r.t - 4.0).abs() < 1e-12);
        // no lag: the long run variance is g0: se = sqrt(1.25 / 4)
        let r0 = newey_west(&[1.0, 2.0, 3.0, 4.0], 0).unwrap();
        assert!((r0.se - (1.25f64 / 4.0).sqrt()).abs() < 1e-12);
        // too few values, or no variance
        assert!(newey_west(&[1.0, 2.0], 1).is_none());
        assert!(newey_west(&[2.0, 2.0, 2.0], 1).is_none());
    }

    #[test]
    fn two_way_cluster_matches_a_hand_computed_case() {
        // years 1, 2; companies A, B (0, 1): (x, y) = (1, 2) (-1, -1) (1, 0) (-1, 1)
        // sxx = 4; sxy = 2; beta = 0.5; residuals 1.5 -0.5 -0.5 1.5; scores u = 1.5 0.5 -0.5 -1.5
        // years: S = 2, -2 -> 8; companies: A 1.0, B -1.0 -> 2; intersection: 2.25 + 0.25 + 0.25 + 2.25 = 5
        // c = 2 / 1 = 2 for both: V = (2 * 8 + 2 * 2 - 5) / 16 = 15 / 16
        let o = |x, y, year, company| Clustered { x, y, year, company };
        let obs = [o(1.0, 2.0, 1, 0), o(-1.0, -1.0, 1, 1), o(1.0, 0.0, 2, 0), o(-1.0, 1.0, 2, 1)];
        let s = two_way_slope(&obs).unwrap();
        assert!((s.beta - 0.5).abs() < 1e-12);
        assert!((s.se * s.se - 15.0 / 16.0).abs() < 1e-12, "{s:?}");
        assert!((s.t - 0.5 / (15.0f64 / 16.0).sqrt()).abs() < 1e-12);
        // one year only: no two-way cluster
        assert!(two_way_slope(&[o(1.0, 2.0, 1, 0), o(-1.0, -1.0, 1, 1), o(0.5, 0.0, 1, 2)]).is_none());
    }

    #[test]
    fn z_ranks_have_mean_zero_and_unit_variance() {
        let z = z_ranks(&[10.0, 30.0, 20.0, 40.0]);
        assert!(z.iter().sum::<f64>().abs() < 1e-12);
        assert!((z.iter().map(|v| v * v).sum::<f64>() / 4.0 - 1.0).abs() < 1e-12);
        assert!(z[1] > z[2] && z[2] > z[0] && z[3] > z[1]);
    }

    #[test]
    fn the_shuffle_keeps_the_values_of_each_date_and_depends_on_the_seed_only() {
        let x: Vec<f64> = (0..12).map(f64::from).collect();
        let g: Vec<i64> = (0..12).map(|i| i64::from(i / 4)).collect();
        let a = shuffle_in_groups(&x, &g, 7);
        assert_eq!(a, shuffle_in_groups(&x, &g, 7), "same seed, same result");
        assert_ne!(a, shuffle_in_groups(&x, &g, 8), "another seed, another permutation");
        for d in 0..3 {
            let mut v: Vec<f64> = (0..12).filter(|i| g[*i] == d).map(|i| a[i]).collect();
            v.sort_by(|p, q| p.total_cmp(q));
            let want: Vec<f64> = (0..12).filter(|i| g[*i] == d).map(|i| x[i]).collect();
            assert_eq!(v, want, "the values of date {d} stay in date {d}");
        }
        assert_ne!(a, x, "the order changes");
        // a date with one item does not move
        assert_eq!(shuffle_in_groups(&[5.0], &[3], 7), vec![5.0]);
    }

    #[test]
    fn the_shuffle_of_a_group_does_not_depend_on_the_other_groups() {
        let x = [1.0, 2.0, 3.0, 4.0, 5.0, 6.0];
        let both = shuffle_in_groups(&x, &[1, 1, 1, 2, 2, 2], 7);
        let first = shuffle_in_groups(&x[..3], &[1, 1, 1], 7);
        assert_eq!(&both[..3], &first[..]);
    }
}
