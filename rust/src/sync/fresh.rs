//! Is a data set old or current? The answer comes from the cache files and the ledger only: no network request.
//!
//! The date of an item is the newest of two records: the date that the cache keeps (the `updated` field of
//! `prices.meta.json`, the date of the newest snapshot file, the date of a file) and the date in the ledger of the sync.
//! The age of the date is counted in market days or in calendar days (`DataSet::age_unit`).

use super::calendar::{calendar_age, market_age, previous_market_day};
use super::config::SyncConfig;
use super::dataset::{AgeUnit, DataSet};
use super::ledger::Ledger;
use super::plan::{price_source_of, FROZEN_PRICE_SOURCE};
use crate::market::{consensus, earnings_dates, options, price_cache, price_cli};
use mapcheck::dates;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// Where the caches are and what day it is.
#[derive(Debug, Clone)]
pub struct Ctx {
    pub repo: PathBuf,
    pub cache: PathBuf,
    /// The folder of the bars of the option bots (`data/raw/trading`, or `TRADING_DATA_DIR`).
    pub trading: PathBuf,
    pub today: i64,
}

impl Ctx {
    pub fn new(repo: &Path) -> Ctx {
        Ctx {
            repo: repo.to_path_buf(),
            cache: price_cli::cache_dir(repo),
            trading: crate::trading::data::Store::from_env(repo).dir().to_path_buf(),
            today: dates::today(),
        }
    }

    pub fn today_text(&self) -> String {
        dates::format(self.today)
    }
}

/// The state of one item.
#[derive(Debug, Clone, PartialEq)]
pub enum State {
    /// The newest record is young enough.
    Current(String),
    /// A record exists and it is too old (or something newer exists at the source), or a part of the data is old.
    Old { date: Option<String>, why: String },
    /// No cache file and no ledger record.
    Missing,
}

impl State {
    pub fn is_current(&self) -> bool {
        matches!(self, State::Current(_))
    }

    pub fn date(&self) -> Option<&str> {
        match self {
            State::Current(d) => Some(d),
            State::Old { date, .. } => date.as_deref(),
            State::Missing => None,
        }
    }
}

/// The date (UTC) of the last change of a file.
pub fn file_date(path: &Path) -> Option<String> {
    let secs = std::fs::metadata(path).and_then(|m| m.modified()).ok()?.duration_since(SystemTime::UNIX_EPOCH).ok()?.as_secs() as i64;
    Some(dates::format(secs / 86_400))
}

/// The newest of a date of the cache and a date of the ledger (ISO dates compare as text).
fn newest(a: Option<String>, b: Option<&str>) -> Option<String> {
    match (a, b) {
        (Some(a), Some(b)) => Some(if b > a.as_str() { b.to_string() } else { a }),
        (Some(a), None) => Some(a),
        (None, Some(b)) => Some(b.to_string()),
        (None, None) => None,
    }
}

/// Is a record of this date young enough for the maximum age?
pub fn young_enough(set: DataSet, date: &str, today: i64, max_age: u32) -> bool {
    match set.age_unit() {
        AgeUnit::MarketDays => market_age(date, today).is_some_and(|a| a < max_age as i64),
        AgeUnit::CalendarDays => calendar_age(date, today).is_some_and(|a| a <= max_age as i64),
    }
}

/// The age text of a date for the status line and the warning: `3 market days` or `9 days`.
pub fn age_text(set: DataSet, date: &str, today: i64) -> String {
    match set.age_unit() {
        AgeUnit::MarketDays => {
            let a = market_age(date, today).unwrap_or(0);
            format!("{a} market day{}", if a == 1 { "" } else { "s" })
        }
        AgeUnit::CalendarDays => {
            let a = calendar_age(date, today).unwrap_or(0);
            format!("{a} day{}", if a == 1 { "" } else { "s" })
        }
    }
}

fn judge(set: DataSet, date: Option<String>, ctx: &Ctx, cfg: &SyncConfig) -> State {
    match date {
        None => State::Missing,
        Some(d) if young_enough(set, &d, ctx.today, cfg.age_of(set)) => State::Current(d),
        Some(d) => {
            let why = format!("{} old", age_text(set, &d, ctx.today));
            State::Old { date: Some(d), why }
        }
    }
}

/// The keys of a data set: the tickers, the symbols of the config, or the fixed items.
pub fn keys_of(set: DataSet, ctx: &Ctx, cfg: &SyncConfig, tickers: &[String], intraday_extra: &[String], option_symbols: &[String]) -> Vec<String> {
    match set {
        DataSet::Sec | DataSet::Filings | DataSet::Prices | DataSet::Estimates | DataSet::Earnings => tickers.to_vec(),
        DataSet::Intraday => {
            let mut out: Vec<String> = Vec::new();
            for s in cfg.intraday_symbols.iter().chain(intraday_extra) {
                if !out.contains(s) {
                    out.push(s.clone());
                }
            }
            out
        }
        DataSet::Options => option_symbols.to_vec(),
        DataSet::Rates => vec!["treasury".into(), "hqm".into()],
        DataSet::Macro => vec!["h15".into()],
        DataSet::Gsw => vec!["gsw".into()],
        DataSet::Futures => futures_keys(),
        DataSet::Vix => vec!["history".into()],
        DataSet::Bonds => {
            // The last `bond_days` market days before today, newest first.
            let mut day = ctx.today;
            (0..cfg.bond_days.max(1))
                .map(|_| {
                    day = previous_market_day(day);
                    dates::format(day)
                })
                .collect()
        }
    }
}

/// The items of the futures data set: the VIX futures curve, the policy path, and the CFTC positions of each root.
/// The Yahoo series of each root are not here since 2026-12-23: the stored files stay, and no program asks for new ones.
pub fn futures_keys() -> Vec<String> {
    let mut out = vec!["vx".to_string(), "policy-path".to_string()];
    for r in crate::futures::facts::ROOTS.iter() {
        out.push(format!("cftc:{}", r.root));
    }
    out
}

/// The files of the filings folder of a ticker: the newest change of a file in it.
fn newest_file_date(dir: &Path) -> Option<String> {
    let mut best: Option<String> = None;
    for entry in std::fs::read_dir(dir).ok()?.flatten() {
        let p = entry.path();
        let d = if p.is_dir() { newest_file_date(&p) } else { file_date(&p) };
        best = newest(best, d.as_deref());
    }
    best
}

/// The date of the cache record of an item (without the ledger).
fn cache_date(set: DataSet, ctx: &Ctx, key: &str) -> Option<String> {
    let c = &ctx.cache;
    match set {
        DataSet::Sec => {
            let check = mapcheck::sec::load_filing_list_check(c, key).map(|k| k.checked);
            check.or_else(|| mapcheck::run::facts_path(c, key).and_then(|p| file_date(&p)))
        }
        DataSet::Filings => newest_file_date(&c.join(key).join("filings")),
        DataSet::Prices => {
            let meta = std::fs::read_to_string(price_cache::meta_path(c, key)).ok().and_then(|t| serde_json::from_str::<price_cache::Meta>(&t).ok()).map(|m| m.updated).filter(|u| !u.is_empty());
            meta.or_else(|| file_date(&price_cache::prices_path(c, key)))
        }
        DataSet::Estimates => {
            let snap = consensus::list_snapshots(c, key).pop();
            let surprise = crate::market::estimates_cache::load_surprises(c, key).map(|s| s.fetched);
            newest(snap, surprise.as_deref())
        }
        DataSet::Earnings => earnings_dates::load_dates(c, key).map(|f| f.updated).filter(|u| !u.is_empty()),
        DataSet::Intraday => file_date(&ctx.trading.join(crate::trading::data::file_name(key, "5m"))),
        DataSet::Options => options::list_snapshots(c, key).pop(),
        DataSet::Rates => match key {
            "treasury" => {
                let year = dates::format(ctx.today)[..4].to_string();
                let a = file_date(&c.join("rates").join(format!("treasury_nominal_{year}.csv")));
                let b = file_date(&c.join("rates").join(format!("treasury_real_{year}.csv")));
                // Both files must be young: the older one counts.
                match (a, b) {
                    (Some(a), Some(b)) => Some(a.min(b)),
                    _ => None,
                }
            }
            "hqm" => file_date(&crate::hqm::dir(c).join("meta.json")),
            _ => None,
        },
        // Its age is the release rule of the series (`state_of`), not a date of a file.
        DataSet::Macro => None,
        DataSet::Gsw => file_date(&crate::forwards::cache_path(&ctx.repo)),
        DataSet::Futures => {
            let dir = c.join("futures");
            if key == "vx" {
                let mut best = None;
                for e in std::fs::read_dir(&dir).ok()?.flatten() {
                    let n = e.file_name().to_string_lossy().to_string();
                    if n.starts_with("cboe_settle_") {
                        best = newest(best, file_date(&e.path()).as_deref());
                    }
                }
                best
            } else if key == "policy-path" {
                file_date(&dir.join("mpt_histdata.xlsx"))
            } else if let Some(root) = key.strip_prefix("cftc:") {
                let code = crate::futures::facts::root(root)?.cftc_code;
                file_date(&dir.join(format!("cftc_{code}_{}.json", FUTURES_CFTC_WEEKS)))
            } else {
                None
            }
        }
        DataSet::Vix => file_date(&c.join("vix").join("VIX_History.csv")),
        DataSet::Bonds => c.join("prices").join(format!("fedinvest_{key}.csv")).is_file().then(|| key.to_string()),
    }
}

/// The weeks of the CFTC positions that the sync asks for (the file name has the number).
pub const FUTURES_CFTC_WEEKS: u32 = 4;

/// The ledger name of a filing that the SEC filing list has and the SEC company facts do not have (value: the filing date).
pub const SEC_GAP: &str = "sec_gap";

/// The filing date of the newest 10-K or 10-Q INSIDE a facts file. The time of the file says nothing: a new clone of the data
/// store gives each file the time of the clone (found on 2026-12-22: 135 companies stayed behind, and each one looked current).
pub fn newest_filing_in_facts(path: &Path) -> Option<String> {
    #[derive(serde::Deserialize)]
    struct Facts {
        #[serde(default)]
        facts: HashMap<String, HashMap<String, Tag>>,
    }
    #[derive(serde::Deserialize)]
    struct Tag {
        #[serde(default)]
        units: HashMap<String, Vec<Fact>>,
    }
    #[derive(serde::Deserialize)]
    struct Fact {
        form: Option<String>,
        filed: Option<String>,
    }
    let facts: Facts = serde_json::from_slice(&mapcheck::run::read_bytes(path).ok()?).ok()?;
    facts
        .facts
        .into_values()
        .flat_map(HashMap::into_values)
        .flat_map(|t| t.units.into_values())
        .flatten()
        .filter(|f| f.form.as_deref().is_some_and(|x| mapcheck::sec::PERIODIC_FORMS.contains(&x)))
        .filter_map(|f| f.filed)
        .max()
}

/// The date of a 10-K or 10-Q of the SEC filing list that the cached facts do not have. `None`: the facts have it, or the list
/// has none, or there is no facts file. A facts file that cannot be read has nothing, so the date is given.
pub fn facts_gap(cache: &Path, ticker: &str) -> Option<String> {
    let filed = mapcheck::sec::load_filing_list_check(cache, ticker)?.latest_periodic?;
    let have = newest_filing_in_facts(&mapcheck::run::facts_path(cache, ticker)?);
    have.is_none_or(|h| h < filed).then_some(filed)
}

/// The state of one item of a data set.
pub fn state_of(ctx: &Ctx, ledger: &Ledger, cfg: &SyncConfig, set: DataSet, key: &str) -> State {
    if set == DataSet::Macro {
        return super::official::state(&ctx.cache, ctx.today);
    }
    let date = newest(cache_date(set, ctx, key), ledger.get(set.name(), key));
    match set {
        DataSet::Bonds => match date {
            // The file of the date exists (or the ledger says that the date was asked): the item is current.
            Some(d) => State::Current(d),
            None => State::Missing,
        },
        DataSet::Filings => {
            let facts = mapcheck::run::facts_path(&ctx.cache, key).and_then(|p| file_date(&p));
            match (date, facts) {
                (None, _) => State::Missing,
                (Some(d), Some(f)) if d.as_str() < f.as_str() => State::Old { date: Some(d), why: "the company facts are newer than the filing files".into() },
                (Some(d), _) => State::Current(d),
            }
        }
        DataSet::Sec => {
            let base = judge(set, date.clone(), ctx, cfg);
            if let State::Current(_) = &base {
                // A filing that the cached facts do not have makes the facts old, whatever the date of the look. When the sync
                // asked and the SEC itself does not have it in the facts, a new request of the same day gives nothing.
                if let Some(filed) = facts_gap(&ctx.cache, key).filter(|f| ledger.get(SEC_GAP, key) != Some(f)) {
                    return State::Old { date, why: format!("a filing of {filed} is newer than the cached facts") };
                }
            }
            base
        }
        _ => judge(set, date, ctx, cfg),
    }
}

/// The state of the part of `earnings` that the SEC gives (the filing list with the 8-K of item 2.02).
pub fn earnings_sec_state(ctx: &Ctx, ledger: &Ledger, cfg: &SyncConfig, key: &str) -> State {
    let date = newest(mapcheck::sec::load_filing_list_check(&ctx.cache, key).map(|k| k.checked), ledger.get("sec", key));
    judge(DataSet::Earnings, date, ctx, cfg)
}

/// The counts of a data set: current, old, with no data.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Counts {
    pub current: usize,
    pub old: usize,
    pub missing: usize,
}

impl Counts {
    pub fn add(&mut self, s: &State) {
        match s {
            State::Current(_) => self.current += 1,
            State::Old { .. } => self.old += 1,
            State::Missing => self.missing += 1,
        }
    }

    pub fn total(&self) -> usize {
        self.current + self.old + self.missing
    }
}

/// The data sets that the value commands read, and the warning when one of them is old. This is the one function of
/// the age check: `fa dcf auto`, `fa verdict` and `fa estimates show` call it, and `fa sync --status` uses the same
/// states. A missing cache gives no warning (the command says that itself). Returns the text of one line, or `None`.
pub fn old_data_warning(repo: &Path, ticker: &str, sets: &[DataSet]) -> Option<String> {
    let ctx = Ctx::new(repo);
    let cfg = SyncConfig::load(repo).unwrap_or_default();
    let ledger = Ledger::load(&ctx.cache);
    let ticker = ticker.to_uppercase();
    let mut old = Vec::new();
    let mut sync_can_help = false;
    for set in sets {
        let key = match set.scope() {
            super::dataset::Scope::Tickers => ticker.clone(),
            _ => keys_of(*set, &ctx, &cfg, &[], &[], &[]).first().cloned().unwrap_or_default(),
        };
        // The value of a company stands on its last reports: a report that the facts do not have is named, also when the SEC has no data for it.
        if let Some(filed) = (*set == DataSet::Sec).then(|| facts_gap(&ctx.cache, &key)).flatten() {
            old.push(format!("sec without the 10-K or 10-Q of {filed}"));
            sync_can_help = true;
        } else if let State::Old { date: Some(d), .. } = state_of(&ctx, &ledger, &cfg, *set, &key) {
            // Do not tell the person to run a sync for data that the sync does not ask.
            let frozen = if set.no_source().is_some() {
                "; no permitted source: the stored file is frozen".to_string()
            } else if *set == DataSet::Prices && price_source_of(&ctx, &key).as_deref() == Some(FROZEN_PRICE_SOURCE) {
                format!("; a frozen Nasdaq file, to replace it: fa prices get {ticker} --source tiingo (or alpaca)")
            } else {
                sync_can_help = true;
                String::new()
            };
            old.push(format!("{} from {d} ({} old, maximum {}{frozen})", set.name(), age_text(*set, &d, ctx.today), cfg.age_of(*set)));
        }
    }
    if old.is_empty() {
        None
    } else {
        let run = if sync_can_help { format!("; run: fa sync {ticker}") } else { String::new() };
        Some(format!("warning: old data for {ticker}: {}{run}", old.join(", ")))
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("fa-sync-fresh-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    pub fn ctx_at(repo: &Path, today: &str) -> Ctx {
        let mut ctx = Ctx::new(repo);
        ctx.today = dates::parse(today).unwrap();
        ctx
    }

    /// A prices cache of a ticker with an `updated` date.
    pub fn write_prices(cache: &Path, ticker: &str, updated: &str, last_date: &str) {
        let dir = cache.join(ticker);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("prices.json"), format!(r#"[{{"date":"{last_date}","open":1,"high":1,"low":1,"close":1,"volume":1}}]"#)).unwrap();
        std::fs::write(
            dir.join("prices.meta.json"),
            format!(r#"{{"source":"tiingo","adjusted":"splits+dividends","updated":"{updated}","first_date":"{last_date}","last_date":"{last_date}","rows":1}}"#),
        )
        .unwrap();
    }

    #[test]
    fn prices_age_in_market_days_with_weekends_and_holidays() {
        let repo = temp("prices");
        let cache = repo.join("data/raw");
        let cfg = SyncConfig::default();
        let ledger = Ledger::in_memory();
        write_prices(&cache, "IBM", "2026-11-20", "2026-11-20"); // a Friday
        for (today, current) in [("2026-11-20", true), ("2026-11-21", true), ("2026-11-22", true), ("2026-11-23", false), ("2026-11-24", false)] {
            let st = state_of(&ctx_at(&repo, today), &ledger, &cfg, DataSet::Prices, "IBM");
            assert_eq!(st.is_current(), current, "{today}: {st:?}");
        }
        // Wednesday data is current on Thanksgiving (no session) and old on the Friday after.
        write_prices(&cache, "IBM", "2026-11-25", "2026-11-25");
        assert!(state_of(&ctx_at(&repo, "2026-11-26"), &ledger, &cfg, DataSet::Prices, "IBM").is_current());
        assert!(!state_of(&ctx_at(&repo, "2026-11-27"), &ledger, &cfg, DataSet::Prices, "IBM").is_current());
        assert_eq!(state_of(&ctx_at(&repo, "2026-11-27"), &ledger, &cfg, DataSet::Prices, "NONE"), State::Missing);
        // A longer maximum age from the config.
        let mut cfg3 = SyncConfig::default();
        cfg3.max_age.insert(DataSet::Prices, 3);
        assert!(state_of(&ctx_at(&repo, "2026-11-30"), &ledger, &cfg3, DataSet::Prices, "IBM").is_current(), "2 market days old, maximum 3");
        assert!(!state_of(&ctx_at(&repo, "2026-12-01"), &ledger, &cfg3, DataSet::Prices, "IBM").is_current(), "3 market days old: the age must be less than the maximum");
        let _ = std::fs::remove_dir_all(&repo);
    }

    #[test]
    fn the_ledger_makes_an_item_current_when_the_cache_has_no_record() {
        let repo = temp("ledger");
        let cfg = SyncConfig::default();
        let mut ledger = Ledger::in_memory();
        let ctx = ctx_at(&repo, "2026-11-19");
        assert_eq!(state_of(&ctx, &ledger, &cfg, DataSet::Estimates, "SPY"), State::Missing);
        ledger.set("estimates", "SPY", "2026-11-15");
        assert!(state_of(&ctx, &ledger, &cfg, DataSet::Estimates, "SPY").is_current(), "4 days, maximum 7");
        ledger.set("estimates", "SPY", "2026-11-10");
        let st = state_of(&ctx, &ledger, &cfg, DataSet::Estimates, "SPY");
        assert!(matches!(&st, State::Old { why, .. } if why.contains("9 days")), "{st:?}");
    }

    #[test]
    fn estimates_are_old_after_seven_calendar_days() {
        let repo = temp("est");
        let cache = repo.join("data/raw");
        let dir = cache.join("IBM/estimates");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("2026-11-12.json"), "{}").unwrap();
        let (cfg, ledger) = (SyncConfig::default(), Ledger::in_memory());
        assert!(state_of(&ctx_at(&repo, "2026-11-19"), &ledger, &cfg, DataSet::Estimates, "IBM").is_current(), "7 days");
        assert!(!state_of(&ctx_at(&repo, "2026-11-20"), &ledger, &cfg, DataSet::Estimates, "IBM").is_current(), "8 days");
        let _ = std::fs::remove_dir_all(&repo);
    }

    /// A facts file with one 10-Q of `filed`, and a later filing of a form that is not a periodic report.
    pub fn write_facts(cache: &Path, ticker: &str, filed: &str) {
        let dir = cache.join(ticker);
        std::fs::create_dir_all(&dir).unwrap();
        let text = format!(
            r#"{{"cik":1,"facts":{{"dei":{{}},"us-gaap":{{"Assets":{{"label":"Assets","units":{{"USD":[{{"end":"2026-01-01","val":1,"form":"10-Q","filed":"{filed}"}},{{"val":2,"form":"424B5","filed":"2099-01-01"}},{{"val":3}}]}}}}}}}}}}"#
        );
        std::fs::write(dir.join("company_facts.json"), text).unwrap();
    }

    pub fn write_check(cache: &Path, ticker: &str, checked: &str, filed: &str) {
        let text = format!(r#"{{"ticker":"{ticker}","checked":"{checked}","latest_periodic":{{"form":"10-Q","filed":"{filed}"}},"filings":[]}}"#);
        std::fs::write(cache.join(ticker).join("sec_8k_earnings.json"), text).unwrap();
    }

    /// The fault of 2026-12-22: the files of a new clone have the time of today, and a filing of an earlier day was not asked for.
    #[test]
    fn a_filing_that_the_facts_do_not_have_makes_them_old_also_when_the_file_is_new() {
        let repo = temp("sec");
        let cache = repo.join("data/raw");
        // The file is written now, so its time is today or later than each date of this test.
        write_facts(&cache, "IBM", "2026-08-26");
        let (cfg, mut ledger) = (SyncConfig::default(), Ledger::in_memory());
        let ctx = ctx_at(&repo, "2026-12-22");
        assert_eq!(newest_filing_in_facts(&cache.join("IBM/company_facts.json")).as_deref(), Some("2026-08-26"), "a 424B5 is not a periodic report");
        write_check(&cache, "IBM", "2026-12-22", "2026-12-09");
        let st = state_of(&ctx, &ledger, &cfg, DataSet::Sec, "IBM");
        assert!(matches!(&st, State::Old { why, .. } if why.contains("2026-12-09") && why.contains("newer than the cached facts")), "{st:?}");
        // The facts have the newest filing: current.
        write_check(&cache, "IBM", "2026-12-22", "2026-08-26");
        assert!(state_of(&ctx, &ledger, &cfg, DataSet::Sec, "IBM").is_current());
        // The sync asked and the SEC facts do not have it: no new request today, for this filing only.
        write_check(&cache, "IBM", "2026-12-22", "2026-12-09");
        ledger.set(SEC_GAP, "IBM", "2026-12-09");
        assert!(state_of(&ctx, &ledger, &cfg, DataSet::Sec, "IBM").is_current());
        ledger.set(SEC_GAP, "IBM", "2026-08-01");
        assert!(!state_of(&ctx, &ledger, &cfg, DataSet::Sec, "IBM").is_current(), "a later filing is asked for");
        // A look of an earlier market day is old, so the sync asks again on the next day.
        ledger.set(SEC_GAP, "IBM", "2026-12-09");
        assert!(!state_of(&ctx_at(&repo, "2026-12-30"), &ledger, &cfg, DataSet::Sec, "IBM").is_current());
        // A facts file that cannot be read has nothing.
        std::fs::write(cache.join("IBM/company_facts.json"), "not json").unwrap();
        assert_eq!(facts_gap(&cache, "IBM").as_deref(), Some("2026-12-09"));
        // The value commands name the report that is missing.
        let w = old_data_warning(&repo, "ibm", &[DataSet::Sec]).unwrap();
        assert!(w.contains("sec without the 10-K or 10-Q of 2026-12-09"), "{w}");
        let _ = std::fs::remove_dir_all(&repo);
    }

    #[test]
    fn the_warning_names_the_old_data_and_the_command() {
        let repo = temp("warn");
        let cache = repo.join("data/raw");
        write_prices(&cache, "IBM", "2020-01-02", "2020-01-02");
        let text = old_data_warning(&repo, "ibm", &[DataSet::Prices, DataSet::Estimates]).unwrap();
        assert!(text.contains("warning: old data for IBM: prices from 2020-01-02") && text.ends_with("run: fa sync IBM"), "{text}");
        assert!(!text.contains("estimates"), "a missing cache gives no warning: {text}");
        write_prices(&cache, "IBM", &dates::format(dates::today()), "2020-01-02");
        assert_eq!(old_data_warning(&repo, "IBM", &[DataSet::Prices]), None);
        let _ = std::fs::remove_dir_all(&repo);
    }

    #[test]
    fn the_warning_does_not_name_the_sync_for_frozen_data() {
        let repo = temp("warn-frozen");
        let cache = repo.join("data/raw");
        write_prices(&cache, "IBM", "2020-01-02", "2020-01-02");
        let meta = price_cache::meta_path(&cache, "IBM");
        std::fs::write(&meta, std::fs::read_to_string(&meta).unwrap().replace("tiingo", "nasdaq")).unwrap();
        std::fs::create_dir_all(cache.join("IBM/estimates")).unwrap();
        std::fs::write(cache.join("IBM/estimates/2020-01-02.json"), "{}").unwrap();
        let text = old_data_warning(&repo, "ibm", &[DataSet::Prices, DataSet::Estimates]).unwrap();
        assert!(text.contains("a frozen Nasdaq file, to replace it: fa prices get IBM --source tiingo"), "{text}");
        assert!(text.contains("estimates from 2020-01-02") && text.contains("no permitted source: the stored file is frozen"), "{text}");
        assert!(!text.contains("fa sync"), "{text}");
        let _ = std::fs::remove_dir_all(&repo);
    }

    #[test]
    fn bonds_item_is_the_last_market_day_before_today() {
        let repo = temp("bonds");
        let ctx = ctx_at(&repo, "2026-11-23"); // a Monday
        let cfg = SyncConfig::default();
        assert_eq!(keys_of(DataSet::Bonds, &ctx, &cfg, &[], &[], &[]), ["2026-11-20"]);
        let ledger = Ledger::in_memory();
        assert_eq!(state_of(&ctx, &ledger, &cfg, DataSet::Bonds, "2026-11-20"), State::Missing);
        let dir = repo.join("data/raw/prices");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("fedinvest_2026-11-20.csv"), "x").unwrap();
        assert!(state_of(&ctx, &ledger, &cfg, DataSet::Bonds, "2026-11-20").is_current());
        let _ = std::fs::remove_dir_all(&repo);
    }

    #[test]
    fn bond_days_gives_the_last_market_days_over_a_weekend_and_a_holiday() {
        let repo = temp("bonddays");
        let five = SyncConfig { bond_days: 5, ..SyncConfig::default() };
        // Monday 2026-11-23: the last market days are Fri 20, Thu 19, Wed 18, Tue 17, Mon 16.
        let ctx = ctx_at(&repo, "2026-11-23");
        assert_eq!(keys_of(DataSet::Bonds, &ctx, &SyncConfig::default(), &[], &[], &[]), ["2026-11-20"]);
        assert_eq!(keys_of(DataSet::Bonds, &ctx, &five, &[], &[], &[]), ["2026-11-20", "2026-11-19", "2026-11-18", "2026-11-17", "2026-11-16"]);
        // Friday 2026-11-27 (day after Thanksgiving 2026-11-26): Thanksgiving and the weekend are not in the list.
        let ctx = ctx_at(&repo, "2026-11-30");
        assert_eq!(keys_of(DataSet::Bonds, &ctx, &five, &[], &[], &[]), ["2026-11-27", "2026-11-25", "2026-11-24", "2026-11-23", "2026-11-20"]);
        let _ = std::fs::remove_dir_all(&repo);
    }
}
