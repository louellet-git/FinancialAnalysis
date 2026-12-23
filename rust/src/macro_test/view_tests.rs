//! The tests of `view.rs`.

use super::*;

fn d(s: &str) -> i64 {
    parse_date(s).unwrap()
}

/// Rows as `q1_rows` gives them: year, [RGDP10, CPI10, STOCK10, BOND10, BILL10], release date, bound.
fn row(y: i32, rgdp: f64, cpi: f64, stock: f64, rel: &str, bound: bool) -> Row {
    (y, [Some(rgdp), Some(cpi), Some(stock), Some(4.0), Some(3.0)], rel.into(), bound)
}

fn gsw() -> (Vec<i64>, Vec<f64>) {
    // decimals: 0.0400 on 2019-03-01, 0.0450 on 2020-03-19 and 2020-03-20, 0.0300 on 2021-03-01
    (vec![d("2019-03-01"), d("2020-03-19"), d("2020-03-20"), d("2021-03-01")], vec![0.04, 0.045, 0.045, 0.03])
}

fn base_rows() -> Vec<Row> {
    vec![row(2019, 2.0, 2.3, 6.0, "2019-03-01", false), row(2020, 2.2, 2.0, 6.4, "2020-03-20", false), row(2021, 1.8, 2.1, 7.0, "2021-03-01", false)]
}

#[test]
fn levels_are_erp_over_gsw10_and_growth_sum() {
    let (g, v) = gsw();
    let (l, skipped) = levels(&base_rows(), &g, &v);
    assert_eq!(skipped, 0);
    assert!((l[0].erp_points() - 2.0).abs() < 1e-9); // 6.0 - 4.0
    assert!((l[1].erp_points() - 1.9).abs() < 1e-9); // 6.4 - 4.5
    assert!((l[0].growth_points() - 4.3).abs() < 1e-9);
}

#[test]
fn unit_040_points_is_0040_decimals() {
    let (g, v) = gsw();
    // ERP 2019 = 6.0 - 4.0 = 2.0; ERP 2020 with the same GSW10 would be 2.4: use stock 6.4 and gsw 4.0.
    let mut v2 = v.clone();
    v2[1] = 0.04;
    v2[2] = 0.04;
    let (l, _) = levels(&base_rows(), &g, &v2);
    let r = view_row(&l, d("2019-06-01"), d("2020-04-01"));
    assert_eq!(r.erp_change, Some(0.0040));
    assert_eq!(csv(&[r]).lines().nth(1).unwrap().split(',').nth(2), Some("0.00400000"));
}

#[test]
fn release_date_not_survey_quarter_sets_the_step() {
    let (g, v) = gsw();
    let (l, _) = levels(&base_rows(), &g, &v);
    // The 2020 survey is a Q1 survey, but its release date is 2020-03-20.
    let before = view_row(&l, d("2020-03-06"), d("2020-03-19"));
    assert_eq!((before.source, before.erp_change), (SOURCE_NONE, None));
    let on = view_row(&l, d("2020-03-13"), d("2020-03-20"));
    assert_eq!(on.source, SOURCE_SPF);
    // D1 on the release date: the release is not after D1, so no release window.
    let after = view_row(&l, d("2020-03-20"), d("2020-03-27"));
    assert_eq!(after.source, SOURCE_NONE);
    assert_eq!(survey_at(&l, d("2020-03-19")).unwrap().release, d("2019-03-01"));
    assert_eq!(survey_at(&l, d("2020-03-20")).unwrap().release, d("2020-03-20"));
}

#[test]
fn real_release_file_lines_set_the_date() {
    // The line format of the Board file: year, quarter, deadline, release; "**" is a note mark.
    let m = spf::parse_release_dates("2026 Q1 3/2/26** 3/6/26**\n     Q2   5/15/26   5/22/26\n");
    assert_eq!(m[&(2026, 1)], "2026-03-06");
}

#[test]
fn empty_row_has_source_no_release_and_no_zero() {
    let (g, v) = gsw();
    let (l, _) = levels(&base_rows(), &g, &v);
    let r = view_row(&l, d("2019-06-07"), d("2019-06-14"));
    assert_eq!((r.erp_change, r.growth_change, r.source), (None, None, "no release"));
    assert!(r.growth_parts.is_empty());
    assert_eq!(csv(&[r]).lines().nth(1).unwrap(), "2019-06-14,2019-06-07,,,no release,");
}

#[test]
fn no_survey_at_d1_is_the_empty_row() {
    let (g, v) = gsw();
    let (l, _) = levels(&base_rows(), &g, &v);
    let r = view_row(&l, d("2018-12-01"), d("2019-03-08"));
    assert_eq!((r.source, r.erp_change), (SOURCE_NONE, None));
}

#[test]
fn output_header_and_sources() {
    let (g, v) = gsw();
    let (l, _) = levels(&base_rows(), &g, &v);
    let wins = [(d("2019-06-07"), d("2019-06-14")), (d("2020-03-13"), d("2020-03-20"))];
    let (rows, covered) = build(&l, &wins);
    assert_eq!(covered, 1);
    let t = csv(&rows);
    let mut lines = t.lines();
    assert_eq!(lines.next().unwrap(), "date,d1,erp_change,growth_change,source,growth_parts");
    for line in lines {
        let f: Vec<&str> = line.split(',').collect();
        assert_eq!(f.len(), 6);
        assert!(SOURCES.contains(&f[4]));
    }
    assert_eq!(rows[1].growth_parts, "RGDP10 2.2 + CPI10 2.0");
    assert!((rows[1].growth_change.unwrap() - (4.2 - 4.3) / 100.0).abs() < 1e-12);
    assert!((rows[1].erp_change.unwrap() - (1.9 - 2.0) / 100.0).abs() < 1e-12);
}

/// Poison: change the later surveys (and the later GSW rows) absurdly. No earlier window moves.
#[test]
fn poison_later_survey_moves_no_earlier_window() {
    let (g, v) = gsw();
    let wins = [(d("2018-06-01"), d("2018-12-01")), (d("2019-02-22"), d("2019-03-01")), (d("2019-06-07"), d("2020-03-13")), (d("2020-03-13"), d("2020-03-20"))];
    let (l0, _) = levels(&base_rows(), &g, &v);
    let mut rows = base_rows();
    rows[2] = row(2021, 99.0, -50.0, 1234.0, "2021-03-01", false);
    let mut v2 = v.clone();
    v2[3] = 9.99;
    let (l1, _) = levels(&rows, &g, &v2);
    for &(a, b) in &wins {
        assert_eq!(view_row(&l0, a, b), view_row(&l1, a, b), "window {a} {b}");
    }
    // A window that holds the poisoned release does move.
    assert_ne!(view_row(&l0, d("2020-06-01"), d("2021-03-05")), view_row(&l1, d("2020-06-01"), d("2021-03-05")));
}

/// Truncation: cut the survey rows and the GSW rows after the 2020 release. Each window up to it is the same row.
#[test]
fn truncation_after_a_survey_gives_the_same_rows() {
    let (g, v) = gsw();
    let (full, _) = levels(&base_rows(), &g, &v);
    let cut = d("2020-03-20");
    let rows: Vec<Row> = base_rows().into_iter().filter(|r| d(&r.2) <= cut).collect();
    let n = g.iter().filter(|&&x| x <= cut).count();
    let (short, _) = levels(&rows, &g[..n], &v[..n]);
    let wins = [(d("2018-06-01"), d("2019-03-01")), (d("2019-03-01"), d("2019-09-01")), (d("2019-09-01"), d("2020-03-20")), (d("2020-03-13"), d("2020-03-20"))];
    for &(a, b) in &wins {
        assert_eq!(view_row(&full, a, b), view_row(&short, a, b));
    }
}

#[test]
fn a_bound_release_or_missing_value_is_left_out() {
    let (g, v) = gsw();
    let mut rows = base_rows();
    rows[1] = row(2020, 2.2, 2.0, 6.4, "2020-03-31", true);
    rows[2].1[2] = None;
    let (l, skipped) = levels(&rows, &g, &v);
    assert_eq!((l.len(), skipped), (1, 2));
}

#[test]
fn gsw_takes_the_last_row_on_or_before_the_release() {
    let (g, v) = gsw();
    assert_eq!(gsw_last(&g, &v, d("2020-03-19")), Some((d("2020-03-19"), 0.045)));
    assert_eq!(gsw_last(&g, &v, d("2020-03-25")), Some((d("2020-03-20"), 0.045)));
    assert_eq!(gsw_last(&g, &v, d("2019-02-28")), None);
}

#[test]
fn levels_never_take_a_gsw_row_after_the_release() {
    // Release 2020-03-20. A row after the release (0.099 on 2020-03-23) must never be used.
    let rows = vec![row(2020, 2.2, 2.0, 6.4, "2020-03-20", false)];
    // A poison row one day after the release (2020-03-21) tests a 1-day look-ahead.
    let (g, v) = (vec![d("2020-03-19"), d("2020-03-20"), d("2020-03-21"), d("2020-03-23")], vec![0.040, 0.045, 0.077, 0.099]);
    let (l, _) = levels(&rows, &g, &v);
    assert!((l[0].gsw10_points - 4.5).abs() < 1e-9);
    assert_eq!(l[0].gsw_gap_days, 0);
    // No row on the release day: the row of the day before, never a later one (1 day or 3 days after).
    let (g, v) = (vec![d("2020-03-19"), d("2020-03-21"), d("2020-03-23")], vec![0.040, 0.077, 0.099]);
    let (l, _) = levels(&rows, &g, &v);
    assert!((l[0].gsw10_points - 4.0).abs() < 1e-9);
    assert_eq!(l[0].gsw_gap_days, 1);
    // A poisoned GSW row after a release and before the next one moves no window.
    let (g0, v0) = gsw();
    let wins = [(d("2019-06-07"), d("2020-04-01")), (d("2020-04-01"), d("2020-12-31"))];
    let (base, _) = build(&levels(&base_rows(), &g0, &v0).0, &wins);
    let mut g1 = g0.clone();
    let mut v1 = v0.clone();
    let at = g1.partition_point(|&x| x < d("2019-03-04"));
    g1.insert(at, d("2019-03-04"));
    v1.insert(at, 9.99);
    let (poisoned, _) = build(&levels(&base_rows(), &g1, &v1).0, &wins);
    assert_eq!(csv(&base), csv(&poisoned));
}

#[test]
fn summary_and_gap_lines() {
    assert_eq!(summary_line(2, 1, 2, 0), "fa: windows 2 | covered 1 | surveys used 2 | surveys left out 0");
    let (g, v) = gsw();
    let (l, _) = levels(&base_rows(), &g, &v);
    assert_eq!(gap_line(&l[1]), "fa: survey 2020-03-20 GSW10 gap 0 days");
}

#[test]
fn windows_file_parses_with_a_header() {
    let w = parse_windows("d1,date\n2019-01-04,2019-01-11\n").unwrap();
    assert_eq!(w, vec![(d("2019-01-04"), d("2019-01-11"))]);
    assert!(parse_windows("2019-01-11,2019-01-04\n").is_err());
    assert!(parse_windows("d1,date\n").is_err());
}

#[test]
fn windows_file_rejects_a_bad_first_line_and_extra_fields() {
    // A first line with one bad date is an error, not a skipped header.
    let e = parse_windows("2019-01-04,2019-1-11x\n2019-01-11,2019-01-18\n").unwrap_err();
    assert!(e.contains("line 1: bad date"), "{e}");
    // A header after a blank line is still a header.
    let w = parse_windows("\n\nd1,date\n2019-01-04,2019-01-11\n").unwrap();
    assert_eq!(w, vec![(d("2019-01-04"), d("2019-01-11"))]);
    // A header that is not the first non-empty line is an error.
    assert!(parse_windows("2019-01-04,2019-01-11\nd1,date\n").is_err());
    // Exactly two fields.
    let e = parse_windows("2019-01-04,2019-01-11,x\n").unwrap_err();
    assert!(e.contains("two fields"), "{e}");
}

#[test]
fn gsw_gap_ten_days_is_kept_eleven_is_left_out() {
    // Release 2020-03-20; GSW rows on 2020-03-10 (gap 10) and 2020-03-09 (gap 11).
    let rows = vec![row(2020, 2.2, 2.0, 6.4, "2020-03-20", false)];
    let (l, skipped) = levels(&rows, &[d("2020-03-10")], &[0.04]);
    assert_eq!((l.len(), skipped, l[0].gsw_gap_days), (1, 0, 10));
    let (l, skipped) = levels(&rows, &[d("2020-03-09")], &[0.04]);
    assert_eq!((l.len(), skipped), (0, 1));
}

#[test]
fn a_left_out_survey_lets_the_older_survey_fill_its_place() {
    let rows = base_rows();
    // The 2020 survey has no GSW row within 10 days; 2019 and 2021 do.
    let (g, v) = (vec![d("2019-03-01"), d("2021-03-01")], vec![0.04, 0.03]);
    let (l, skipped) = levels(&rows, &g, &v);
    assert_eq!((l.len(), skipped), (2, 1));
    assert_eq!(survey_at(&l, d("2020-12-31")).unwrap().release, d("2019-03-01"));
}

fn xlsx_fixture() -> Vec<u8> {
    use rust_xlsxwriter::Workbook;
    let mut wb = Workbook::new();
    let data: [(&str, [f64; 2]); 5] =
        [("RGDP10", [2.0, 2.2]), ("CPI10", [2.3, 2.0]), ("STOCK10", [6.0, 6.4]), ("BOND10", [4.0, 4.0]), ("BILL10", [3.0, 3.0])];
    for (name, v) in data {
        let ws = wb.add_worksheet();
        ws.set_name(name).unwrap();
        ws.write_string(0, 0, "YEAR").unwrap();
        ws.write_string(0, 1, "QUARTER").unwrap();
        ws.write_string(0, 2, "VALUE").unwrap();
        for (i, (y, x)) in [(2019.0, v[0]), (2020.0, v[1])].into_iter().enumerate() {
            ws.write_number(i as u32 + 1, 0, y).unwrap();
            ws.write_number(i as u32 + 1, 1, 1.0).unwrap();
            ws.write_number(i as u32 + 1, 2, x).unwrap();
        }
    }
    wb.save_to_buffer().unwrap()
}

fn gsw_csv() -> String {
    let mut h = vec!["Date".to_string()];
    h.extend(["BETA0", "BETA1", "BETA2", "BETA3", "TAU1", "TAU2"].map(String::from));
    for n in [1, 4, 9] {
        h.push(format!("SVEN1F{n:02}"));
    }
    for p in ["SVENF", "SVENPY", "SVENY"] {
        for n in 1..=30 {
            h.push(format!("{p}{n:02}"));
        }
    }
    let mut t = format!("Zero-coupon yield,Continuously Compounded,SVENYXX\n\n{}\n", h.join(","));
    for (day, y10) in [("2019-03-01", "4.0"), ("2020-03-20", "4.5")] {
        let f: Vec<String> = h.iter().map(|c| if c == "Date" { day.into() } else if c == "SVENY10" { y10.into() } else { "1.0".into() }).collect();
        t += &(f.join(",") + "\n");
    }
    t
}

/// The reader path of `command()`: synthetic xlsx, release dates and GSW in a temp dir; fixed answer.
#[test]
fn command_reads_the_cache_and_writes_the_rows() {
    let tmp = TempCache::new("full");
    let root = &tmp.0;
    let out = root.join("out.csv");
    let args = tmp.args(&["--out", out.to_str().unwrap()]);
    assert_eq!(command(root, &args).unwrap(), 0);
    let text = std::fs::read_to_string(&out).unwrap();
    // ERP 2019 = 6.0 - 4.0 = 2.0; ERP 2020 = 6.4 - 4.5 = 1.9; growth 4.3 to 4.2.
    let want = "date,d1,erp_change,growth_change,source,growth_parts\n2019-06-14,2019-06-07,,,no release,\n2020-04-01,2019-06-07,-0.00100000,-0.00100000,spf,RGDP10 2.2 + CPI10 2.0\n";
    assert_eq!(text, want);
}

/// A unique temp dir with the synthetic cache; it is removed on drop, also when a test fails.
struct TempCache(PathBuf);

impl TempCache {
    fn new(tag: &str) -> TempCache {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static N: AtomicUsize = AtomicUsize::new(0);
        let root = std::env::temp_dir().join(format!("fa_view_test_{}_{}_{}", std::process::id(), tag, N.fetch_add(1, Ordering::SeqCst)));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("macro/spf")).unwrap();
        std::fs::create_dir_all(root.join("rates")).unwrap();
        let t = TempCache(root);
        let r = &t.0;
        std::fs::write(r.join("macro/spf/medianLevel_2026-11-21.xlsx"), xlsx_fixture()).unwrap();
        std::fs::write(r.join("macro/spf/spf-release-dates_2026-11-21.txt"), "2019 Q1 2/22/19 3/1/19\n2020 Q1 3/2/20 3/20/20\n").unwrap();
        std::fs::write(r.join("rates/gsw_feds200628.csv"), gsw_csv()).unwrap();
        std::fs::write(r.join("w.csv"), "d1,date\n2019-06-07,2019-06-14\n2019-06-07,2020-04-01\n").unwrap();
        t
    }
    /// `--cache DIR --windows DIR/w.csv` plus the extra arguments.
    fn args(&self, extra: &[&str]) -> Vec<String> {
        let mut a = vec!["--cache".to_string(), self.0.to_str().unwrap().to_string(), "--windows".to_string(), self.0.join("w.csv").to_str().unwrap().to_string()];
        a.extend(extra.iter().map(|s| s.to_string()));
        a
    }
}

impl Drop for TempCache {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn strs(a: &[&str]) -> Vec<String> {
    a.iter().map(|s| s.to_string()).collect()
}

#[test]
fn empty_inputs_give_no_level_and_the_empty_row() {
    let (l, skipped) = levels(&[], &[], &[]);
    assert_eq!((l.len(), skipped), (0, 0));
    let r = view_row(&[], d("2019-06-07"), d("2019-06-14"));
    assert_eq!((r.erp_change, r.growth_change, r.source), (None, None, SOURCE_NONE));
    assert!(r.growth_parts.is_empty());
}

#[test]
fn a_window_over_three_releases_uses_the_survey_at_d2_and_the_one_at_d1() {
    let (g, v) = gsw();
    let (l, _) = levels(&base_rows(), &g, &v);
    // D1 2019-06-07 -> survey 2019 (ERP 6.0-4.0 = 2.0, growth 2.0+2.3 = 4.3).
    // D2 2021-04-01 -> survey 2021 (ERP 7.0-3.0 = 4.0, growth 1.8+2.1 = 3.9), not the 2020 one.
    let r = view_row(&l, d("2019-06-07"), d("2021-04-01"));
    assert_eq!(r.source, SOURCE_SPF);
    assert!((r.erp_change.unwrap() - 0.02).abs() < 1e-12); // +2.0 points
    assert!((r.growth_change.unwrap() + 0.004).abs() < 1e-12); // -0.4 points
    assert_eq!(r.growth_parts, "RGDP10 1.8 + CPI10 2.1");
}

#[test]
fn windows_file_crlf_equals_lf() {
    let lf = parse_windows("d1,date\n2019-01-04,2019-01-11\n2019-01-11,2019-01-18\n").unwrap();
    let crlf = parse_windows("d1,date\r\n2019-01-04,2019-01-11\r\n2019-01-11,2019-01-18\r\n").unwrap();
    assert_eq!(lf, crlf);
    assert_eq!(lf.len(), 2);
}

#[test]
fn windows_file_error_texts() {
    let e = parse_windows("2019-01-04\n").unwrap_err();
    assert_eq!(e, "windows line 1: want d1,date (two fields)");
    let e = parse_windows("2019-01-04,2019-01-04\n").unwrap_err();
    assert!(e.contains("line 1") && e.contains("d1 must be before date"), "{e}");
    let e = parse_windows("2019-01-04,2019-01-11\n2019-01-11,2019-13-45\n").unwrap_err();
    assert_eq!(e, "windows line 2: bad date");
}

#[test]
fn command_errors_and_help() {
    let t = TempCache::new("err");
    let root = &t.0;
    // A missing windows file and a missing GSW file: the text says that nothing is downloaded.
    let mut a = t.args(&[]);
    a[3] = root.join("none.csv").to_str().unwrap().to_string();
    match command(root, &a) {
        Err(CmdError::Data(m)) => assert!(m.contains("downloads nothing"), "{m}"),
        x => panic!("{x:?}"),
    }
    std::fs::remove_file(root.join("rates/gsw_feds200628.csv")).unwrap();
    match command(root, &t.args(&[])) {
        Err(CmdError::Data(m)) => assert!(m.contains("downloads nothing"), "{m}"),
        x => panic!("{x:?}"),
    }
    // No release-dates file: an error that names the file kind.
    std::fs::remove_file(root.join("macro/spf/spf-release-dates_2026-11-21.txt")).unwrap();
    match command(root, &t.args(&[])) {
        Err(CmdError::Data(m)) => assert!(m.contains("no spf-release-dates_*.txt"), "{m}"),
        x => panic!("{x:?}"),
    }
    // No medianLevel file.
    std::fs::remove_file(root.join("macro/spf/medianLevel_2026-11-21.xlsx")).unwrap();
    match command(root, &t.args(&[])) {
        Err(CmdError::Data(m)) => assert!(m.contains("no medianLevel_*.xlsx"), "{m}"),
        x => panic!("{x:?}"),
    }
    // Usage errors.
    assert_eq!(command(root, &strs(&["--cache"])), Err(CmdError::Usage("--cache needs a value".into())));
    assert_eq!(command(root, &strs(&["--bogus"])), Err(CmdError::Usage("unknown flag '--bogus'".into())));
    assert_eq!(command(root, &strs(&["--help"])), Ok(0));
}

#[test]
fn command_writes_to_stdout_without_out() {
    let t = TempCache::new("stdout");
    assert_eq!(command(&t.0, &t.args(&[])).unwrap(), 0);
}

#[test]
fn levels_skip_unparsable_date_missing_gsw_and_missing_values() {
    let (g, v) = gsw();
    // A release string that is not a date.
    let (l, s) = levels(&[row(2019, 2.0, 2.3, 6.0, "soon", false)], &g, &v);
    assert_eq!((l.len(), s), (0, 1));
    // No GSW row at all.
    let (l, s) = levels(&base_rows()[..1], &[], &[]);
    assert_eq!((l.len(), s), (0, 1));
    // Missing RGDP10, then missing CPI10.
    let mut r = base_rows();
    r[0].1[0] = None;
    let (l, s) = levels(&r[..1], &g, &v);
    assert_eq!((l.len(), s), (0, 1));
    let mut r = base_rows();
    r[0].1[1] = None;
    let (l, s) = levels(&r[..1], &g, &v);
    assert_eq!((l.len(), s), (0, 1));
}
