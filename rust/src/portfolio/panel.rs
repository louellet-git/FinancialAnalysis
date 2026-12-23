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
    // a given --out is checked before the run-time read (a default path is checked below, when its dates are known)
    if let Some(p) = opt(args, "--out") {
        if live_on {
            crate::market::live_closes::refuse_tracked_output(&cache, &[p])?;
        }
        if Path::new(p).exists() {
            return Err(format!("{p}: the file exists; the command does not replace a file"));
        }
    }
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
#[path = "panel_tests.rs"]
mod tests;
