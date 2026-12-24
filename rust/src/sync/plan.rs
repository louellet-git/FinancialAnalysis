//! The plan of a run: what is old, what is current, and which requests go to which host. The plan reads the caches and the
//! ledger only; it makes no network request. `--dry-run` prints it, `--status` prints the counts of it.

use super::config::SyncConfig;
use super::dataset::{host_seconds, DataSet, Scope, ALL};
use super::fresh::{earnings_sec_state, keys_of, state_of, Counts, Ctx, State, SEC_GAP};
use super::ledger::Ledger;
use crate::market::price_cache;
use std::collections::BTreeMap;

/// Which keys exist (a key is never read here beyond "is it set").
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct KeyInfo {
    pub tiingo: bool,
    pub alpaca: bool,
    pub fmp: bool,
}

impl KeyInfo {
    pub fn read(repo: &std::path::Path) -> KeyInfo {
        use crate::market::keys::read_key;
        KeyInfo {
            tiingo: read_key(repo, crate::market::price_source::TIINGO_KEY_ENV).is_some(),
            alpaca: crate::market::alpaca::Keys::read(repo).is_some(),
            fmp: crate::market::fmp::api_key(repo).is_some(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PlanItem {
    pub set: DataSet,
    pub key: String,
    /// The hosts that the item can ask, the first source first. The first host is the queue of the item.
    pub hosts: Vec<String>,
    /// The requests that the item needs (an estimate).
    pub requests: usize,
    /// `missing`, `old` or `forced`.
    pub why: String,
}

#[derive(Debug, Clone, Default)]
pub struct Plan {
    pub items: Vec<PlanItem>,
    /// The state counts of each data set in the plan (the data sets that were selected and not skipped).
    pub counts: Vec<(DataSet, Counts)>,
    /// The oldest date of each data set (the cache record of the item that is the oldest).
    pub oldest: Vec<(DataSet, String)>,
    /// A data set that does not run, with the reason.
    pub skipped: Vec<(DataSet, String)>,
    /// The companies whose newest 10-K or 10-Q is in the SEC filing list and not in the SEC company facts, with its date. The sync
    /// asked for it; the data are not there. They are in `counts` as current, so the status names them on a line of their own.
    pub waiting: Vec<(String, String)>,
    /// Lines for the summary: what a missing key or contact would add.
    pub hints: Vec<String>,
    /// A part of a data set that the run does not ask, with the reason (the rest of the data set runs).
    pub notes: Vec<(DataSet, String)>,
}

impl Plan {
    /// The requests of each host (the first host of an item), and the seconds that they take.
    pub fn host_load(&self) -> BTreeMap<String, (usize, f64)> {
        let mut out: BTreeMap<String, usize> = BTreeMap::new();
        for it in &self.items {
            *out.entry(it.hosts[0].clone()).or_default() += it.requests;
        }
        out.into_iter().map(|(h, n)| (h.clone(), (n, host_seconds(&h, n)))).collect()
    }

    /// The seconds of the run: the hosts run at the same time, so the longest queue decides.
    pub fn estimated_seconds(&self) -> f64 {
        self.host_load().values().map(|(_, s)| *s).fold(0.0, f64::max)
    }

    pub fn counts_of(&self, set: DataSet) -> Option<Counts> {
        self.counts.iter().find(|(s, _)| *s == set).map(|(_, c)| *c)
    }
}

pub struct PlanInput<'a> {
    pub ctx: &'a Ctx,
    pub cfg: &'a SyncConfig,
    pub ledger: &'a Ledger,
    /// All tickers of the run, in a stable order.
    pub tickers: Vec<String>,
    /// The tickers that the person named on the command line (they get the filings).
    pub focus: Vec<String>,
    pub sets: Vec<DataSet>,
    pub force: bool,
    /// Is there a SEC contact? If not, `sec_error` says why (the text of the skip line).
    pub sec_contact: bool,
    pub sec_error: String,
    pub keys: KeyInfo,
    pub intraday_extra: Vec<String>,
    pub option_symbols: Vec<String>,
}

/// The source of a stored price file that no program can ask now: the file is frozen (decision of 2026-12-24).
pub const FROZEN_PRICE_SOURCE: &str = "nasdaq";

/// The source in the record of the stored price file of a ticker.
pub fn price_source_of(ctx: &Ctx, ticker: &str) -> Option<String> {
    std::fs::read_to_string(price_cache::meta_path(&ctx.cache, ticker)).ok().and_then(|t| serde_json::from_str::<price_cache::Meta>(&t).ok()).map(|m| m.source)
}

/// The sources of the prices of a ticker, in the order of the existing code: Tiingo (with a key), Alpaca (with keys; last). A
/// cache of one source keeps that source: the cache is not mixed, and a block of its host does not make the sync replace the
/// cache with the data of another source. Only when the key of the cache source is gone, the other source is tried. A stored
/// Nasdaq file is frozen: no host, also when a key exists (a person names a source with `fa prices get --source`).
pub fn price_hosts(ctx: &Ctx, ticker: &str, keys: &KeyInfo) -> Vec<String> {
    let mut available: Vec<&str> = Vec::new();
    if keys.tiingo {
        available.push("tiingo");
    }
    if keys.alpaca {
        // Last: the IEX close is not the official close and the history is short (2020-07-27); see `price_source::sources`.
        available.push("alpaca");
    }
    match price_source_of(ctx, ticker) {
        Some(s) if s == FROZEN_PRICE_SOURCE => Vec::new(),
        Some(s) if available.contains(&s.as_str()) => vec![s],
        _ => available.into_iter().map(String::from).collect(),
    }
}

/// The first tickers of a long list, for one line.
fn first_of(keys: &[String]) -> String {
    let shown: Vec<&str> = keys.iter().take(12).map(String::as_str).collect();
    let more = if keys.len() > 12 { format!(" ... {} more", keys.len() - 12) } else { String::new() };
    format!("{}{more}", shown.join(" "))
}

fn why(state: &State, force: bool) -> Option<&'static str> {
    if force {
        return Some("forced");
    }
    match state {
        State::Current(_) => None,
        State::Old { .. } => Some("old"),
        State::Missing => Some("missing"),
    }
}

/// The requests of `fa bonds hqm get`: one for each file that is missing, at least 1 (the open file is asked
/// again when it is old).
fn hqm_requests(cache: &std::path::Path) -> usize {
    let d = crate::hqm::dir(cache);
    crate::hqm::FILES.iter().filter(|n| !d.join(format!("{n}.xls")).exists()).count().max(1)
}

/// The windows of one request for the Alpaca bars: one month each.
fn intraday_requests(ctx: &Ctx, symbol: &str, alpaca: bool) -> usize {
    if !alpaca {
        return 1;
    }
    let file = ctx.trading.join(crate::trading::data::file_name(symbol, "5m"));
    let from = last_date_of_file(&file).and_then(|d| mapcheck::dates::parse(&d)).unwrap_or(ctx.today - DEFAULT_INTRADAY_DAYS);
    (((ctx.today - from) / 28) + 1).max(1) as usize
}

/// The first run of the intraday bars goes back this many days (the depth of the Yahoo source).
pub const DEFAULT_INTRADAY_DAYS: i64 = 60;

/// The date of the last data line of a bars file.
pub fn last_date_of_file(path: &std::path::Path) -> Option<String> {
    let text = std::fs::read_to_string(path).ok()?;
    let line = text.lines().rev().find(|l| !l.is_empty() && !l.starts_with("time") && !l.starts_with("date"))?;
    let d: String = line.chars().take(10).collect();
    mapcheck::dates::parse(&d).map(|_| d)
}

pub fn make_plan(inp: &PlanInput) -> Plan {
    let mut plan = Plan::default();
    for set in ALL {
        if !inp.sets.contains(&set) {
            continue;
        }
        if let Some(why) = set.no_source() {
            plan.skipped.push((set, why));
            continue;
        }
        // A part of a data set that is not asked: the run says so, and the rest of the data set runs.
        let part = match set {
            DataSet::Earnings => Some("the Nasdaq calendar scan"),
            DataSet::Rates => Some("the BLS CPI"),
            _ => None,
        };
        if let Some(part) = part {
            plan.notes.push((set, format!("{part} is skipped: {}", mapcheck::http::TERMS_NOT_READ)));
        }
        if set.needs_sec_contact() && !inp.sec_contact {
            plan.skipped.push((set, inp.sec_error.clone()));
            continue;
        }
        let keys = keys_of(set, inp.ctx, inp.cfg, &inp.tickers, &inp.intraday_extra, &inp.option_symbols);
        if keys.is_empty() {
            let why = match set.scope() {
                Scope::Tickers => "no tickers: give TICKER..., --tickers-file F, or tickers_file in sync.toml".to_string(),
                _ => "no symbols".to_string(),
            };
            plan.skipped.push((set, why));
            continue;
        }
        let mut counts = Counts::default();
        let mut oldest: Option<String> = None;
        // The tickers whose prices are not asked: a frozen file, or no source without a key.
        let (mut frozen, mut unsourced): (Vec<String>, Vec<String>) = (Vec::new(), Vec::new());
        for key in &keys {
            // Earnings: only the SEC part (the 8-K list) is asked, so its state is the state of the item.
            let state = if set == DataSet::Earnings { earnings_sec_state(inp.ctx, inp.ledger, inp.cfg, key) } else { state_of(inp.ctx, inp.ledger, inp.cfg, set, key) };
            if set == DataSet::Sec && state.is_current() {
                if let Some(filed) = inp.ledger.get(SEC_GAP, key) {
                    plan.waiting.push((key.clone(), filed.to_string()));
                }
            }
            if let Some(d) = state.date() {
                if oldest.as_deref().is_none_or(|o| d < o) {
                    oldest = Some(d.to_string());
                }
            }
            // Filings: only a ticker that the person named, or that has a filings folder already.
            if set == DataSet::Filings {
                let has_folder = inp.ctx.cache.join(key).join("filings").is_dir();
                if !has_folder && !inp.focus.contains(key) {
                    continue;
                }
            }
            counts.add(&state);
            let Some(w) = why(&state, inp.force) else { continue };
            let (hosts, requests): (Vec<String>, usize) = match set {
                DataSet::Sec => (vec!["sec".into()], if matches!(state, State::Missing) { 3 } else { 2 }),
                DataSet::Filings => (vec!["sec".into()], 3),
                DataSet::Prices => {
                    let hosts = price_hosts(inp.ctx, key, &inp.keys);
                    if hosts.is_empty() {
                        let is_frozen = price_source_of(inp.ctx, key).as_deref() == Some(FROZEN_PRICE_SOURCE);
                        if is_frozen { &mut frozen } else { &mut unsourced }.push(key.clone());
                        continue;
                    }
                    (hosts, 1)
                }
                DataSet::Earnings => {
                    // The `sec` item of the same ticker looks at the same filing list: then no new request is needed.
                    let shared = inp.sets.contains(&DataSet::Sec) && plan.items.iter().any(|i| i.set == DataSet::Sec && &i.key == key);
                    (vec!["sec".into()], usize::from(!shared))
                }
                DataSet::Intraday => {
                    let alpaca = inp.keys.alpaca;
                    // Alpaca only (no Yahoo since 2026-12-23). No keys: the job fails with a message.
                    (vec!["alpaca".into()], intraday_requests(inp.ctx, key, alpaca))
                }
                DataSet::Options => {
                    // Alpaca only (the Cboe delayed quotes are not read: T-20261121-cboe-off). No keys: the job fails with a message.
                    (vec!["alpaca".to_string()], 1)
                }
                DataSet::Rates => {
                    if key == "treasury" {
                        (vec!["treasury".into()], 2)
                    } else {
                        // `hqm`: one request for each missing file (the first run: 9), at least one for the open file.
                        (vec!["treasury".into()], hqm_requests(&inp.ctx.cache))
                    }
                }
                DataSet::Macro => (vec!["federalreserve".into()], 1),
                DataSet::Gsw => (vec!["federalreserve".into()], 1),
                DataSet::Futures => {
                    let host = if key == "vx" {
                        "cboe"
                    } else if key == "policy-path" {
                        "atlantafed"
                    } else {
                        "cftc"
                    };
                    (vec![host.into()], 1)
                }
                DataSet::Vix => (vec!["cboe".into()], 1),
                DataSet::Bonds => (vec!["treasurydirect".into()], 4),
                DataSet::Estimates => unreachable!("no source: skipped above"),
            };
            plan.items.push(PlanItem { set, key: key.clone(), hosts, requests, why: w.into() });
        }
        if !frozen.is_empty() {
            plan.notes.push((set, format!("{} ticker(s) are not asked: the stored file is from Nasdaq and is frozen (decision of 2026-12-24): {}. To replace a file: fa prices get TICKER --source tiingo (or alpaca)", frozen.len(), first_of(&frozen))));
        }
        if !unsourced.is_empty() {
            plan.notes.push((set, format!("{} ticker(s) are not asked, because there is no price source without TIINGO_API_KEY or the Alpaca keys: {}", unsourced.len(), first_of(&unsourced))));
        }
        plan.counts.push((set, counts));
        if let Some(o) = oldest {
            plan.oldest.push((set, o));
        }
    }
    // What a missing key would add (said once, in the summary).
    let wants = |s: DataSet| inp.sets.contains(&s);
    if !inp.keys.alpaca && (wants(DataSet::Prices) || wants(DataSet::Intraday) || wants(DataSet::Options)) {
        plan.hints.push("APCA_API_KEY_ID and APCA_API_SECRET_KEY would add Alpaca (prices, intraday bars, option chain, the only source of the option data set)".into());
    }
    if !inp.keys.tiingo && wants(DataSet::Prices) {
        plan.hints.push("TIINGO_API_KEY would add Tiingo (prices with split and dividend adjusted history of more than 30 years)".into());
    }
    plan
}

#[cfg(test)]
pub(crate) mod tests {
    use super::super::fresh::tests::{ctx_at, temp, write_check, write_facts, write_prices};
    use super::*;

    pub fn input<'a>(ctx: &'a Ctx, cfg: &'a SyncConfig, ledger: &'a Ledger, tickers: &[&str], sets: &[DataSet]) -> PlanInput<'a> {
        PlanInput {
            ctx,
            cfg,
            ledger,
            tickers: tickers.iter().map(|s| s.to_string()).collect(),
            focus: tickers.iter().map(|s| s.to_string()).collect(),
            sets: sets.to_vec(),
            force: false,
            sec_contact: true,
            sec_error: String::new(),
            keys: KeyInfo::default(),
            intraday_extra: vec![],
            option_symbols: vec!["SPY".into()],
        }
    }

    fn keys_of_plan(p: &Plan, set: DataSet) -> Vec<String> {
        p.items.iter().filter(|i| i.set == set).map(|i| i.key.clone()).collect()
    }

    #[test]
    fn a_report_that_the_sec_facts_do_not_have_is_asked_for_and_then_named() {
        let repo = temp("plan-sec-gap");
        let cache = repo.join("data/raw");
        write_facts(&cache, "MAA", "2026-04-30");
        write_check(&cache, "MAA", "2026-12-22", "2026-10-29");
        let (cfg, mut ledger) = (SyncConfig::default(), Ledger::in_memory());
        let ctx = ctx_at(&repo, "2026-12-22");
        let p = make_plan(&input(&ctx, &cfg, &ledger, &["MAA"], &[DataSet::Sec]));
        assert_eq!((keys_of_plan(&p, DataSet::Sec), p.waiting.len()), (vec!["MAA".to_string()], 0), "not asked yet");
        ledger.set(SEC_GAP, "MAA", "2026-10-29");
        let p = make_plan(&input(&ctx, &cfg, &ledger, &["MAA"], &[DataSet::Sec]));
        assert!(p.items.is_empty());
        assert_eq!(p.waiting, [("MAA".to_string(), "2026-10-29".to_string())]);
        assert_eq!(p.counts_of(DataSet::Sec), Some(Counts { current: 1, old: 0, missing: 0 }));
        let _ = std::fs::remove_dir_all(&repo);
    }

    #[test]
    fn prices_plan_follows_the_cache_state_and_the_calendar() {
        let repo = temp("plan-prices");
        let cache = repo.join("data/raw");
        write_prices(&cache, "IBM", "2026-11-20", "2026-11-20"); // current on Saturday
        write_prices(&cache, "MSFT", "2026-11-18", "2026-11-18"); // old on Saturday
        let (cfg, ledger) = (SyncConfig::default(), Ledger::in_memory());
        let ctx = ctx_at(&repo, "2026-11-21");
        let keys = KeyInfo { tiingo: true, ..KeyInfo::default() };
        let p = make_plan(&PlanInput { keys, ..input(&ctx, &cfg, &ledger, &["IBM", "MSFT", "NVDA"], &[DataSet::Prices]) });
        assert_eq!(keys_of_plan(&p, DataSet::Prices), ["MSFT", "NVDA"]);
        assert_eq!(p.counts_of(DataSet::Prices), Some(Counts { current: 1, old: 1, missing: 1 }));
        assert_eq!(p.items[0].why, "old");
        assert_eq!(p.items[1].why, "missing");
        // On Monday IBM is old too.
        let monday = ctx_at(&repo, "2026-11-23");
        let p = make_plan(&PlanInput { keys, ..input(&monday, &cfg, &ledger, &["IBM", "MSFT", "NVDA"], &[DataSet::Prices]) });
        assert_eq!(keys_of_plan(&p, DataSet::Prices), ["IBM", "MSFT", "NVDA"]);
        let _ = std::fs::remove_dir_all(&repo);
    }

    #[test]
    fn force_plans_everything_and_only_and_skip_choose_the_data_sets() {
        let repo = temp("plan-force");
        write_prices(&repo.join("data/raw"), "IBM", "2026-11-20", "2026-11-20");
        let (cfg, ledger) = (SyncConfig::default(), Ledger::in_memory());
        let ctx = ctx_at(&repo, "2026-11-21");
        let mut inp = input(&ctx, &cfg, &ledger, &["IBM"], &[DataSet::Prices]);
        inp.keys.tiingo = true;
        assert!(make_plan(&inp).items.is_empty());
        inp.force = true;
        let p = make_plan(&inp);
        assert_eq!(p.items.len(), 1);
        assert_eq!(p.items[0].why, "forced");
        // The data sets that are not selected are not in the plan.
        inp.sets = vec![DataSet::Gsw, DataSet::Vix];
        let p = make_plan(&inp);
        let sets: Vec<DataSet> = p.items.iter().map(|i| i.set).collect();
        assert_eq!(sets, [DataSet::Gsw, DataSet::Vix]);
        let _ = std::fs::remove_dir_all(&repo);
    }

    #[test]
    fn without_the_sec_contact_the_sec_data_sets_are_skipped_and_the_others_run() {
        let repo = temp("plan-sec");
        let (cfg, ledger) = (SyncConfig::default(), Ledger::in_memory());
        let ctx = ctx_at(&repo, "2026-11-19");
        let mut inp = input(&ctx, &cfg, &ledger, &["IBM"], &[DataSet::Sec, DataSet::Filings, DataSet::Prices, DataSet::Earnings]);
        inp.sec_contact = false;
        inp.sec_error = "no SEC contact found (test)".into();
        inp.keys.tiingo = true;
        let p = make_plan(&inp);
        let skipped: Vec<DataSet> = p.skipped.iter().map(|(s, _)| *s).collect();
        assert_eq!(skipped, [DataSet::Sec, DataSet::Filings, DataSet::Earnings]);
        assert!(p.skipped[0].1.contains("no SEC contact found (test)"));
        assert_eq!(keys_of_plan(&p, DataSet::Prices), ["IBM"]);
        // The earnings data set has the SEC part only: without the contact it has no item, and the line of the calendar stays.
        assert!(keys_of_plan(&p, DataSet::Earnings).is_empty());
        assert!(p.notes.iter().any(|(s, n)| *s == DataSet::Earnings && n.starts_with("the Nasdaq calendar scan is skipped: no person has read")), "{:?}", p.notes);
        // With the contact: the ticker has an item of the SEC host.
        inp.sec_contact = true;
        let p = make_plan(&inp);
        assert_eq!(keys_of_plan(&p, DataSet::Earnings), ["IBM"]);
        assert_eq!(keys_of_plan(&p, DataSet::Sec), ["IBM"]);
        // The earnings item of the SEC host shares the look at the filing list with the `sec` item: no request of its own.
        assert_eq!(p.items.iter().find(|i| i.set == DataSet::Earnings && i.key == "IBM").unwrap().requests, 0);
        let _ = std::fs::remove_dir_all(&repo);
    }

    #[test]
    fn filings_only_for_the_named_tickers_and_the_tickers_that_have_a_folder() {
        let repo = temp("plan-filings");
        std::fs::create_dir_all(repo.join("data/raw/MSFT/filings/0001")).unwrap();
        let (cfg, ledger) = (SyncConfig::default(), Ledger::in_memory());
        let ctx = ctx_at(&repo, "2026-11-19");
        let mut inp = input(&ctx, &cfg, &ledger, &["IBM", "MSFT", "AAPL"], &[DataSet::Filings]);
        inp.focus = vec!["IBM".into()];
        let p = make_plan(&inp);
        assert_eq!(keys_of_plan(&p, DataSet::Filings), ["IBM", "MSFT"]);
        let _ = std::fs::remove_dir_all(&repo);
    }

    #[test]
    fn the_price_source_of_the_cache_is_kept() {
        let repo = temp("plan-hosts");
        write_prices(&repo.join("data/raw"), "IBM", "2026-11-18", "2026-11-18"); // a cache of tiingo
        let ctx = ctx_at(&repo, "2026-11-19");
        let none = KeyInfo::default();
        assert!(price_hosts(&ctx, "NEW", &none).is_empty(), "no key: no source");
        let all = KeyInfo { tiingo: true, alpaca: true, fmp: false };
        assert_eq!(price_hosts(&ctx, "NEW", &all), ["tiingo", "alpaca"], "no cache: the order of the existing code");
        assert_eq!(price_hosts(&ctx, "IBM", &all), ["tiingo"], "the cache of Tiingo stays with Tiingo");
        let _ = std::fs::remove_dir_all(&repo);
    }

    #[test]
    fn a_stored_nasdaq_price_file_is_frozen_and_named() {
        let repo = temp("plan-frozen");
        let cache = repo.join("data/raw");
        write_prices(&cache, "IBM", "2026-11-10", "2026-11-10");
        let meta = price_cache::meta_path(&cache, "IBM");
        std::fs::write(&meta, std::fs::read_to_string(&meta).unwrap().replace("tiingo", "nasdaq")).unwrap();
        let (cfg, ledger) = (SyncConfig::default(), Ledger::in_memory());
        let ctx = ctx_at(&repo, "2026-11-19");
        let all = KeyInfo { tiingo: true, alpaca: true, fmp: false };
        assert!(price_hosts(&ctx, "IBM", &all).is_empty());
        for force in [false, true] {
            let p = make_plan(&PlanInput { keys: all, force, ..input(&ctx, &cfg, &ledger, &["IBM", "NEW"], &[DataSet::Prices]) });
            assert_eq!(keys_of_plan(&p, DataSet::Prices), ["NEW"], "force {force}");
            assert_eq!(p.counts_of(DataSet::Prices), Some(Counts { current: 0, old: 1, missing: 1 }));
            let [(set, note)] = p.notes.as_slice() else { panic!("{:?}", p.notes) };
            assert_eq!(*set, DataSet::Prices);
            assert!(note.starts_with("1 ticker(s) are not asked: the stored file is from Nasdaq and is frozen") && note.contains(": IBM. To replace a file: fa prices get TICKER --source tiingo"), "{note}");
        }
        // Without a key the frozen file and the new ticker are named each with its own reason.
        let p = make_plan(&input(&ctx, &cfg, &ledger, &["IBM", "NEW"], &[DataSet::Prices]));
        assert!(p.items.is_empty());
        assert_eq!(p.notes.len(), 2, "{:?}", p.notes);
        assert!(p.notes[1].1.ends_with("there is no price source without TIINGO_API_KEY or the Alpaca keys: NEW"), "{:?}", p.notes);
        let _ = std::fs::remove_dir_all(&repo);
    }

    #[test]
    fn the_estimate_of_time_is_the_longest_queue_not_the_sum() {
        let repo = temp("plan-time");
        let (cfg, ledger) = (SyncConfig::default(), Ledger::in_memory());
        let ctx = ctx_at(&repo, "2026-11-19");
        let p = make_plan(&input(&ctx, &cfg, &ledger, &["IBM", "MSFT"], &[DataSet::Sec, DataSet::Gsw, DataSet::Vix, DataSet::Options]));
        let load = p.host_load();
        assert_eq!(load["sec"].0, 6);
        assert_eq!(load["federalreserve"].0, 1);
        assert_eq!(load["cboe"].0, 1);
        let sum: f64 = load.values().map(|(_, s)| s).sum();
        assert!(p.estimated_seconds() < sum);
        assert!((p.estimated_seconds() - load["sec"].1).abs() < 1e-9);
        // A missing key gives a hint (once).
        assert_eq!(p.hints.iter().filter(|h| h.contains("would add Alpaca")).count(), 1);
        let _ = std::fs::remove_dir_all(&repo);
    }

    #[test]
    fn no_tickers_skips_the_ticker_data_sets_with_a_reason() {
        let repo = temp("plan-none");
        let (cfg, ledger) = (SyncConfig::default(), Ledger::in_memory());
        let ctx = ctx_at(&repo, "2026-11-19");
        let p = make_plan(&input(&ctx, &cfg, &ledger, &[], &[DataSet::Prices, DataSet::Vix]));
        assert_eq!(p.skipped.len(), 1);
        assert!(p.skipped[0].1.contains("no tickers"));
        assert_eq!(keys_of_plan(&p, DataSet::Vix), ["history"]);
        let _ = std::fs::remove_dir_all(&repo);
    }
}
