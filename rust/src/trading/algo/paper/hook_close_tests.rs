use super::*;
use super::test_support::*;

    #[test]
    fn control_6_e_by_the_program_sells_the_call_to_close_from_14_30_of_the_day_before_the_last_trading_day() {
        // The call expires on Monday 2026-10-12; the fixture calendar makes Friday 2026-10-09 the last trading day before it.
        let mut r = orig("g5-6e");
        decide(&mut r.h, 0, Side::Buy, 1, &spy(T0));
        assert_eq!(oposts(&r).len(), 1);
        let at = |d: &str, h: i64, m: i64| ny_ms(d, h, m);
        let tick = |r: &mut ORig, ms: i64, bid: f64| {
            r.clock.set(ms / 1000);
            r.quotes.borrow_mut()[0] = quote(OSYM, Some(bid), Some(bid + 0.2), 0);
            r.quotes.borrow_mut()[0].quote_t = Some(ms / 1000 - 1);
            r.h.poll(&inp(ms, 700.0, 700.1));
        };
        // The expiry is Monday 10-12: T (the last trading day before it) is Friday 10-09 and T-1 is Thursday 10-08. The window opens at 14:30 of T-1.
        tick(&mut r, at("2026-10-07", 15, 40), 12.0);
        tick(&mut r, at("2026-10-08", 14, 29), 12.0);
        assert_eq!(oposts(&r).len(), 1, "not two days before, not before 14:30 of T-1");
        tick(&mut r, at("2026-10-08", 14, 30), 12.003);
        let p = oposts(&r);
        assert_eq!(p.len(), 2, "{}", r.buf.text());
        let b: Value = serde_json::from_str(p[1].body.as_deref().unwrap()).unwrap();
        assert_eq!((b["symbol"].as_str().unwrap(), b["side"].as_str().unwrap(), b["limit_price"].as_str().unwrap(), b["time_in_force"].as_str().unwrap()), (OSYM, "sell", "12.01", "day"), "a limit at least the bid, a day order");
        assert!(r.buf.text().contains("6 e: the close window"));
        assert_eq!(r.w.borrow().pos, 0, "closed (the mock fills at once)");
        // The ALERT stays.
        assert!(r.buf.lines().iter().any(|v| v["kind"] == "paper_alert"));
        // Never after a stop or a kill: a held call, a stop, then the close window: no sell.
        let mut r = orig("g5-6e-stopped");
        decide(&mut r.h, 0, Side::Buy, 1, &spy(T0));
        r.h.stop(Stop::Until, &spy(T0 + 1000), None);
        tick(&mut r, at("2026-10-09", 14, 35), 12.0);
        assert_eq!(oposts(&r).len(), 1);
        let mut r = orig("g5-6e-kill");
        decide(&mut r.h, 0, Side::Buy, 1, &spy(T0));
        std::fs::write(r.dir.join("STOP"), "stop").unwrap();
        tick(&mut r, at("2026-10-08", 14, 35), 12.0);
        assert_eq!(oposts(&r).len(), 1, "a kill file: no order");
        // A refused close (a crossed quote) is tried again after 30 s.
        let mut r = orig("g5-6e-retry");
        decide(&mut r.h, 0, Side::Buy, 1, &spy(T0));
        r.quotes.borrow_mut()[0] = quote(OSYM, Some(12.5), Some(12.2), 0);
        r.clock.set(at("2026-10-09", 14, 31) / 1000);
        r.quotes.borrow_mut()[0].quote_t = Some(at("2026-10-09", 14, 31) / 1000);
        r.h.poll(&inp(at("2026-10-09", 14, 31), 700.0, 700.1));
        assert!(refusal_text(&r).contains("crossed"), "a crossed quote: the close is refused and tried again: {}", refusal_text(&r));
        tick(&mut r, at("2026-10-09", 14, 31) + 10_000, 12.0);
        assert_eq!(oposts(&r).len(), 1, "within 30 s: no second try");
        tick(&mut r, at("2026-10-09", 14, 32), 12.0);
        assert_eq!(oposts(&r).len(), 2, "the next try after 30 s");
        // The decision of 2026-11-30: also after the person's deadline (15:00) and on the expiry day itself.
        for (name, ms) in [("g5-6e-late", at("2026-10-09", 15, 30)), ("g5-6e-expiry-day", at("2026-10-12", 10, 0))] {
            let mut r = orig(name);
            decide(&mut r.h, 0, Side::Buy, 1, &spy(T0));
            tick(&mut r, ms, 12.0);
            assert_eq!(oposts(&r).len(), 2, "{name}: the program sells to close: {}", r.buf.text());
        }
    }

    #[test]
    fn control_6_e_by_the_program_is_one_working_order_repriced_at_most_every_5_minutes_inside_the_cap() {
        let at = |d: &str, h: i64, m: i64| ny_ms(d, h, m);
        let tick = |r: &mut ORig, ms: i64, bid: f64| {
            r.clock.set(ms / 1000);
            r.quotes.borrow_mut()[0] = quote(OSYM, Some(bid), Some(bid + 0.2), 0);
            r.quotes.borrow_mut()[0].quote_t = Some(ms / 1000 - 1);
            r.h.poll(&inp(ms, 700.0, 700.1));
        };
        let mut r = orig("g5-6e-working");
        decide(&mut r.h, 0, Side::Buy, 1, &spy(T0));
        r.w.borrow_mut().hold = true; // the close does not fill
        let t0 = at("2026-10-09", 14, 30);
        tick(&mut r, t0, 12.0);
        assert_eq!(oposts(&r).len(), 2);
        // The order works on: no cancel after 30 s, and no second order while it is open.
        for k in 1..=8 {
            tick(&mut r, t0 + k * 30_000, 11.9);
        }
        let deletes = r.log.borrow().iter().filter(|q| q.method == Method::Delete).count();
        assert_eq!((deletes, oposts(&r).len()), (0, 2), "one working order, no 30-second cancel");
        let patches = |r: &ORig| r.log.borrow().iter().filter(|q| q.method == Method::Patch).cloned().collect::<Vec<_>>();
        assert!(patches(&r).is_empty(), "no reprice before 5 minutes");
        // After 5 minutes its limit follows the bid: one replacement, a new client id of the sleeve's prefix, a limit at least the bid.
        let before = r.h.orders_today;
        tick(&mut r, t0 + 300_000, 11.903);
        let p = patches(&r);
        assert_eq!(p.len(), 1, "{}", r.buf.text());
        assert_eq!(r.h.orders_today, before + 1, "a replacement counts as an order");
        let b: Value = serde_json::from_str(p[0].body.as_deref().unwrap()).unwrap();
        assert_eq!(b["limit_price"].as_str(), Some("11.91"));
        assert!(b["client_order_id"].as_str().unwrap().starts_with("fa-2026-10-09-spy-opt-b-demo-SPYOPT-"), "{b}");
        assert!(r.buf.lines().iter().any(|v| v["kind"] == "paper_replace"));
        // Within the next 5 minutes: no second reprice.
        tick(&mut r, t0 + 400_000, 11.5);
        assert_eq!(patches(&r).len(), 1);
        // Each replacement counts; it needs 2 free orders (itself and one for a person's close). At cap - 2 it goes; then at cap - 1 it holds.
        r.h.orders_today = LIMITS.orders_per_day - 2;
        tick(&mut r, t0 + 700_000, 11.0);
        assert_eq!((patches(&r).len(), r.h.orders_today), (2, LIMITS.orders_per_day - 1), "at cap - 2 a reprice goes and counts");
        tick(&mut r, t0 + 1_100_000, 10.5);
        assert_eq!(patches(&r).len(), 2, "at cap - 1 it holds its last order at its limit");
        assert!(r.buf.text().contains("the cap of the day has no room"));
        assert_eq!(r.h.orders_today, LIMITS.orders_per_day - 1, "one order stays free for a person's close");
    }

    // ---- the close window one trading day earlier, the close-only run, two processes (T-20261202-option-close-early)

    /// A world in which the option sleeve holds one call (bought on 2026-10-01; it expires on Monday 2026-10-12).
    fn held_world() -> Rc<RefCell<OWorld>> {
        let w = oworld();
        {
            let mut b = w.borrow_mut();
            b.pos = 1;
            b.avg_entry = 10.4;
            b.orders.push(OOrd { id: "o-1".into(), cid: "fa-2026-10-01-spy-opt-b-demo-SPYOPT-0001".into(), symbol: OSYM.into(), side: "buy".into(), qty: 1, limit: "10.40".into(), status: "filled".into(), avg: None });
        }
        w
    }

    /// A hook of the option sleeve on a shared world, started at `ms` (a close-only run when `close_only`), with a bid of 12.00.
    fn orig_at(name: &str, w: &Rc<RefCell<OWorld>>, close_only: bool, ms: i64) -> (ORig, Result<Vec<String>, String>) {
        orig_build(name, base_contracts(), vec![quote(OSYM, Some(12.0), Some(12.2), 0)], w.clone(), true, close_only, ms)
    }

    /// The clock of the fixture and a fresh quote at `ms`, with the bid `bid`.
    fn set_now(r: &ORig, ms: i64, bid: f64) {
        r.clock.set(ms / 1000);
        r.quotes.borrow_mut()[0] = quote(OSYM, Some(bid), Some(bid + 0.2), 0);
        r.quotes.borrow_mut()[0].quote_t = Some(ms / 1000 - 1);
    }

    /// `close_only_run` with a clock that the loop moves (a wait of `poll_ms`), until `until` (New York hours and minutes).
    fn co_run(r: &mut ORig, from_ms: i64, until: (i64, i64), poll_ms: u64) -> CloseOnlyEnd {
        let t = Rc::new(std::cell::Cell::new(from_ms));
        set_now(r, from_ms, 12.0);
        let (clock, quotes, t1, t2) = (r.clock.clone(), r.quotes.clone(), t.clone(), t.clone());
        let mut now = move || t1.get();
        let mut sleep = move |ms: u64| {
            t2.set(t2.get() + ms as i64);
            clock.set(t2.get() / 1000);
            quotes.borrow_mut()[0].quote_t = Some(t2.get() / 1000 - 1);
        };
        r.h.close_only_run(&mut now, &mut sleep, poll_ms, until.0 * 3600 + until.1 * 60)
    }

    fn all_posts(r: &ORig) -> Vec<Value> {
        oposts(r).iter().map(|q| serde_json::from_str(q.body.as_deref().unwrap()).unwrap()).collect()
    }

    const FIXED_ID: &str = "fa-2026-10-08-spy-opt-b-demo-SPYOPT-0000";

    #[test]
    fn the_close_only_run_ends_at_once_with_no_option_and_waits_for_the_close_window() {
        let t0 = ny_ms("2026-10-08", 14, 30);
        // The sleeve holds no option: one line, exit 0, no order.
        let (mut r, s) = orig_at("co-flat", &oworld(), true, t0);
        s.unwrap();
        let end = co_run(&mut r, t0, (15, 55), 5_000);
        assert_eq!(end, CloseOnlyEnd::NoOption("close-only: the sleeve spy-opt-b holds no option".into()));
        assert_eq!((end.code(), end.line().as_str()), (0, "close-only: the sleeve spy-opt-b holds no option"));
        assert!(r.log.borrow().iter().all(|q| q.method == Method::Get), "no POST, no PATCH, no DELETE");
        // A call is held and its close window opens at 14:30 of Thursday 2026-10-08 (T-1): the day before, one line, exit 0, no order.
        let (mut r, s) = orig_at("co-not-due", &held_world(), true, ny_ms("2026-10-07", 15, 0));
        s.unwrap();
        let end = co_run(&mut r, ny_ms("2026-10-07", 15, 0), (15, 55), 5_000);
        assert!(matches!(&end, CloseOnlyEnd::NotDue(t) if t.contains("holds SPY261012C00700000") && t.contains("opens 2026-10-08 14:30 New York")), "{end:?}");
        assert_eq!(end.code(), 0);
        assert!(r.log.borrow().iter().all(|q| q.method == Method::Get));
        // 11:35 of T-1: the window opens at 14:30 today, so the run waits (no request while it waits) and then sells the call.
        let (mut r, s) = orig_at("co-waits", &held_world(), true, ny_ms("2026-10-08", 11, 35));
        s.unwrap();
        let gets = r.log.borrow().len();
        let end = co_run(&mut r, ny_ms("2026-10-08", 11, 35), (15, 55), 5_000);
        assert!(matches!(&end, CloseOnlyEnd::Filled(_)), "{end:?}: {}", r.buf.text());
        let p = all_posts(&r);
        assert_eq!(p.len(), 1);
        let sent = r.buf.lines().iter().find(|v| v["kind"] == "paper_order").and_then(|v| v["t_ms"].as_i64()).unwrap_or(0);
        assert!(sent >= ny_ms("2026-10-08", 14, 30), "not before 14:30 of T-1");
        assert!(r.log.borrow().len() - gets < 40, "no request loop while it waits: {}", r.log.borrow().len() - gets);
        // A kill file written during the wait ends the run at once: Refused, no order, and no more sleep.
        let (mut r, s) = orig_at("co-kill-wait", &held_world(), true, ny_ms("2026-10-08", 11, 35));
        s.unwrap();
        let t = Rc::new(std::cell::Cell::new(ny_ms("2026-10-08", 11, 35)));
        set_now(&r, t.get(), 12.0);
        let (t1, t2, stop, sleeps) = (t.clone(), t.clone(), r.dir.join("STOP"), Rc::new(std::cell::Cell::new(0u32)));
        let (sl1, sl2) = (sleeps.clone(), sleeps.clone());
        let mut now = move || t1.get();
        let mut sleep = move |ms: u64| {
            sl1.set(sl1.get() + 1);
            t2.set(t2.get() + ms as i64);
            if sl1.get() == 10 {
                std::fs::write(&stop, "stop").unwrap();
            }
        };
        let end = r.h.close_only_run(&mut now, &mut sleep, 5_000, 15 * 3600 + 55 * 60);
        assert!(matches!(&end, CloseOnlyEnd::Refused(t) if t.contains("kill file")), "{end:?}");
        assert_eq!(sl2.get(), 10, "no sleep after the kill file");
        assert!(oposts(&r).is_empty());
        // The window opens after the end time of the run: the run ends at once.
        let (mut r, s) = orig_at("co-not-due-until", &held_world(), true, ny_ms("2026-10-08", 11, 35));
        s.unwrap();
        assert!(matches!(co_run(&mut r, ny_ms("2026-10-08", 11, 35), (14, 0), 5_000), CloseOnlyEnd::NotDue(_)));
        assert!(oposts(&r).is_empty());
    }

    #[test]
    fn the_close_only_run_sells_the_call_with_the_deterministic_client_id_and_reports_the_end() {
        let t0 = ny_ms("2026-10-08", 14, 30);
        let w = held_world();
        let (mut r, s) = orig_at("co-fill", &w, true, t0);
        s.unwrap();
        let end = co_run(&mut r, t0, (15, 55), 5_000);
        assert!(matches!(&end, CloseOnlyEnd::Filled(_)) && end.line().starts_with("CLOSE FILLED: ") && end.code() == 0, "{end:?}");
        let p = all_posts(&r);
        assert_eq!(p.len(), 1, "{}", r.buf.text());
        assert_eq!((p[0]["side"].as_str(), p[0]["symbol"].as_str(), p[0]["limit_price"].as_str(), p[0]["time_in_force"].as_str(), p[0]["client_order_id"].as_str()), (Some("sell"), Some(OSYM), Some("12.00"), Some("day"), Some(FIXED_ID)));
        assert_eq!(w.borrow().pos, 0);
        assert!(r.buf.lines().iter().any(|v| v["kind"] == "paper_close_only_end"));
        // A close that does not fill before the end time: CLOSE NOT FILLED, exit 1, one working order, no cancel (it ends itself at the close of the day).
        let w = held_world();
        let (mut r, s) = orig_at("co-notfilled", &w, true, t0);
        s.unwrap();
        w.borrow_mut().hold = true;
        let end = co_run(&mut r, t0, (14, 40), 30_000);
        assert!(matches!(&end, CloseOnlyEnd::NotFilled(t) if t.contains("still held")) && end.line().starts_with("CLOSE NOT FILLED: ") && end.code() == 1, "{end:?}");
        assert_eq!(oposts(&r).len(), 1, "one working order, no second close while it is open");
        assert!(r.log.borrow().iter().all(|q| q.method != Method::Delete), "the working close is left at the broker");
        assert_eq!(w.borrow().pos, 1);
        // The next close of the day (the first one was cancelled by a person) has a counter id, not the deterministic one.
        let w = held_world();
        let (mut r, s) = orig_at("co-second-id", &w, false, t0);
        s.unwrap();
        w.borrow_mut().hold = true;
        set_now(&r, t0, 12.0);
        r.h.poll(&inp(t0, 700.0, 700.1));
        w.borrow_mut().orders.iter_mut().find(|o| o.cid == FIXED_ID).unwrap().status = "canceled".into();
        for k in 1..=2 {
            set_now(&r, t0 + k * 31_000, 12.0);
            r.h.poll(&inp(t0 + k * 31_000, 700.0, 700.1));
        }
        let ids: Vec<String> = all_posts(&r).iter().map(|b| b["client_order_id"].as_str().unwrap().to_string()).collect();
        assert_eq!(ids, vec![FIXED_ID.to_string(), "fa-2026-10-08-spy-opt-b-demo-SPYOPT-0001".to_string()], "the main loop makes the same first id");
        assert!(r.h.stop_request().is_none());
    }

    #[test]
    fn the_close_only_run_never_sends_an_order_that_opens_or_adds_and_keeps_the_cap_of_the_day() {
        let t0 = ny_ms("2026-10-08", 14, 30);
        let (mut r, s) = orig_at("co-never-buys", &held_world(), true, t0);
        s.unwrap();
        // At the one place that every order passes: a buy of the call, a buy of the stock, a sell of the stock.
        for (side, sym) in [(Side::Buy, OSYM), (Side::Buy, "SPY"), (Side::Sell, "SPY"), (Side::Buy, OTHER_SYM)] {
            r.h.submit(Tracked { side, symbol: sym.into(), qty: 1, limit: 12.0, mult: 100, decision_ms: t0, ..Tracked::blank() });
        }
        assert!(oposts(&r).is_empty(), "{}", r.buf.text());
        assert_eq!(refusal_text(&r).matches("close-only run: only a sell to close of an option contract goes").count(), 4, "{}", refusal_text(&r));
        // The decision path of the engine (a buy signal) cannot open either.
        decide(&mut r.h, 0, Side::Buy, 1, &spy(t0));
        assert!(oposts(&r).is_empty());
        // The cap of the day: at 9 orders the close (and its possible cancel) does not fit: refused, the run ends, nothing is sent.
        let (mut r, s) = orig_at("co-cap", &held_world(), true, t0);
        s.unwrap();
        r.h.orders_today = LIMITS.orders_per_day - 1;
        let end = co_run(&mut r, t0, (15, 55), 5_000);
        assert!(matches!(&end, CloseOnlyEnd::Refused(t) if t.contains("cap reached")) && end.line().starts_with("CLOSE REFUSED: ") && end.code() == 1, "{end:?}");
        assert!(oposts(&r).is_empty());
        // A kill file: no order.
        let (mut r, s) = orig_at("co-kill", &held_world(), true, t0);
        s.unwrap();
        std::fs::write(r.dir.join("STOP"), "stop").unwrap();
        let end = co_run(&mut r, t0, (15, 55), 5_000);
        assert!(matches!(&end, CloseOnlyEnd::Refused(t) if t.contains("kill file")), "{end:?}");
        assert!(oposts(&r).is_empty());
    }

    #[test]
    fn two_processes_send_one_close_the_second_waits_or_follows_the_first() {
        let t0 = ny_ms("2026-10-08", 14, 30);
        // (a) The close-only run sends first; the main loop sees the open order of its sleeve and sends none, and it does not stop.
        let w = held_world();
        w.borrow_mut().hold = true;
        let (mut c, s) = orig_at("2p-a-co", &w, true, t0);
        s.unwrap();
        let (mut m, s) = orig_at("2p-a-main", &w, false, t0);
        s.unwrap();
        set_now(&c, t0, 12.0);
        assert!(c.h.close_only_tick(t0).is_none());
        assert_eq!(all_posts(&c).len(), 1);
        for k in 1..=3 {
            set_now(&m, t0 + k * 31_000, 12.0);
            m.h.poll(&inp(t0 + k * 31_000, 700.0, 700.1));
        }
        assert!(oposts(&m).is_empty(), "the main loop sends no second close while an order of the sleeve is open: {}", m.buf.text());
        assert!(m.h.stop_request().is_none(), "waiting is not a stop: {:?}", m.h.stop_request());
        assert!(m.buf.text().contains("no close now"), "{}", m.buf.text());
        assert_eq!(w.borrow().orders.iter().filter(|o| o.side == "sell").count(), 1);
        // The close of the close-only run fills: the main loop sees its call gone and ends as a planned stop that names the sleeve's own close,
        // not as an exercise or a person's close.
        {
            let mut x = w.borrow_mut();
            x.orders.iter_mut().filter(|o| o.side == "sell").for_each(|o| o.status = "filled".into());
            x.pos = 0;
        }
        let t1 = t0 + 4 * 31_000 + OPTION_POSITION_EVERY_MS;
        set_now(&m, t1, 12.0);
        m.h.poll(&inp(t1, 700.0, 700.1));
        let why = m.h.failed.clone().unwrap_or_default();
        assert!(why.contains("sold to close by another process of the sleeve") && why.contains(FIXED_ID) && why.contains("not a breach"), "{why}: {}", m.buf.text());
        assert!(oposts(&m).is_empty());

        // (b) The main loop sends first; the close-only run starts with that order open (no refusal at the start), takes it over, reprices it, and sees the fill.
        let w = held_world();
        w.borrow_mut().hold = true;
        w.borrow_mut().submitted_at = crate::usage::format_utc(t0 / 1000);
        let (mut m, s) = orig_at("2p-b-main", &w, false, t0);
        s.unwrap();
        set_now(&m, t0, 12.0);
        m.h.poll(&inp(t0, 700.0, 700.1));
        assert_eq!(all_posts(&m).len(), 1);
        let (mut c, s) = orig_at("2p-b-co", &w, true, t0 + 2_000);
        let lines = s.expect("a close-only run starts while the close of the main loop is open");
        assert!(lines.iter().any(|l| l.contains("close-only run follows")), "{lines:?}");
        set_now(&c, t0 + 3_000, 12.0);
        assert!(c.h.close_only_tick(t0 + 3_000).is_none());
        assert!(oposts(&c).is_empty(), "no second close");
        assert!(c.h.tracked.iter().any(|t| t.open() && t.working && t.client_order_id == FIXED_ID), "the open close is followed");
        // The bid falls: within 5 minutes of the order's submit time no reprice; after them the close-only run reprices the order it follows (one
        // replacement; a new client id of the sleeve).
        set_now(&c, t0 + 10_000, 11.5);
        assert!(c.h.close_only_tick(t0 + 10_000).is_none());
        assert!(c.log.borrow().iter().all(|q| q.method != Method::Patch), "no reprice before 5 minutes: {}", c.buf.text());
        let t5 = t0 + 5 * 60_000 + 1_000;
        set_now(&c, t5, 11.5);
        assert!(c.h.close_only_tick(t5).is_none());
        let patches: Vec<Req> = c.log.borrow().iter().filter(|q| q.method == Method::Patch).cloned().collect();
        assert_eq!(patches.len(), 1, "{}", c.buf.text());
        let b: Value = serde_json::from_str(patches[0].body.as_deref().unwrap()).unwrap();
        assert_eq!(b["limit_price"].as_str(), Some("11.50"));
        assert!(b["client_order_id"].as_str().unwrap().starts_with("fa-2026-10-08-spy-opt-b-demo-SPYOPT-"));
        // The replacement fills at the broker: the close-only run ends with CLOSE FILLED.
        {
            let mut x = w.borrow_mut();
            x.orders.iter_mut().find(|o| o.status == "accepted").unwrap().status = "filled".into();
            x.pos = 0;
        }
        set_now(&c, t5 + 4_000, 11.5);
        let end = c.h.close_only_tick(t5 + 4_000);
        assert!(matches!(end, Some(CloseOnlyEnd::Filled(_))), "{end:?}: {}", c.buf.text());

        // (c) A race: both pass the reads, the other process sends the id a moment before this one. The broker refuses the duplicate: "another process
        // sent the close", not an API error and not a stop; the next loops wait.
        let w = held_world();
        w.borrow_mut().hold = true;
        w.borrow_mut().race_cid = Some(FIXED_ID.into());
        let (mut m, s) = orig_at("2p-c-main", &w, false, t0);
        s.unwrap();
        let before = m.h.orders_today;
        set_now(&m, t0, 12.0);
        m.h.poll(&inp(t0, 700.0, 700.1));
        assert_eq!(oposts(&m).len(), 1, "one attempt: {}", m.buf.text());
        assert_eq!((m.h.api_errors, m.h.stop_request(), m.h.orders_today), (0, None, before), "the refused duplicate is no API error, no stop and no order of this process");
        assert!(m.buf.text().contains("another process sent the close of the day"), "{}", m.buf.text());
        for k in 1..=3 {
            set_now(&m, t0 + k * 31_000, 12.0);
            m.h.poll(&inp(t0 + k * 31_000, 700.0, 700.1));
        }
        assert_eq!(oposts(&m).len(), 1, "no second POST while the other close is open");
        assert!(m.h.stop_request().is_none());
        assert_eq!(m.h.orders_today, before + 1, "the next read of the orders of the sleeve counts the order of the other process");

        // (d) The same race when the broker answers 409 (not 422): the same read-back by client id, the same result.
        let w = held_world();
        w.borrow_mut().hold = true;
        w.borrow_mut().race_cid = Some(FIXED_ID.into());
        w.borrow_mut().race_status = 409;
        let (mut m, s) = orig_at("2p-d-main", &w, false, t0);
        s.unwrap();
        let before = m.h.orders_today;
        set_now(&m, t0, 12.0);
        m.h.poll(&inp(t0, 700.0, 700.1));
        assert_eq!((oposts(&m).len(), m.h.api_errors, m.h.stop_request(), m.h.orders_today), (1, 0, None, before), "409: {}", m.buf.text());
        assert!(m.buf.text().contains("another process sent the close of the day"), "{}", m.buf.text());
    }

    #[test]
    fn a_new_entry_is_refused_when_its_close_window_is_open_already() {
        // An expiry of 7 days (the shortest that the rule takes) on the plain calendar: Monday 2026-09-28; T = Friday 09-25, T-1 = Thursday 09-24: the
        // window is not open on Monday 09-21, so the entry goes.
        let contracts = vec![contract("SPY260928C00700000", Some(900.0))];
        let q = vec![quote("SPY260928C00700000", Some(10.0), Some(10.4), 2)];
        let (mut r, s) = orig_with("b-window-ok", contracts.clone(), q.clone(), oworld(), true);
        s.unwrap();
        decide(&mut r.h, 0, Side::Buy, 1, &spy(T0));
        assert_eq!(oposts(&r).len(), 1, "{}", refusal_text(&r));
        // A calendar with only 09-21 and 09-28 as trading days (holidays between): T = 09-21 has no T-1, so the window starts early (fail closed) and is open.
        let w = oworld();
        w.borrow_mut().calendar = Some(vec![("2026-09-21".into(), "16:00".into()), ("2026-09-28".into(), "16:00".into())]);
        let (mut r, s) = orig_with("b-window-open", contracts, q, w, true);
        s.unwrap();
        decide(&mut r.h, 0, Side::Buy, 1, &spy(T0));
        assert!(oposts(&r).is_empty() && refusal_text(&r).contains("close window of 6 e"), "{}", refusal_text(&r));
    }

    /// A fresh stock quote of the close (quote time ms, bid, ask).
    fn close_quote(bid: f64) -> Result<(i64, f64, f64), String> {
        Ok((T0 - 500, bid, bid + 0.1))
    }

    #[test]
    fn the_close_command_sells_at_most_the_ledger_position_and_never_buys() {
        // The account holds 2 SPY: 1 of spy-a and 1 of dcf-stocks. A close of spy-a sells its own 1, never B's share.
        let w = world();
        sleeve_order(&w, "fa-2026-09-18-spy-a-demo-SPY-0001", "buy", "filled");
        sleeve_order(&w, "fa-2026-09-18-dcf-stocks-demo-SPY-0001", "buy", "filled");
        w.borrow_mut().pos = 2;
        let mut r = rig_build("close-ledger", &w, "spy-a", |h| h.with_close(false, false));
        started(&mut r).unwrap();
        let text = r.h.close_send(T0, close_quote(700.003)).unwrap();
        let p = posts(&r);
        assert_eq!(p.len(), 1, "{text}");
        let b: Value = serde_json::from_str(p[0].body.as_deref().unwrap()).unwrap();
        assert_eq!((b["side"].as_str(), b["qty"].as_str(), b["limit_price"].as_str(), b["time_in_force"].as_str(), b["type"].as_str()), (Some("sell"), Some("1"), Some("700.01"), Some("day"), Some("limit")), "a limit of at least the bid, a day order");
        assert!(b["client_order_id"].as_str().unwrap().starts_with("fa-2026-09-21-spy-a-close-SPY-"), "{b}");
        assert_eq!(w.borrow().pos, 1, "B's share stays");
        // A second close: the sleeve holds nothing now, so nothing is sent (a close never buys).
        let e = r.h.close_send(T0 + 1000, close_quote(700.0)).unwrap_err();
        assert!(e.contains("holds nothing") && e.contains("never buys"), "{e}");
        assert!(posts(&r).iter().all(|q| q.body.as_deref().is_some_and(|b| b.contains("\"sell\""))), "never a buy");
        // The ledger balances: the close has the sleeve prefix, so a run of spy-a starts flat and counts the close in its cap.
        let mut a = rig_on("close-ledger-run", &w, Some("spy-a"));
        started(&mut a).unwrap();
        assert_eq!((a.h.broker_pos, a.h.orders_today), (0, 1));
        // A crossed or old quote refuses the close.
        let w2 = world();
        sleeve_order(&w2, "fa-2026-09-18-spy-a-demo-SPY-0001", "buy", "filled");
        w2.borrow_mut().pos = 1;
        let mut r = rig_build("close-quote", &w2, "spy-a", |h| h.with_close(false, false));
        started(&mut r).unwrap();
        assert!(r.h.close_send(T0, Ok((T0 - 500, 700.2, 700.1))).unwrap_err().contains("crossed"));
        assert!(r.h.close_send(T0, Ok((T0 - 60_000, 700.0, 700.1))).unwrap_err().contains("s old"));
        assert!(posts(&r).is_empty());
        // The option sleeve: a sell to close of the held call, a limit of at least its bid.
        let w = oworld();
        {
            let mut x = w.borrow_mut();
            x.pos = 1;
            x.avg_entry = 10.4;
            x.orders.push(OOrd { id: "b1".into(), cid: "fa-2026-09-18-spy-opt-b-demo-SPYOPT-0001".into(), symbol: OSYM.into(), side: "buy".into(), qty: 1, limit: "10.40".into(), status: "filled".into(), avg: None });
        }
        let (mut r, _) = orig_with("close-option", base_contracts(), vec![quote(OSYM, Some(10.003), Some(10.4), 2)], w.clone(), false);
        r.h = std::mem::replace(&mut r.h, PaperHook::new(Mode::DryRun, "SPY", "demo", PathBuf::from("/no/stop"), Box::new(Buf::default()), "", 1)).with_close(false, false);
        r.h.start(T0, Err("not read".into()), &r.dir.join("peak.json")).unwrap();
        r.h.close_send(T0, Err("not used".into())).unwrap();
        let p = oposts(&r);
        let b: Value = serde_json::from_str(p[0].body.as_deref().unwrap()).unwrap();
        assert_eq!((p.len(), b["symbol"].as_str(), b["side"].as_str(), b["limit_price"].as_str()), (1, Some(OSYM), Some("sell"), Some("10.01")));
        assert!(b["client_order_id"].as_str().unwrap().starts_with("fa-2026-09-21-spy-opt-b-close-SPYOPT-"));
    }

    #[test]
    fn the_close_command_is_refused_after_a_kill_without_after_kill_and_allowed_with_it() {
        let w = world();
        sleeve_order(&w, "fa-2026-09-18-spy-a-demo-SPY-0001", "buy", "filled");
        w.borrow_mut().pos = 1;
        let mut r = rig_build("close-kill", &w, "spy-a", |h| h.with_close(false, false));
        std::fs::write(r.dir.join("STOP"), "stop").unwrap();
        assert!(started(&mut r).unwrap_err().contains("needs --after-kill"));
        assert!(posts(&r).is_empty());
        let mut r = rig_build("close-after-kill", &w, "spy-a", |h| h.with_close(true, false));
        std::fs::write(r.dir.join("STOP"), "stop").unwrap();
        started(&mut r).unwrap();
        r.h.close_send(T0, close_quote(700.0)).unwrap();
        assert_eq!(posts(&r).len(), 1);
        let l = r.buf.lines();
        let start = l.iter().find(|v| v["kind"] == "paper_close_start").unwrap();
        assert_eq!((start["after_kill"].as_bool(), start["kill_file_present"].as_bool()), (Some(true), Some(true)), "the journal records the flag");
        assert!(l.iter().any(|v| v["kind"] == "paper_note" && v["note"].as_str().unwrap().contains("--after-kill")));
        // A run of the same sleeve is still refused by the kill file (only the close may run after a kill).
        let mut run = rig_on("close-kill-run", &w, Some("spy-a"));
        std::fs::write(run.dir.join("STOP"), "stop").unwrap();
        started(&mut run).unwrap();
        decide(&mut run.h, 0, Side::Sell, 1, &inp(T0 + 1000, 700.0, 700.1));
        assert!(posts(&run).is_empty());
    }

    #[test]
    fn the_close_command_may_run_after_a_sleeve_stop_and_after_the_account_stop() {
        let w = world();
        sleeve_order(&w, "fa-2026-09-18-spy-a-demo-SPY-0001", "buy", "filled");
        w.borrow_mut().pos = 1;
        // The sleeve stop: a P&L peak 1,801 USD above the P&L now (10% of the peak value 16,800 is 1,680) refuses a run of spy-a, and a close goes.
        let mut run = rig_on("close-sstop-run", &w, Some("spy-a"));
        std::fs::write(sleeve_peak_path(&run.dir.join("peak.json"), "spy-a"), "{\"peak_pnl\": 1800.0}").unwrap();
        assert!(started(&mut run).unwrap_err().contains("the sleeve stop of spy-a"));
        let mut r = rig_build("close-sstop", &w, "spy-a", |h| h.with_close(false, false));
        std::fs::write(sleeve_peak_path(&r.dir.join("peak.json"), "spy-a"), "{\"peak_pnl\": 1800.0}").unwrap();
        let lines = started(&mut r).unwrap();
        assert!(lines.iter().any(|l| l.contains("may run after the sleeve stop")), "{lines:?}");
        r.h.close_send(T0, close_quote(700.0)).unwrap();
        assert_eq!(posts(&r).len(), 1);
        // The account daily loss stop: a run is refused, a close goes (the stop is not set in the close either).
        let w = world();
        sleeve_order(&w, "fa-2026-09-18-spy-a-demo-SPY-0001", "buy", "filled");
        {
            let mut x = w.borrow_mut();
            x.pos = 1;
            x.last_equity = Some(100_000.0);
            x.equity = 97_500.0;
        }
        assert!(started(&mut rig_on("close-astop-run", &w, Some("spy-a"))).unwrap_err().contains("account daily loss stop"));
        let mut r = rig_build("close-astop", &w, "spy-a", |h| h.with_close(false, false));
        started(&mut r).unwrap();
        r.h.close_send(T0, close_quote(700.0)).unwrap();
        assert_eq!(posts(&r).len(), 1, "{}", r.buf.text());
        assert!(r.h.stop_request().is_none());
    }

    #[test]
    fn at_the_cap_one_closing_order_goes_the_report_shows_a_note_and_a_second_one_is_refused() {
        let w = world();
        sleeve_order(&w, "fa-2026-09-18-spy-a-demo-SPY-0001", "buy", "filled");
        for k in 1..=5 {
            sleeve_order(&w, &format!("fa-2026-09-21-spy-a-demo-SPY-{k:04}"), "buy", "canceled");
        }
        {
            let mut x = w.borrow_mut();
            x.pos = 1;
            x.fill = false; // the close does not fill
        }
        // A run is at the cap (5 orders and 5 cancels): it refuses. The close goes once, with the id of the closing order above the cap.
        let mut run = rig_on("cap-run", &w, Some("spy-a"));
        started(&mut run).unwrap();
        decide(&mut run.h, 0, Side::Sell, 1, &inp(T0 + 1000, 700.0, 700.1));
        assert!(posts(&run).is_empty());
        let mut r = rig_build("cap-close", &w, "spy-a", |h| h.with_close(false, false));
        started(&mut r).unwrap();
        r.h.close_send(T0, close_quote(700.0)).unwrap();
        let p = posts(&r);
        assert_eq!(p.len(), 1, "{}", r.buf.text());
        let cid = serde_json::from_str::<Value>(p[0].body.as_deref().unwrap()).unwrap()["client_order_id"].as_str().unwrap().to_string();
        assert!(cid.starts_with("fa-2026-09-21-spy-a-closecap-SPY-"), "{cid}");
        assert!(r.h.stop_request().is_none(), "the cap does not stop the close");
        // It is cancelled (not filled); a second close is refused: one closing order above the cap a day.
        w.borrow_mut().orders.last_mut().unwrap().status = "canceled".into();
        let mut r2 = rig_build("cap-close-2", &w, "spy-a", |h| h.with_close(false, false));
        started(&mut r2).unwrap();
        let e = r2.h.close_send(T0 + 60_000, Ok((T0 + 59_500, 700.0, 700.1))).unwrap_err();
        assert!(e.contains("a second one is refused"), "{e}");
        assert!(posts(&r2).is_empty());
        // The report: 9 orders of the sleeve (the cap is reached) and the closing order above the cap with its cancel (11 in all): a note, no breach.
        let mut d = rep_data();
        d.orders = (1..=9).map(|n| rep_order(n, "SPY", if n % 2 == 1 { Side::Buy } else { Side::Sell }, 1, 1, 700.0, 700.0, n as i64 * 120)).collect();
        d.orders.push(ReportOrder { cid: "fa-2026-09-21-spy-a-closecap-SPY-0010".into(), status: "canceled".into(), filled_qty: 0, filled_avg: 0.0, ..rep_order(10, "SPY", Side::Sell, 1, 0, 0.0, 700.0, 1300) });
        d.positions = vec![("SPY".into(), UNITS_PER_SHARE)];
        d.prices.spy_raw = vec![("2026-09-21".into(), 700.0)];
        let rep = evaluate_report(&d, "2026-09-21", &report_env(), None);
        assert!(rep.breaches.is_empty(), "{:?}", rep.breaches);
        assert!(rep.lines.iter().any(|l| l.contains("closing order above the cap by a person") && l.contains("a note, not a breach")), "{:?}", rep.lines);
        // Two of them are a breach.
        d.orders.push(ReportOrder { cid: "fa-2026-09-21-spy-a-closecap-SPY-0011".into(), ..d.orders.last().unwrap().clone() });
        assert!(evaluate_report(&d, "2026-09-21", &report_env(), None).breaches.iter().any(|b| b.contains("closing orders above the cap")));
    }
