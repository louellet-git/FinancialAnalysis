//! The tests of `panel.rs`.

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
