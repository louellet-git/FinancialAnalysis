//! Excess return on book equity: one general form for a company whose value is its book equity plus the present value
//! of the return above the cost of equity (ticket `T-20261120-evaluator-utility`; design
//! `analysis/priors/utility_value_model_design_2026-11-30.md`, sections 2 and 2b; model document
//! `docs/models/utility-excess-return.md`). The form has no part that is specific to one kind of company. The utility
//! evaluator (`auto_utility.rs`) fills its inputs; the bank model can fill them with its own numbers.
//!
//! Equations, for `t = 1..N` (N = `years`, 10 in the automatic model):
//! - ROE: `r(t) = mu + phi (r(t-1) - mu) + e(t)`, `r(0) = r0`, `e ~ N(0, sigma^2)`.
//! - Book equity: `B(t) = B(t-1) (1 + r(t) (1 - pi))` with `pi` the gross payout (dividends + buybacks, over net
//!   income; share issues are not growth of the shares of today) and `B(0)` the book equity.
//! - Value: `V = B(0) + sum_t (r(t) - k) B(t-1) / (1 + k)^t + TV / (1 + k)^N`.
//! - Terminal value: `TV = B(N) (mu - k) / (k - g)`: after year N the ROE is `mu` and the book equity grows at `g`.
//!   `g = min(g_cap, mu (1 - pi))`: the growth cannot be larger than the long-run cap, and it cannot be larger than
//!   what the retained earnings pay for at the ROE `mu`.
//! - A refusal if `k - g` is below `MIN_K_MINUS_G` (1 point): `TV` has no useful value when `g` is close to `k`.
//!
//! The second shock `x(t)` (the bank model, `auto_bank.rs`; design `analysis/priors/bank_value_model_design_2026-12-22.md`)
//! is other comprehensive income over the common equity at the start of the year, `x ~ N(0, sigma_x^2)`. It is in the return
//! and in the growth of equity: `B(t) = B(t-1) (1 + r(t) (1 - pi) + x(t))` and the spread of the year is
//! `(r(t) + x(t) - k) B(t-1)`. A utility has `sigma_x = 0`, so the form above is unchanged.
//!
//! The yield form (the insurer model, `auto_insurer.rs`; design `analysis/priors/insurer_value_model_design_2026-12-23.md`,
//! section 4): `payout_yield = Some(d)`. The payout is a share of the equity at the start of the year, `d(t) = max(0, d + u(t))`,
//! and `B(t) = B(t-1) (1 + r(t) - d(t))`, `g = min(g_cap, mu - d)`. The pair `(e(t), u(t))` is drawn from a pool of past pairs
//! (`simulate_pool`). `None` (utility and bank): the form above, unchanged.
//!
//! The value at the means is the path with no shocks. The paths draw the shocks from one stream of numbers from the seed, in
//! the sequence path 1 year 1, path 1 year 2, ... With `sigma_x = 0` they draw `e` only; else, for each year, `e` and then `x`.
//! `mu`, `phi`, `sigma`, `sigma_x`, `pi`, `k` and `g` are fixed numbers. The price of the stock is not an input.

use super::nprandom::Pcg64;
use super::stats::{percentile, sorted_copy};

/// The smallest `k - g` for which the model gives a value (1 point).
pub const MIN_K_MINUS_G: f64 = 0.01;

/// The ROE of the years 1 to N and the book equity of the years 0 to N of one path.
pub type RoeEquity = (Vec<f64>, Vec<f64>);

/// The two shocks of each year of one path.
type Draw<'a> = &'a dyn Fn(&mut Pcg64) -> (Vec<f64>, Vec<f64>);

/// The inputs of the form. Amounts are in one unit (dollars or dollars for each share); rates are decimals.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Excess {
    /// Book equity `B(0)`.
    pub b0: f64,
    /// The last ROE `r(0)`.
    pub r0: f64,
    /// The long-run ROE.
    pub mu: f64,
    pub phi: f64,
    /// Standard deviation of the ROE shock.
    pub sigma: f64,
    /// Standard deviation of the shock `x` (other comprehensive income over equity); 0 for a utility.
    pub sigma_x: f64,
    /// Net payout `pi`.
    pub payout: f64,
    /// `Some(d)`: the yield form (payout as a share of the equity at the start; `payout` is not read).
    pub payout_yield: Option<f64>,
    /// Cost of equity `k`.
    pub k: f64,
    /// The cap of the long-run growth.
    pub g_cap: f64,
    pub years: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ExcessError {
    /// `k - g` is below `MIN_K_MINUS_G`.
    SmallSpread { k: f64, g: f64 },
    /// An input is not a finite number, or `years` is 0.
    Invalid(String),
}

impl std::fmt::Display for ExcessError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ExcessError::SmallSpread { k, g } => write!(f, "k - g is {:.2} points (k {:.2}%, g {:.2}%): below the limit of {:.0} point, the terminal value has no useful size", (k - g) * 100.0, k * 100.0, g * 100.0, MIN_K_MINUS_G * 100.0),
            ExcessError::Invalid(m) => write!(f, "excess return form: {m}"),
        }
    }
}

/// One path: the value and its parts, and the ROE and the book equity of each year.
#[derive(Debug, Clone, PartialEq)]
pub struct Parts {
    pub value: f64,
    /// `B(0)`.
    pub book: f64,
    /// Present value of the spreads `(r(t) - k) B(t-1)`, years 1 to N.
    pub pv_spreads: f64,
    /// Present value of the terminal value.
    pub pv_terminal: f64,
    /// `r(1) .. r(N)`.
    pub roe: Vec<f64>,
    /// `B(0) .. B(N)`.
    pub equity: Vec<f64>,
}

impl Parts {
    /// The share of the value that the terminal value gives (`NaN` when the value is not above 0).
    pub fn terminal_share(&self) -> f64 {
        if self.value > 0.0 { self.pv_terminal / self.value } else { f64::NAN }
    }
}

/// The paths of one input set.
#[derive(Debug, Clone, PartialEq)]
pub struct Sim {
    pub paths: usize,
    pub p10: f64,
    pub p50: f64,
    pub p90: f64,
    pub mean: f64,
    pub mean_pv_spreads: f64,
    pub mean_pv_terminal: f64,
    /// `mean_pv_terminal / mean`: the share of the mean value that the terminal value gives.
    pub terminal_share: f64,
    /// The value of each path, ascending.
    pub values: Vec<f64>,
}

impl Excess {
    /// The growth after year N: `min(g_cap, mu (1 - pi))`; in the yield form `min(g_cap, mu - d)`.
    pub fn growth(&self) -> f64 {
        self.g_cap.min(self.payout_yield.map_or_else(|| self.mu * (1.0 - self.payout), |d| self.mu - d))
    }

    fn check(&self) -> Result<f64, ExcessError> {
        let all = [self.b0, self.r0, self.mu, self.phi, self.sigma, self.sigma_x, self.payout, self.payout_yield.unwrap_or(0.0), self.k, self.g_cap];
        if self.years == 0 || all.iter().any(|x| !x.is_finite()) {
            return Err(ExcessError::Invalid("an input is not a finite number, or the number of years is 0".into()));
        }
        let g = self.growth();
        if self.k - g < MIN_K_MINUS_G {
            return Err(ExcessError::SmallSpread { k: self.k, g });
        }
        Ok(g)
    }

    /// The ROE and the book equity of the years for the shocks `shocks[0..N]`.
    pub fn roe_equity(&self, shocks: &[f64]) -> RoeEquity {
        self.roe_equity_x(shocks, &[])
    }

    /// `roe_equity` with the shocks `x[0..N]` of the other comprehensive income (missing shocks count as 0). In the yield
    /// form the second series is the payout shock `u`.
    pub fn roe_equity_x(&self, shocks: &[f64], x: &[f64]) -> RoeEquity {
        let mut roe = Vec::with_capacity(self.years);
        let mut equity = Vec::with_capacity(self.years + 1);
        equity.push(self.b0);
        let mut r = self.r0;
        for t in 0..self.years {
            r = self.mu + self.phi * (r - self.mu) + shocks.get(t).copied().unwrap_or(0.0);
            roe.push(r);
            let second = x.get(t).copied().unwrap_or(0.0);
            equity.push(equity[t] * match self.payout_yield {
                Some(d) => 1.0 + r - (d + second).max(0.0),
                None => 1.0 + r * (1.0 - self.payout) + second,
            });
        }
        (roe, equity)
    }

    /// The value of one path with the given ROE shocks (missing shocks count as 0).
    pub fn path(&self, shocks: &[f64]) -> Result<Parts, ExcessError> {
        self.path_x(shocks, &[])
    }

    /// The value of one path with the ROE shocks and the shocks `x` (missing shocks count as 0).
    pub fn path_x(&self, shocks: &[f64], x: &[f64]) -> Result<Parts, ExcessError> {
        let g = self.check()?;
        let (roe, equity) = self.roe_equity_x(shocks, x);
        let mut pv_spreads = 0.0;
        let mut disc = 1.0;
        for t in 0..self.years {
            disc *= 1.0 + self.k;
            // in the yield form the second series is the payout shock, which is not a return
            let oci = if self.payout_yield.is_some() { 0.0 } else { x.get(t).copied().unwrap_or(0.0) };
            pv_spreads += (roe[t] + oci - self.k) * equity[t] / disc;
        }
        let terminal = equity[self.years] * (self.mu - self.k) / (self.k - g);
        let pv_terminal = terminal / disc;
        Ok(Parts { value: self.b0 + pv_spreads + pv_terminal, book: self.b0, pv_spreads, pv_terminal, roe, equity })
    }

    /// The value at the means: the path with no shocks.
    pub fn at_means(&self) -> Result<Parts, ExcessError> {
        self.path(&[])
    }

    /// The shocks `e` and `x` of one path. With `sigma_x = 0` no number is drawn for `x`, so the stream of a utility is the same as before.
    fn draw(&self, rng: &mut Pcg64) -> (Vec<f64>, Vec<f64>) {
        let (mut e, mut x) = (Vec::with_capacity(self.years), Vec::new());
        for _ in 0..self.years {
            e.push(rng.normal(0.0, self.sigma));
            if self.sigma_x > 0.0 {
                x.push(rng.normal(0.0, self.sigma_x));
            }
        }
        (e, x)
    }

    /// The ROE and equity paths of `n` shock sets (one stream from the seed; no value is needed, so `k` and `g` are not
    /// checked). Each path: `(roe, equity)`.
    pub fn shocked_paths(&self, n: usize, seed: u64) -> Vec<RoeEquity> {
        let mut rng = Pcg64::new(seed);
        (0..n)
            .map(|_| {
                let (e, x) = self.draw(&mut rng);
                self.roe_equity_x(&e, &x)
            })
            .collect()
    }

    /// One path of pairs `(e, u)` drawn with replacement from `pool` (the yield form).
    fn draw_pool(&self, pool: &[(f64, f64)], rng: &mut Pcg64) -> (Vec<f64>, Vec<f64>) {
        (0..self.years).map(|_| pool[((rng.next_double() * pool.len() as f64) as usize).min(pool.len() - 1)]).unzip()
    }

    /// `shocked_paths` with the pairs of `pool` (not empty).
    pub fn shocked_paths_pool(&self, pool: &[(f64, f64)], n: usize, seed: u64) -> Vec<RoeEquity> {
        let mut rng = Pcg64::new(seed);
        (0..n)
            .map(|_| {
                let (e, u) = self.draw_pool(pool, &mut rng);
                self.roe_equity_x(&e, &u)
            })
            .collect()
    }

    /// The value of `n` paths of ROE shocks from `seed`: P10, P50, P90, the mean and the parts of the mean.
    pub fn simulate(&self, n: usize, seed: u64) -> Result<Sim, ExcessError> {
        self.sim_with(n, seed, &|rng| self.draw(rng))
    }

    /// `simulate` with the pairs of `pool`.
    pub fn simulate_pool(&self, pool: &[(f64, f64)], n: usize, seed: u64) -> Result<Sim, ExcessError> {
        if pool.is_empty() {
            return Err(ExcessError::Invalid("the pool of shock pairs is empty".into()));
        }
        self.sim_with(n, seed, &|rng| self.draw_pool(pool, rng))
    }

    fn sim_with(&self, n: usize, seed: u64, draw: Draw) -> Result<Sim, ExcessError> {
        self.check()?;
        let mut rng = Pcg64::new(seed);
        let mut values = Vec::with_capacity(n);
        let (mut spreads, mut terminal) = (0.0, 0.0);
        for _ in 0..n {
            let (e, x) = draw(&mut rng);
            let p = self.path_x(&e, &x)?;
            spreads += p.pv_spreads;
            terminal += p.pv_terminal;
            values.push(p.value);
        }
        let nf = n.max(1) as f64;
        let mean = values.iter().sum::<f64>() / nf;
        let s = sorted_copy(&values);
        let q = |x: f64| if s.is_empty() { f64::NAN } else { percentile(&s, x) };
        Ok(Sim {
            paths: n,
            p10: q(10.0),
            p50: q(50.0),
            p90: q(90.0),
            mean,
            mean_pv_spreads: spreads / nf,
            mean_pv_terminal: terminal / nf,
            terminal_share: if mean > 0.0 { terminal / nf / mean } else { f64::NAN },
            values: s,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn company() -> Excess {
        Excess { b0: 100.0, r0: 0.14, mu: 0.10, phi: 0.5, sigma: 0.058, payout: 0.5, payout_yield: None, k: 0.08, g_cap: 0.03, years: 3, sigma_x: 0.0 }
    }

    /// U1, fixed answer with the shocks off. A made-up company: B(0) = 100, r(0) = 14%, mu = 10%, phi = 0.5,
    /// pi = 0.5, k = 8%, cap 3%, 3 years. Hand calculation (exact fractions):
    /// r(1) = 0.10 + 0.5 (0.14 - 0.10) = 0.12; r(2) = 0.10 + 0.5 (0.12 - 0.10) = 0.11; r(3) = 0.10 + 0.5 (0.11 - 0.10) = 0.105.
    /// B(1) = 100 (1 + 0.12 x 0.5) = 106; B(2) = 106 x 1.055 = 111.83; B(3) = 111.83 x 1.0525 = 117.701075.
    /// Spreads: (0.12 - 0.08) 100 / 1.08 = 3.703703703704; (0.11 - 0.08) 106 / 1.08^2 = 3.18 / 1.1664 = 2.726337448560;
    /// (0.105 - 0.08) 111.83 / 1.08^3 = 2.79575 / 1.259712 = 2.219356487832. Sum 8.649397640095.
    /// g = min(0.03, 0.10 x 0.5 = 0.05) = 0.03; TV = 117.701075 x (0.10 - 0.08) / (0.08 - 0.03) = 47.08043;
    /// PV(TV) = 47.08043 / 1.259712 = 37.373963255093. V = 100 + 8.649397640095 + 37.373963255093 = 146.023360895188.
    /// Terminal share 37.373963255093 / 146.023360895188 = 0.255945096908.
    #[test]
    fn u1_the_value_with_the_shocks_off_is_the_hand_calculation() {
        let p = company().at_means().unwrap();
        let near = |a: f64, b: f64| assert!((a - b).abs() < 1e-9, "{a} vs {b}");
        for (got, want) in p.roe.iter().zip([0.12, 0.11, 0.105]) {
            near(*got, want);
        }
        for (got, want) in p.equity.iter().zip([100.0, 106.0, 111.83, 117.701075]) {
            near(*got, want);
        }
        near(p.pv_spreads, 8.649397640095);
        near(company().growth(), 0.03);
        near(p.pv_terminal, 37.373963255093);
        near(p.value, 146.023360895188);
        near(p.terminal_share(), 0.255945096908);
        near(p.book, 100.0);
    }

    /// Ten years, r(0) = mu, so r(t) = mu for all t and B(t) = B(0) x^t with x = 1 + mu (1 - pi). With q = x / (1 + k) the
    /// sum of the spreads is a geometric sum: (mu - k) B(0) / (1 + k) x (1 - q^10) / (1 - q). B(0) = 200, mu = 10%, pi = 0.5,
    /// k = 9%, cap 4%: x = 1.05, g = min(0.04, 0.05) = 0.04. Exact fractions: the spreads 15.596865317744, PV(TV) 27.522507745804,
    /// V = 243.119373063549, terminal share 0.113205736749.
    #[test]
    fn u1_ten_years_with_a_constant_roe_is_the_geometric_sum() {
        let e = Excess { b0: 200.0, r0: 0.10, mu: 0.10, phi: 0.3, sigma: 0.058, sigma_x: 0.0, payout: 0.5, payout_yield: None, k: 0.09, g_cap: 0.04, years: 10 };
        let p = e.at_means().unwrap();
        assert!((p.pv_spreads - 15.596865317744).abs() < 1e-9, "{}", p.pv_spreads);
        assert!((p.pv_terminal - 27.522507745804).abs() < 1e-9, "{}", p.pv_terminal);
        assert!((p.value - 243.119373063549).abs() < 1e-9, "{}", p.value);
        assert!((p.terminal_share() - 0.113205736749).abs() < 1e-9);
    }

    /// With a ROE equal to the cost of equity in all years and in the terminal value, the company is worth its book equity.
    #[test]
    fn a_roe_equal_to_the_cost_of_equity_gives_the_book_value() {
        let e = Excess { b0: 55.0, r0: 0.09, mu: 0.09, phi: 0.2, sigma: 0.05, sigma_x: 0.0, payout: 0.6, payout_yield: None, k: 0.09, g_cap: 0.03, years: 10 };
        assert!((e.at_means().unwrap().value - 55.0).abs() < 1e-9);
    }

    /// The growth is the lower of the cap and what the retained earnings pay for. pi = 0.8, mu = 0.10: mu (1 - pi) = 0.02 < 0.04.
    #[test]
    fn the_growth_is_cut_by_the_retention() {
        let e = Excess { payout: 0.8, g_cap: 0.04, ..company() };
        assert!((e.growth() - 0.02).abs() < 1e-12);
        assert!((Excess { payout: 0.2, g_cap: 0.04, ..company() }.growth() - 0.04).abs() < 1e-12);
        // a payout above 1 shrinks the book equity: the growth is negative
        assert!(Excess { payout: 1.04, ..company() }.growth() < 0.0);
    }

    /// k - g below 1 point: a refusal; exactly 1 point or more: a value. The two cases of the bound: the cap, and the retention.
    #[test]
    fn k_minus_g_below_one_point_is_a_refusal() {
        let e = Excess { k: 0.0399, g_cap: 0.03, ..company() };
        assert!(matches!(e.at_means(), Err(ExcessError::SmallSpread { .. })));
        assert!(matches!(e.simulate(10, 1), Err(ExcessError::SmallSpread { .. })));
        assert!(Excess { k: 0.0401, g_cap: 0.03, ..company() }.at_means().is_ok());
        // a short book: mu (1 - pi) = 0.02 is the bound, k = 0.029 is a refusal
        assert!(matches!(Excess { k: 0.029, payout: 0.8, g_cap: 0.04, ..company() }.at_means(), Err(ExcessError::SmallSpread { .. })));
        assert!(matches!(Excess { b0: f64::NAN, ..company() }.at_means(), Err(ExcessError::Invalid(_))));
    }

    /// A path with given shocks: r(1) = 0.10 + 0.5 x 0.04 + 0.03 = 0.15 (shock 0.03); the later years carry the shock by phi.
    #[test]
    fn a_shock_enters_the_roe_and_is_carried_by_phi() {
        let (roe, equity) = company().roe_equity(&[0.03, 0.0, -0.01]);
        // r(1) = 0.12 + 0.03 = 0.15; r(2) = 0.10 + 0.5 x 0.05 = 0.125; r(3) = 0.10 + 0.5 x 0.025 - 0.01 = 0.1025
        for (got, want) in roe.iter().zip([0.15, 0.125, 0.1025]) {
            assert!((got - want).abs() < 1e-12, "{got} vs {want}");
        }
        // B(1) = 100 x (1 + 0.15 x 0.5) = 107.5
        assert!((equity[1] - 107.5).abs() < 1e-12);
    }

    /// B1 of the bank design, hand calculation with the shocks on. B(0) = 100, r(0) = mu = 10%, phi = 0.5, pi = 0.5, k = 8%,
    /// cap 3%, 2 years, e = (+0.02, -0.01), x = (+0.03, -0.02).
    /// r(1) = 0.10 + 0.02 = 0.12; r(2) = 0.10 + 0.5 x 0.02 - 0.01 = 0.10.
    /// B(1) = 100 (1 + 0.12 x 0.5 + 0.03) = 109; B(2) = 109 (1 + 0.10 x 0.5 - 0.02) = 112.27.
    /// Spreads: (0.12 + 0.03 - 0.08) 100 / 1.08 = 7 / 1.08 = 6.481481481481; (0.10 - 0.02 - 0.08) = 0.
    /// g = min(0.03, 0.05) = 0.03; TV = 112.27 x (0.10 - 0.08) / 0.05 = 44.908; PV = 44.908 / 1.1664 = 38.501371742112.
    /// V = 100 + 6.481481481481 + 38.501371742112 = 144.982853223594.
    #[test]
    fn b1_the_shock_x_is_in_the_return_and_in_the_growth() {
        let e = Excess { r0: 0.10, years: 2, ..company() };
        let p = e.path_x(&[0.02, -0.01], &[0.03, -0.02]).unwrap();
        let near = |a: f64, b: f64| assert!((a - b).abs() < 1e-9, "{a} vs {b}");
        near(p.roe[0], 0.12);
        near(p.roe[1], 0.10);
        near(p.equity[1], 109.0);
        near(p.equity[2], 112.27);
        near(p.pv_spreads, 6.481481481481);
        near(p.pv_terminal, 38.501371742112);
        near(p.value, 144.982853223594);
    }

    /// B1 of the bank design: with fixed shocks e and x for 10 years and mu = k, the value is the present value of the
    /// dividends D(t) = pi r(t) B(t-1) and of B(10).
    #[test]
    fn b1_with_mu_equal_to_k_the_value_is_the_dividends_and_the_last_book_value() {
        let e = Excess { b0: 80.0, r0: 0.13, mu: 0.09, phi: 0.3, sigma: 0.03, sigma_x: 0.02, payout: 0.6, payout_yield: None, k: 0.09, g_cap: 0.04, years: 10 };
        let shocks = [0.02, -0.03, 0.01, 0.0, -0.05, 0.04, 0.0, 0.015, -0.01, 0.005];
        let x = [-0.04, 0.02, 0.01, -0.01, 0.03, 0.0, -0.02, 0.005, 0.012, -0.03];
        let p = e.path_x(&shocks, &x).unwrap();
        let mut disc = 1.0;
        let mut dividends = 0.0;
        for t in 0..10 {
            disc *= 1.09;
            dividends += 0.6 * p.roe[t] * p.equity[t] / disc;
        }
        let v = dividends + p.equity[10] / disc;
        assert!(p.pv_terminal.abs() < 1e-12);
        assert!((p.value - v).abs() < 1e-9, "{} vs {v}", p.value);
    }

    /// With sigma_x = 0 the paths draw the numbers of before; with sigma_x above 0 the value spreads more.
    #[test]
    fn the_shock_x_is_drawn_only_when_its_size_is_above_zero() {
        let e = Excess { years: 10, ..company() };
        let mut rng = Pcg64::new(7);
        let shocks: Vec<f64> = (0..10).map(|_| rng.normal(0.0, e.sigma)).collect();
        assert_eq!(e.simulate(1, 7).unwrap().values[0], e.path(&shocks).unwrap().value);
        let wide = Excess { sigma_x: 0.05, ..e };
        let (a, b) = (e.simulate(2000, 7).unwrap(), wide.simulate(2000, 7).unwrap());
        assert!(b.p90 - b.p10 > a.p90 - a.p10);
        assert_eq!(wide.at_means().unwrap(), e.at_means().unwrap(), "x = 0 at the means");
    }

    /// With sigma = 0 each path is the path at the means, so all quantiles and the mean are the value at the means.
    #[test]
    fn with_no_shock_size_the_paths_are_the_value_at_the_means() {
        let e = Excess { sigma: 0.0, years: 10, ..company() };
        let v = e.at_means().unwrap().value;
        let s = e.simulate(50, 7).unwrap();
        for x in [s.p10, s.p50, s.p90, s.mean] {
            assert!((x - v).abs() < 1e-9, "{x} vs {v}");
        }
        assert!((s.terminal_share - e.at_means().unwrap().terminal_share()).abs() < 1e-12);
    }

    /// The seed gives the paths: the same seed the same numbers, another seed other numbers; the mean over many paths is
    /// near the value at the means (the value is almost linear in the shocks), and P10 < P50 < P90.
    #[test]
    fn the_paths_come_from_the_seed() {
        let e = Excess { years: 10, ..company() };
        let (a, b, c) = (e.simulate(2000, 7).unwrap(), e.simulate(2000, 7).unwrap(), e.simulate(2000, 8).unwrap());
        assert_eq!(a, b);
        assert_ne!(a.mean, c.mean);
        assert!(a.p10 < a.p50 && a.p50 < a.p90);
        let v = e.at_means().unwrap().value;
        assert!((a.mean / v - 1.0).abs() < 0.03, "{} vs {v}", a.mean);
        // the shocked paths have the number of years asked
        let paths = e.shocked_paths(5, 7);
        assert_eq!(paths.len(), 5);
        assert!(paths.iter().all(|(r, b)| r.len() == 10 && b.len() == 11));
    }

    /// C1 of the insurer design, shocks off, by hand. B(0) = 100, r(0) = 14%, mu = 10%, phi = 0.5, d = 4%, k = 8%, cap 3%,
    /// 2 years. r = 12%, 11%. B(1) = 100 (1.08) = 108; B(2) = 108 (1.07) = 115.56. Spreads: 4 / 1.08 + 0.03 x 108 / 1.1664.
    /// g = min(0.03, 0.06) = 0.03; TV = 115.56 x 0.02 / 0.05 = 46.224.
    #[test]
    fn c1_the_yield_form_with_the_shocks_off_is_the_hand_calculation() {
        let e = Excess { payout_yield: Some(0.04), years: 2, ..company() };
        let p = e.at_means().unwrap();
        let want = 100.0 + 4.0 / 1.08 + 3.24 / 1.1664 + 46.224 / 1.1664;
        assert!((p.equity[2] - 115.56).abs() < 1e-9);
        assert!((p.value - want).abs() < 1e-9, "{} vs {want}", p.value);
        // the growth is cut by the return less the payout yield
        assert!((Excess { payout_yield: Some(0.08), ..e }.growth() - 0.02).abs() < 1e-12);
    }

    /// C1: `r = k` in all years gives `V = B(0)`, for each payout yield.
    #[test]
    fn c1_a_roe_equal_to_the_cost_of_equity_gives_the_book_value_in_the_yield_form() {
        let e = Excess { r0: 0.09, mu: 0.09, k: 0.09, payout_yield: Some(0.07), years: 10, ..company() };
        assert!((e.at_means().unwrap().value - 100.0).abs() < 1e-9);
    }

    /// C1: with fixed pairs and `mu = k`, the value is the present value of the payouts `d(t) B(t-1)` and of `B(10)`. A shock
    /// that takes the payout below 0 gives a payout of 0.
    #[test]
    fn c1_with_fixed_pairs_the_value_is_the_payouts_and_the_last_book_value() {
        let e = Excess { r0: 0.13, mu: 0.09, k: 0.09, payout_yield: Some(0.05), years: 10, ..company() };
        let shocks = [0.02, -0.03, 0.01, 0.0, -0.25, 0.04, 0.0, 0.015, -0.01, 0.005];
        let u = [-0.08, 0.02, 0.01, -0.01, 0.03, 0.0, -0.02, 0.005, 0.012, -0.03];
        let p = e.path_x(&shocks, &u).unwrap();
        let (mut disc, mut v) = (1.0, 0.0);
        for (u, b) in u.iter().zip(&p.equity) {
            disc *= 1.09;
            v += (0.05 + u).max(0.0) * b / disc;
        }
        v += p.equity[10] / disc;
        assert!((p.value - v).abs() < 1e-9, "{} vs {v}", p.value);
        assert_eq!(p.equity[1], 100.0 * (1.0 + p.roe[0]), "d(1) = max(0, 0.05 - 0.08) = 0");
    }

    /// The pool: a pool of one zero pair gives the value at the means; the seed gives the paths.
    #[test]
    fn the_pool_gives_the_paths_from_the_seed() {
        let e = Excess { payout_yield: Some(0.05), years: 10, ..company() };
        let v = e.at_means().unwrap().value;
        assert!((e.simulate_pool(&[(0.0, 0.0)], 20, 7).unwrap().p10 - v).abs() < 1e-9);
        let pool = [(0.05, 0.02), (-0.05, -0.02), (0.0, 0.0)];
        let (a, b) = (e.simulate_pool(&pool, 500, 7).unwrap(), e.simulate_pool(&pool, 500, 7).unwrap());
        assert_eq!(a, b);
        assert!(a.p10 < a.p50 && a.p50 < a.p90);
        assert!(e.simulate_pool(&[], 5, 7).is_err());
    }
}
