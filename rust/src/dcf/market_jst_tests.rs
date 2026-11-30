//! Tests of the JST reader and predictors. All values are invented; the column names are the real ones (design section 2).
//! The "growth fixture": eq_capgain 0.0404, eq_div_rtn 0.04, eq_tr 0.0804, bill 0.03, cpi 100 x 1.02^(y - 1900), ltrate
//! (5 + 0.1 (y - 1900)) percent. Real price index grows 2% a year, so the dividend DCF has a closed form (see the tests).
use super::*;

fn rec(tr: f64, cg: f64, dv: f64, bill: f64, lt: f64, cpi: f64) -> Rec {
    Rec { eq_tr: Some(tr), eq_capgain: Some(cg), eq_div_rtn: Some(dv), bill_rate: Some(bill), ltrate: Some(lt), cpi: Some(cpi) }
}

/// Years `first..=last` of the growth fixture, in decimals (after `to_decimals`). The CPI starts at `cpi_from`.
fn growth(first: i32, last: i32, cpi_from: i32) -> BTreeMap<i32, Rec> {
    (first..=last)
        .map(|y| {
            let mut r = rec(0.0804, 0.0404, 0.04, 0.03, (5.0 + 0.1 * (y - 1900) as f64) / 100.0, 100.0 * 1.02f64.powi(y - 1900));
            if y < cpi_from {
                r.cpi = None;
            }
            (y, r)
        })
        .collect()
}

fn near(a: f64, b: f64, tol: f64) {
    assert!((a - b).abs() <= tol, "{a} vs {b}");
}

// ---- R-0 -----------------------------------------------------------------

fn country_with_fails(n: i32, fails: i32, gap: f64) -> BTreeMap<i32, Rec> {
    (0..n)
        .map(|k| {
            let mut r = rec(0.10, 0.06, 0.04, 0.02, 4.0, 100.0 + k as f64);
            if k < fails {
                r.eq_tr = Some(0.10 + gap);
            }
            (1900 + k, r)
        })
        .collect()
}

#[test]
fn r0_convention_check_counts_and_the_five_percent_rule() {
    let mut j = Jst::new();
    j.insert("A".into(), country_with_fails(20, 0, 0.0));
    j.insert("B".into(), country_with_fails(20, 2, 0.0006)); // 2 of 20 = 10%: out
    j.insert("C".into(), country_with_fails(20, 1, 0.0006)); // 1 of 20 = 5%, not more: in
    j.insert("D".into(), country_with_fails(20, 20, 0.0004)); // gap 0.0004 is inside the tolerance: in
    let mut with_gap = country_with_fails(10, 0, 0.0);
    with_gap.get_mut(&1900).unwrap().eq_capgain = None; // a year without capgain is not checked
    j.insert("E".into(), with_gap);
    let c = convention_check(&j).unwrap();
    let row = |n: &str| c.rows.iter().find(|r| r.country == n).unwrap().clone();
    assert_eq!((row("A").checked, row("A").failed, row("A").out), (20, 0, false));
    assert_eq!((row("B").checked, row("B").failed, row("B").out), (20, 2, true));
    assert_eq!((row("C").checked, row("C").failed, row("C").out), (20, 1, false));
    assert_eq!((row("D").checked, row("D").failed, row("D").out), (20, 0, false));
    assert_eq!((row("E").checked, row("E").failed, row("E").out), (9, 0, false));
    assert_eq!(c.bill_scale, 1.0);
    near(c.median_abs_bill, 0.02, 1e-15);
}

#[test]
fn r0_unit_check_percent_bill_rate_is_divided_by_100_and_percent_eq_tr_is_an_error() {
    let mut j = Jst::new();
    let mut a = country_with_fails(10, 0, 0.0);
    for r in a.values_mut() {
        r.bill_rate = Some(2.5); // percent
    }
    j.insert("A".into(), a);
    let c = convention_check(&j).unwrap();
    assert_eq!(c.bill_scale, 0.01);
    to_decimals(&mut j, c.bill_scale);
    let r = j["A"][&1900];
    near(r.bill_rate.unwrap(), 0.025, 1e-15);
    near(r.ltrate.unwrap(), 0.04, 1e-15); // 4.0 percent, divided by 100 in all cases
    // eq_tr in percent: the check stops
    let mut k = Jst::new();
    let mut b = country_with_fails(10, 0, 0.0);
    for r in b.values_mut() {
        r.eq_tr = Some(10.0);
    }
    k.insert("B".into(), b);
    assert!(convention_check(&k).unwrap_err().0.contains("eq_tr is not in decimals"));
}

// ---- the reader ----------------------------------------------------------

const CSV: &str = "country,year,eq_tr,eq_capgain,eq_div_rtn,bill_rate,ltrate,cpi,extra\n\
Australia,1900,0.10,0.06,0.04,0.02,4.5,100,x\n\
Australia,1901,0.11,0.07,0.04,0.02,NA,101,x\n\
UK,1900,0.05,,0.03,0.01,3.5,50,x\n";

fn check_fixture(j: &Jst) {
    assert_eq!(j.len(), 2);
    let a = &j["Australia"];
    assert_eq!(a[&1900], Rec { eq_tr: Some(0.10), eq_capgain: Some(0.06), eq_div_rtn: Some(0.04), bill_rate: Some(0.02), ltrate: Some(4.5), cpi: Some(100.0) });
    assert_eq!(a[&1901].ltrate, None);
    assert_eq!(j["UK"][&1900].eq_capgain, None);
    assert_eq!(j["UK"][&1900].cpi, Some(50.0));
}

#[test]
fn csv_reader_reads_the_real_column_names_and_missing_cells() {
    check_fixture(&read_csv(CSV, "f.csv").unwrap());
    assert!(read_csv("country,year,eq_tr\nA,1900,0.1\n", "f.csv").unwrap_err().0.contains("no column 'eq_capgain'"));
    assert!(read_csv("country,year,eq_tr,eq_capgain,eq_div_rtn,bill_rate,ltrate,cpi\nA,1900,zz,,,,,\n", "f.csv").unwrap_err().0.contains("'zz' is not a number"));
    let dup = "country,year,eq_tr,eq_capgain,eq_div_rtn,bill_rate,ltrate,cpi\nA,1900,,,,,,\nA,1900,,,,,,\n";
    assert!(read_csv(dup, "f.csv").unwrap_err().0.contains("twice"));
}

/// An xlsx with 30 columns (the used ones after 28 other columns, so that a two-letter column reference is read), text and
/// number cells, and empty cells.
fn xlsx_fixture() -> Vec<u8> {
    use rust_xlsxwriter::Workbook;
    let mut wb = Workbook::new();
    let ws = wb.add_worksheet();
    ws.set_name("Data").unwrap();
    // columns 0..=25 unused, then the names: AA = 26 .. AH = 33
    for c in 0..26u16 {
        ws.write_string(0, c, format!("pad{c}")).unwrap();
    }
    for (k, name) in COLUMNS.iter().enumerate() {
        ws.write_string(0, 26 + k as u16, *name).unwrap();
    }
    let rows: [(&str, f64, [Option<f64>; 6]); 3] = [
        ("Australia", 1900.0, [Some(0.10), Some(0.06), Some(0.04), Some(0.02), Some(4.5), Some(100.0)]),
        ("Australia", 1901.0, [Some(0.11), Some(0.07), Some(0.04), Some(0.02), None, Some(101.0)]),
        ("UK", 1900.0, [Some(0.05), None, Some(0.03), Some(0.01), Some(3.5), Some(50.0)]),
    ];
    for (i, (c, y, v)) in rows.iter().enumerate() {
        let r = i as u32 + 1;
        ws.write_number(r, 5, 999.0).unwrap(); // a pad cell with a number
        ws.write_string(r, 26, *c).unwrap();
        ws.write_number(r, 27, *y).unwrap();
        for (k, x) in v.iter().enumerate() {
            if let Some(x) = x {
                ws.write_number(r, 28 + k as u16, *x).unwrap();
            }
        }
    }
    // a second sheet that must not be read
    let ws2 = wb.add_worksheet();
    ws2.set_name("Documentation").unwrap();
    ws2.write_string(0, 0, "nothing").unwrap();
    wb.save_to_buffer().unwrap()
}

#[test]
fn xlsx_reader_reads_the_first_sheet_with_two_letter_columns_and_empty_cells() {
    let b = xlsx_fixture();
    check_fixture(&read_xlsx(&b, None, "f.xlsx").unwrap().0);
    let (j, st) = read_xlsx(&b, Some("Data"), "f.xlsx").unwrap();
    check_fixture(&j);
    // 3 rows: 21 numbers in used columns + 3 pad numbers; 3 + 26 + 8 header and country strings (shared strings counted by cell)
    assert_eq!((st.error_cells, st.bool_cells, st.no_ref_cells), (0, 0, 0));
    assert_eq!(st.numeric_cells, 3 + 3 + 3 * 6 - 2);
    assert_eq!(st.text_cells, 26 + 8 + 3);
    assert!(read_xlsx(&b, Some("Documentation"), "f.xlsx").unwrap_err().0.contains("no column"));
    assert_eq!(col_number("A1"), Some(0));
    assert_eq!(col_number("Z9"), Some(25));
    assert_eq!(col_number("AA1"), Some(26));
    assert_eq!(col_number("AB12"), Some(27));
}

// ---- R-1: segments and the price index ------------------------------------

#[test]
fn r1_segments_price_index_and_dividend() {
    // capgain 1900: 0.5 (not used: the base year), 1901: 0.10, 1902: 0.20, 1903: -0.50, 1904 missing, 1905 .. 1907: 0.10
    let cg = [(1900, Some(0.5)), (1901, Some(0.10)), (1902, Some(0.20)), (1903, Some(-0.50)), (1904, None), (1905, Some(0.10)), (1906, Some(0.10)), (1907, Some(0.10))];
    let m: BTreeMap<i32, Rec> = cg.iter().map(|(y, c)| (*y, Rec { eq_capgain: *c, eq_div_rtn: Some(0.05), cpi: Some(100.0), ..Default::default() })).collect();
    let c = Ctry::new("X", &m);
    assert_eq!(c.segment(1900), Some(0));
    assert_eq!(c.segment(1903), Some(0));
    assert_eq!(c.segment(1904), None);
    assert_eq!(c.segment(1905), Some(1));
    near(c.price_index(1900).unwrap(), 1.0, 0.0);
    near(c.price_index(1901).unwrap(), 1.10, 1e-15);
    near(c.price_index(1902).unwrap(), 1.32, 1e-15);
    near(c.price_index(1903).unwrap(), 0.66, 1e-15);
    assert_eq!(c.price_index(1904), None);
    near(c.price_index(1905).unwrap(), 1.0, 0.0); // a new base
    near(c.price_index(1906).unwrap(), 1.10, 1e-15);
    // D_Y = eq_div_rtn_Y x P_(Y-1); none at the first year of a segment
    assert_eq!(c.dividend(1900), None);
    near(c.dividend(1901).unwrap(), 0.05, 1e-15);
    near(c.dividend(1902).unwrap(), 0.055, 1e-15);
    near(c.dividend(1903).unwrap(), 0.066, 1e-15);
    assert_eq!(c.dividend(1905), None);
    near(c.dividend(1906).unwrap(), 0.05, 1e-15); // base of the new segment, not of the old one
    near(c.dividend(1907).unwrap(), 0.055, 1e-15);
}

#[test]
fn r1_a_growth_window_does_not_cross_a_segment_break() {
    let mut m = growth(1900, 1940, 1900);
    m.get_mut(&1915).unwrap().eq_capgain = None; // break in 1915
    let c = Ctry::new("X", &m);
    // 1921 needs P_1920, D_1919 and D_1910: D_1910 is in the first segment, P_1920 in the second
    assert!(c.inputs(1921, 1).is_none());
    // 1929: p = 1928, k = 1927, j = 1917: all in the second segment (base 1916; its first year has no D)
    assert!(c.inputs(1929, 1).is_some());
    assert!(c.inputs(1928, 1).is_none()); // j = 1916 is the base year: no D
}

// ---- R-2 / R-3: timing and the engine premium -------------------------------

#[test]
fn r2_inputs_of_both_timing_variants_and_p1_by_hand() {
    let c = Ctry::new("X", &growth(1900, 1940, 1900));
    // primary, Y = 1921: P_1920, ltrate_1920 (7.0 percent), D up to 1919, cpi_1919 and cpi_1909
    let a = c.inputs(1921, 1).unwrap();
    // the CPI index starts at 100, so each real value carries the factor 1/100
    near(a.price_real, 1.02f64.powi(20) / 100.0, 1e-14);
    near(a.d_real, 0.04 * 1.02f64.powi(17) / 100.0, 1e-14);
    near(a.g0, 0.02, 1e-12);
    near(a.rr, 0.07 - 0.02, 1e-12);
    assert!(a.positive);
    assert_eq!(a.p1, None); // 19 years of D (1901 to 1919): P1 needs 20
    // sensitivity, Y = 1921: P_1921, ltrate_1921 (7.1 percent), D up to 1920, cpi_1920 and cpi_1910
    let b = c.inputs(1921, 0).unwrap();
    near(b.price_real, 1.02f64.powi(21) / 100.0, 1e-14);
    near(b.d_real, 0.04 * 1.02f64.powi(18) / 100.0, 1e-14);
    near(b.rr, 0.071 - 0.02, 1e-12);
    near(b.p1.unwrap(), 0.04 / 1.02f64.powi(3) + 0.02 - 0.051, 1e-12); // 20 years of D (1901 to 1920)
    near(b.p1.unwrap(), 0.0066928934, 1e-9);
    // primary at Y = 1922: P1 = 0.04 / 1.02^3 + g - rr with g = 0.02, rr = 0.071 - 0.02
    let d = c.inputs(1922, 1).unwrap();
    near(d.p1.unwrap(), 0.0066928934, 1e-9);
}

#[test]
fn r3_engine_premium_equals_the_hand_value() {
    // g0 = L = 2%: V = d0 (1 + L) / (r - L), so erp = L + d0 (1 + L) / P - rr = 0.02 + 0.04 / 1.0404 - 0.05
    let c = Ctry::new("X", &growth(1900, 1940, 1900));
    let i = c.inputs(1921, 1).unwrap();
    let hand = 0.02 + 0.04 / 1.0404 - 0.05;
    near(hand, 0.008446751249519407, 1e-15);
    near(premium(&i, ENGINE).unwrap(), hand, 1e-9);
    near(premium(&i, Kind::Gordon).unwrap(), hand, 1e-12); // erp_gordon is the same here: g0 = L
    // the premium is the root: V at the root equals the real price
    let v = crate::dcf::market::value(i.d_real, i.g0, L_REAL, N_FADE, i.rr + premium(&i, ENGINE).unwrap());
    near(v, i.price_real, 1e-9);
}

#[test]
fn r3_dropped_pairs_have_a_reason_and_a_count() {
    // no dividend: eq_div_rtn 0 gives D = 0
    let m: BTreeMap<i32, Rec> = growth(1900, 1940, 1900).into_iter().map(|(y, mut r)| {
        r.eq_div_rtn = Some(0.0);
        (y, r)
    }).collect();
    let c = Ctry::new("Z", &m);
    let es = entries(&c, 1912, 1930, 1, true);
    let covered = es.iter().filter(|e| e.covered()).count();
    assert_eq!(covered, 18); // Y = 1913 .. 1930
    assert_eq!(super::super::market_jst_score::drop_counts(&es, ENGINE), vec![("no_dividend", 18)]);
    // a price near zero: no root (the value at the highest premium is above the price)
    let low: BTreeMap<i32, Rec> = growth(1900, 1940, 1900).into_iter().map(|(y, mut r)| {
        r.eq_capgain = Some(-0.99);
        (y, r)
    }).collect();
    let c = Ctry::new("Z", &low);
    let es = entries(&c, 1912, 1930, 1, true);
    assert_eq!(super::super::market_jst_score::drop_counts(&es, ENGINE), vec![("no_root_high", 18)]);
}

// ---- R-4: the outcome ------------------------------------------------------

#[test]
fn r4_outcome_equals_the_hand_value() {
    // RT = 1.0804 / 1.02 - 1, RB = 1.03 / 1.02 - 1, X = 0.0504 / 1.02
    let c = Ctry::new("X", &growth(1900, 1940, 1900));
    near(c.outcome(1921).unwrap(), 0.0504 / 1.02, 1e-12);
    near(c.outcome(1921).unwrap(), 0.04941176470588235, 1e-12);
}

#[test]
fn r4_outcome_needs_each_year_and_may_cross_a_segment_break() {
    let mut m = growth(1900, 1935, 1900);
    m.get_mut(&1920).unwrap().eq_capgain = None; // a segment break: the outcome does not use levels
    let c = Ctry::new("X", &m);
    assert!(c.outcome(1915).is_some());
    let mut m2 = m.clone();
    m2.get_mut(&1922).unwrap().bill_rate = None;
    assert!(Ctry::new("X", &m2).outcome(1915).is_none()); // window 1916..1925 has the gap
    assert!(Ctry::new("X", &m2).outcome(1925).is_some()); // window 1926..1935
    let mut m3 = m.clone();
    m3.get_mut(&1924).unwrap().cpi = None;
    assert!(Ctry::new("X", &m3).outcome(1915).is_none());
    let mut m4 = m.clone();
    m4.get_mut(&1918).unwrap().eq_tr = None;
    assert!(Ctry::new("X", &m4).outcome(1915).is_none());
    assert!(c.outcome(1926).is_none()); // needs 1936
}

// ---- R-5: entry -------------------------------------------------------------

#[test]
fn r5_first_index_year_is_the_later_of_the_two_rules() {
    // first capgain 1900: first year of D 1901; D + 12 = 1913 (record R0 item 1: 10 steps); cpi from 1900: 1900 + 12 = 1912
    let c = Ctry::new("X", &growth(1900, 1940, 1900));
    assert_eq!(c.first_index_year(1), Some(1913));
    assert_eq!(c.first_index_year(0), Some(1912));
    // cpi from 1905: 1905 + 12 = 1917
    let c = Ctry::new("X", &growth(1900, 1940, 1905));
    assert_eq!(c.first_index_year(1), Some(1917));
    // the first index year is where the inputs start to exist
    let c0 = Ctry::new("X", &growth(1900, 1940, 1900));
    assert!(c0.inputs(1912, 1).is_none());
    assert!(c0.inputs(1913, 1).is_some());
    assert!(c0.inputs(1911, 0).is_none());
    assert!(c0.inputs(1912, 0).is_some());
    let c5 = Ctry::new("X", &growth(1900, 1940, 1905));
    assert!(c5.inputs(1916, 1).is_none());
    assert!(c5.inputs(1917, 1).is_some());
}

#[test]
fn r5_no_fill_a_missing_input_gives_no_pair() {
    let mut m = growth(1900, 1940, 1900);
    m.get_mut(&1920).unwrap().ltrate = None; // ltrate_(Y-1) for Y = 1921
    let c = Ctry::new("X", &m);
    assert!(c.inputs(1921, 1).is_none());
    assert!(c.inputs(1922, 1).is_some());
    let mut m = growth(1900, 1940, 1900);
    m.get_mut(&1909).unwrap().cpi = None; // cpi_(Y-12) for Y = 1921
    assert!(Ctry::new("X", &m).inputs(1921, 1).is_none());
    let mut m = growth(1900, 1940, 1900);
    m.get_mut(&1919).unwrap().eq_div_rtn = None; // D_(Y-2)
    assert!(Ctry::new("X", &m).inputs(1921, 1).is_none());
    // a dividend in the middle of the window is not an input of the engine
    let mut m = growth(1900, 1940, 1900);
    m.get_mut(&1915).unwrap().eq_div_rtn = None;
    assert!(Ctry::new("X", &m).inputs(1921, 1).is_some());
}

// ---- R-7: exclusions --------------------------------------------------------

#[test]
fn r7_a_pair_that_touches_a_span_is_removed() {
    // lag 1: predictor years from Y - 12, outcome years to Y + 10
    assert!(!excluded("Germany", 1903, 1)); // 1891 .. 1913
    assert!(excluded("Germany", 1904, 1)); // 1892 .. 1914
    assert!(!excluded("Japan", 1930, 1));
    assert!(excluded("Japan", 1931, 1)); // 1919 .. 1941
    assert!(excluded("Japan", 1961, 1)); // 1949 .. 1971
    assert!(!excluded("Japan", 1962, 1));
    // lag 0: predictor years from Y - 11
    assert!(excluded("Japan", 1960, 0)); // 1949 .. 1970
    assert!(!excluded("Japan", 1961, 0)); // 1950 .. 1971
    // another country is not touched
    assert!(!excluded("France", 1920, 1));
    // Germany between the two spans: Y = 1925 touches 1939-1948 through the outcome window? 1913 .. 1935: touches 1914-1924
    assert!(excluded("Germany", 1925, 1));
    assert!(excluded("Germany", 1936, 1)); // 1924 .. 1946
    assert!(excluded("Germany", 1960, 1)); // 1948 .. 1970
    assert!(!excluded("Germany", 1961, 1));
    // the list
    assert_eq!(EXCLUSIONS.len(), 6);
}

#[test]
fn r7_entries_mark_the_removed_pairs_and_the_full_sample_keeps_them() {
    let c = Ctry::new("Japan", &growth(1900, 1990, 1900));
    let with = entries(&c, 1912, 1980, 1, true);
    let without = entries(&c, 1912, 1980, 1, false);
    let removed = with.iter().filter(|e| e.excluded).count();
    // the engine inputs touch 1941-1949 for Y = 1931 .. 1961 (31 pairs); from 1962 the shortened P1 window (record R0c) is
    // clear, so no later pair is lost
    assert_eq!(removed, 1961 - 1931 + 1);
    assert_eq!(with.iter().filter(|e| e.excluded_by_p1).count(), 0);
    assert_eq!(without.iter().filter(|e| e.excluded).count(), 0);
    assert_eq!(with.iter().filter(|e| e.covered()).count() + removed, without.iter().filter(|e| e.covered()).count());
}

// ---- the poison test and the truncation test ----------------------------------

/// A panel with values that differ from year to year, so that a wrong year would change the result.
fn varied(first: i32, last: i32) -> BTreeMap<i32, Rec> {
    (first..=last)
        .map(|y| {
            let w = ((y * 37) % 11) as f64;
            let cg = 0.02 + 0.01 * w;
            let dv = 0.03 + 0.002 * (((y * 13) % 7) as f64);
            let r = rec(cg + dv, cg, dv, 0.01 + 0.001 * w, 0.04 + 0.002 * w, 100.0 * 1.02f64.powi(y - 1900) * (1.0 + 0.001 * w));
            (y, r)
        })
        .collect()
}

fn inputs_eq(a: Option<Inputs>, b: Option<Inputs>) {
    match (a, b) {
        (None, None) => {}
        (Some(a), Some(b)) => {
            let same = |x: f64, y: f64| x == y || (x.is_nan() && y.is_nan());
            assert!(same(a.price_real, b.price_real) && same(a.d_real, b.d_real) && same(a.g0, b.g0) && same(a.rr, b.rr), "{a:?} {b:?}");
            assert_eq!(a.p1.map(f64::to_bits), b.p1.map(f64::to_bits));
            assert_eq!(a.positive, b.positive);
        }
        (a, b) => panic!("{a:?} {b:?}"),
    }
}

#[test]
fn poison_a_value_at_year_y_plus_1_changes_no_predictor_at_y() {
    let base = varied(1900, 1960);
    let full = Ctry::new("X", &base);
    for lag in [0, 1] {
        for y in 1915..=1950 {
            // destroy every year above y: the predictor at y uses none of them
            let poisoned: BTreeMap<i32, Rec> = base.iter().map(|(yy, r)| (*yy, if *yy > y { rec(9.9e6, -0.9, 7e5, 3e4, 8e3, -5.0) } else { *r })).collect();
            let p = Ctry::new("X", &poisoned);
            inputs_eq(full.inputs(y, lag), p.inputs(y, lag));
        }
    }
    // the same with only year y + 1 changed
    let mut one = base.clone();
    one.insert(1931, rec(9.9e6, 5.0, 7e5, 3e4, 8e3, 1e-9));
    inputs_eq(full.inputs(1930, 1), Ctry::new("X", &one).inputs(1930, 1));
    inputs_eq(full.inputs(1930, 0), Ctry::new("X", &one).inputs(1930, 0));
    // the poison does reach the outcome (the test can fail): X(1930) uses 1931
    assert_ne!(full.outcome(1930).map(f64::to_bits), Ctry::new("X", &one).outcome(1930).map(f64::to_bits));
}

#[test]
fn poison_the_primary_variant_skips_year_y_on_purpose() {
    // a value at year Y itself changes the lag-0 predictor at Y and does not change the lag-1 predictor at Y
    let base = varied(1900, 1960);
    let full = Ctry::new("X", &base);
    let mut m = base.clone();
    m.insert(1930, rec(0.5, 0.4, 0.3, 0.2, 0.1, 777.0));
    let p = Ctry::new("X", &m);
    inputs_eq(full.inputs(1930, 1), p.inputs(1930, 1));
    assert_ne!(full.inputs(1930, 0).unwrap().price_real.to_bits(), p.inputs(1930, 0).unwrap().price_real.to_bits());
}

#[test]
fn truncation_cutting_the_data_after_t_changes_no_predictor_at_or_before_t() {
    let base = varied(1900, 1990);
    let full = Ctry::new("X", &base);
    for t in [1925, 1931, 1950, 1977] {
        let cut: BTreeMap<i32, Rec> = base.range(..=t).map(|(y, r)| (*y, *r)).collect();
        let c = Ctry::new("X", &cut);
        for lag in [0, 1] {
            for y in 1900..=t {
                inputs_eq(full.inputs(y, lag), c.inputs(y, lag));
            }
        }
        // segment numbers and price index at or before t are the same
        for y in 1900..=t {
            assert_eq!(full.segment(y), c.segment(y));
            assert_eq!(full.price_index(y).map(f64::to_bits), c.price_index(y).map(f64::to_bits));
            assert_eq!(full.dividend(y).map(f64::to_bits), c.dividend(y).map(f64::to_bits));
        }
    }
}

#[test]
fn truncation_with_a_segment_break_before_t() {
    let mut base = varied(1900, 1990);
    base.get_mut(&1930).unwrap().eq_capgain = None;
    let full = Ctry::new("X", &base);
    let cut: BTreeMap<i32, Rec> = base.range(..=1960).map(|(y, r)| (*y, *r)).collect();
    let c = Ctry::new("X", &cut);
    for lag in [0, 1] {
        for y in 1900..=1960 {
            inputs_eq(full.inputs(y, lag), c.inputs(y, lag));
        }
    }
}

// ---- record R0 item 1: g0 over 10 steps ---------------------------------------

#[test]
fn r0_g0_is_the_growth_over_10_steps_and_fails_at_9() {
    // CPI 1 and a flat price index (capgain 0): real D = div_Y. div = 1 every year except year k = 1923 (div 1.5).
    // Y = 1925, lag 1: p = 1924, k = 1923, j = k - 10 = 1913. g0 = 1.5^(1/10) - 1 = 0.0413797; 9 steps would use D_1914 = 1
    // and give 1.5^(1/9) - 1 = 0.0460.
    let m: BTreeMap<i32, Rec> = (1900..=1940)
        .map(|y| (y, Rec { eq_tr: Some(0.0), eq_capgain: Some(0.0), eq_div_rtn: Some(if y == 1923 { 1.5 } else { 1.0 }), bill_rate: Some(0.0), ltrate: Some(0.05), cpi: Some(1.0) }))
        .collect();
    let c = Ctry::new("X", &m);
    let i = c.inputs(1925, 1).unwrap();
    near(i.g0, 1.5f64.powf(0.1) - 1.0, 1e-14);
    near(i.g0, 0.041379744, 1e-8);
    assert!((i.g0 - (1.5f64.powf(1.0 / 9.0) - 1.0)).abs() > 1e-3, "the 9-step value is not the answer");
    // the first year of the 11 values is Y - 12 = 1913: a missing D there gives no pair, a missing D at 1914 does not
    let mut a = m.clone();
    a.get_mut(&1913).unwrap().eq_div_rtn = None;
    assert!(Ctry::new("X", &a).inputs(1925, 1).is_none());
    let mut b = m.clone();
    b.get_mut(&1914).unwrap().eq_div_rtn = None;
    assert!(Ctry::new("X", &b).inputs(1925, 1).is_some());
    assert_eq!(G0_STEPS, 10);
}

// ---- code review m3, m4, m5 ------------------------------------------------------------

#[test]
fn m3_cell_types_are_counted_and_a_boolean_in_a_used_column_stops_the_run() {
    let strings = vec!["Australia".to_string()];
    let row = r#"<c r="A2" t="s"><v>0</v></c><c r="B2"><v>1900</v></c><c r="C2" t="e"><v>#N/A</v></c><c r="D2" t="b"><v>1</v></c><c t="n"><v>5</v></c><c r="F2" s="3"/><c r="G2" t="str"><v>abc</v></c>"#;
    let mut st = ReadStats::default();
    let cs = row_cells(row, &strings, &mut st);
    assert_eq!(st, ReadStats { numeric_cells: 2, text_cells: 2, error_cells: 1, bool_cells: 1, no_ref_cells: 1 });
    assert_eq!(cs.len(), 5); // the cell without a reference is skipped; the empty cell has no text
    assert_eq!(cs[2], (2, Raw::Blank)); // an error cell is read as missing
    assert_eq!(cs[3], (3, Raw::Bool));
    // a boolean in a used column is an error with the file, line and column
    let header: Vec<String> = COLUMNS.iter().map(|s| s.to_string()).collect();
    let mut line: Vec<Raw> = vec![Raw::Text("A".into()), Raw::Num(1900.0)];
    line.extend([Raw::Bool, Raw::Blank, Raw::Blank, Raw::Blank, Raw::Blank, Raw::Blank]);
    let err = table_to_jst(&header, vec![line], "f.xlsx").unwrap_err().0;
    assert!(err.contains("boolean") && err.contains("eq_tr"), "{err}");
    // an error cell in a used column is a missing value
    let mut line: Vec<Raw> = vec![Raw::Text("A".into()), Raw::Num(1900.0)];
    line.extend([Raw::Blank, Raw::Num(0.1), Raw::Blank, Raw::Blank, Raw::Blank, Raw::Blank]);
    assert_eq!(table_to_jst(&header, vec![line], "f.xlsx").unwrap()["A"][&1900].eq_tr, None);
}

#[test]
fn m3_a_real_xlsx_with_a_boolean_and_an_error_cell() {
    use rust_xlsxwriter::{Formula, Workbook};
    let mut wb = Workbook::new();
    let ws = wb.add_worksheet();
    for (k, name) in COLUMNS.iter().enumerate() {
        ws.write_string(0, k as u16, *name).unwrap();
    }
    ws.write_string(1, 0, "Australia").unwrap();
    ws.write_number(1, 1, 1900.0).unwrap();
    ws.write_formula(1, 2, Formula::new("=NA()").set_result("#N/A")).unwrap();
    ws.write_number(1, 3, 0.1).unwrap();
    let ok = wb.save_to_buffer().unwrap();
    let (j, st) = read_xlsx(&ok, None, "f.xlsx").unwrap();
    assert_eq!(j["Australia"][&1900].eq_tr, None);
    assert_eq!(st.error_cells, 1);
    let mut wb = Workbook::new();
    let ws = wb.add_worksheet();
    for (k, name) in COLUMNS.iter().enumerate() {
        ws.write_string(0, k as u16, *name).unwrap();
    }
    ws.write_string(1, 0, "Australia").unwrap();
    ws.write_number(1, 1, 1900.0).unwrap();
    ws.write_boolean(1, 2, true).unwrap();
    assert!(read_xlsx(&wb.save_to_buffer().unwrap(), None, "f.xlsx").unwrap_err().0.contains("boolean"));
    // text that is not a number in a used column
    let mut wb = Workbook::new();
    let ws = wb.add_worksheet();
    for (k, name) in COLUMNS.iter().enumerate() {
        ws.write_string(0, k as u16, *name).unwrap();
    }
    ws.write_string(1, 0, "Australia").unwrap();
    ws.write_number(1, 1, 1900.0).unwrap();
    ws.write_string(1, 2, "abc").unwrap();
    assert!(read_xlsx(&wb.save_to_buffer().unwrap(), None, "f.xlsx").unwrap_err().0.contains("'abc' is not a number"));
}

#[test]
fn m4_a_quote_in_a_csv_is_an_error() {
    let head = "country,year,eq_tr,eq_capgain,eq_div_rtn,bill_rate,ltrate,cpi\n";
    let err = read_csv(&format!("{head}\"UK\",1900,0.1,,,,,\n"), "f.csv").unwrap_err().0;
    assert!(err.contains("line 2") && err.contains("quote"), "{err}");
    assert!(read_csv("\"country\",year,eq_tr,eq_capgain,eq_div_rtn,bill_rate,ltrate,cpi\nUK,1900,,,,,,\n", "f.csv").unwrap_err().0.contains("line 1"));
    assert!(read_csv(&format!("{head}UK,1900,0.1,,,,,\n"), "f.csv").is_ok());
}

#[test]
fn m5_a_return_at_or_below_minus_one_is_a_named_drop_not_a_nan() {
    let mut m = growth(1900, 1940, 1900);
    m.get_mut(&1925).unwrap().eq_tr = Some(-1.0);
    m.get_mut(&1930).unwrap().bill_rate = Some(-1.5);
    let c = Ctry::new("X", &m);
    assert_eq!(c.outcome_checked(1915), Err("bad_return")); // window 1916..1925 holds -1.0
    assert_eq!(c.outcome(1915), None);
    assert_eq!(c.outcome_checked(1925), Err("bad_return")); // 1926..1935 holds the bill rate -1.5
    assert!(c.outcome_checked(1920).is_err());
    assert!(c.outcome_checked(1930).is_ok()); // 1931..1940: no bad year in it
    let mut m2 = growth(1900, 1940, 1900);
    m2.get_mut(&1922).unwrap().cpi = None;
    assert_eq!(Ctry::new("X", &m2).outcome_checked(1915), Err("no_outcome_data"));
    // the entry says it
    let es = entries(&c, 1913, 1930, 1, true);
    let e15 = es.iter().find(|e| e.year == 1915).unwrap();
    assert!(e15.bad_return && e15.outcome.is_none() && !e15.covered());
    assert!(!es.iter().find(|e| e.year == 1930).unwrap().bad_return);
}

// ---- premium drop reasons -----------------------------------------------------------------

fn inp(d: f64, g0: f64, rr: f64, price: f64) -> Inputs {
    Inputs { price_real: price, d_real: d, g0, rr, p1: None, positive: true, p1_from: None }
}

#[test]
fn r3_each_drop_reason_of_the_premium() {
    let (d, g0, rr) = (1.0, 0.02, 0.03);
    let v = |r: f64| crate::dcf::market::value(d, g0, L_REAL, N_FADE, r);
    // a root inside the range
    let ok = premium(&inp(d, g0, rr, v(rr + 0.05)), ENGINE).unwrap();
    near(ok, 0.05, 1e-9);
    // a root at the upper end (within 1e-9) and just inside it
    assert_eq!(premium(&inp(d, g0, rr, v(rr + ERP_HI)), ENGINE), Err("root_at_end"));
    assert_eq!(premium(&inp(d, g0, rr, v(rr + ERP_HI - 1e-10)), ENGINE), Err("root_at_end"));
    near(premium(&inp(d, g0, rr, v(rr + ERP_HI - 1e-6)), ENGINE).unwrap(), ERP_HI - 1e-6, 1e-9);
    // a root at the lower end of the range: rr 0.2 gives l - rr = -0.18 < ERP_LO, so the range starts at -0.10
    let rr2 = 0.2;
    let v2 = |r: f64| crate::dcf::market::value(d, g0, L_REAL, N_FADE, r);
    assert_eq!(premium(&inp(d, g0, rr2, v2(rr2 + ERP_LO)), ENGINE), Err("root_at_end"));
    near(premium(&inp(d, g0, rr2, v2(rr2 - 0.09)), ENGINE).unwrap(), -0.09, 1e-9);
    // r at L: the root sits on the lower bound l - rr (r <= L)
    assert_eq!(premium(&inp(d, g0, rr, v(L_REAL + 1.5e-9)), ENGINE), Err("root_at_end"));
    // the price above the value at the lowest premium: no root (low); below the value at the highest premium: none (high)
    assert_eq!(premium(&inp(d, g0, rr, 1e13), ENGINE), Err("no_root_low"));
    assert_eq!(premium(&inp(d, g0, rr, 1e-6), ENGINE), Err("no_root_high"));
    // the range is empty when l - rr + 1e-9 >= 0.30
    assert_eq!(premium(&inp(d, g0, -0.5, 1.0), ENGINE), Err("no_root_rate"));
    // no dividend, Gordon and engine; no P1 window; not finite
    let mut z = inp(d, g0, rr, 1.0);
    z.positive = false;
    assert_eq!(premium(&z, ENGINE), Err("no_dividend"));
    assert_eq!(premium(&z, Kind::Gordon), Err("no_dividend"));
    assert_eq!(premium(&inp(d, g0, rr, 1.0), Kind::P1), Err("no_p1_window"));
    assert_eq!(premium(&inp(d, g0, rr, 0.0), Kind::Gordon), Err("not_finite"));
    let mut q = inp(d, g0, rr, 1.0);
    q.p1 = Some(0.04);
    assert_eq!(premium(&q, Kind::P1), Ok(0.04));
    assert_eq!(ENDPOINT_EPS, 1e-9);
}

#[test]
fn r3_no_root_rate_is_counted_and_named_per_country() {
    // ltrate -0.5 gives rr about -0.52: the search range is empty for each pair
    let m: BTreeMap<i32, Rec> = growth(1900, 1940, 1900).into_iter().map(|(y, mut r)| {
        r.ltrate = Some(-0.5);
        (y, r)
    }).collect();
    let es = entries(&Ctry::new("X", &m), 1913, 1930, 1, true);
    assert_eq!(super::super::market_jst_score::drop_counts(&es, ENGINE), vec![("no_root_rate", 18)]);
}

// ---- record R0b item 14 and R0c: the P1 window and R-7 ---------------------------------------------

#[test]
fn r0c_a_p1_window_never_crosses_a_span_and_the_pair_stays() {
    // Germany, capgain with no gap through 1914-1924 and 1939-1948, D from 1901. The dividend yield is 0.08 up to 1948 and 0.04
    // after, so a window that crosses the span would give another growth.
    let m: BTreeMap<i32, Rec> = growth(1900, 1990, 1900).into_iter().map(|(y, mut r)| {
        if y <= 1948 {
            r.eq_div_rtn = Some(0.08);
        }
        (y, r)
    }).collect();
    let c = Ctry::new("Germany", &m);
    let es = entries(&c, 1913, 1980, 1, true);
    let at = |y: i32| es.iter().find(|e| e.year == y).unwrap();
    // 1960: the engine window (from Y - 12 = 1948) touches 1939-1948: out by the engine rule, not by the P1 window
    assert!(excluded("Germany", 1960, 1));
    assert!(at(1960).excluded && !at(1960).excluded_by_p1);
    // 1961: the engine window (1949 to 1971) is clear and the pair stays; the shortened P1 window is D 1949 .. 1959 = 11 values: no P1
    assert!(!excluded("Germany", 1961, 1) && at(1961).covered());
    assert_eq!(at(1961).inputs.unwrap().p1_from, None);
    assert_eq!(at(1961).inputs.unwrap().p1, None);
    // 1969: D 1949 .. 1967 = 19 values: no P1. 1970: D 1949 .. 1968 = 20 values: P1 from 1949.
    assert_eq!(at(1969).inputs.unwrap().p1_from, None);
    assert!(at(1969).covered());
    assert_eq!(at(1970).inputs.unwrap().p1_from, Some(1949));
    // hand P1 at 1970: d / price = 0.04 / 1.02^3, g = 0.02 over 1949 .. 1968, rr = 0.119 - 0.02 (ltrate_1969 = 11.9 percent)
    near(at(1970).inputs.unwrap().p1.unwrap(), 0.04 / 1.02f64.powi(3) + 0.02 - 0.099, 1e-9);
    near(at(1970).inputs.unwrap().p1.unwrap(), -0.0413071066, 1e-9);
    // 1972: the window starts at the first D year after the span, 1949, and reads D 1949 .. 1970 = 22 values
    let i72 = at(1972).inputs.unwrap();
    assert_eq!(i72.p1_from, Some(1949));
    near(i72.p1.unwrap(), 0.04 / 1.02f64.powi(3) + 0.02 - 0.101, 1e-9);
    near(i72.p1.unwrap(), -0.0433071066, 1e-9);
    assert!(at(1972).covered());
    // without the shortening the window starts in 1901 and crosses both spans: another value
    let long = c.inputs(1972, 1).unwrap();
    assert_eq!(long.p1_from, Some(1901));
    assert!((long.p1.unwrap() - i72.p1.unwrap()).abs() > 1e-3);
    // no pair is lost to the P1 window: the shortened window never touches a span
    assert!(es.iter().all(|e| !e.excluded_by_p1));
    // before the first span the window starts at the first D year of the segment
    assert_eq!(at(1930).inputs.unwrap().p1_from, Some(1901));
    // France has no span: nothing removed
    let f = entries(&Ctry::new("France", &growth(1900, 1990, 1900)), 1913, 1980, 1, true);
    assert!(f.iter().all(|e| !e.excluded && !e.excluded_by_p1));
    // the full sample keeps every pair and does not shorten the window
    assert!(entries(&c, 1913, 1980, 1, false).iter().all(|e| !e.excluded));
    assert_eq!(entries(&c, 1913, 1980, 1, false).iter().find(|e| e.year == 1972).unwrap().inputs.unwrap().p1_from, Some(1901));
    // a segment that starts after the span: the P1 window is clear
    let mut m = growth(1900, 1990, 1900);
    m.get_mut(&1950).unwrap().eq_capgain = None; // a new segment from 1951, its first D year is 1952
    let g = Ctry::new("Germany", &m);
    let i = g.inputs(1975, 1).unwrap();
    assert_eq!(i.p1_from, Some(1952));
    assert!(!excluded_by_p1_window("Germany", 1975, Some(&i)));
    assert!(!entries(&g, 1913, 1980, 1, true).iter().find(|e| e.year == 1975).unwrap().excluded);
}
