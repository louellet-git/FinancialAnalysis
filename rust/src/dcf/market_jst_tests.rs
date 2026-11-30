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
    check_fixture(&read_xlsx(&b, None, "f.xlsx").unwrap());
    check_fixture(&read_xlsx(&b, Some("Data"), "f.xlsx").unwrap());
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
    // 1928: p = 1927, k = 1926, j = 1917: all in the second segment (base 1916; its first year has no D)
    assert!(c.inputs(1928, 1).is_some());
    assert!(c.inputs(1927, 1).is_none()); // j = 1916 is the base year: no D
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
    assert_eq!(covered, 19);
    assert_eq!(super::super::market_jst_score::drop_counts(&es, ENGINE), vec![("no_dividend", 19)]);
    // a price near zero: no root (the value at the highest premium is above the price)
    let low: BTreeMap<i32, Rec> = growth(1900, 1940, 1900).into_iter().map(|(y, mut r)| {
        r.eq_capgain = Some(-0.99);
        (y, r)
    }).collect();
    let c = Ctry::new("Z", &low);
    let es = entries(&c, 1912, 1930, 1, true);
    assert_eq!(super::super::market_jst_score::drop_counts(&es, ENGINE), vec![("no_root_high", 19)]);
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
    // first capgain 1900: first year of D 1901; D + 11 = 1912; cpi from 1900: 1900 + 12 = 1912
    let c = Ctry::new("X", &growth(1900, 1940, 1900));
    assert_eq!(c.first_index_year(1), Some(1912));
    assert_eq!(c.first_index_year(0), Some(1911));
    // cpi from 1905: 1905 + 12 = 1917
    let c = Ctry::new("X", &growth(1900, 1940, 1905));
    assert_eq!(c.first_index_year(1), Some(1917));
    // the first index year is where the inputs start to exist
    let c0 = Ctry::new("X", &growth(1900, 1940, 1900));
    assert!(c0.inputs(1911, 1).is_none());
    assert!(c0.inputs(1912, 1).is_some());
    assert!(c0.inputs(1910, 0).is_none());
    assert!(c0.inputs(1911, 0).is_some());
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
    assert_eq!(removed, 1961 - 1931 + 1); // Y = 1931 .. 1961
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
