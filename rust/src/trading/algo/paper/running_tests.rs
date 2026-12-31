use super::test_support::*;
use super::*;

/// The three tasks of 2026-12 (the dates of the committed file on 2026-12-31).
fn december() -> Vec<OrderTask> {
    vec![task_of(SLEEVE_STOCK, "2026-11-30", "2026-12-31", None), task_of(SLEEVE_OPTION, "2026-11-30", "2026-12-31", None), task_of(SLEEVE_DCF, "2026-11-30", "2027-03-02", Some("2026-12-08"))]
}

fn empty_account(tasks: Vec<OrderTask>) -> ReportData {
    ReportData { orders: vec![], order_tasks: Ok(tasks), ..rep_data() }
}

fn order_on(date: &str, sleeve: &str, symbol: &str, side: Side, shares: i64) -> ReportOrder {
    ReportOrder { cid: format!("fa-{date}-{sleeve}-x-{symbol}-0001"), date: date.into(), ..rep_order(1, symbol, side, shares, shares, 100.0, 100.0, 0) }
}

#[test]
fn a_sleeve_counts_from_the_start_of_its_task_to_its_end_and_not_a_day_more() {
    let t = december();
    let pct = |date: &str| running_sleeves(&empty_account(t.clone()), date).unwrap().pct();
    // spy-a 15 and spy-opt-b 5 until 2026-12-31; dcf-stocks 20 from its first-build day 2026-12-08 to 2027-03-02.
    for (date, want) in [("2026-11-29", 0.0), ("2026-11-30", 20.0), ("2026-12-07", 20.0), ("2026-12-08", 40.0), ("2026-12-31", 40.0), ("2027-01-01", 20.0), ("2027-03-02", 20.0), ("2027-03-03", 0.0)] {
        assert_eq!(pct(date), want, "{date}");
    }
    assert_eq!(active_sleeves(&t, "2027-01-01").unwrap(), vec![SLEEVE_DCF]);
    // Two tasks of one sleeve count one time.
    let two = vec![task_of(SLEEVE_STOCK, "2026-11-30", "2026-12-31", None), task_of(SLEEVE_STOCK, "2026-12-15", "2027-01-31", None)];
    assert_eq!(running_sleeves(&empty_account(two), "2026-12-20").unwrap().pct(), 15.0);
}

#[test]
fn with_dcf_stocks_alone_both_account_limits_use_its_20_percent() {
    let r = running_sleeves(&empty_account(december()), "2027-01-04").unwrap();
    assert_eq!(r.line(), "account limits: the sleeves that run on 2027-01-04: dcf-stocks 20% = 20% of the account equity");
    assert!(r.alerts().is_empty());
    assert_eq!(account_gross_limit(100_000.0, r.pct()), 20_000.0);
    // 2% of 20,000 is 400 USD. With the fixed list of three sleeves the stop was 800 USD.
    let a = |equity: f64| Account { equity, cash: equity, last_equity: Some(100_000.0) };
    assert!(account_loss_stop(&a(99_600.0), r.pct()).is_none());
    assert!(account_loss_stop(&a(99_599.99), r.pct()).unwrap().contains("2% of 20000.00 USD"));
    // The order check: 19,310 USD plus 690 USD is 20,000 USD.
    let buy = buy1(690.0);
    let f = Facts { account_equity: Some(100_000.0), running_pct: Some(r.pct()), ..good_facts() };
    assert!(check_order(&buy, &Facts { account_gross: Some(19_310.0), ..f.clone() }, true).0.is_empty());
    assert!(check_order(&buy, &Facts { account_gross: Some(19_310.01), ..f.clone() }, true).0[0].contains("is over 20000.00 USD"));
    assert!(check_order(&buy, &Facts { running_pct: None, ..f }, true).0.iter().any(|m| m.contains("the sum of the sleeves that run is not known")));
}

#[test]
fn a_task_file_that_is_not_readable_or_empty_refuses_and_is_a_breach_of_the_report() {
    assert!(active_sleeves(&[], "2026-12-31").unwrap_err().contains("has no order task"));
    let bad = OrderTask { end: "soon".into(), ..december().remove(0) };
    assert!(active_sleeves(&[bad], "2026-12-31").unwrap_err().contains("end 'soon' is not a date"));
    let unknown = OrderTask { sleeve: "new".into(), ..december().remove(0) };
    assert!(active_sleeves(&[unknown], "2026-12-31").unwrap_err().contains("'new' is not known"));
    for tasks in [Ok(vec![]), Err("the file is not there".to_string())] {
        let d = ReportData { order_tasks: tasks, ..rep_data() };
        assert!(running_sleeves(&d, "2026-09-21").is_err());
        let r = evaluate_report(&d, "2026-09-21", &report_env(), None);
        assert!(r.breaches.iter().any(|b| b.starts_with("the account limits cannot be checked")), "{:?}", r.breaches);
        // So the start gate refuses each sleeve.
        assert!(breach_gate(&d, &report_env(), SLEEVE_DCF, &["2026-09-21".to_string()], &mut |_| Ok(false)).is_err());
    }
    // A run that did not get the list does not start; the message says why.
    let mut rig = rig_on("running-none", &world(), Some(SLEEVE_STOCK));
    rig.h.running_pct = None;
    assert_eq!(started(&mut rig).unwrap_err(), RUNNING_NOT_KNOWN);
}

#[test]
fn a_sleeve_with_a_position_after_the_end_of_its_task_stays_in_the_sum_with_an_alert_and_does_not_start() {
    let bought = order_on("2026-12-30", SLEEVE_STOCK, "SPY", Side::Buy, 1);
    let mut d = ReportData { orders: vec![bought.clone()], ..empty_account(december()) };
    let r = running_sleeves(&d, "2027-01-04").unwrap();
    assert_eq!((r.pct(), r.sleeves.clone()), (35.0, vec![(SLEEVE_STOCK, RunsBy::Position), (SLEEVE_DCF, RunsBy::Task)]));
    assert_eq!(r.alerts().len(), 1);
    assert!(r.alerts()[0].starts_with("ALERT: sleeve spy-a has a position or an order on 2027-01-04"));
    assert!(sleeve_may_start(&r, SLEEVE_STOCK).unwrap_err().contains("no order task of sleeve spy-a is active"));
    assert!(sleeve_may_start(&r, SLEEVE_OPTION).is_err());
    assert_eq!(sleeve_may_start(&r, SLEEVE_DCF), Ok(()));
    // On the day of its close it is in the sum (its loss of the day is in the equity); the day after it is out.
    d.orders.push(order_on("2027-01-05", SLEEVE_STOCK, "SPY", Side::Sell, 1));
    assert_eq!(running_sleeves(&d, "2027-01-05").unwrap().pct(), 35.0);
    assert_eq!(running_sleeves(&d, "2027-01-06").unwrap().pct(), 20.0);
    // With an active task there is no alert.
    assert!(running_sleeves(&d, "2026-12-31").unwrap().alerts().is_empty());
}

#[test]
fn the_report_shows_the_sleeves_and_uses_their_percent_for_the_daily_loss() {
    // 2026-09-21: the equity falls 5,000 USD from 1,002,000 USD (0.5%). Three sleeves (40%): the stop is 8,016 USD. dcf-stocks alone (20%): 4,008 USD.
    let mut d = ReportData { orders: vec![], equity: Some(997_000.0), ..rep_data() };
    let over = |d: &ReportData| evaluate_report(d, "2026-09-21", &report_env(), None);
    let r = over(&d);
    assert!(r.lines.iter().any(|l| l.contains("spy-a 15% + spy-opt-b 5% + dcf-stocks 20% = 40% of the account equity")), "{:?}", r.lines);
    assert!(!r.breaches.iter().any(|b| b.contains("the daily loss")), "{:?}", r.breaches);
    d.order_tasks = Ok(vec![task_of(SLEEVE_STOCK, "2026-01-01", "2026-09-20", None), task_of(SLEEVE_DCF, "2026-01-01", "2027-12-31", Some("2026-01-01"))]);
    let r = over(&d);
    assert!(r.lines.iter().any(|l| l.contains("dcf-stocks 20% = 20% of the account equity")), "{:?}", r.lines);
    assert!(r.breaches.iter().any(|b| b.contains("the daily loss 5000.00 USD of the account is over 2% of 200400.00 USD")), "{:?}", r.breaches);
    // No sleeve runs and nothing is held: the daily loss has no base, and it is a line, not a breach.
    d.order_tasks = Ok(vec![task_of(SLEEVE_STOCK, "2026-01-01", "2026-09-20", None)]);
    let r = over(&d);
    assert!(r.lines.iter().any(|l| l.contains("no sleeve is known to run on this date")) && !r.breaches.iter().any(|b| b.contains("the daily loss")), "{:?}", r.breaches);
}

#[test]
fn the_committed_task_file_keeps_the_ended_tasks_for_the_reports_of_past_dates() {
    let tasks = parse_order_tasks(&tasks_text()).unwrap();
    assert!(active_sleeves(&tasks, "2026-12-08").unwrap().contains(&SLEEVE_DCF));
}
