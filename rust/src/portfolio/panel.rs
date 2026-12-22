//! `fa portfolio panel`: the signal panel of the value-rank strategy (ticket `T-20261130-signal-panel`).
//!
//! The score of `ValueRank` (model P50 over the close) does not depend on the weights, the cost, the sector rule, the hold or
//! the calendar of a variant. The panel computes it once, for each ticker and each rebalance day of the three calendars
//! (weekly, monthly, quarterly), through the one function `ValueRank::model_row`. `fa portfolio backtest --panel FILE` reads
//! the scores and runs no model. The model of day D reads nothing from D or later (the tests of `strategies.rs` hold the
//! poison tests; the truncation test of this file holds the panel).
//!
//! File: one header line `# fa-panel v2 key=value ...`, then a CSV. The header holds the keys of the inputs; a reader
//! (`check_use`) refuses a file whose key differs from the run. The code key is a hash of the source files of the score
//! (`build.rs`, `score_code_key`), not the commit of the repository.

use super::cli::{check_options, day_of, load_inputs, load_vr_parts, opt, read_live, table_file_of, value_rank_years, write_new, Inputs};
use super::harness::{git, sha256_hex, store_state};
use super::strategies::{Pick, ValueRank};
use super::{rebalance_days, Prices, Rebalance, View};
use crate::dcf::auto::index_from_cache;
use crate::dcf::auto_returns::{beta_dropped, beta_reset, RetParams};
use rayon::prelude::*;
use std::collections::BTreeMap;
use std::fmt::Write;
use std::path::{Path, PathBuf};

pub const USAGE: &str = "\
fa portfolio panel --tickers-file F --start D [OPTIONS]
  The signal panel of value-rank: for each ticker and each rebalance day (the weekly, the monthly, the quarterly and the sleeve days of the
  backtest calendar, from --start), the score (model P50 over the close of the day before; also P10, P25, P75, P90, the mean and the base
  revenue of the same run), the three ratios of the rival signals, and the median dollar volume of 20 days, with the same point-in-time inputs
  as `fa portfolio backtest --strategy value-rank`. It is computed once, in parallel. Then
  `fa portfolio backtest --strategy value-rank --panel FILE ...` reads the scores and runs no model. No network.
  --tickers-file F   the universe (the text is hashed into the header)
  --start D          first day, YYYY-MM-DD       --end D  last day (default: the last SPY day)
  --cache DIR        the data store (default <repo>/data/raw). The command only reads it.
  --live-closes      add the closes after the last store row from Alpaca (feed sip), in memory only; keys APCA_API_KEY_ID and
                     APCA_API_SECRET_KEY. The header then says live_closes, live_newest and live_missing, the default name ends
                     in _live, and the file stays local (not in the data cache or a git work tree).
  --table FILE       parameter table (default analysis/priors/process_priors_2026-11-19.toml)
  --paths N (300)    paths of each model (100 or more)        --seed S (7)
  --out FILE         the panel (default <repo>/data/processed/panel_<start>_<end>_<8 characters of the tickers hash>.csv;
                     a file is never replaced)
  The first line of the file holds the keys: the commit of the store, the key of the score code, the split table (hash and
  commit), the hash of the tickers file, the hash of the parameter table, start, end, paths and seed. The backtest refuses a
  panel whose key differs from the run.";

/// What a backtest reads of one panel row: the score, the accession number and the three ratios of the signals.
#[derive(Debug, Clone, PartialEq)]
pub struct Cell {
    pub score: f64,
    pub accession: String,
    pub fcf_yield: Option<f64>,
    pub earnings_yield: Option<f64>,
    pub book_to_price: Option<f64>,
}

/// The scores of a panel: day, then ticker, then the cell.
pub type Scores = BTreeMap<i64, BTreeMap<String, Cell>>;

/// The key of the source of the score, from `build.rs`.
pub const CODE_KEY: &str = match option_env!("FA_SCORE_CODE_KEY") {
    Some(k) => k,
    None => "",
};

/// The compiler of this binary (`rustc -V`, '_' for each space), from `build.rs`. The float code of a new compiler can differ in the last digit.
pub const RUSTC: &str = match option_env!("FA_RUSTC_VERSION") {
    Some(k) => k,
    None => "unknown",
};

/// One row of the panel: one ticker on one day that has a score.
#[derive(Debug, Clone, PartialEq)]
pub struct PanelRow {
    pub date: i64,
    pub ticker: String,
    /// The last close before `date` and its day.
    pub close_day: i64,
    pub close: f64,
    pub p50: f64,
    /// `p50 / close`: the score that the strategy ranks.
    pub score: f64,
    pub accession: String,
    /// FCF / market cap, net income to common / market cap, common equity / market cap (negative with a negative equity). Empty: an
    /// input is missing.
    pub fcf_yield: Option<f64>,
    pub earnings_yield: Option<f64>,
    pub book_to_price: Option<f64>,
    /// The other quantiles and the mean of the per-share value of the same model run (empty: not finite).
    pub p10: Option<f64>,
    pub p25: Option<f64>,
    pub p75: Option<f64>,
    pub p90: Option<f64>,
    pub mean: Option<f64>,
    /// The revenue of the base year of the model (US$).
    pub base_revenue: Option<f64>,
    /// The median of close x volume over the last 20 trading days up to the close day (days with no volume left out; empty with fewer than 10 days).
    pub dollar_volume_med20: Option<f64>,
}

const COLUMNS: &str = "date,ticker,close_day,close,p50,score,accession,fcf_yield,earnings_yield,book_to_price,p10,p25,p75,p90,mean,base_revenue,dollar_volume_med20";
const N_COLUMNS: usize = 17;

/// The first line of a panel file up to the version.
const MAGIC: &str = "# fa-panel v2 ";

/// A finite number, else `None`.
fn fin(x: f64) -> Option<f64> {
    x.is_finite().then_some(x)
}

/// A daily row of a price file: day, close, volume (0 when the file has none).
pub type Bar = (i64, f64, i64);

/// The median of close x volume over the last 20 rows up to `day` (the row of `day` included). A row with no volume (0) is left out;
/// fewer than 10 rows with a volume: `None`.
pub fn dollar_volume_med20(bars: &[Bar], day: i64) -> Option<f64> {
    let end = bars.partition_point(|b| b.0 <= day);
    let mut v: Vec<f64> = bars[end.saturating_sub(20)..end].iter().filter(|b| b.2 > 0 && b.1.is_finite()).map(|b| b.1 * b.2 as f64).collect();
    if v.len() < 10 {
        return None;
    }
    v.sort_by(|a, b| a.total_cmp(b));
    let n = v.len();
    Some(if n % 2 == 1 { v[n / 2] } else { 0.5 * (v[n / 2 - 1] + v[n / 2]) })
}

fn cell(x: Option<f64>) -> String {
    x.map_or(String::new(), |v| v.to_string())
}

/// The header line: `key=value` words (no space in a value).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Header(pub BTreeMap<String, String>);

impl Header {
    pub fn line(&self) -> String {
        let words: Vec<String> = self.0.iter().map(|(k, v)| format!("{k}={v}")).collect();
        format!("{MAGIC}{}", words.join(" "))
    }

    pub fn parse(line: &str) -> Result<Header, String> {
        if line.starts_with("# fa-panel v1 ") {
            return Err("this is a panel of the old format (fa-panel v1: no ratio, quantile or sleeve columns): build it again with fa portfolio panel".into());
        }
        let rest = line.strip_prefix(MAGIC).ok_or("the first line is not a 'fa-panel v2' header")?;
        let mut m = BTreeMap::new();
        for w in rest.split_whitespace() {
            let (k, v) = w.split_once('=').ok_or_else(|| format!("header word '{w}' is not key=value"))?;
            m.insert(k.to_string(), v.to_string());
        }
        Ok(Header(m))
    }

    pub fn get(&self, k: &str) -> &str {
        self.0.get(k).map_or("", String::as_str)
    }
}

/// What the store, the split table and the score code are now.
#[derive(Debug, Clone, PartialEq)]
pub struct Provenance {
    pub code_key: String,
    pub store: String,
    pub store_dirty: String,
    pub splits_sha256: String,
    pub splits_commit: String,
    /// The source of the closes of a run-time read (`--live-closes`); empty: the store closes only.
    pub live_closes: String,
}

/// The header value of a panel (or of a run) with closes of a run-time read.
pub const LIVE_CLOSES_KEY: &str = "alpaca_sip";

fn text_or_none(x: Option<String>) -> String {
    x.filter(|s| !s.is_empty()).unwrap_or_else(|| "none".to_string())
}

impl Provenance {
    /// The state of the cache (the store) and of `<cache>/_corporate/splits.csv`; the code key is the one of the build.
    pub fn current(cache: &Path) -> Provenance {
        let (commit, dirty) = store_state(cache);
        let splits = cache.join("_corporate").join("splits.csv");
        Provenance {
            code_key: CODE_KEY.to_string(),
            store: text_or_none(commit),
            store_dirty: dirty.map_or("unknown".to_string(), |d| d.to_string()),
            splits_sha256: std::fs::read(&splits).map(|b| sha256_hex(&b)).unwrap_or_else(|_| "none".into()),
            splits_commit: text_or_none(git(cache, &["log", "-1", "--format=%H", "--", "_corporate/splits.csv"])),
            live_closes: String::new(),
        }
    }

    /// The provenance of a run with `--live-closes` (`on`), or the same one.
    pub(super) fn with_live_closes(mut self, on: bool) -> Provenance {
        if on {
            self.live_closes = LIVE_CLOSES_KEY.to_string();
        }
        self
    }

    pub(super) fn put(&self, h: &mut Header) {
        for (k, v) in [("code_key", &self.code_key), ("store", &self.store), ("store_dirty", &self.store_dirty), ("splits_sha256", &self.splits_sha256), ("splits_commit", &self.splits_commit)] {
            h.0.insert(k.to_string(), v.clone());
        }
        // only a run with the run-time read has the key: a store-only header is the same as before
        if !self.live_closes.is_empty() {
            h.0.insert("live_closes".to_string(), self.live_closes.clone());
        }
    }
}

/// The parameters of the run that must be the ones of the panel.
#[derive(Debug, Clone, PartialEq)]
pub struct Want {
    pub tickers_sha256: String,
    pub table_sha256: String,
    pub paths: usize,
    pub seed: u64,
    /// The first and the last day of the run.
    pub start: i64,
    pub end: i64,
}

/// The days of the panel: the weekly, the monthly, the quarterly and the sleeve rebalance days of the calendar `cal`, from `start` to `end`.
pub fn panel_days(cal: &[i64], start: i64, end: i64) -> Vec<i64> {
    let mut v: Vec<i64> = [Rebalance::Weekly, Rebalance::Monthly, Rebalance::Quarterly, Rebalance::Sleeve].iter().flat_map(|r| rebalance_days(cal, start, end, *r)).collect();
    v.sort_unstable();
    v.dedup();
    v
}

/// The first day of `needed` that is not in `have` (both sorted).
pub fn missing_day(have: &[i64], needed: &[i64]) -> Option<i64> {
    needed.iter().copied().find(|d| have.binary_search(d).is_err())
}

/// A reader refuses a panel whose key differs from the run. Each message names the field. `now` is the store, the split table
/// and the code of the run; `want` the parameters.
pub fn check_use(h: &Header, now: &Provenance, want: &Want) -> Result<(), String> {
    let mut bad = Vec::new();
    let mut cmp = |k: &str, now: &str| {
        if h.get(k) != now {
            bad.push(format!("{k}: panel {}, run {now}", h.get(k)));
        }
    };
    cmp("code_key", &now.code_key);
    cmp("store", &now.store);
    cmp("splits_sha256", &now.splits_sha256);
    cmp("splits_commit", &now.splits_commit);
    cmp("tickers_sha256", &want.tickers_sha256);
    cmp("table_sha256", &want.table_sha256);
    cmp("paths", &want.paths.to_string());
    cmp("seed", &want.seed.to_string());
    if h.get("live_closes") != now.live_closes {
        let text = |x: &str| if x.is_empty() { "store only".to_string() } else { x.to_string() };
        bad.push(format!("live_closes: panel {}, run {} (a panel with closes of a run-time read is not a store-only panel: use it only with --live-closes, never for a run of record)", text(h.get("live_closes")), text(&now.live_closes)));
    }
    if now.code_key.is_empty() {
        bad.push("code_key: this binary has no key of the score code".to_string());
    }
    if now.store == "none" {
        bad.push("store: the cache is not the top folder of a git repository, so the panel cannot be tied to a store".to_string());
    }
    if h.get("store_dirty") != "false" || now.store_dirty != "false" {
        bad.push(format!("store_dirty: panel {}, run {} (a panel is used only with a store that has no uncommitted change)", h.get("store_dirty"), now.store_dirty));
    }
    let day = |k: &str| mapcheck::dates::parse(h.get(k));
    match (day("start"), day("end")) {
        (Some(s), Some(e)) => {
            if want.start < s {
                bad.push(format!("start: panel {}, run {} (the run starts before the panel)", h.get("start"), mapcheck::dates::format(want.start)));
            }
            if want.end > e {
                bad.push(format!("end: panel {}, run {} (the run ends after the panel)", h.get("end"), mapcheck::dates::format(want.end)));
            }
        }
        _ => bad.push("start or end: not a date in the header".to_string()),
    }
    if bad.is_empty() {
        Ok(())
    } else {
        Err(format!("the panel does not match this run ({}): build it again with fa portfolio panel", bad.join("; ")))
    }
}

/// The rows of the panel for the days and the tickers, sorted by day and ticker, and the number of models that dropped the beta
/// on each day (only the days with a count above 0). Parallel over the tickers of one day. The model is
/// `ValueRank::model_row`, the one function under the score of the strategy.
pub fn build_rows(vr: &ValueRank, prices: &Prices, bars: &BTreeMap<String, Vec<Bar>>, universe: &[String], days: &[i64]) -> (Vec<PanelRow>, Vec<(i64, usize)>) {
    let mut rows = Vec::new();
    let mut beta = Vec::new();
    for d in days {
        beta_reset();
        let view = View::new(*d, prices);
        let day: Vec<PanelRow> = universe
            .par_iter()
            .filter_map(|t| {
                let r = vr.model_row(&view, t)?;
                let dv = bars.get(t).and_then(|b| dollar_volume_med20(b, r.close_day));
                Some(PanelRow {
                    date: *d,
                    ticker: t.clone(),
                    close_day: r.close_day,
                    close: r.close,
                    p50: r.p50,
                    score: r.ratio,
                    accession: r.accession,
                    fcf_yield: r.ratios.fcf_yield,
                    earnings_yield: r.ratios.earnings_yield,
                    book_to_price: r.ratios.book_to_price,
                    p10: fin(r.p10),
                    p25: fin(r.p25),
                    p75: fin(r.p75),
                    p90: fin(r.p90),
                    mean: fin(r.mean),
                    base_revenue: fin(r.base_revenue),
                    dollar_volume_med20: dv,
                })
            })
            .collect();
        rows.extend(day);
        if beta_dropped() > 0 {
            beta.push((*d, beta_dropped()));
        }
    }
    (rows, beta)
}

/// The CSV text of the rows (after the header line). A number is written in the shortest form that reads back exactly.
pub fn rows_csv(rows: &[PanelRow]) -> String {
    let mut s = String::with_capacity(rows.len() * 80);
    let _ = writeln!(s, "{COLUMNS}");
    for r in rows {
        let _ = writeln!(
            s,
            "{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{}",
            mapcheck::dates::format(r.date),
            r.ticker,
            mapcheck::dates::format(r.close_day),
            r.close,
            r.p50,
            r.score,
            r.accession,
            cell(r.fcf_yield),
            cell(r.earnings_yield),
            cell(r.book_to_price),
            cell(r.p10),
            cell(r.p25),
            cell(r.p75),
            cell(r.p90),
            cell(r.mean),
            cell(r.base_revenue),
            cell(r.dollar_volume_med20)
        );
    }
    s
}

/// Read a panel text: the header, and the rows. The header says the number of rows: a cut file is an error.
pub fn read_panel(text: &str) -> Result<(Header, Vec<PanelRow>), String> {
    let mut lines = text.lines();
    let header = Header::parse(lines.next().unwrap_or(""))?;
    if lines.next() != Some(COLUMNS) {
        return Err("the panel columns are not the expected ones".into());
    }
    let num = |w: &str, what: &str| w.parse::<f64>().map_err(|_| format!("panel: bad {what} '{w}'"));
    let opt_num = |w: &str, what: &str| if w.is_empty() { Ok(None) } else { num(w, what).map(Some) };
    let day = |w: &str| mapcheck::dates::parse(w).ok_or_else(|| format!("panel: bad date '{w}'"));
    let mut rows = Vec::new();
    for l in lines {
        let w: Vec<&str> = l.split(',').collect();
        if w.len() != N_COLUMNS {
            return Err(format!("panel: a row has {} fields, not {N_COLUMNS}: '{l}'", w.len()));
        }
        rows.push(PanelRow {
            date: day(w[0])?,
            ticker: w[1].to_string(),
            close_day: day(w[2])?,
            close: num(w[3], "close")?,
            p50: num(w[4], "p50")?,
            score: num(w[5], "score")?,
            accession: w[6].to_string(),
            fcf_yield: opt_num(w[7], "fcf_yield")?,
            earnings_yield: opt_num(w[8], "earnings_yield")?,
            book_to_price: opt_num(w[9], "book_to_price")?,
            p10: opt_num(w[10], "p10")?,
            p25: opt_num(w[11], "p25")?,
            p75: opt_num(w[12], "p75")?,
            p90: opt_num(w[13], "p90")?,
            mean: opt_num(w[14], "mean")?,
            base_revenue: opt_num(w[15], "base_revenue")?,
            dollar_volume_med20: opt_num(w[16], "dollar_volume_med20")?,
        });
    }
    if header.get("n_rows") != rows.len().to_string() {
        return Err(format!("the panel header says {} rows, the file has {}: the file is cut", header.get("n_rows"), rows.len()));
    }
    Ok((header, rows))
}

/// The scores of a panel for `ValueRank::panel`.
pub fn scores_of(rows: &[PanelRow]) -> Scores {
    let mut m = Scores::new();
    for r in rows {
        m.entry(r.date).or_default().insert(r.ticker.clone(), Cell { score: r.score, accession: r.accession.clone(), fcf_yield: r.fcf_yield, earnings_yield: r.earnings_yield, book_to_price: r.book_to_price });
    }
    m
}

/// A panel that a backtest uses.
pub struct Loaded {
    pub scores: Scores,
    /// The scored universe of the build (the tickers with SEC facts of the standard template), in the order of the tickers file.
    pub universe: Vec<String>,
    /// The number of models that dropped the beta at the build, for each day (only days above 0).
    pub beta_by_day: BTreeMap<i64, usize>,
    pub sha256: String,
    /// The compiler of the build of the panel (`RUSTC` of that binary).
    pub rustc: String,
    /// The rows of the panel (the sleeve report reads the model value, the close day, the revenue and the dollar volume of each).
    pub rows: Vec<PanelRow>,
}

/// Read the panel file for a backtest. Refuses it (a message that names the field) when the key differs from the run, or
/// when a rebalance day of the run (`needed`) is not a day of the panel. `cal` is the calendar of SPY (all days).
pub fn load_for_backtest(path: &Path, now: &Provenance, want: &Want, cal: &[i64], needed: &[i64]) -> Result<Loaded, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("--panel {}: {e}", path.display()))?;
    let (h, rows) = read_panel(&text).map_err(|e| format!("--panel {}: {e}", path.display()))?;
    check_use(&h, now, want)?;
    let (Some(s), Some(e)) = (mapcheck::dates::parse(h.get("start")), mapcheck::dates::parse(h.get("end"))) else { return Err("the panel header has no start or end".into()) };
    let in_window: Vec<i64> = cal.iter().copied().filter(|d| *d >= s && *d <= e).collect();
    if let Some(d) = missing_day(&panel_days(&in_window, s, e), needed) {
        return Err(format!(
            "the panel has no scores for the rebalance day {}: a weekly, monthly or quarterly day of the run that is not a day of the panel (start {}, end {}); use a start that is a rebalance day, or build the panel again",
            mapcheck::dates::format(d),
            h.get("start"),
            h.get("end")
        ));
    }
    let universe: Vec<String> = h.get("universe").split(',').filter(|t| !t.is_empty()).map(str::to_string).collect();
    Ok(Loaded { scores: scores_of(&rows), universe, beta_by_day: parse_beta(h.get("beta_by_day"))?, sha256: sha256_hex(text.as_bytes()), rustc: h.get("rustc").to_string(), rows })
}

/// `beta_by_day`: `YYYY-MM-DD:n,...`.
fn parse_beta(text: &str) -> Result<BTreeMap<i64, usize>, String> {
    text.split(',')
        .filter(|w| !w.is_empty())
        .map(|w| {
            let (d, n) = w.split_once(':').ok_or_else(|| format!("panel header: bad beta_by_day word '{w}'"))?;
            Ok((mapcheck::dates::parse(d).ok_or_else(|| format!("panel header: bad date '{d}'"))?, n.parse().map_err(|_| format!("panel header: bad count '{n}'"))?))
        })
        .collect()
}

const KNOWN: [&str; 8] = ["--tickers-file", "--cache", "--start", "--end", "--table", "--paths", "--seed", "--out"];

/// `fa portfolio panel`.
pub fn command(repo: &Path, args: &[String]) -> Result<(), String> {
    let (without, live_on) = crate::market::live_closes::take_flag(args);
    let args: &[String] = &without;
    check_options(args, &KNOWN)?;
    let cache: PathBuf = opt(args, "--cache").map(PathBuf::from).unwrap_or_else(|| repo.join("data").join("raw"));
    let num = |name: &str, default: u64| -> Result<u64, String> { opt(args, name).map_or(Ok(default), |v| v.parse().map_err(|_| format!("{name} '{v}': a whole number"))) };
    let paths = num("--paths", 300)? as usize;
    if paths < 100 {
        return Err(format!("--paths {paths}: 100 or more"));
    }
    let seed = num("--seed", 7)?;
    let start = day_of(args, "--start")?.ok_or("--start is needed")?;
    if opt(args, "--tickers-file").is_none() {
        return Err("--tickers-file is needed (the panel of a whole cache is not a default)".into());
    }
    let t0 = std::time::Instant::now();
    let live = if live_on { Some(read_live(repo, args, &cache)?) } else { None };
    let Inputs { tickers, raw, prices, universe_text, bars } = load_inputs(args, &cache)?;
    let tickers_sha = sha256_hex(universe_text.unwrap_or_default().as_bytes());
    let spy_last = prices.0["SPY"].last().map(|x| x.0).ok_or("SPY has no prices")?;
    let end = day_of(args, "--end")?.unwrap_or(spy_last);
    let out_path = match opt(args, "--out") {
        Some(p) => PathBuf::from(p),
        None => repo.join("data").join("processed").join(format!("panel_{}_{}_{}{}.csv", mapcheck::dates::format(start), mapcheck::dates::format(end), &tickers_sha[..8], if live_on { "_live" } else { "" })),
    };
    if live_on {
        crate::market::live_closes::refuse_tracked_output(&cache, &[&out_path.to_string_lossy()])?;
    }
    if out_path.exists() {
        return Err(format!("{}: the file exists; the command does not replace a file", out_path.display()));
    }
    let cal: Vec<i64> = prices.0["SPY"].iter().map(|x| x.0).filter(|d| *d >= start && *d <= end).collect();
    let days = panel_days(&cal, start, end);

    let parts = load_vr_parts(repo, args, &cache, &tickers)?;
    let (years, universe) = value_rank_years(&parts, &cache, &tickers, start, None);
    eprintln!("panel: {} of {} tickers have SEC facts with the standard template; {} days", universe.len(), tickers.len(), days.len());
    let index = index_from_cache(&cache);
    let params = RetParams { table: &parts.table, fade: &parts.fade, rules: &parts.rules, curves: parts.curves.as_ref(), index: None, lag: 100, paths, seed };
    let vr = ValueRank { years, series: &raw, index: index.as_deref(), params, scored: Default::default(), signals: Default::default(), sectors: None, pick: Pick::Top, panel: None, signal: super::strategies::Signal::P50Ratio, shuffle: None };
    let t_model = std::time::Instant::now();
    let (rows, beta) = build_rows(&vr, &prices, &bars, &universe, &days);
    let secs = t_model.elapsed().as_secs_f64();

    let prov = Provenance::current(&cache).with_live_closes(live_on);
    let mut h = Header::default();
    prov.put(&mut h);
    if let Some(s) = &live {
        h.0.insert("live_newest".to_string(), s.newest.clone().unwrap_or_else(|| "none".into()));
        h.0.insert("live_missing".to_string(), s.missing_names());
    }
    let table_file = table_file_of(repo, args);
    for (k, v) in [
        ("table_sha256", std::fs::read(&table_file).map(|b| sha256_hex(&b)).unwrap_or_else(|_| "none".into())),
        ("paths", paths.to_string()),
        ("seed", seed.to_string()),
        ("start", mapcheck::dates::format(start)),
        ("end", mapcheck::dates::format(end)),
        ("tickers_sha256", tickers_sha),
        ("n_days", days.len().to_string()),
        ("n_rows", rows.len().to_string()),
        ("rustc", RUSTC.to_string()),
        ("beta_by_day", beta.iter().map(|(d, n)| format!("{}:{n}", mapcheck::dates::format(*d))).collect::<Vec<_>>().join(",")),
        ("universe", universe.join(",")),
    ] {
        h.0.insert(k.to_string(), v);
    }
    if let Some(dir) = out_path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    write_new(&out_path.to_string_lossy(), &format!("{}\n{}", h.line(), rows_csv(&rows)))?;
    if let Some(s) = &live {
        print!("{}", s.text());
        println!("This panel has closes of the run-time read: keep it local. A backtest takes it only with --live-closes; a run of record does not take it.");
    }
    print!("{}", parts.split_note);
    println!(
        "panel written: {} ({} rows, {} tickers, {} days). Models {:.1} s on {} threads; with the loading {:.1} s.",
        out_path.display(),
        rows.len(),
        universe.len(),
        days.len(),
        secs,
        rayon::current_num_threads(),
        t0.elapsed().as_secs_f64()
    );
    if prov.store == "none" || prov.store_dirty != "false" {
        println!("WARNING: the store is not a clean git repository (store={}, store_dirty={}): a backtest refuses this panel.", prov.store, prov.store_dirty);
    }
    println!("{}", super::harness::UNIVERSE_LABEL);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(s: &str) -> i64 {
        mapcheck::dates::parse(s).unwrap()
    }

    fn rows() -> Vec<PanelRow> {
        let none = PanelRow { date: d("2020-09-04"), ticker: "B".into(), close_day: d("2020-09-03"), close: 7.0, p50: 0.3, score: 0.1, accession: String::new(), fcf_yield: None, earnings_yield: None, book_to_price: None, p10: None, p25: None, p75: None, p90: None, mean: None, base_revenue: None, dollar_volume_med20: None };
        vec![
            PanelRow {
                date: d("2020-09-04"),
                ticker: "A".into(),
                close_day: d("2020-09-03"),
                close: 12.3456789012345,
                p50: 20.0 / 3.0,
                score: 10.0 / 3.0,
                accession: "0000000001-20-000001".into(),
                fcf_yield: Some(0.05),
                earnings_yield: Some(-0.01),
                book_to_price: Some(-0.2),
                p10: Some(1.0),
                p25: Some(2.0),
                p75: Some(9.5),
                p90: Some(12.0),
                mean: Some(7.25),
                base_revenue: Some(1.5e9),
                dollar_volume_med20: Some(2.5e7),
            },
            none,
        ]
    }

    fn text_of(r: &[PanelRow]) -> String {
        let mut h = Header::default();
        h.0.insert("code_key".into(), "abc".into());
        h.0.insert("n_rows".into(), r.len().to_string());
        format!("{}\n{}", h.line(), rows_csv(r))
    }

    #[test]
    fn the_panel_text_reads_back_exactly() {
        let (h, back) = read_panel(&text_of(&rows())).unwrap();
        assert_eq!(h.get("code_key"), "abc");
        assert_eq!(back, rows());
    }

    #[test]
    fn a_cut_panel_or_a_file_with_no_header_is_refused() {
        let text = text_of(&rows());
        let cut: String = text.lines().take(3).collect::<Vec<_>>().join("\n");
        assert!(read_panel(&cut).unwrap_err().contains("cut"));
        assert!(read_panel("date,ticker\n").is_err());
    }

    #[test]
    fn an_old_panel_of_version_1_is_refused_with_a_clear_message() {
        let e = read_panel("# fa-panel v1 code_key=abc n_rows=0\ndate,ticker,close_day,close,p50,score,accession\n").unwrap_err();
        assert!(e.contains("old format") && e.contains("fa-panel v1") && e.contains("build it again"), "{e}");
        assert_eq!(read_panel(&text_of(&rows())).map(|x| x.1.len()), Ok(2));
    }

    fn bars(n: usize, volume: impl Fn(usize) -> i64) -> Vec<Bar> {
        (0..n).map(|i| (1000 + i as i64, 10.0 + i as f64, volume(i))).collect()
    }

    #[test]
    fn the_dollar_volume_is_the_median_of_close_times_volume_over_20_days() {
        // days 0..30, volume 100 each: the last 20 days up to day index 29 are 10..=29, close 20..=39, dollar volume 2000..=3900;
        // 20 values: the median is the mean of the 10th and 11th = (2900 + 3000) / 2 = 2950
        let b = bars(30, |_| 100);
        assert_eq!(dollar_volume_med20(&b, 1029), Some(2950.0));
        // a later day (after the last bar) gives the same window
        assert_eq!(dollar_volume_med20(&b, 1100), Some(2950.0));
        // the cut at an earlier day moves the window: up to index 19, closes 10..=29, values 1000..=2900, median (1900 + 2000) / 2
        assert_eq!(dollar_volume_med20(&b, 1019), Some(1950.0));
    }

    #[test]
    fn days_with_no_volume_are_left_out_and_fewer_than_10_days_give_an_empty_cell() {
        // 20 days; the 8 even days up to index 15 have no volume: 12 days left (9 odd up to 15 are 8, plus 16..19 = 12), still 10 or more
        let b = bars(20, |i| if i % 2 == 0 && i < 16 { 0 } else { 10 });
        let left = b[0..20].iter().filter(|x| x.2 > 0).count();
        assert_eq!(left, 12);
        // the values: 10*(11, 13, 15, 17, 19, 20, 21, 22, 23, 24, 25 ...) are computed from the closes 10 + i
        let mut v: Vec<f64> = b.iter().filter(|x| x.2 > 0).map(|x| x.1 * 10.0).collect();
        v.sort_by(|a, c| a.total_cmp(c));
        assert_eq!(dollar_volume_med20(&b, 1019), Some(0.5 * (v[5] + v[6])));
        // 9 days with a volume: no value
        let few = bars(20, |i| if i < 9 { 10 } else { 0 });
        assert_eq!(dollar_volume_med20(&few, 1019), None);
        // fewer than 10 rows in total
        assert_eq!(dollar_volume_med20(&bars(9, |_| 5), 1008), None);
    }

    #[test]
    fn the_sleeve_days_are_the_first_trading_day_on_or_after_the_20th_of_march_may_august_and_november() {
        // a calendar of weekdays in 2020 (1970-01-01 was a Thursday)
        let cal: Vec<i64> = (d("2020-01-01")..=d("2020-12-31")).filter(|x| (x + 3).rem_euclid(7) < 5).collect();
        let got: Vec<String> = rebalance_days(&cal, d("2020-01-01"), d("2020-12-31"), Rebalance::Sleeve).iter().map(|x| mapcheck::dates::format(*x)).collect();
        // 20 March 2020 is a Friday; 20 May a Wednesday; 20 August a Thursday; 20 November a Friday
        assert_eq!(got, ["2020-03-20", "2020-05-20", "2020-08-20", "2020-11-20"]);
        // 20 June 2020 is a Saturday, but June is not a sleeve month; 20 Sept 2020 is a Sunday: not a sleeve month either.
        // A calendar that has no 20th: the next trading day (21 March 2021 is a Sunday: the 22nd)
        let cal21: Vec<i64> = (d("2021-01-01")..=d("2021-12-31")).filter(|x| (x + 3).rem_euclid(7) < 5).collect();
        let got21: Vec<String> = rebalance_days(&cal21, d("2021-01-01"), d("2021-12-31"), Rebalance::Sleeve).iter().map(|x| mapcheck::dates::format(*x)).collect();
        assert_eq!(got21[0], "2021-03-22");
        // a start after the 20th of March skips that day
        assert_eq!(rebalance_days(&cal, d("2020-03-21"), d("2020-12-31"), Rebalance::Sleeve).len(), 3);
        // the panel has the sleeve days
        let days = panel_days(&cal, d("2020-01-01"), d("2020-12-31"));
        assert_eq!(missing_day(&days, &rebalance_days(&cal, d("2020-01-01"), d("2020-12-31"), Rebalance::Sleeve)), None);
    }

    fn now() -> Provenance {
        Provenance { code_key: "k1".into(), store: "s1".into(), store_dirty: "false".into(), splits_sha256: "h1".into(), splits_commit: "c1".into(), live_closes: String::new() }
    }

    fn want() -> Want {
        Want { tickers_sha256: "t1".into(), table_sha256: "p1".into(), paths: 300, seed: 7, start: d("2019-01-02"), end: d("2020-12-31") }
    }

    /// The header that matches `now()` and `want()`.
    fn header() -> Header {
        let mut h = Header::default();
        now().put(&mut h);
        for (k, v) in [("tickers_sha256", "t1"), ("table_sha256", "p1"), ("paths", "300"), ("seed", "7"), ("start", "2018-01-01"), ("end", "2021-06-30")] {
            h.0.insert(k.into(), v.into());
        }
        h
    }

    #[test]
    fn a_panel_with_the_same_key_is_used() {
        assert_eq!(check_use(&header(), &now(), &want()), Ok(()));
    }

    #[test]
    fn each_other_key_is_refused_with_the_name_of_the_field() {
        // (field in the file, other value)
        for (key, value) in [
            ("store", "s0"),
            ("code_key", "k0"),
            ("splits_sha256", "h0"),
            ("splits_commit", "c0"),
            ("tickers_sha256", "t0"),
            ("table_sha256", "p0"),
            ("paths", "100"),
            ("seed", "8"),
        ] {
            let mut bad = header();
            bad.0.insert(key.into(), value.into());
            let e = check_use(&bad, &now(), &want()).unwrap_err();
            assert!(e.contains(&format!("{key}: panel {value}")) && e.contains("build it again"), "{key}: {e}");
        }
    }

    #[test]
    fn a_panel_with_closes_of_a_run_time_read_is_not_taken_as_a_store_only_panel() {
        // the header of a store-only run has no word of the run-time read: the same bytes as before the option
        let mut store = Header::default();
        now().put(&mut store);
        assert!(!store.line().contains("live_closes"), "{}", store.line());
        assert_eq!(now().with_live_closes(false), now());
        let live = now().with_live_closes(true);
        let mut h = header();
        live.put(&mut h);
        assert_eq!(h.get("live_closes"), LIVE_CLOSES_KEY);
        let e = check_use(&h, &now(), &want()).unwrap_err();
        assert!(e.contains("live_closes: panel alpaca_sip, run store only") && e.contains("run of record"), "{e}");
        assert!(check_use(&h, &live, &want()).is_ok());
        assert!(check_use(&header(), &live, &want()).unwrap_err().contains("live_closes: panel store only"));
    }

    #[test]
    fn a_dirty_or_unknown_store_the_window_and_an_empty_code_key_are_refused() {
        let mut dirty = header();
        dirty.0.insert("store_dirty".into(), "true".into());
        assert!(check_use(&dirty, &now(), &want()).unwrap_err().contains("store_dirty"));
        let mut run_dirty = now();
        run_dirty.store_dirty = "true".into();
        assert!(check_use(&header(), &run_dirty, &want()).unwrap_err().contains("store_dirty"));
        let none = Provenance { store: "none".into(), ..now() };
        let mut h = header();
        h.0.insert("store".into(), "none".into());
        assert!(check_use(&h, &none, &want()).unwrap_err().contains("store:"));
        let no_key = Provenance { code_key: String::new(), ..now() };
        let mut h = header();
        h.0.insert("code_key".into(), String::new());
        assert!(check_use(&h, &no_key, &want()).unwrap_err().contains("code_key"));
        // the run starts before the panel, or ends after it
        let early = Want { start: d("2017-12-01"), ..want() };
        assert!(check_use(&header(), &now(), &early).unwrap_err().contains("start:"));
        let late = Want { end: d("2021-07-01"), ..want() };
        assert!(check_use(&header(), &now(), &late).unwrap_err().contains("end:"));
    }

    #[test]
    fn a_rebalance_day_that_the_panel_does_not_have_is_found() {
        let cal: Vec<i64> = (d("2020-01-01")..=d("2020-12-31")).filter(|x| (x + 3).rem_euclid(7) < 5).collect();
        let days = panel_days(&cal, d("2020-01-01"), d("2020-12-31"));
        assert!(days.windows(2).all(|w| w[0] < w[1]));
        // the monthly and the quarterly days are in the panel
        let monthly = rebalance_days(&cal, d("2020-01-01"), d("2020-12-31"), Rebalance::Monthly);
        assert_eq!(missing_day(&days, &monthly), None);
        // a monthly calendar from the 15th of March has a first day that the panel does not have
        let later = rebalance_days(&cal, d("2020-03-15"), d("2020-12-31"), Rebalance::Monthly);
        assert_eq!(missing_day(&days, &later), Some(d("2020-03-16")));
    }

    #[test]
    fn a_file_with_the_right_key_is_read_and_a_rebalance_day_that_is_not_a_panel_day_is_refused() {
        let cal: Vec<i64> = (d("2018-01-01")..=d("2021-06-30")).filter(|x| (x + 3).rem_euclid(7) < 5).collect();
        let mut h = header();
        for (k, v) in [("n_rows", "0"), ("universe", "A,B"), ("beta_by_day", "2018-02-02:3"), ("rustc", "rustc_1.0")] {
            h.0.insert(k.into(), v.into());
        }
        let path = std::env::temp_dir().join(format!("fa_panel_test_{}.csv", std::process::id()));
        std::fs::write(&path, format!("{}\n{COLUMNS}\n", h.line())).unwrap();
        let w = Want { start: d("2018-01-01"), end: d("2021-06-30"), ..want() };
        let monthly = rebalance_days(&cal, w.start, w.end, Rebalance::Monthly);
        let ok = load_for_backtest(&path, &now(), &w, &cal, &monthly).unwrap();
        assert_eq!((ok.universe, ok.rustc.as_str(), ok.beta_by_day.get(&d("2018-02-02"))), (vec!["A".to_string(), "B".to_string()], "rustc_1.0", Some(&3)));
        // a monthly run that starts in the middle of a month has a first day that the panel does not have
        let late = Want { start: d("2019-03-14"), ..want() };
        let needed = rebalance_days(&cal, late.start, late.end, Rebalance::Monthly);
        let e = load_for_backtest(&path, &now(), &late, &cal, &needed).err().unwrap();
        assert!(e.contains("2019-03-14") && e.contains("not a day of the panel"), "{e}");
        // a key that differs is refused before the days are read
        let other = Provenance { store: "s9".into(), ..now() };
        assert!(load_for_backtest(&path, &other, &w, &cal, &monthly).err().unwrap().contains("store: panel s1"));
        std::fs::remove_file(&path).unwrap();
    }

    #[test]
    fn the_header_line_reads_back() {
        let h = header();
        assert_eq!(Header::parse(&h.line()).unwrap(), h);
        assert!(Header::parse("# fa-trades v1 a=1").is_err());
        assert!(h.line().starts_with("# fa-panel v2 "));
    }

    // ---- the key of the score code: the exclude list must not hold a module that the score reaches ----

    /// The text of a brace list up to its matching '}' (the text starts after the '{'); nested braces are counted.
    fn brace_body(text: &str) -> &str {
        let mut depth = 0usize;
        for (i, c) in text.char_indices() {
            match c {
                '{' => depth += 1,
                '}' if depth == 0 => return &text[..i],
                '}' => depth -= 1,
                _ => {}
            }
        }
        text
    }

    /// The paths of the items of a use list (the text inside the braces), with nested lists expanded:
    /// `dcf::{auto, paths}, rates_derived::f` gives `dcf::auto`, `dcf::paths`, `rates_derived::f`.
    fn use_tree(body: &str) -> Vec<Vec<String>> {
        let ident = |c: char| c.is_ascii_alphanumeric() || c == '_';
        // the items at depth 0
        let mut items = Vec::new();
        let (mut depth, mut start) = (0usize, 0usize);
        for (i, c) in body.char_indices() {
            match c {
                '{' => depth += 1,
                '}' => depth = depth.saturating_sub(1),
                ',' if depth == 0 => {
                    items.push(&body[start..i]);
                    start = i + 1;
                }
                _ => {}
            }
        }
        items.push(&body[start..]);
        let mut out = Vec::new();
        for item in items {
            let item = item.trim();
            let (head, nested) = match item.find('{') {
                Some(k) => (&item[..k], Some(brace_body(&item[k + 1..]))),
                None => (item, None),
            };
            let prefix: Vec<String> = head.split("::").map(str::trim).take_while(|w| !w.is_empty() && w.chars().all(ident)).map(str::to_string).collect();
            match nested {
                Some(inner) => {
                    for sub in use_tree(inner) {
                        let mut p = prefix.clone();
                        p.extend(sub);
                        out.push(p);
                    }
                }
                None if !prefix.is_empty() => out.push(prefix),
                None => {}
            }
        }
        out
    }

    #[test]
    fn a_nested_use_list_is_read_to_its_end() {
        let body = "dcf::{auto, paths}, rates_derived::fred_form_csv};";
        let got = use_tree(brace_body(body));
        let want: Vec<Vec<String>> = [vec!["dcf", "auto"], vec!["dcf", "paths"], vec!["rates_derived", "fred_form_csv"]]
            .iter().map(|v| v.iter().map(|s| s.to_string()).collect()).collect();
        assert_eq!(got, want);
        assert_eq!(use_tree("a::{b::{c, d}, e}, f"), [vec!["a", "b", "c"], vec!["a", "b", "d"], vec!["a", "e"], vec!["f"]].iter().map(|v| v.iter().map(|s| s.to_string()).collect::<Vec<String>>()).collect::<Vec<_>>());
    }

    /// A known limit: the walk follows `use` paths only. A trait impl in an excluded file for a type of the score would not be
    /// seen; none exists today.
    /// The files (paths from `src`, with '/') that `use crate::..` and `super::..` paths reach from `roots`, through the files
    /// themselves (a path is resolved to the module files on its way: `dcf/mod.rs`, then `dcf/auto.rs`). Test files are not walked.
    /// `skip`: pairs (file, file) whose edge is not followed.
    /// The code of a file that the walk reads: the text up to the first `#[cfg(test)]` that a module follows (`mod x`, `pub mod x`,
    /// also with other attributes between them, for example `#[path = ".."]`). A `#[cfg(test)]` on another item (a fn, a use, a
    /// const) does not stop the walk: that item and the code after it are walked (QA finding 1 of PR 493). A known limit: code after
    /// a test module is not walked; the test modules are at the end of the files.
    fn score_text(full: &str) -> &str {
        let mut from = 0;
        while let Some(i) = full[from..].find("#[cfg(test)]") {
            let at = from + i;
            let mut rest = full[at + "#[cfg(test)]".len()..].trim_start();
            while rest.starts_with("#[") {
                match rest.find(']') {
                    Some(end) => rest = rest[end + 1..].trim_start(),
                    None => break,
                }
            }
            let item = rest.strip_prefix("pub(crate) ").or_else(|| rest.strip_prefix("pub(super) ")).or_else(|| rest.strip_prefix("pub ")).unwrap_or(rest);
            if item.starts_with("mod ") {
                return &full[..at];
            }
            from = at + 1;
        }
        full
    }

    fn reached(src: &Path, roots: &[&str], skip: &[(&str, &str)]) -> std::collections::BTreeSet<String> {
        // the module files on the way of a path (segments from the crate root)
        let resolve = |segs: &[String]| -> Vec<String> {
            let mut out = Vec::new();
            let mut dir = PathBuf::new();
            if src.join("mod.rs").exists() {
                out.push("mod.rs".to_string());
            }
            for seg in segs {
                let file = dir.join(format!("{seg}.rs"));
                let sub = dir.join(seg);
                if src.join(&file).is_file() {
                    out.push(file.to_string_lossy().replace('\\', "/"));
                    if !src.join(&sub).is_dir() {
                        break;
                    }
                }
                if src.join(&sub).is_dir() {
                    if src.join(&sub).join("mod.rs").is_file() {
                        out.push(sub.join("mod.rs").to_string_lossy().replace('\\', "/"));
                    }
                    dir = sub;
                    continue;
                }
                break;
            }
            out
        };
        let ident = |c: char| c.is_ascii_alphanumeric() || c == '_';
        let mut seen = std::collections::BTreeSet::new();
        let mut todo: Vec<String> = roots.iter().map(|r| r.to_string()).collect();
        while let Some(f) = todo.pop() {
            if !seen.insert(f.clone()) {
                continue;
            }
            let Ok(full) = std::fs::read_to_string(src.join(&f)) else { continue };
            // the test module at the end of a file is not code of the score
            let text = score_text(&full);
            // the module path of the file
            let mut module: Vec<String> = f.trim_end_matches(".rs").split('/').map(str::to_string).collect();
            if module.last().map(String::as_str) == Some("mod") {
                module.pop();
            }
            let mut found: Vec<Vec<String>> = Vec::new(); // paths from the crate root
            // the child modules that this file declares (`mod x;`): a bare path `x::...` (also in `use` and `pub use`) is a path from here
            let children: Vec<String> = text.lines().filter_map(|l| {
                let l = l.trim();
                let l = l.strip_prefix("pub(crate) ").or_else(|| l.strip_prefix("pub ")).unwrap_or(l);
                let name = l.strip_prefix("mod ")?.strip_suffix(';')?.trim();
                (!name.is_empty() && name.chars().all(ident)).then(|| name.to_string())
            }).collect();
            let mut kinds: Vec<String> = vec!["crate::".into(), "super::".into(), "self::".into()];
            kinds.extend(children.iter().map(|c| format!("{c}::")));
            for kind in &kinds {
                let kind = kind.as_str();
                let bare = !matches!(kind, "crate::" | "super::" | "self::");
                for (pos, _) in text.match_indices(kind) {
                    let prev = text[..pos].chars().next_back();
                    if prev.is_some_and(ident) || (bare && prev == Some(':')) {
                        continue; // part of a longer name, or a later segment of a longer path
                    }
                    // the base: the crate root, the parent module (one `super` for each `super::` in a row), or this module
                    // (`self::` and a bare child path, which keeps its first segment)
                    let mut base: Vec<String> = Vec::new();
                    let mut rest = &text[pos..];
                    if kind == "super::" {
                        let mut up = module.clone();
                        while let Some(r) = rest.strip_prefix("super::") {
                            up.pop();
                            rest = r;
                        }
                        base = up;
                    } else if kind == "crate::" {
                        rest = &rest["crate::".len()..];
                    } else if kind == "self::" {
                        base = module.clone();
                        rest = &rest["self::".len()..];
                    } else {
                        base = module.clone();
                    }
                    found.push(base.clone());
                    // the path: idents joined by '::', or a brace list of paths
                    let mut path = base.clone();
                    let mut cur = rest;
                    loop {
                        let n = cur.find(|c: char| !ident(c)).unwrap_or(cur.len());
                        if n == 0 {
                            break;
                        }
                        path.push(cur[..n].to_string());
                        found.push(path.clone());
                        match cur[n..].strip_prefix("::") {
                            Some(more) => cur = more,
                            None => break,
                        }
                    }
                    if let Some(list) = cur.strip_prefix('{') {
                        // a brace list can hold nested lists: read it with a depth count
                        for item in use_tree(brace_body(list)) {
                            let mut p = path.clone();
                            p.extend(item);
                            found.push(p);
                        }
                    }
                }
            }
            for p in found {
                for g in resolve(&p) {
                    let is_test = g.rsplit('/').next().is_some_and(|n| n.contains("tests"));
                    if !is_test && g != f && !skip.contains(&(f.as_str(), g.as_str())) {
                        todo.push(g);
                    }
                }
            }
        }
        seen
    }

    /// The scorer: `ValueRank` and its helpers (`strategies.rs`), the panel code, the engine types (`mod.rs`) and the loaders (`cli.rs`;
    /// the edges from `cli.rs` and `harness.rs` to the risk output, the calibration, the sleeve report, the trade simulator and the
    /// walk-forward are for the report and the run log, not for the score).
    const ROOTS: [&str; 4] = ["portfolio/strategies.rs", "portfolio/panel.rs", "portfolio/mod.rs", "portfolio/cli.rs"];
    const SKIP: [(&str, &str); 6] = [
        ("portfolio/cli.rs", "portfolio/risk.rs"),
        ("portfolio/cli.rs", "portfolio/calibrate.rs"),
        ("portfolio/cli.rs", "portfolio/sleeve_report.rs"),
        ("portfolio/cli.rs", "portfolio/trades.rs"),
        ("portfolio/cli.rs", "portfolio/walkforward.rs"),
        ("portfolio/harness.rs", "portfolio/risk.rs"),
    ];

    fn exclude_list() -> Vec<String> {
        include_str!("../../score_key_exclude.txt").lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')).map(str::to_string).collect()
    }

    #[test]
    fn the_score_reaches_no_module_of_the_exclude_list_of_the_key() {
        let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
        let reach = reached(&manifest.join("src"), &ROOTS, &SKIP);
        // the walk works: it finds the models, the random numbers, the curves and the prices
        for must in ["dcf/auto.rs", "dcf/paths.rs", "dcf/auto_returns.rs", "ratemodels/rng.rs", "portfolio/mod.rs", "forwards.rs"] {
            assert!(reach.contains(must), "the walk of the imports does not reach {must}: {reach:?}");
        }
        let exclude = exclude_list();
        assert!(!exclude.is_empty());
        for x in &exclude {
            assert!(manifest.join(x).exists(), "the exclude list has {x}, which does not exist");
            let hit: Vec<&String> = reach.iter().filter(|f| {
                let p = format!("src/{f}");
                p == *x || p.starts_with(&format!("{x}/"))
            }).collect();
            assert!(hit.is_empty(), "the exclude list has {x}, which the score reaches by use crate:: ({hit:?}): do not exclude it");
        }
    }

    /// The walk follows a re-export (`pub use x::f`), a bare child path (`x::f()`) and `self::` of a module that the file declares
    /// (`mod x;`), and it does not reach a file that no path names (QA finding on PR 488: sync/fresh.rs behind `pub use`).
    #[test]
    fn the_walk_follows_a_re_export_a_bare_child_path_and_self() {
        let src = std::env::temp_dir().join(format!("fa-walk-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&src);
        std::fs::create_dir_all(src.join("m")).unwrap();
        let write = |f: &str, t: &str| std::fs::write(src.join(f), t).unwrap();
        write("a.rs", "pub fn f() { crate::m::g(); }\n");
        write("m/mod.rs", "mod inner;\nmod other;\nmod third;\nmod fourth;\npub use inner::g;\nuse self::third::t;\nfn h() { other::k(); t(); }\n");
        write("m/inner.rs", "pub fn g() {}\n");
        write("m/other.rs", "pub fn k() {}\n");
        write("m/third.rs", "pub fn t() {}\n");
        write("m/fourth.rs", "pub fn u() {}\n");
        write("m/unused.rs", "pub fn z() {}\n");
        let reach = reached(&src, &["a.rs"], &[]);
        for must in ["a.rs", "m/mod.rs", "m/inner.rs", "m/other.rs", "m/third.rs"] {
            assert!(reach.contains(must), "{must} not reached: {reach:?}");
        }
        // a declared child that no path names, and a file that is not declared, are not reached
        assert!(!reach.contains("m/fourth.rs") && !reach.contains("m/unused.rs"), "{reach:?}");
        let _ = std::fs::remove_dir_all(&src);
    }

    /// QA finding 1 of PR 493 (the mutant): code after an early `#[cfg(test)]` on a fn is score code and is walked; a test module
    /// (also one with a `#[path]` line) is not walked. With the old rule (cut at the first `#[cfg(test)]`), `m.rs` is not reached.
    #[test]
    fn the_walk_reads_the_code_after_a_test_only_item_and_not_a_test_module() {
        let src = std::env::temp_dir().join(format!("fa-walk-cfg-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&src);
        std::fs::create_dir_all(&src).unwrap();
        let write = |f: &str, t: &str| std::fs::write(src.join(f), t).unwrap();
        write("a.rs", "#[cfg(test)]\nfn helper() {}\npub fn f() { crate::m::g(); }\n#[cfg(test)]\n#[allow(dead_code)]\nmod tests {\n    fn t() { crate::n::h(); }\n}\n");
        write("b.rs", "pub fn f() { crate::p::q(); }\n#[cfg(test)]\n#[path = \"b_more.rs\"]\npub(crate) mod more;\n");
        write("b_more.rs", "fn t() { crate::n::h(); }\n");
        for f in ["m.rs", "n.rs", "p.rs"] {
            write(f, "pub fn g() {}\n");
        }
        let reach = reached(&src, &["a.rs", "b.rs"], &[]);
        assert!(reach.contains("m.rs") && reach.contains("p.rs"), "{reach:?}");
        assert!(!reach.contains("n.rs") && !reach.contains("b_more.rs"), "{reach:?}");
        assert_eq!(score_text("fn a() {}\n#[cfg(test)]\nuse x::y;\nfn b() {}\n"), "fn a() {}\n#[cfg(test)]\nuse x::y;\nfn b() {}\n");
        assert_eq!(score_text("fn a() {}\n#[cfg(test)]\nmod tests {}\n"), "fn a() {}\n");
        let _ = std::fs::remove_dir_all(&src);
    }

    /// The code of the key of `build.rs` (one copy, `score_key.rs`).
    mod key_code {
        include!("../../score_key.rs");
    }

    /// Refactoring stage 1, condition 2 of the gate: a change of an excluded file does not change the key; a change of a kept file
    /// and a new line in the exclude list do (so a panel built before the change is refused by `check_use`: "build it again").
    #[test]
    fn the_key_ignores_an_excluded_file_and_changes_with_a_kept_file_and_with_the_exclude_list() {
        let root = std::env::temp_dir().join(format!("fa-score-key-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for d in ["src/trading/algo", "src/dcf"] {
            std::fs::create_dir_all(root.join(d)).unwrap();
        }
        let write = |f: &str, t: &str| std::fs::write(root.join(f), t).unwrap();
        write("score_key_exclude.txt", "src/trading/algo\n");
        write("src/trading/algo/paper.rs", "fn a() {}\n");
        write("src/dcf/auto.rs", "fn b() {}\n");
        let k0 = key_code::score_code_key(&root);
        write("src/trading/algo/paper.rs", "fn a() { let x = 1; }\n");
        assert_eq!(key_code::score_code_key(&root), k0, "a change of an excluded file changed the key");
        write("src/dcf/auto.rs", "fn b() { let y = 2; }\n");
        let k1 = key_code::score_code_key(&root);
        assert_ne!(k1, k0, "a change of a kept file did not change the key");
        write("score_key_exclude.txt", "src/trading/algo\nsrc/other\n");
        assert_ne!(key_code::score_code_key(&root), k1, "a new line of the exclude list did not change the key");
        let _ = std::fs::remove_dir_all(&root);
        // the real tree: the code of the test gives the key of this build, and the order code of the sleeves is out of the key
        assert_eq!(key_code::score_code_key(Path::new(env!("CARGO_MANIFEST_DIR"))), CODE_KEY);
        assert!(exclude_list().iter().any(|x| x == "src/trading/algo"));
    }
}
