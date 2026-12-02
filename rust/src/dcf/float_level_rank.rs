//! `fa dcf float-proxy level-rank`: does the SEC cover price proxy, in place of the real close, change the RANKS of P50 / price
//! inside a float-date year? A level check of the proxy (condition of Quality and Risk). No return enters the page, and it
//! computes no V, B or H statistic. The P50 comes from the walkforward machinery on the SEEN cuts only.

use super::auto::*;
use super::auto_cli::{cache_dir, Opts};
use super::auto_returns::{beta_reset, ranks, spearman};
use super::float_proxy::{close_on_or_before, load_rows};
use super::float_proxy_check::{CLOSE_GAP_DAYS, MIN_YEAR_PAIRS};
use super::walkforward::*;
use super::DcfError;
use mapcheck::registry::Registry;
use rayon::prelude::*;
use std::collections::BTreeMap;
use std::fmt::Write;
use std::path::Path;

/// The cuts of the run: the seen cuts of the M2 record (their 10-Ks are filed 2017 to 2023).
pub const CUTS: std::ops::RangeInclusive<i32> = 2016..=2022;
pub const YEARS: std::ops::RangeInclusive<i32> = 2017..=2023;
/// The P50 of the last 10-K before the float date counts if the 10-K is at most this many days older (about 15 months).
pub const MAX_AGE_DAYS: i64 = 456;
/// Share counts: index 2 is (ii-b) weighted-average basic (main), index 0 is (i) the cover count.
pub const COLUMNS: [(usize, &str); 2] = [(2, "(ii-b) weighted-average basic (main)"), (0, "(i) cover count")];

/// The P50 of the last 10-K filed strictly before day `t`, at most `MAX_AGE_DAYS` before. `filings`: (filing day, P50 per share).
pub fn pick_p50(filings: &[(i64, f64)], t: i64) -> Option<f64> {
    filings.iter().filter(|(d, _)| *d < t && t - *d <= MAX_AGE_DAYS).max_by_key(|(d, _)| *d).map(|(_, p)| *p)
}

/// The result of one float-date year.
#[derive(Debug, Clone, PartialEq)]
pub struct YearResult {
    pub year: i32,
    pub n: usize,
    pub rho: Option<f64>,
    /// Companies whose percentile rank moves by more than 5 and more than 10 points.
    pub over5: usize,
    pub over10: usize,
}

/// Percentile ranks 0..100 (ties: mean rank).
pub fn percentile_ranks(x: &[f64]) -> Vec<f64> {
    let n = x.len();
    ranks(x).iter().map(|r| if n > 1 { (r - 1.0) / (n as f64 - 1.0) * 100.0 } else { 50.0 }).collect()
}

/// `pairs`: (P50, proxy price, close) of one year. Signals: P50 / proxy and P50 / close.
pub fn year_result(year: i32, pairs: &[(f64, f64, f64)]) -> YearResult {
    let a: Vec<f64> = pairs.iter().map(|p| p.0 / p.1).collect();
    let b: Vec<f64> = pairs.iter().map(|p| p.0 / p.2).collect();
    let (pa, pb) = (percentile_ranks(&a), percentile_ranks(&b));
    let moves: Vec<f64> = pa.iter().zip(&pb).map(|(x, y)| (x - y).abs()).collect();
    YearResult { year, n: pairs.len(), rho: spearman(&a, &b), over5: moves.iter().filter(|m| **m > 5.0).count(), over10: moves.iter().filter(|m| **m > 10.0).count() }
}

/// The mean of the Spearman values of the years with at least `MIN_YEAR_PAIRS` pairs, and the number of those years.
pub fn mean_rho(rows: &[YearResult]) -> Option<(f64, usize)> {
    let v: Vec<f64> = rows.iter().filter(|r| r.n >= MIN_YEAR_PAIRS).filter_map(|r| r.rho).collect();
    (!v.is_empty()).then(|| (v.iter().sum::<f64>() / v.len() as f64, v.len()))
}

/// The remedy test of the version 6 proposal (Fundamental Research, commit 993f079, item 6; the order fixed before the numbers).
/// Step 1: the Spearman of P50/proxy against P50/close inside each third of float size of the year, the mean over the thirds.
/// Step 2: the same Spearman on the points of the two upper float thirds (plain ranks). The float is the float fact of the row
/// (the float at t). Thirds by rank of the float: the lower third is the first n/3 points (integer division), the middle third up
/// to 2n/3, the upper third the rest.
#[derive(Debug, Clone, PartialEq)]
pub struct RemedyYear {
    pub year: i32,
    pub n: usize,
    /// Spearman inside the lower, middle and upper float third (None: fewer than `MIN_YEAR_PAIRS` points in the third).
    pub thirds: [Option<f64>; 3],
    /// The points of the two upper thirds and their Spearman.
    pub upper_n: usize,
    pub upper: Option<f64>,
}

impl RemedyYear {
    /// Step 1 of one year: the mean of the three thirds, when all three have a value.
    pub fn step1(&self) -> Option<f64> {
        let v: Vec<f64> = self.thirds.iter().flatten().copied().collect();
        (v.len() == 3).then(|| v.iter().sum::<f64>() / 3.0)
    }
}

/// `pairs`: (P50, proxy price, close, float) of one year.
pub fn remedy_year(year: i32, pairs: &[(f64, f64, f64, f64)]) -> RemedyYear {
    let mut v: Vec<&(f64, f64, f64, f64)> = pairs.iter().collect();
    v.sort_by(|a, b| a.3.total_cmp(&b.3));
    let n = v.len();
    let rho = |x: &[&(f64, f64, f64, f64)]| -> Option<f64> {
        if x.len() < MIN_YEAR_PAIRS {
            return None;
        }
        let a: Vec<f64> = x.iter().map(|p| p.0 / p.1).collect();
        let b: Vec<f64> = x.iter().map(|p| p.0 / p.2).collect();
        spearman(&a, &b)
    };
    let (c1, c2) = (n / 3, 2 * n / 3);
    RemedyYear { year, n, thirds: [rho(&v[..c1]), rho(&v[c1..c2]), rho(&v[c2..])], upper_n: n - c1, upper: rho(&v[c1..]) }
}

/// The mean over the years of a value (the years that have it), and the number of those years.
pub fn mean_of(v: &[Option<f64>]) -> Option<(f64, usize)> {
    let x: Vec<f64> = v.iter().flatten().copied().collect();
    (!x.is_empty()).then(|| (x.iter().sum::<f64>() / x.len() as f64, x.len()))
}

pub struct Header {
    pub store_commit: String,
    pub code_commit: String,
    pub tickers: usize,
    pub seconds: f64,
}

/// The threshold of this test, set in the version 6 proposal before the measurement (Fundamental Research, commit afafcc4; condition 2
/// of the gate of Quality and Risk): a mean Spearman of 0.95 or more = the proxy signal stands; below 0.95 = the two gates decide a
/// remedy before the blind read.
pub const THRESHOLD: f64 = 0.95;

/// The verdict line of a mean against `THRESHOLD`.
pub fn verdict(mean: f64) -> &'static str {
    if mean >= THRESHOLD {
        "AT OR ABOVE the threshold: the proxy signal stands"
    } else {
        "BELOW the threshold: the two gates decide a remedy before the blind read"
    }
}

pub fn page(h: &Header, cols: &[(&str, Vec<YearResult>)], remedy: &[(&str, Vec<RemedyYear>)]) -> String {
    let mut s = String::new();
    let _ = writeln!(s, "SEC cover price proxy: level-bias test of the ranks of P50 / price\n");
    let _ = writeln!(s, "Store commit: {}", h.store_commit);
    let _ = writeln!(s, "Code commit:  {}", h.code_commit);
    let _ = writeln!(s, "Tickers asked: {}. Run time {:.0} s.\n", h.tickers, h.seconds);
    let _ = writeln!(s, "Question: inside one float-date year, does the proxy price in place of the real close change the ranks of P50 / price?");
    let _ = writeln!(s, "Float date t: the end of a 10-K dei:EntityPublicFloat fact, float years {} to {}, after the scale filter (flagged rows out).", YEARS.start(), YEARS.end());
    let _ = writeln!(s, "P50 at t: P50 per share of the automatic model of the last 10-K filed before t (not on t), at most {MAX_AGE_DAYS} days before t.");
    let _ = writeln!(s, "  The model rows come from the walkforward machinery, cuts {} to {} in one call (seen cuts; no blind cut is called).", CUTS.start(), CUTS.end());
    let _ = writeln!(s, "Real close: the close on or before t, at most {CLOSE_GAP_DAYS} days before. A pair needs a P50, a filtered proxy and a close.");
    let _ = writeln!(s, "Signals: P50 / proxy and P50 / close. Spearman inside the year; the mean uses years with at least {MIN_YEAR_PAIRS} pairs.");
    let _ = writeln!(s, "Move: the difference of the two percentile ranks (0 to 100) of one company inside its year.");
    let _ = writeln!(s, "This page is a level check. The shared walkforward compute also reads the later prices (the price changes after each filing); this command drops them, so no later price change enters the page. It gives no statistic of the walkforward test.");
    let _ = writeln!(s, "Threshold (version 6 proposal, commit afafcc4, set before this measurement; condition 2 of Quality and Risk): a mean Spearman of {THRESHOLD:.2} or more = the proxy signal stands; below = the two gates decide a remedy before the blind read. The main count is (ii-b).\n");
    for (name, rows) in cols {
        let _ = writeln!(s, "Count {name}");
        let _ = writeln!(s, "  year       n  Spearman  move>5  move>10");
        for r in rows {
            let sp = r.rho.map_or("     n/a".to_string(), |x| format!("{x:8.4}"));
            let pc = |k: usize| if r.n > 0 { format!("{:5.1}%", 100.0 * k as f64 / r.n as f64) } else { "   n/a".into() };
            let _ = writeln!(s, "  {}  {:>6}  {sp}  {:>6}  {:>7}", r.year, r.n, pc(r.over5), pc(r.over10));
        }
        let n: usize = rows.iter().map(|r| r.n).sum();
        let (o5, o10) = (rows.iter().map(|r| r.over5).sum::<usize>(), rows.iter().map(|r| r.over10).sum::<usize>());
        match mean_rho(rows) {
            Some((m, y)) => {
                let _ = writeln!(s, "  mean of the Spearman values over {y} years: {m:.4}: {}", verdict(m));
            }
            None => {
                let _ = writeln!(s, "  mean of the Spearman values: n/a");
            }
        }
        if n > 0 {
            let _ = writeln!(s, "  all years together: n {n}, rank move > 5 points {:.1}%, > 10 points {:.1}%\n", 100.0 * o5 as f64 / n as f64, 100.0 * o10 as f64 / n as f64);
        }
    }
    let _ = writeln!(s, "Remedy test (version 6 proposal, commit 993f079, item 6; the order was fixed before these numbers). Step 1: the Spearman inside each float third of the year, the mean over the thirds, then over the years; {THRESHOLD:.2} or more = step 1 passes (the design then ranks inside the thirds). Step 2 (read if step 1 is below): the plain Spearman on the two upper float thirds, the mean over the years; {THRESHOLD:.2} or more = step 2 passes (the design then ranks the points of the two upper thirds). Step 3: below both = the float table does not decide. The float is the float fact of the row (the float at t).\n");
    for (name, rows) in remedy {
        let _ = writeln!(s, "Count {name}");
        let _ = writeln!(s, "  year       n   lower  middle   upper  step 1   n up  step 2");
        let f = |x: Option<f64>| x.map_or("     n/a".to_string(), |v| format!("{v:8.4}"));
        for r in rows {
            let _ = writeln!(s, "  {}  {:>6}{}{}{}{}  {:>5}{}", r.year, r.n, f(r.thirds[0]), f(r.thirds[1]), f(r.thirds[2]), f(r.step1()), r.upper_n, f(r.upper));
        }
        let s1: Vec<Option<f64>> = rows.iter().map(|r| r.step1()).collect();
        let s2: Vec<Option<f64>> = rows.iter().map(|r| r.upper).collect();
        match mean_of(&s1) {
            Some((m, y)) => { let _ = writeln!(s, "  step 1, mean over {y} years: {m:.4}: {}", if m >= THRESHOLD { "AT OR ABOVE the threshold: step 1 passes" } else { "BELOW the threshold: read step 2" }); }
            None => { let _ = writeln!(s, "  step 1: n/a"); }
        }
        match mean_of(&s2) {
            Some((m, y)) => { let _ = writeln!(s, "  step 2, mean over {y} years: {m:.4}: {}\n", if m >= THRESHOLD { "AT OR ABOVE the threshold" } else { "BELOW the threshold" }); }
            None => { let _ = writeln!(s, "  step 2: n/a\n"); }
        }
    }
    let _ = writeln!(s, "Limits:");
    let _ = writeln!(s, "- Survivors only: the tickers are the names of today. The proxy error for companies that left is not measured.");
    let _ = writeln!(s, "- Seen cuts only ({} to {}). The blind cuts are not called. The proxy is not validated for the float years before 2017.", CUTS.start(), CUTS.end());
    let _ = writeln!(s, "- Rule of use (Quality and Risk, 2026-12-02): the proxy of a float date t is public only from the filing of the 10-K that prints it (about 237 days after t); it is never the price at its own float date. This test is a level check of the data only.");
    let _ = writeln!(s, "- A high Spearman is partly built in: the float is shares x price, so the proxy follows the close by construction. The test shows the size of the data errors in the ranks, not information.");
    let _ = writeln!(s, "- The float excludes the shares of affiliates: the level of P/close is below 1 for small floats; only the ranks are tested.");
    let _ = writeln!(s, "- The scale filter uses SEC facts only. The P50 is anchored at the first close on or after the filing day + 1, up to 7 days later (the price of the model path and its beta).");
    s
}

pub fn run(repo: &Path, cache: &Path, tickers: &[String], out: Option<&str>) -> Result<(), DcfError> {
    if let Some(c) = CUTS.clone().find(|c| blind_cut(*c)) {
        return Err(DcfError(format!("cut {c} is a blind cut: refused")));
    }
    let t0 = std::time::Instant::now();
    let cuts: Vec<i32> = CUTS.collect();
    let tickers: Vec<String> = tickers.iter().filter(|t| *t != "SPY").cloned().collect();
    let registry = Registry::embedded().map_err(DcfError)?;
    let splits = crate::market::splits::load_splits(cache).map_err(DcfError)?;
    let curves = std::fs::read_to_string(cache.join("rates").join("gsw_feds200628.csv")).ok().and_then(|t| crate::forwards::parse_gsw(&t).ok());
    let index = index_from_cache(cache);
    let prices = |t: &str| price_file(cache, t);
    let rules = Rules::default();
    beta_reset();
    let inputs: Vec<CompanyInput> = tickers.par_iter().filter_map(|t| load_company(&registry, cache, t, &cuts, &splits, None)).collect();
    let tables = tables_of(&inputs, &cuts);
    let run = Run { tables: &tables, rules: &rules, curves: curves.as_ref(), index: index.as_deref(), poison_prices: None };
    let rows = compute(&inputs, &prices, &run);
    let mut p50: BTreeMap<&str, Vec<(i64, f64)>> = BTreeMap::new();
    for r in &rows {
        if let (Some(v), Some(d)) = (&r.value, mapcheck::dates::parse(&r.filed)) {
            p50.entry(r.ticker.as_str()).or_default().push((d, v.dist.p50));
        }
    }
    // the float rows and the closes
    let mut pairs: Vec<BTreeMap<i32, Vec<(f64, f64, f64, f64)>>> = vec![BTreeMap::new(); COLUMNS.len()];
    let loaded: Vec<_> = tickers.par_iter().filter_map(|t| load_rows(cache, t, &splits).map(|(r, p)| (t.clone(), r, p))).collect();
    for (t, frows, closes) in &loaded {
        let Some(list) = p50.get(t.as_str()) else { continue };
        for fr in frows {
            let Ok(year) = fr.end[..4].parse::<i32>() else { continue };
            if !YEARS.contains(&year) {
                continue;
            }
            let (Some(p), Some(close)) = (pick_p50(list, fr.day()), close_on_or_before(closes, fr.day(), CLOSE_GAP_DAYS)) else { continue };
            for (ci, (k, _)) in COLUMNS.iter().enumerate() {
                if let (false, Some(px)) = (fr.flagged(*k), fr.proxy[*k].as_ref()) {
                    pairs[ci].entry(year).or_default().push((p, px.price, close, fr.float));
                }
            }
        }
    }
    let three = |v: &[(f64, f64, f64, f64)]| v.iter().map(|p| (p.0, p.1, p.2)).collect::<Vec<_>>();
    let cols: Vec<(&str, Vec<YearResult>)> = COLUMNS.iter().enumerate().map(|(ci, (_, name))| (*name, YEARS.map(|y| year_result(y, &three(pairs[ci].get(&y).map_or(&[][..], |v| v.as_slice())))).collect())).collect();
    let remedy: Vec<(&str, Vec<RemedyYear>)> = COLUMNS.iter().enumerate().map(|(ci, (_, name))| (*name, YEARS.map(|y| remedy_year(y, pairs[ci].get(&y).map_or(&[][..], |v| v.as_slice()))).collect())).collect();
    let h = Header {
        store_commit: git(cache, &["rev-parse", "HEAD"]).unwrap_or_else(|| "not a git repository".into()),
        code_commit: format!("{} ({})", git(repo, &["rev-parse", "HEAD"]).unwrap_or_else(|| "unknown".into()), if git(repo, &["status", "--porcelain"]).is_some() { "uncommitted changes" } else { "clean" }),
        tickers: tickers.len(),
        seconds: t0.elapsed().as_secs_f64(),
    };
    let text = page(&h, &cols, &remedy);
    print!("{text}");
    if let Some(f) = out {
        std::fs::write(f, &text).map_err(|x| DcfError(format!("{f}: {x}")))?;
    }
    Ok(())
}

pub fn command_args(repo: &Path, o: &Opts, tickers: &[String]) -> Result<(), DcfError> {
    run(repo, &cache_dir(repo, o), tickers, o.get("--out"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_10k_before_t_is_chosen() {
        let t = 1000;
        // filed 990 (P 1), 900 (P 2); one filed on t and one after t do not count
        let l = [(900, 2.0), (990, 1.0), (1000, 7.0), (1010, 8.0)];
        assert_eq!(pick_p50(&l, t), Some(1.0));
        // only a filing after t: none
        assert_eq!(pick_p50(&[(1001, 5.0)], t), None);
        // one 457 days before does not count; 456 days does
        assert_eq!(pick_p50(&[(t - 457, 5.0)], t), None);
        assert_eq!(pick_p50(&[(t - 456, 5.0)], t), Some(5.0));
        // an old filing is not taken when a newer one is too late
        assert_eq!(pick_p50(&[(t - 457, 5.0), (t + 3, 9.0)], t), None);
    }

    #[test]
    fn spearman_and_moves_of_a_tiny_set() {
        // P50 = 1 for all: signals are 1 / proxy and 1 / close. Same order -> 1.
        let same: Vec<(f64, f64, f64)> = (1..=6).map(|i| (1.0, i as f64, 2.0 * i as f64)).collect();
        let r = year_result(2020, &same);
        assert_eq!((r.n, r.over5, r.over10), (6, 0, 0));
        assert!((r.rho.unwrap() - 1.0).abs() < 1e-12);
        // the close order is the reverse: Spearman -1; percentile ranks 0,20,..100 against 100,..0: moves 100,60,20,20,60,100
        let rev: Vec<(f64, f64, f64)> = (1..=6).map(|i| (1.0, i as f64, 7.0 - i as f64)).collect();
        let r = year_result(2020, &rev);
        assert!((r.rho.unwrap() + 1.0).abs() < 1e-12);
        assert_eq!((r.over5, r.over10), (6, 6));
        // one swap of neighbours in 6: Spearman 1 - 6*2/(6*35) = 0.9428..; moves of 20 points for two companies
        let swap = [(1.0, 1.0, 1.0), (1.0, 2.0, 3.0), (1.0, 3.0, 2.0), (1.0, 4.0, 4.0), (1.0, 5.0, 5.0), (1.0, 6.0, 6.0)];
        let r = year_result(2020, &swap);
        assert!((r.rho.unwrap() - (1.0 - 12.0 / 210.0)).abs() < 1e-12);
        assert_eq!((r.over5, r.over10), (2, 2));
        assert_eq!(percentile_ranks(&[10.0, 30.0, 20.0]), vec![0.0, 100.0, 50.0]);
    }

    #[test]
    fn the_mean_uses_years_with_enough_pairs() {
        let y = |n, rho| YearResult { year: 2020, n, rho: Some(rho), over5: 0, over10: 0 };
        let (m, k) = mean_rho(&[y(30, 0.9), y(25, 0.7), y(5, 0.0)]).unwrap();
        assert_eq!(k, 2);
        assert!((m - 0.8).abs() < 1e-12);
        assert!(mean_rho(&[y(5, 0.5)]).is_none());
    }

    #[test]
    fn the_page_holds_no_return_and_no_v_b_h_line() {
        let h = Header { store_commit: "abc".into(), code_commit: "def".into(), tickers: 3, seconds: 1.0 };
        let rows: Vec<YearResult> = YEARS.map(|y| YearResult { year: y, n: 30, rho: Some(0.9), over5: 3, over10: 1 }).collect();
        let pairs: Vec<(f64, f64, f64, f64)> = (1..=90).map(|i| (100.0, 10.0 + i as f64, 10.0 + i as f64, i as f64)).collect();
        let remedy: Vec<RemedyYear> = YEARS.map(|y| remedy_year(y, &pairs)).collect();
        let p = page(&h, &[("(ii-b)", rows)], &[("(ii-b)", remedy)]).to_lowercase();
        assert!(p.contains("step 1, mean over 7 years: 1.0000") && p.contains("step 2, mean over 7 years: 1.0000"), "{p}");
        for bad in ["return", "v1", "v2", "v3", "b1", "b2", "h1", "newey", "placebo", "excess"] {
            assert!(!p.contains(bad), "the page holds '{bad}'");
        }
        assert!(p.contains("store commit") && p.contains("code commit") && p.contains("survivors") && p.contains("seen cuts"));
    }

    #[test]
    fn the_cuts_are_seen_cuts() {
        assert!(CUTS.clone().all(|c| !blind_cut(c)));
    }

    /// The threshold of the version 6 proposal and the verdict line.
    #[test]
    fn threshold_and_verdict() {
        assert_eq!(THRESHOLD, 0.95);
        assert!(verdict(0.9493).starts_with("BELOW"));
        assert!(verdict(0.95).starts_with("AT OR ABOVE"));
        assert!(verdict(0.97).starts_with("AT OR ABOVE"));
    }

    /// The remedy test on a fixed set: thirds by float, the mean of the thirds, the two upper thirds.
    #[test]
    fn remedy_thirds_and_upper() {
        // 60 points: float 1..60. In the lower third (float 1..20) the proxy reverses the order; in the two upper thirds it is exact.
        let pairs: Vec<(f64, f64, f64, f64)> = (1..=60).map(|i| {
            let f = i as f64;
            let close = 10.0 + f;
            let proxy = if i <= 20 { 100.0 - f } else { close };
            (100.0, proxy, close, f)
        }).collect();
        let r = remedy_year(2020, &pairs);
        assert_eq!((r.n, r.upper_n), (60, 40));
        assert!((r.thirds[0].unwrap() + 1.0).abs() < 1e-12, "{r:?}");
        assert!((r.thirds[1].unwrap() - 1.0).abs() < 1e-12 && (r.thirds[2].unwrap() - 1.0).abs() < 1e-12);
        assert!((r.step1().unwrap() - 1.0 / 3.0).abs() < 1e-12);
        assert!((r.upper.unwrap() - 1.0).abs() < 1e-12);
        // a third with fewer than MIN_YEAR_PAIRS points has no value, so step 1 of that year is n/a
        let small = remedy_year(2021, &pairs[..45]);
        assert!(small.thirds[0].is_none() && small.step1().is_none());
        assert_eq!(mean_of(&[Some(0.9), None, Some(1.0)]), Some((0.95, 2)));
    }
}
