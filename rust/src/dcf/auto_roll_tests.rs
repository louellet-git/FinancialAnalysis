use super::*;

fn y(end: &str, rev: f64, ocf: f64, capex: f64) -> YearData {
    YearData { end: end.into(), filed: format!("{end}F"), revenue: Some(rev), operating_cash_flow: Some(ocf), capex: Some(capex), sbc: Some(rev * 0.02), ..Default::default() }
}

fn q(end: &str, days: i64, rev: f64, ocf: f64, capex: f64) -> Option<YtdYear> {
    // the fiscal year of the same calendar year, in one scope
    let year = years().iter().find(|f| f.end[..4] == end[..4]).and_then(|f| f.revenue);
    Some(YtdYear { y: y(end, rev, ocf, capex), days, scope: ScopeRevenue { first: Some(rev), year_before: year, year_after: None } })
}

fn years() -> Vec<YearData> {
    vec![y("2021-12-31", 100.0, 20.0, 5.0), y("2022-12-31", 120.0, 24.0, 6.0), y("2023-12-31", 150.0, 30.0, 8.0), y("2024-12-31", 200.0, 44.0, 10.0)]
}

/// Nine months of 2025, 2024, 2023, 2022, 2021.
fn ytd() -> Vec<Option<YtdYear>> {
    vec![
        q("2025-09-30", 273, 190.0, 45.0, 9.0),
        q("2024-09-30", 274, 140.0, 30.0, 7.0),
        q("2023-09-30", 273, 110.0, 21.0, 5.0),
        q("2022-09-30", 273, 88.0, 17.0, 4.0),
        q("2021-09-30", 273, 74.0, 15.0, 3.0),
    ]
}

fn go(years: &[YearData], ytd: &[Option<YtdYear>]) -> Result<Vec<YearData>, NoRoll> {
    roll(years, ytd, 3, &RollLimits::default(), &|v| v.len())
}

/// Fixed answers by hand: revenue 200 + 190 - 140 = 250; 150 + 140 - 110 = 180; 120 + 110 - 88 = 142; 100 + 88 - 74 = 114.
#[test]
fn the_rolled_years_equal_the_hand_values() {
    let r = go(&years(), &ytd()).unwrap();
    let rev: Vec<f64> = r.iter().map(|y| y.revenue.unwrap()).collect();
    assert!(rev.iter().zip([114.0, 142.0, 180.0, 250.0]).all(|(a, b)| (a - b).abs() < 1e-9), "{rev:?}");
    let last = r.last().unwrap();
    assert_eq!((last.end.as_str(), last.filed.as_str()), ("2025-09-30", "2025-09-30F"));
    assert!((last.operating_cash_flow.unwrap() - 59.0).abs() < 1e-9); // 44 + 45 - 30
    assert!((last.capex.unwrap() - 12.0).abs() < 1e-9); // 10 + 9 - 7
    assert!((last.sbc.unwrap() - 5.0).abs() < 1e-9); // 2% of 200, 190 and 140
    assert!((r[3].revenue.unwrap() / r[2].revenue.unwrap() - 1.0 - 70.0 / 180.0).abs() < 1e-9);
}

/// A flow with no year-to-date value keeps its share of revenue; the purchases of businesses count as 0 there.
#[test]
fn a_missing_flow_keeps_its_share_and_a_missing_purchase_is_zero() {
    let (mut fy, mut yt) = (years(), ytd());
    fy[3].interest = Some(4.0);
    fy[3].acquisitions = Some(30.0);
    yt[1].as_mut().unwrap().y.acquisitions = Some(12.0);
    let last = go(&fy, &yt).unwrap().pop().unwrap();
    assert!((last.interest.unwrap() - 5.0).abs() < 1e-9); // 4 x 250 / 200
    assert!((last.acquisitions.unwrap() - 18.0).abs() < 1e-9); // 30 + 0 - 12
    assert_eq!(last.acquisitions_second, None);
    // the second line: 7 in the fiscal year, on top of the first line
    fy[3].acquisitions_second = Some(7.0);
    let last = go(&fy, &yt).unwrap().pop().unwrap();
    assert!((last.acq_spend(true) - 25.0).abs() < 1e-9 && (last.acq_spend(false) - 18.0).abs() < 1e-9);
}

/// One case for each reason to keep the fiscal years.
#[test]
fn each_reason_to_keep_the_fiscal_years() {
    assert_eq!(go(&years(), &[]), Err(NoRoll::NoLater10Q));
    let mut a = ytd();
    a[1] = None;
    assert_eq!(go(&years(), &a), Err(NoRoll::MissingFlow));
    let mut a = ytd();
    a[0].as_mut().unwrap().y.capex = None;
    assert_eq!(go(&years(), &a), Err(NoRoll::MissingFlow));
    let mut a = ytd();
    a[0].as_mut().unwrap().days = 285; // 11 days longer
    assert_eq!(go(&years(), &a), Err(NoRoll::Length));
    a[0].as_mut().unwrap().days = 284; // 10 days: permitted
    assert!(go(&years(), &a).is_ok());
    let mut a = ytd();
    a[1].as_mut().unwrap().scope.first = Some(142.0); // 1.4% lower now, and no 10-K has the new scope yet
    assert_eq!(go(&years(), &a), Err(NoRoll::Scope));
    a[1].as_mut().unwrap().scope.first = Some(141.0); // 0.7%: permitted
    assert!(go(&years(), &a).is_ok());
    // two rolled years are not enough
    let mut a = ytd();
    a[3] = None;
    assert_eq!(go(&years(), &a), Err(NoRoll::ShortHistory));
    // three rolled years of a fiscal history of four are enough; of six they are not
    let mut a = ytd();
    a[4] = None;
    assert_eq!(go(&years(), &a).unwrap().len(), 3);
    let mut long = vec![y("2019-12-31", 80.0, 1.0, 1.0), y("2020-12-31", 90.0, 1.0, 1.0)];
    long.extend(years());
    assert_eq!(go(&long, &a), Err(NoRoll::ShortHistory));
}

/// A quarter of 14 weeks: the period is 7 days longer, and the roll uses its real revenue.
#[test]
fn a_quarter_of_14_weeks_rolls() {
    let mut a = ytd();
    a[0].as_mut().unwrap().days = 280;
    a[0].as_mut().unwrap().y.revenue = Some(195.0);
    assert!((go(&years(), &a).unwrap().last().unwrap().revenue.unwrap() - 255.0).abs() < 1e-9);
}

/// Q2: with no 10-Q after the last fiscal year the rule changes nothing of the model file; with one, the base is the last quarter.
#[test]
fn with_no_later_10q_the_model_file_is_the_same() {
    use super::super::auto::{build, AutoInputs, BuildOptions, Market, Rules};
    let table = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join(super::super::auto::DEFAULT_TABLE);
    let (table, fade) = super::super::auto_cli::load_table(&table).unwrap();
    let scale = |mut y: YearData| {
        for v in [&mut y.revenue, &mut y.operating_cash_flow, &mut y.capex, &mut y.sbc] {
            *v = v.map(|x| x * 1e8);
        }
        y
    };
    let mut inputs = AutoInputs { ticker: "T".into(), template: "standard".into(), status: "PASS".into(), years: years().into_iter().map(scale).collect(), ..Default::default() };
    let model = |i: &AutoInputs, on: bool| build(i, &table, &fade, &Market::default(), &Rules { base_roll: on, ..Rules::default() }, BuildOptions { valuation: false }).unwrap();
    assert_eq!(model(&inputs, true).toml, model(&inputs, false).toml);
    assert_eq!(model(&inputs, true).warnings, model(&inputs, false).warnings);
    let wide = |p: Option<YtdYear>| p.map(|p| YtdYear { scope: ScopeRevenue { first: p.scope.first.map(|r| r * 1e8), year_before: p.scope.year_before.map(|r| r * 1e8), year_after: None }, y: scale(p.y), ..p });
    inputs.ytd = ytd().into_iter().map(wide).collect();
    assert!((model(&inputs, true).summary.base_revenue - 250e8).abs() < 1.0);
    assert!((model(&inputs, false).summary.base_revenue - 200e8).abs() < 1.0);
}

/// An old year has one scope (condition of Quality and Risk, 2026-12-22). The fiscal year 2023 that the model reads is 150; the nine months
/// of 2023 are 110. They go into the rolled year 2023 (150 + 140 - x) and into the rolled year 2022 (120 + x - 88).
#[test]
fn an_old_year_rolls_with_a_year_to_date_of_its_scope() {
    let with = |scope: ScopeRevenue| {
        let mut a = ytd();
        a[2].as_mut().unwrap().scope = scope;
        let r = roll(&years(), &a, 1, &RollLimits::default(), &|v| v.len()).unwrap_or_default();
        // three older years stay in the history of four; only 2023 can have a factor that is not 1
        let f = factors(&years(), &a, r.len(), &RollLimits::default());
        assert!(r.is_empty() || (f.len() == 3 && f[1..] == [1.0, 1.0] && (f[0] == 1.0) == (r[2].revenue == Some(180.0))), "{f:?}");
        r.iter().map(|y| (y.revenue.unwrap() * 100.0).round() / 100.0).collect::<Vec<_>>()
    };
    // the quarter was given again (130 -> 110) and a later 10-K gave the year again (175 -> 150): the pair 150 and 110 is one scope
    assert_eq!(with(ScopeRevenue { first: Some(130.0), year_before: Some(175.0), year_after: Some(150.0) }), [114.0, 142.0, 180.0, 250.0]);
    // the year was given again later (175 -> 150), the quarter was not: the quarter in the new scope is 110 x 150 / 175 = 94.29
    assert_eq!(with(ScopeRevenue { first: Some(110.0), year_before: Some(175.0), year_after: Some(150.0) }), [114.0, 126.29, 195.71, 250.0]);
    // the quarter was given again and no later 10-K has the year: the history stops, and one year is too short
    assert!(with(ScopeRevenue { first: Some(130.0), year_before: Some(150.0), year_after: None }).is_empty());
}
