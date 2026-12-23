use super::*;

impl PaperHook {
    // ------------------------------------------------------------ step B: one long call

    /// The market calendar for the dates `today` to `expiry`: holidays and early closes (`GET /v2/calendar` on the paper host). A calendar that is
    /// held and has the expiry day is used again.
    pub(super) fn read_calendar(&mut self, today: &str, expiry: &str) -> Result<option::MarketCalendar, String> {
        if let Some(c) = self.opt.as_ref().and_then(|o| o.calendar.as_ref()).filter(|c| c.is_trading_day(expiry)) {
            return Ok(c.clone());
        }
        // The read starts 14 calendar days before today, so that the last trading days before an expiry are known also on the expiry day itself.
        let start = crate::trading::calendar::parse_iso(today).map(|d| crate::trading::calendar::iso(d - CALENDAR_BACK_DAYS)).ok_or_else(|| format!("the date '{today}' is not valid"))?;
        let v = self.call(Method::Get, &format!("/v2/calendar?start={start}&end={expiry}"), None).map_err(|e| format!("the market calendar is not readable: {e}"))?;
        let cal = option::MarketCalendar::parse(&v).map_err(|e| format!("the market calendar is not readable: {e}"))?;
        if let Some(o) = self.opt.as_mut() {
            o.calendar = Some(cal.clone());
        }
        Ok(cal)
    }

    /// The contract of an entry (control 6 b to d and A-158): the expiry nearest to 21 days; at that expiry, the strike nearest to the quote whose debit
    /// (limit x 100) is at most 5% of the sleeve capital and which passes every quote test of control 6 c. If none passes, the entry is refused.
    /// A real run also needs the market calendar (the expiry is a trading day) and an expiry that is not after the end of the order task.
    /// All prices are from the indicative feed. The age of a quote is measured from the read of the snapshots.
    fn option_entry(&mut self, spot: f64) -> Result<Chosen, Vec<String>> {
        let strict = self.tr.is_some();
        let today = crate::market::alpaca::ny_day(self.now_ms.div_euclid(1000)).0;
        let under = self.symbol.clone();
        let cap = self.facts.capital.map(|c| c * LIMITS.order_pct / 100.0);
        if strict && cap.is_none() {
            return Err(vec!["the sleeve capital is not known: the debit cannot be tested against the 5% cap".into()]);
        }
        let (from, to) = option::expiry_window(&today).map_err(|e| vec![e])?;
        // The reads of the option feed count in the request budget of the sleeve (the contract list and each chunk of snapshots).
        if strict && !self.budget.take(self.now_ms) {
            return Err(vec!["the request budget of the minute is used: the contract list is not read".into()]);
        }
        let list = {
            let feed = &mut self.opt.as_mut().ok_or_else(|| vec!["no option feed".to_string()])?.feed;
            feed.contracts(&under, &from, &to, spot - option::STRIKE_BELOW, spot * (1.0 + option::STRIKE_ABOVE_SHARE)).map_err(|e| vec![format!("the contract list is not readable: {e}")])?
        };
        let ranked = option::rank_contracts(&today, spot, &under, &list).map_err(|e| vec![e])?;
        let expiry = ranked.first().map(|c| c.expiry.clone()).ok_or_else(|| vec!["no strike is listed at the chosen expiry".to_string()])?;
        if strict {
            let cal = self.read_calendar(&today, &expiry).map_err(|e| vec![format!("{e}: fail closed, no entry")])?;
            if !cal.is_trading_day(&expiry) {
                return Err(vec![format!("the expiry {expiry} is not a trading day in the market calendar (a holiday or a weekend)")]);
            }
            // Control 6 e (2026-12-02): never open a call whose close window is open already (the program would sell it at once). With an expiry
            // of at least 7 days this cannot happen in a real calendar; the test keeps it so.
            if option::program_close_due(&expiry, self.now_ms.div_euclid(1000), &cal) {
                let (from, secs) = option::close_window_from(&expiry, &cal);
                return Err(vec![format!("the expiry {expiry}: its close window of 6 e opens {from} {:02}:{:02} New York and is open now, so no entry (the program would sell the call to close at once)", secs / 3600, secs % 3600 / 60)]);
            }
            match self.task_end.as_deref() {
                Some(end) if expiry.as_str() > end => return Err(vec![format!("the expiry {expiry} is after the end {end} of the order task: the position would outlive the permission, so no entry")]),
                Some(_) => {}
                None => return Err(vec!["the end date of the order task is not known: the expiry cannot be tested against it, so no entry".into()]),
            }
        }
        let days = crate::trading::calendar::parse_iso(&expiry).zip(crate::trading::calendar::parse_iso(&today)).map_or(0, |(e, t)| e - t);
        let mut why: Vec<String> = vec![];
        let mut tested = 0usize;
        // The strikes nearest the money first, in chunks of snapshots: the search stops at the first chunk that has a strike that passes.
        for chunk in ranked.chunks(option::QUOTE_CHUNK) {
            let symbols: Vec<String> = chunk.iter().map(|c| c.symbol.clone()).collect();
            if strict && !self.budget.take(self.now_ms) {
                return Err(vec!["the request budget of the minute is used: the option snapshots are not read".into(), why.join(" | ")]);
            }
            let quotes = {
                let feed = &mut self.opt.as_mut().ok_or_else(|| vec!["no option feed".to_string()])?.feed;
                feed.quotes(&symbols).map_err(|e| vec![format!("the option quotes are not readable: {e}")])?
            };
            let read_secs = (self.clock)();
            for c in chunk {
                tested += 1;
                let q = quotes.iter().find(|q| q.symbol == c.symbol);
                let (oi, oi_source) = match (q.and_then(|q| q.open_interest), c.open_interest) {
                    (Some(x), _) => (Some(x), "the snapshot"),
                    (None, Some(x)) => (Some(x), "the contract list (the count of the day before)"),
                    (None, None) => (None, "none"),
                };
                let eq = match option::check_entry_quote(q, oi, read_secs) {
                    Ok(eq) => eq,
                    Err(r) => {
                        if why.len() < 8 {
                            why.push(format!("contract {} (indicative feed): {}", c.symbol, r.join("; ")));
                        }
                        continue;
                    }
                };
                let limit = option::cents_down(eq.ask);
                let debit = limit * option::MULTIPLIER as f64;
                if let Some(cap) = cap.filter(|cap| debit > *cap + 1e-9) {
                    if why.len() < 8 {
                        why.push(format!("contract {}: the debit {debit:.2} USD (limit {limit:.2} x 100) is over {}% of the sleeve capital, {cap:.2} USD", c.symbol, LIMITS.order_pct));
                    }
                    continue;
                }
                let age = q.and_then(|q| q.quote_t).map_or(-1, |t| read_secs - t);
                return Ok(Chosen { symbol: c.symbol.clone(), expiry: c.expiry.clone(), strike: c.strike, bid: eq.bid, ask: eq.ask, limit, oi: oi.unwrap_or(0.0), oi_source, days, age_secs: age, tried: why.clone() });
            }
        }
        Err(vec![format!("no strike of the expiry {expiry} passes the debit cap of 6 b and the quote tests of 6 c ({tested} strikes tested, the nearest to {spot:.2} first)"), why.join(" | ")])
    }

    /// The close: the held contract, a bid, and a fresh quote (the age is measured from the read of the snapshot). The limit is the bid, never below it.
    pub(super) fn option_exit(&mut self) -> Result<Chosen, Vec<String>> {
        if self.tr.is_some() && !self.budget.take(self.now_ms) {
            return Err(vec!["the request budget of the minute is used: the option quote is not read".into()]);
        }
        let o = self.opt.as_mut().ok_or_else(|| vec!["no option feed".to_string()])?;
        let (sym, expiry) = o.contract.clone().ok_or_else(|| vec!["this run has no option contract to close".to_string()])?;
        let quotes = o.feed.quotes(std::slice::from_ref(&sym)).map_err(|e| vec![format!("contract {sym}: the option quote is not readable: {e}")])?;
        let now = (self.clock)();
        let q = quotes.iter().find(|q| q.symbol == sym);
        let eq = option::check_exit_quote(q, now).map_err(|mut v| {
            v.insert(0, format!("contract {sym} (indicative feed)"));
            v
        })?;
        let strike = option::parse_occ(&sym).map_or(0.0, |x| x.strike);
        Ok(Chosen { symbol: sym, expiry, strike, bid: eq.bid, ask: q.and_then(|q| q.ask).unwrap_or(0.0), limit: option::cents_up(eq.bid), oi: 0.0, oi_source: "not tested for a close", days: 0, age_secs: q.and_then(|q| q.quote_t).map_or(-1, |t| now - t), tried: vec![] })
    }

    pub(super) fn decision_option(&mut self, ctx: &DecisionCtx) {
        let mut t = Tracked { decision_id: Some(ctx.id), side: ctx.side, qty: ctx.qty.min(LIMITS.max_qty).max(0), mult: option::MULTIPLIER, decision_ms: ctx.input.read_ms, written: false, ..Tracked::blank() };
        if self.stopped {
            t.refused.push("the run is stopped: no new order".into());
            self.finish_refused(t);
            return;
        }
        // The trading window first: outside it no contract is chosen and no request is made.
        if let Some(why) = window_refusal(&self.window(), crate::market::alpaca::ny_day(self.now_ms.div_euclid(1000)).1, ctx.side) {
            t.refused.push(why);
            self.finish_refused(t);
            return;
        }
        // Control 6 a: no second entry while a position is held or a buy order is open. This is tested BEFORE the contract is chosen, so that a
        // refused entry never replaces the contract that the exit and the daily mark use.
        if ctx.side == Side::Buy && (self.broker_pos != 0 || self.open_qty(Side::Buy) > 0) {
            t.refused.push(format!("an option position is held or a buy order is open: at most one open option position for the sleeve (control 6 a), so no second entry (position {})", self.broker_pos));
            self.finish_refused(t);
            return;
        }
        let r = if ctx.side == Side::Buy { self.option_entry(ctx.input.mid()) } else { self.option_exit() };
        match r {
            Ok(c) => {
                println!("  OPTION {} (indicative feed): {} expiry {} ({} days) strike {:.2}, bid {:.2} ask {:.2}, limit {:.2}, max loss at entry {:.2} USD (limit x 100), open interest {:.0} from {}, quote age {} s", if ctx.side == Side::Buy { "to open" } else { "to close" }, c.symbol, c.expiry, c.days, c.strike, c.bid, c.ask, c.limit, c.limit * option::MULTIPLIER as f64, c.oi, c.oi_source, c.age_secs);
                self.log_soft(json!({"kind": "paper_contract", "decision_id": ctx.id, "price_source": "indicative", "symbol": c.symbol, "expiry": c.expiry, "strike": c.strike, "bid": c.bid, "ask": c.ask, "limit": c.limit, "open_interest": c.oi, "open_interest_source": c.oi_source, "quote_age_secs": c.age_secs, "days_to_expiry": c.days, "tried_before": c.tried}));
                t.symbol = c.symbol.clone();
                t.limit = c.limit;
                t.bid = c.bid;
                t.ask = c.ask;
                self.submit(t);
                // The contract that the run holds is set only after the broker accepted the order (or, in a dry run, the order was written).
                if ctx.side == Side::Buy && self.tracked.last().is_some_and(|x| x.refused.is_empty() && x.status != "failed") {
                    if let Some(o) = self.opt.as_mut() {
                        o.contract = Some((c.symbol, c.expiry));
                    }
                }
            }
            Err(reasons) => {
                t.refused = reasons;
                self.finish_refused(t);
            }
        }
    }

    /// The calendar for the ALERT of a held contract: the one that is held, else one read (a failed read is not repeated for 5 minutes). `None`: not
    /// known (a dry run, or the read failed): the ALERT then uses the early weekday rule.
    fn calendar_for_alert(&mut self, expiry: &str) -> Option<option::MarketCalendar> {
        self.tr.as_ref()?;
        if let Some(c) = self.opt.as_ref().and_then(|o| o.calendar.as_ref()).filter(|c| c.is_trading_day(expiry)) {
            return Some(c.clone());
        }
        if self.opt.as_ref().and_then(|o| o.calendar_failed_ms).is_some_and(|t| self.now_ms - t < 300_000) {
            return None;
        }
        let today = crate::market::alpaca::ny_day(self.now_ms.div_euclid(1000)).0;
        match self.read_calendar(&today, expiry) {
            Ok(c) => Some(c),
            Err(e) => {
                if let Some(o) = self.opt.as_mut() {
                    o.calendar_failed_ms = Some(self.now_ms);
                }
                self.log_soft(json!({"kind": "paper_error", "stage": "market calendar", "error": e}));
                None
            }
        }
    }

    /// Each loop of a step B run: the preview once, the mark of the held contract, the ALERT line, the check of the account positions and of the notices.
    pub(super) fn option_poll(&mut self, input: &Input) {
        let now_secs = self.now_ms.div_euclid(1000);
        if self.opt.as_ref().is_some_and(|o| !o.previewed) {
            if let Some(o) = self.opt.as_mut() {
                o.previewed = true;
            }
            self.option_preview(input.mid());
        }
        let held = self.opt.as_ref().and_then(|o| o.contract.clone()).filter(|_| self.broker_pos != 0);
        if let Some((sym, expiry)) = held {
            // The mark for the daily stop: the bid, zero with no bid or no snapshot (control 6 e). A failed read of the feed is a logged error and
            // counts with the API errors; the last mark stays (it is never set to zero by an error that nobody sees).
            let quote = self.opt.as_mut().map(|o| o.feed.quotes(std::slice::from_ref(&sym)));
            match quote {
                Some(Ok(v)) => {
                    let q = v.iter().find(|q| q.symbol == sym);
                    if q.is_none() {
                        self.log_soft(json!({"kind": "paper_note", "note": "the feed has no snapshot of the held contract: the mark is zero (control 6 e)", "symbol": sym}));
                    }
                    let mark = option::mark_bid(q);
                    if let Some(o) = self.opt.as_mut() {
                        o.mark = mark;
                        o.feed_errors = 0;
                    }
                }
                Some(Err(e)) => {
                    let n = self.opt.as_mut().map_or(0, |o| {
                        o.feed_errors += 1;
                        o.feed_errors
                    });
                    let e = self.clean(&e);
                    self.log_soft(json!({"kind": "paper_error", "stage": "option mark", "error": e, "feed_errors_in_a_row": n, "mark_kept": self.opt.as_ref().map(|o| o.mark)}));
                    if n >= MAX_API_ERRORS {
                        self.failed.get_or_insert(format!("{MAX_API_ERRORS} reads of the option feed failed in a row: the mark of the position is not known"));
                    }
                }
                None => {}
            }
            let cal = self.calendar_for_alert(&expiry);
            if let Some(line) = option::alert_line(&sym, &expiry, now_secs, cal.as_ref()) {
                let mark = self.opt.as_ref().map(|o| o.mark);
                println!("  {line}");
                self.log_soft(json!({"kind": "paper_alert", "alert": line, "mark_bid_indicative": mark}));
            }
            // 6 e by the program (G5): inside the close window (from 30 minutes before the deadline of the trading day before the last trading day
            // before the expiry, to the expiry day) the run sells the call to close by itself, whatever the signal (the ALERT stays). Never after a
            // stop or a kill: `submit` refuses then.
            if cal.as_ref().is_some_and(|c| option::program_close_due(&expiry, now_secs, c)) {
                self.program_close_step(input, "6 e: the close window (from 14:30 of the trading day before the last trading day before the expiry, to the expiry day); the program sells the call to close with one working order", true);
            }
        }
        if self.tr.is_some() && self.failed.is_none() && self.started {
            self.option_account_checks();
        }
    }

    /// Control 6 e: an option position that no order of ours made, or an exercise or assignment notice, is a stop of control 4.
    fn option_account_checks(&mut self) {
        let idle = !self.tracked.iter().any(Tracked::open);
        let due = self.opt.as_ref().is_some_and(|o| self.now_ms - o.last_position_read_ms >= OPTION_POSITION_EVERY_MS);
        if idle && due {
            if let Some(o) = self.opt.as_mut() {
                o.last_position_read_ms = self.now_ms;
            }
            if let Ok(v) = self.call(Method::Get, "/v2/positions", None) {
                if let Ok(ps) = parse_option_positions(&v) {
                    let ours = self.opt.as_ref().and_then(|o| o.contract.as_ref()).map(|c| c.0.clone());
                    let bad = ps.iter().find(|p| !(self.broker_pos != 0 && Some(&p.symbol) == ours.as_ref() && p.qty == self.broker_pos));
                    if let Some(p) = bad {
                        let why = format!("an option position that no order of ours made: {} quantity {} (our quantity {}): a stop of control 4 (control 6 e)", p.symbol, p.qty, self.broker_pos);
                        self.log_soft(json!({"kind": "paper_error", "stage": "position check", "error": why}));
                        self.failed.get_or_insert(why);
                    } else if self.broker_pos != 0 && !ps.iter().any(|p| Some(&p.symbol) == ours.as_ref()) {
                        // The close-only process of the sleeve (another container) may have sold the call: a filled sell of today with the
                        // sleeve's prefix that covers our quantity. That is a planned end of this loop (not a breach); else a stop of control 4.
                        if let Some(cid) = ours.as_deref().and_then(|sym| self.own_sell_today(sym)) {
                            let why = format!("our call was sold to close by another process of the sleeve (client id {cid}): the run ends (a planned stop, not a breach)");
                            self.log_soft(json!({"kind": "paper_note", "note": why}));
                            self.failed.get_or_insert(why);
                        } else {
                            let why = format!("our option position of {} quantity is gone from the account (exercise, assignment or a person closed it): a stop of control 4 (control 6 e)", self.broker_pos);
                            self.log_soft(json!({"kind": "paper_error", "stage": "position check", "error": why}));
                            self.failed.get_or_insert(why);
                        }
                    }
                }
            }
        }
        let due = self.opt.as_ref().is_some_and(|o| self.now_ms - o.last_notice_read_ms >= OPTION_NOTICE_EVERY_MS);
        if due && self.failed.is_none() {
            if let Some(o) = self.opt.as_mut() {
                o.last_notice_read_ms = self.now_ms;
            }
            let after = ny_midnight(self.now_ms.div_euclid(1000) - 86_400);
            if let Ok(Value::Array(n)) = self.call(Method::Get, &format!("/v2/account/activities?activity_types={OPTION_EVENT_TYPES}&after={after}"), None) {
                if !n.is_empty() {
                    let why = format!("{} expiry, exercise or assignment notice(s): a stop of control 4 (control 6 e)", n.len());
                    self.log_soft(json!({"kind": "paper_error", "stage": "notice check", "error": why}));
                    self.failed.get_or_insert(why);
                }
            }
        }
    }

    /// At the first input of a step B run: what the run would choose now, and the result of each check of control 6 (a read of the data, no order).
    fn option_preview(&mut self, spot: f64) {
        println!("  OPTION PREVIEW (step B, a long {} call; all option prices are from the indicative feed, not OPRA):", self.symbol);
        let held = self.opt.as_ref().and_then(|o| o.contract.clone()).filter(|_| self.broker_pos != 0);
        if let Some((sym, exp)) = held {
            println!("    the run holds {sym} (expiry {exp}); control 6 a: no second option position; the rule may sell it to close at the bid");
            self.log_soft(json!({"kind": "paper_option_preview", "holds": sym}));
            return;
        }
        match self.option_entry(spot) {
            Ok(c) => {
                println!("    would choose {} expiry {} ({} days; rule 7 to 45, nearest to {}), strike {:.2} (the nearest to the SPY mid {spot:.2} that passes 6 c; a dry run does not read the account, so the 5% cap of the sleeve is not applied here: a --send run can choose a strike further out), indicative bid {:.2} ask {:.2}", c.symbol, c.expiry, c.days, option::TARGET_DAYS, c.strike, c.bid, c.ask);
                println!("    6 b: limit {:.2} x 100 = max loss {:.2} USD (counts for the 5% cap, the 10% position limit, the gross exposure and the cash)", c.limit, c.limit * option::MULTIPLIER as f64);
                println!("    6 c: limit {:.2} is at most the ask {:.2}; quote age {} s (at most {}); spread {:.1}% of the mid (at most {:.0}%); open interest {:.0} from {} (at least {:.0}): all pass", c.limit, c.ask, c.age_secs, option::MAX_QUOTE_AGE_SECS, (c.ask - c.bid) / ((c.ask + c.bid) / 2.0) * 100.0, option::MAX_SPREAD_SHARE * 100.0, c.oi, c.oi_source, option::MIN_OPEN_INTEREST);
                println!("    6 a: at most one open option position, 1 contract, no short leg, no multi-leg order, the program never exercises; 6 e: ALERT lines from the first loop of the last two trading days before {}", c.expiry);
                if self.tr.is_none() {
                    println!("    (a dry run does not read the account or the market calendar: the 5% cap of the sleeve, the cash, the trading day of the expiry and the end of the task are checked in a --send run)");
                }
                self.log_soft(json!({"kind": "paper_option_preview", "price_source": "indicative", "symbol": c.symbol, "expiry": c.expiry, "strike": c.strike, "bid": c.bid, "ask": c.ask, "limit": c.limit, "max_loss": c.limit * option::MULTIPLIER as f64, "open_interest": c.oi, "open_interest_source": c.oi_source, "quote_age_secs": c.age_secs, "days_to_expiry": c.days}));
            }
            Err(r) => {
                println!("    the run would REFUSE an entry now: {}", r.join("; "));
                self.log_soft(json!({"kind": "paper_option_preview", "refused": r}));
            }
        }
    }

    /// `flat_at_close`: between the no-new time and the latest time the program sells our long position (a limit at the bid, a day order). It tries
    /// again every 30 s while no sell is open. It never runs after a stop or a kill (`submit` refuses then), and the cap of 10 orders holds.
    pub(super) fn flat_at_close_step(&mut self, input: &Input) {
        if !self.flat_at_close {
            return;
        }
        let w = self.window();
        let tod = crate::market::alpaca::ny_day(self.now_ms.div_euclid(1000)).1;
        if tod < w.no_new || tod >= w.latest {
            return;
        }
        self.program_close_step(input, "flat at the close: the task asks the program to close our position", false);
    }

    /// A close that the program makes by itself (flat at the close, 6 e): a sell of our position with a limit at the bid, a day order. It tries again
    /// every 30 s while no sell is open and the position is held. Never after a stop, a kill or a failure (`submit` refuses a stopped run and a kill
    /// file), and the cap of 10 orders holds. The engine follows the fill (`check_syncs`).
    pub(super) fn program_close_step(&mut self, input: &Input, note: &str, working: bool) {
        if self.stopped || self.failed.is_some() || self.broker_pos <= 0 || !(self.tr.is_none() || self.started) {
            return;
        }
        let last_try = self.last_flat_try_ms.max(self.last_expiry_close_try_ms);
        if self.open_qty(Side::Sell) > 0 || (last_try > 0 && self.now_ms - last_try < 30_000) {
            return;
        }
        self.last_flat_try_ms = self.now_ms;
        self.last_expiry_close_try_ms = self.now_ms;
        // 6 e, two processes (the main loop and a close-only firing, no shared disk): the broker is the only common truth. No new close while an order
        // of the sleeve is open at the broker; the ids of the closes that the other process sent are learned first.
        if working && self.is_option() && self.tr.is_some() {
            if let Err(why) = self.close_precheck() {
                self.log_soft(json!({"kind": "paper_note", "note": "no close now: another close of the sleeve is open at the broker, or the orders of the sleeve are not readable; it is read again in 30 s", "why": why}));
                return;
            }
            if self.broker_pos <= 0 || self.open_qty(Side::Sell) > 0 {
                return; // the precheck took over an open close (close-only), or the close of the other process filled
            }
        }
        let qty = self.broker_pos.min(LIMITS.max_qty);
        let mut t = Tracked { decision_id: None, side: Side::Sell, qty, decision_ms: input.read_ms, written: false, ..Tracked::blank() };
        if working && self.is_option() {
            let date = crate::market::alpaca::ny_day(self.now_ms.div_euclid(1000)).0;
            t.fixed_id = Some(self.fixed_close_id(&date));
        }
        if self.is_option() {
            t.mult = option::MULTIPLIER;
            match self.option_exit() {
                Ok(c) => {
                    t.symbol = c.symbol;
                    t.limit = c.limit;
                    t.bid = c.bid;
                    t.ask = c.ask;
                }
                Err(r) => {
                    t.refused = r;
                    self.finish_refused(t);
                    return;
                }
            }
        } else {
            t.symbol = self.symbol.clone();
            t.limit = cents(input.bid);
            t.bid = input.bid;
            t.ask = input.ask;
        }
        self.log_soft(json!({"kind": "paper_note", "note": note, "qty": qty, "symbol": t.symbol}));
        self.closing_by_program = working;
        self.submit(t);
        self.closing_by_program = false;
        // 6 e: ONE working day order (no cancel after 30 s, so the cap is not spent); its limit follows the bid at most every 5 minutes.
        if working {
            if let Some(last) = self.tracked.last_mut().filter(|x| x.decision_id.is_none() && x.refused.is_empty() && !x.dry) {
                last.working = true;
            }
        }
    }
}
