//! The tests of `price_cache.rs`.

use super::*;
use std::cell::RefCell;
use std::rc::Rc;

/// A source with canned rows. `calls` records `(from)` of each request.
struct Fake {
    name: &'static str,
    dividends: bool,
    rows: Rc<RefCell<Vec<Row>>>,
    calls: Rc<RefCell<Vec<Option<String>>>>,
    error: Rc<RefCell<Option<FetchError>>>,
}

impl PriceSource for Fake {
    fn name(&self) -> &'static str {
        self.name
    }
    fn adjusts_dividends(&self) -> bool {
        self.dividends
    }
    fn fetch(&self, _t: &str, from: Option<&str>, _to: &str) -> Result<Vec<Row>, FetchError> {
        self.calls.borrow_mut().push(from.map(String::from));
        if let Some(e) = self.error.borrow().clone() {
            return Err(e);
        }
        Ok(self.rows.borrow().iter().filter(|r| from.is_none_or(|f| r.date.as_str() >= f)).cloned().collect())
    }
}

struct Rig {
    rows: Rc<RefCell<Vec<Row>>>,
    calls: Rc<RefCell<Vec<Option<String>>>>,
    error: Rc<RefCell<Option<FetchError>>>,
}

fn fake(name: &'static str, dividends: bool, rows: Vec<Row>) -> (Box<dyn PriceSource>, Rig) {
    let rig = Rig { rows: Rc::new(RefCell::new(rows)), calls: Rc::new(RefCell::new(vec![])), error: Rc::new(RefCell::new(None)) };
    (Box::new(Fake { name, dividends, rows: rig.rows.clone(), calls: rig.calls.clone(), error: rig.error.clone() }), rig)
}

fn row(date: &str, close: f64) -> Row {
    Row { date: date.into(), open: close, high: close, low: close, close, volume: 100, adj_close: Some(close), dividend: None, split: None }
}

/// Weekdays of January 2024 from the 1st (a Monday), `n` rows, close 100 + day index.
fn series(n: usize) -> Vec<Row> {
    (0..n).map(|i| row(&mapcheck::dates::format(parse_date("2024-01-01").unwrap() + i as i64), 100.0 + i as f64)).collect()
}

fn opt(today: &str) -> Options {
    Options { today: today.into(), full: false, forced: false, retry_wait: Duration::ZERO, again: false }
}

fn dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("fa_pc_{}_{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    d
}

#[test]
fn first_load_then_incremental_with_corrected_last_days() {
    let d = dir("incr");
    let (src, rig) = fake("yahoo", true, series(30));
    let srcs = vec![src];
    let mut run = Run::default();
    let s = update_ticker(&d, "tst", &srcs, &opt("2024-01-30"), &mut run);
    assert!(matches!(s, Status::Updated { full: true, added: 30, .. }), "{s:?}");
    assert_eq!(rig.calls.borrow()[0], None);
    assert_eq!(last_close(&d, "TST").unwrap().date, "2024-01-30");
    assert_eq!(last_close(&d, "TST").unwrap().source, "yahoo");
    // Updated today: current, no request.
    assert_eq!(update_ticker(&d, "TST", &srcs, &opt("2024-01-30"), &mut run), Status::Current);
    assert_eq!(rig.calls.borrow().len(), 1);
    // Two new days; the last cached day is corrected by 0.01%: an incremental update, the correction is taken.
    {
        let mut rows = rig.rows.borrow_mut();
        rows.push(row("2024-01-31", 130.0));
        rows.push(row("2024-02-01", 131.0));
        let l = rows.len() - 3;
        rows[l].close = 128.99 * 1.0001;
        rows[l].adj_close = Some(128.99 * 1.0001);
    }
    let s = update_ticker(&d, "TST", &srcs, &opt("2024-02-02"), &mut run);
    assert!(matches!(s, Status::Updated { full: false, added: 2, .. }), "{s:?}");
    assert_eq!(rig.calls.borrow()[1].as_deref(), Some("2024-01-20"), "10 days before the last row");
    let h = history(&d, "TST").unwrap();
    assert_eq!(h.len(), 32);
    assert!((h[29].close - 128.99 * 1.0001).abs() < 1e-5, "the corrected day replaced the old row");
    assert_eq!(valid_meta(&d, "TST", &h).unwrap().updated, "2024-02-02");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn split_or_dividend_in_the_overlap_gets_the_full_history() {
    let d = dir("split");
    let (src, rig) = fake("yahoo", true, series(30));
    let srcs = vec![src];
    let mut run = Run::default();
    update_ticker(&d, "TST", &srcs, &opt("2024-01-30"), &mut run);
    // A 2-for-1 split: the whole adjusted history is half.
    {
        let mut rows = rig.rows.borrow_mut();
        for r in rows.iter_mut() {
            r.close /= 2.0;
            r.open /= 2.0;
            r.high /= 2.0;
            r.low /= 2.0;
            r.adj_close = Some(r.close);
        }
    }
    let s = update_ticker(&d, "TST", &srcs, &opt("2024-01-31"), &mut run);
    match &s {
        Status::Updated { full: true, note, .. } => assert!(note.contains("differs"), "{note}"),
        other => panic!("{other:?}"),
    }
    assert_eq!(rig.calls.borrow().len(), 3, "incremental request, then the full request");
    assert_eq!(history(&d, "TST").unwrap()[0].close, 50.0);
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn failed_source_keeps_the_cache_and_429_stops_the_source() {
    let d = dir("fail");
    let (src, rig) = fake("yahoo", true, series(30));
    let srcs = vec![src];
    let mut run = Run::default();
    update_ticker(&d, "TST", &srcs, &opt("2024-01-30"), &mut run);
    let before = std::fs::read_to_string(prices_path(&d, "TST")).unwrap();
    *rig.error.borrow_mut() = Some(FetchError::RateLimited("HTTP 429 for x".into()));
    let s = update_ticker(&d, "TST", &srcs, &opt("2024-02-05"), &mut run);
    assert!(matches!(&s, Status::Failed(m) if m.contains("429") && m.contains("cache is unchanged")), "{s:?}");
    assert_eq!(rig.calls.borrow().len(), 3, "one request, one new try, then no more");
    assert!(run.blocked.contains("yahoo"));
    // The next ticker does not ask the stopped source.
    let s = update_ticker(&d, "TST", &srcs, &opt("2024-02-05"), &mut run);
    assert!(matches!(s, Status::Failed(_)));
    assert_eq!(rig.calls.borrow().len(), 3);
    assert_eq!(std::fs::read_to_string(prices_path(&d, "TST")).unwrap(), before);
    // A plain error and an empty reply also keep the file.
    let mut run = Run::default();
    *rig.error.borrow_mut() = Some(FetchError::Failed("boom".into()));
    assert!(matches!(update_ticker(&d, "TST", &srcs, &opt("2024-02-06"), &mut run), Status::Failed(m) if m.contains("boom")));
    *rig.error.borrow_mut() = None;
    rig.rows.borrow_mut().clear();
    let mut o = opt("2024-02-06");
    o.full = true;
    assert!(matches!(update_ticker(&d, "TST", &srcs, &o, &mut run), Status::Failed(_)));
    assert_eq!(std::fs::read_to_string(prices_path(&d, "TST")).unwrap(), before);
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn second_source_does_not_shorten_or_mix_the_cache() {
    let d = dir("mix");
    let (yahoo, _) = fake("yahoo", true, series(100));
    let mut run = Run::default();
    update_ticker(&d, "TST", &[yahoo], &opt("2024-04-10"), &mut run);
    // Yahoo fails; Nasdaq (splits only) has 20 rows: it does not replace 100 rows.
    let (y2, y2rig) = fake("yahoo", true, vec![]);
    *y2rig.error.borrow_mut() = Some(FetchError::Failed("down".into()));
    let (nas, _) = fake("nasdaq", false, series(20));
    let s = update_ticker(&d, "TST", &[y2, nas], &opt("2024-04-11"), &mut run);
    assert!(matches!(&s, Status::Failed(m) if m.contains("down") && m.contains("the cache stays")), "{s:?}");
    assert_eq!(history(&d, "TST").unwrap().len(), 100);
    assert_eq!(last_close(&d, "TST").unwrap().source, "yahoo");
    // A forced source with as many rows replaces the file; the record then says nasdaq and splits.
    let (nas, _) = fake("nasdaq", false, series(100));
    let mut o = opt("2024-04-11");
    o.forced = true;
    let s = update_ticker(&d, "TST", &[nas], &o, &mut run);
    assert!(matches!(&s, Status::Updated { source, full: true, note, .. } if source == "nasdaq" && note.contains("not mixed")), "{s:?}");
    let h = history(&d, "TST").unwrap();
    assert_eq!(valid_meta(&d, "TST", &h).unwrap().adjusted, ADJUSTED_SPLITS);
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn a_frozen_file_gets_no_new_row_and_no_replacement_unless_a_source_is_named() {
    for frozen in ["yahoo", "nasdaq"] {
        let d = dir(&format!("frozen-{frozen}"));
        update_ticker(&d, "TST", &[fake(frozen, true, series(30)).0], &opt("2024-02-20"), &mut Run::default());
        let before = std::fs::read(prices_path(&d, "TST")).unwrap();
        for full in [false, true] {
            let (t, rig) = fake("tiingo", false, series(60));
            let o = Options { full, ..opt("2024-04-10") };
            let Status::Failed(why) = update_ticker(&d, "TST", &[t], &o, &mut Run::default()) else { panic!("the file must stay") };
            assert!(why.contains(&format!("came from {frozen}")) && why.contains("--source"), "{why}");
            assert!(rig.calls.borrow().is_empty(), "no request");
            assert_eq!(std::fs::read(prices_path(&d, "TST")).unwrap(), before, "full {full}");
        }
        let named = Options { forced: true, ..opt("2024-04-10") };
        let status = update_ticker(&d, "TST", &[fake("tiingo", false, series(60)).0], &named, &mut Run::default());
        assert!(matches!(status, Status::Updated { .. }), "{status:?}");
    }
}

#[test]
fn an_alpaca_row_does_not_go_into_a_clone_of_the_store() {
    let d = dir("alpaca-git");
    assert!(std::process::Command::new("git").args(["init", "-q"]).arg(&d).status().unwrap().success());
    let sources = |rows: Vec<Row>| vec![fake("nasdaq", false, vec![]).0, fake("alpaca", false, rows).0];
    let status = update_ticker(&d, "AAA", &sources(series(30)), &opt("2026-11-20"), &mut Run::default());
    assert!(matches!(&status, Status::Failed(e) if e.contains("must not go into the store")), "{status:?}");
    assert!(!crate::market::prices::cache_path(&d, "AAA").exists());
    // an other source writes there, and a cache with no git takes the rows
    let status = update_ticker(&d, "AAA", &[fake("nasdaq", false, series(30)).0], &opt("2026-11-20"), &mut Run::default());
    assert!(matches!(status, Status::Updated { .. }), "{status:?}");
    let status = update_ticker(&dir("alpaca-plain"), "AAA", &sources(series(30)), &opt("2026-11-20"), &mut Run::default());
    assert!(matches!(&status, Status::Updated { source, .. } if source == "alpaca"), "{status:?}");
}

#[test]
fn legacy_cache_without_record_is_yahoo_and_a_record_that_disagrees_is_ignored() {
    let d = dir("legacy");
    std::fs::create_dir_all(d.join("OLD")).unwrap();
    let rows: Vec<PricePoint> = series(30).iter().map(|r| to_point(r, true)).collect();
    std::fs::write(prices_path(&d, "OLD"), serde_json::to_string(&rows).unwrap()).unwrap();
    assert_eq!(last_close(&d, "OLD").unwrap().source, "cache (no source record)");
    let (y, rig) = fake("yahoo", true, series(35));
    let s = update_ticker(&d, "OLD", &[y], &opt("2024-02-05"), &mut Run::default());
    assert!(matches!(s, Status::Updated { full: false, added: 5, .. }), "{s:?}");
    assert!(rig.calls.borrow()[0].is_some());
    // Another program wrote more rows: the record is stale.
    let mut more = history(&d, "OLD").unwrap();
    more.push(PricePoint { date: "2024-03-01".into(), open: 1.0, high: 1.0, low: 1.0, close: 1.0, volume: 1 });
    std::fs::write(prices_path(&d, "OLD"), serde_json::to_string(&more).unwrap()).unwrap();
    assert_eq!(last_close(&d, "OLD").unwrap().source, "cache (no source record)");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn the_file_text_names_the_source_of_the_record() {
    let d = dir("text");
    std::fs::create_dir_all(d.join("T")).unwrap();
    let rows: Vec<PricePoint> = series(3).iter().map(|r| to_point(r, true)).collect();
    std::fs::write(prices_path(&d, "T"), serde_json::to_string(&rows).unwrap()).unwrap();
    assert_eq!(file_text(&d, "t"), "data/raw/T/prices.json", "no record, no source");
    std::fs::write(meta_path(&d, "T"), serde_json::to_string(&meta_for(&rows, "yahoo", ADJUSTED_ALL, "2024-01-03")).unwrap()).unwrap();
    assert_eq!(file_text(&d, "T"), "data/raw/T/prices.json, source yahoo");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn conversion_and_age() {
    let mut r = row("2024-01-02", 100.0);
    r.adj_close = Some(90.0);
    r.open = 102.0;
    let p = to_point(&r, true);
    assert_eq!((p.close, p.open), (90.0, 91.8));
    let p = to_point(&r, false);
    assert_eq!((p.close, p.open), (100.0, 102.0));
    assert_eq!(weekdays_between("2024-01-05", "2024-01-08"), Some(1), "Friday to Monday");
    assert_eq!(weekdays_between("2024-01-02", "2024-01-02"), Some(0));
    assert_eq!(weekdays_between("2024-01-02", "2024-01-12"), Some(8));
}

#[test]
fn a_thousand_tickers_update_in_seconds_without_network() {
    let d = dir("speed");
    let t0 = std::time::Instant::now();
    let (src, _) = fake("yahoo", true, series(260));
    let srcs = vec![src];
    let mut run = Run::default();
    for i in 0..1000 {
        let s = update_ticker(&d, &format!("T{i}"), &srcs, &opt("2024-09-30"), &mut run);
        assert!(matches!(s, Status::Updated { .. }));
    }
    assert!(t0.elapsed().as_secs() < 20, "{:?}", t0.elapsed());
    let _ = std::fs::remove_dir_all(&d);
}

/// A source with multi-symbol requests: `batch_calls` counts `fetch_many`, `single_calls` counts `fetch`.
type BatchCalls = Rc<RefCell<Vec<(usize, Option<String>)>>>;

struct Batch {
    rows: Rc<RefCell<Vec<Row>>>,
    batch_calls: BatchCalls,
    single_calls: Rc<RefCell<usize>>,
}

impl PriceSource for Batch {
    fn name(&self) -> &'static str {
        "alpaca"
    }
    fn adjusts_dividends(&self) -> bool {
        false
    }
    fn detail(&self) -> Option<String> {
        Some("feed=iex adjustment=split".into())
    }
    fn batch_size(&self) -> usize {
        2
    }
    fn fetch(&self, _t: &str, from: Option<&str>, _to: &str) -> Result<Vec<Row>, FetchError> {
        *self.single_calls.borrow_mut() += 1;
        Ok(self.rows.borrow().iter().filter(|r| from.is_none_or(|f| r.date.as_str() >= f)).cloned().collect())
    }
    fn fetch_many(&self, tickers: &[String], from: Option<&str>, to: &str) -> Result<std::collections::HashMap<String, Vec<Row>>, FetchError> {
        self.batch_calls.borrow_mut().push((tickers.len(), from.map(String::from)));
        let mut m = std::collections::HashMap::new();
        for t in tickers {
            m.insert(t.clone(), self.fetch(t, from, to)?);
            *self.single_calls.borrow_mut() -= 1; // the batch is one request; fetch above is only the row filter
        }
        Ok(m)
    }
}

#[test]
fn many_tickers_use_batch_requests_and_keep_the_cache_rules() {
    let d = dir("batch");
    let rows = Rc::new(RefCell::new(series(30)));
    let (batch_calls, single_calls) = (Rc::new(RefCell::new(vec![])), Rc::new(RefCell::new(0usize)));
    let src = Batch { rows: rows.clone(), batch_calls: batch_calls.clone(), single_calls: single_calls.clone() };
    let names: Vec<String> = ["AAA", "BBB", "CCC"].iter().map(|s| s.to_string()).collect();
    let mut run = Run::default();
    let mut statuses = vec![Status::Current; 3];
    update_many(&d, &names, &src, &opt("2024-02-05"), &mut run, |i, s| statuses[i] = s.clone());
    assert!(statuses.iter().all(|s| matches!(s, Status::Updated { full: true, .. })), "{statuses:?}");
    assert_eq!(*batch_calls.borrow(), vec![(2, None), (1, None)], "3 tickers, 2 in a request: 2 requests for the full histories");
    let meta: Meta = serde_json::from_str(&std::fs::read_to_string(meta_path(&d, "BBB")).unwrap()).unwrap();
    assert_eq!((meta.source.as_str(), meta.adjusted.as_str(), meta.detail.as_deref()), ("alpaca", "splits", Some("feed=iex adjustment=split")));
    assert_eq!(history(&d, "CCC").unwrap().len(), 30);

    // The next day: each ticker has a cache of this source: one request from the earliest overlap day of the group.
    batch_calls.borrow_mut().clear();
    rows.borrow_mut().push(row("2024-01-31", 130.0));
    let mut statuses = vec![Status::Current; 3];
    update_many(&d, &names, &src, &opt("2024-02-06"), &mut run, |i, s| statuses[i] = s.clone());
    assert!(statuses.iter().all(|s| matches!(s, Status::Updated { full: false, .. })), "{statuses:?}");
    assert_eq!(batch_calls.borrow().len(), 2);
    assert!(batch_calls.borrow().iter().all(|(_, from)| from.is_some()));
    // A ticker that was updated today is current and is not asked.
    batch_calls.borrow_mut().clear();
    let mut statuses = vec![Status::Failed(String::new()); 3];
    update_many(&d, &names, &src, &Options { forced: false, ..opt("2024-02-06") }, &mut run, |i, s| statuses[i] = s.clone());
    assert!(statuses.iter().all(|s| *s == Status::Current));
    assert!(batch_calls.borrow().is_empty());

    // A split in the history: the overlap differs, and the ticker gets its full history with its own request (the fallback).
    for r in rows.borrow_mut().iter_mut() {
        r.close /= 2.0;
        r.open /= 2.0;
        r.high /= 2.0;
        r.low /= 2.0;
    }
    batch_calls.borrow_mut().clear();
    *single_calls.borrow_mut() = 0;
    let mut statuses = vec![Status::Current; 3];
    update_many(&d, &names, &src, &opt("2024-02-07"), &mut run, |i, s| statuses[i] = s.clone());
    assert!(statuses.iter().all(|s| matches!(s, Status::Updated { full: true, .. })), "{statuses:?}");
    assert_eq!(*single_calls.borrow(), 3, "one full request for each ticker");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn a_batch_of_alpaca_asks_nothing_for_a_clone_of_the_store() {
    let d = crate::market::live_closes::git_folder("batch");
    let src = Batch { rows: Rc::new(RefCell::new(series(10))), batch_calls: Rc::new(RefCell::new(vec![])), single_calls: Rc::new(RefCell::new(0)) };
    let mut statuses = vec![Status::Current; 2];
    update_many(&d, &["AAA".into(), "BBB".into()], &src, &opt("2024-02-05"), &mut Run::default(), |i, s| statuses[i] = s.clone());
    assert!(statuses.iter().all(|s| matches!(s, Status::Failed(e) if e.contains("must not go into the store"))), "{statuses:?}");
    assert!(src.batch_calls.borrow().is_empty() && *src.single_calls.borrow() == 0, "no request");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn a_rate_limited_batch_stops_the_source_and_keeps_the_cache() {
    let d = dir("batch429");
    let src = Batch { rows: Rc::new(RefCell::new(series(10))), batch_calls: Rc::new(RefCell::new(vec![])), single_calls: Rc::new(RefCell::new(0)) };
    let names: Vec<String> = ["AAA", "BBB", "CCC", "DDD"].iter().map(|s| s.to_string()).collect();
    struct Limited(Batch);
    impl PriceSource for Limited {
        fn name(&self) -> &'static str {
            "alpaca"
        }
        fn adjusts_dividends(&self) -> bool {
            false
        }
        fn batch_size(&self) -> usize {
            2
        }
        fn fetch(&self, t: &str, f: Option<&str>, to: &str) -> Result<Vec<Row>, FetchError> {
            self.0.fetch(t, f, to)
        }
        fn fetch_many(&self, _t: &[String], _f: Option<&str>, _to: &str) -> Result<std::collections::HashMap<String, Vec<Row>>, FetchError> {
            Err(FetchError::RateLimited("HTTP 429 for x".into()))
        }
    }
    let mut run = Run::default();
    let mut statuses = vec![Status::Current; 4];
    update_many(&d, &names, &Limited(src), &opt("2024-02-05"), &mut run, |i, s| statuses[i] = s.clone());
    assert!(statuses.iter().all(|s| matches!(s, Status::Failed(m) if m.contains("429"))), "{statuses:?}");
    assert!(run.blocked.contains("alpaca"));
    assert!(history(&d, "AAA").is_none(), "no file was written");
    let _ = std::fs::remove_dir_all(&d);
}
