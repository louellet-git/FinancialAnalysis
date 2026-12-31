use super::*;

/// The result of the report of one date.
#[derive(Debug, Clone, PartialEq)]
pub struct Report {
    pub lines: Vec<String>,
    pub breaches: Vec<String>,
    /// The stops of one sleeve on a market move (its daily loss or its fall of 10% from its peak, with no order of it after the stop): a STOP of
    /// that sleeve only, not a BREACH. The run of that sleeve holds the stop; the other sleeves start (Quality and Risk, item 2, 2026-12-15).
    pub stops: Vec<String>,
    /// The sleeves whose stop is NOT CHECKABLE on the date (each has its line in `stops`). The breach gate refuses the start of these sleeves only.
    pub not_checkable: Vec<&'static str>,
}

impl Report {
    /// The last line: exactly `RISK PASS` or `RISK BREACH: <reasons>`.
    pub fn verdict(&self) -> String {
        if self.breaches.is_empty() {
            "RISK PASS".to_string()
        } else {
            format!("RISK BREACH: {}", self.breaches.join("; "))
        }
    }
}

/// The report of the New York date `date` against the envelope and the stops. `journal` is the order journal of the day, if it exists: it adds the
/// refusals, the errors and, for each order, the simulator fill next to the broker fill and the spread paid. The checks that read only the broker
/// are the ones that can breach.
pub fn evaluate_report(d: &ReportData, date: &str, e: &Envelope, journal: Option<&str>) -> Report {
    let mut lines = vec![];
    let mut breaches: Vec<String> = vec![];
    let mut stops: Vec<String> = vec![];
    let mut not_checkable: Vec<&'static str> = vec![];
    let (today, now_of_day) = crate::market::alpaca::ny_day(d.now_secs);
    // Before 16:20 New York the daily bar of today is not the close (the session is open, or the free plan is 15 minutes late).
    let open_bar = date == today && now_of_day < 16 * 3600 + 20 * 60;
    let last_bar = |sleeve: &str| open_bar && (sleeve == SLEEVE_STOCK || sleeve == SLEEVE_OPTION);
    let mut day: Vec<&ReportOrder> = d.orders.iter().filter(|o| o.date == date).collect();
    day.sort_by(|a, b| (a.submitted_secs, &a.cid).cmp(&(b.submitted_secs, &b.cid)));
    let count = |st: &str| day.iter().filter(|o| o.status == st).count();
    lines.push(format!("risk report of {date} (the broker, GET only): our orders {} (filled {}, canceled {}, rejected {}, other {})", day.len(), count("filled"), count("canceled"), count("rejected"), day.len() - count("filled") - count("canceled") - count("rejected")));
    // The capital of the day: the history point of the date, else the nearest earlier point, else the equity now.
    let capital = d.history.iter().rfind(|(h, _)| h.as_str() <= date).map(|(_, x)| *x).or(d.equity);
    // The capital of the 5% limit of an order: the equity at the close before the date (the `last_equity` of the order day), which the run sizes
    // its buys with. The close of the date itself comes after the orders: it moves the limit of an order that was sent before it. No earlier
    // point: the capital of the day.
    let order_capital = d.history.iter().rfind(|(h, _)| h.as_str() < date).map(|(_, x)| *x).or(capital);
    // The checks for each sleeve (the sleeve is a part of the client id): the caps, the types and the sleeve limits.
    let mut groups: std::collections::BTreeMap<String, Vec<&ReportOrder>> = Default::default();
    for o in &day {
        match sleeve_of_cid(&o.cid, e) {
            Some(n) => groups.entry(n).or_default().push(o),
            None => breaches.push(format!("order {} has no sleeve of the envelope in its client id", o.cid)),
        }
    }
    for (name, orders) in &groups {
        // A cancel counts as an order (control 6): an order with the status `canceled` was cancelled by a cancel request.
        let cancels = orders.iter().filter(|o| o.status == "canceled").count();
        lines.push(format!("  sleeve {name}: {} order(s) and {cancels} cancel(s)", orders.len()));
        // `fa algo close` may send ONE closing order above the cap of a day (a close reduces the risk): it and its cancel are a note, not a breach.
        // A second one is a breach.
        let above: Vec<&&ReportOrder> = orders.iter().filter(|o| is_close_cap_id(&o.cid, name)).collect();
        let above_n = above.first().map_or(0, |o| 1 + usize::from(o.status == "canceled"));
        if let Some(o) = above.first() {
            lines.push(format!("  sleeve {name}: closing order above the cap by a person: {} (status {}): a note, not a breach", o.cid, o.status));
        }
        if above.len() > 1 {
            breaches.push(format!("sleeve {name}: {} closing orders above the cap on {date}; at most one is allowed", above.len()));
        }
        let counted = orders.len() + cancels - above_n;
        // The cap of the day: 10 for each sleeve; for dcf-stocks control 6 g (the order-day formula, and no new order on another day).
        let cap = if name == SLEEVE_DCF {
            let rule_cap = match dcf_cap_of_day(d, date) {
                Ok(c) => Some(c),
                Err(why) => {
                    // Not an order day: an order of the rule is a BREACH (a close by a person is not one of them).
                    let rule_orders: Vec<&&ReportOrder> = orders.iter().filter(|o| !is_close_id(&o.cid, name)).collect();
                    if !rule_orders.is_empty() {
                        breaches.push(format!("sleeve {name}: {} order(s) on {date}, which is not an order day of 6 g ({why})", rule_orders.len()));
                    }
                    None
                }
            };
            // A day with a close by a person: the cap of the run's close (`dcf_person_cap`) for all the orders of the day, and the orders of the
            // rule alone stay inside the cap of the rule.
            if orders.iter().any(|o| is_close_id(&o.cid, name)) {
                if let Some(rc) = rule_cap {
                    let rule: Vec<&&ReportOrder> = orders.iter().filter(|o| !is_close_id(&o.cid, name)).collect();
                    let rule_n = rule.len() + rule.iter().filter(|o| o.status == "canceled").count();
                    if rc > 0 && rule_n > rc {
                        breaches.push(format!("sleeve {name}: {rule_n} orders and cancels of the rule on {date}, the cap of the order day is {rc}"));
                    }
                }
                dcf_person_cap(rule_cap)
            } else {
                rule_cap.unwrap_or(0)
            }
        } else {
            e.caps.max_orders_per_day
        };
        // The run refuses a new order when the order and its possible cancel do not both fit, so a day ends one below the cap (with a refusal) or at
        // the cap (the last order and its cancel). Both are the planned stop "cap reached", not a breach; only more than the cap is a breach.
        if cap > 0 && counted + 1 >= cap {
            lines.push(format!("  sleeve {name}: {CAP_REACHED_TEXT} ({counted} of {cap} orders a day): a planned stop, not a breach"));
        }
        let Some(sl) = e.sleeve.iter().find(|x| &x.name == name) else { continue };
        if cap > 0 && counted > cap {
            breaches.push(format!("sleeve {name}: {} orders and {cancels} cancels ({counted} in all without the one closing order above the cap; a cancel counts as an order) on {date}, the cap is {cap}", orders.len()));
        }
        let times: Vec<i64> = orders.iter().filter_map(|o| o.submitted_secs).collect();
        if let Some(w) = times.windows(e.caps.max_orders_per_minute + 1).find(|w| w[w.len() - 1] - w[0] < 60) {
            breaches.push(format!("sleeve {name}: more than {} orders inside 60 seconds (from {})", e.caps.max_orders_per_minute, crate::usage::format_utc(w[0])));
        }
        // 6 g: one order a name a day for dcf-stocks. The one exception (6 g amended): a fractional order that the broker rejected, then the whole-share
        // order of the same name in the same firing; and the steps of a close (the market part, a person's close). These are not a breach.
        if name == SLEEVE_DCF {
            let mut per: std::collections::BTreeMap<&str, usize> = Default::default();
            for o in orders.iter().filter(|o| !is_market_part_id(&o.cid) && !is_close_id(&o.cid, name) && !(o.status == "rejected" && o.qty_units % UNITS_PER_SHARE != 0)) {
                *per.entry(o.symbol.as_str()).or_insert(0) += 1;
            }
            for (sym, n) in per.iter().filter(|(_, n)| **n > 1) {
                breaches.push(format!("sleeve {name}: {n} orders for {sym} on {date}; one a name a day (6 g), except a rejected fractional order and its whole-share order"));
            }
        }
        // The notices of the 7 days before the date: a close by a person after one is named in a note.
        let week_before = crate::trading::calendar::parse_iso(date).map(|d| crate::trading::calendar::iso(d - 7)).unwrap_or_default();
        let notices: Vec<String> = d.events.iter().filter(|x| x.date.as_str() >= week_before.as_str() && x.date.as_str() <= date).map(|x| format!("{} {} {} x{}", x.kind, x.date, x.symbol, x.qty)).collect();
        for o in orders {
            let mult = order_mult(&o.symbol);
            let is_opt = mult != 1;
            // The sleeve dcf-stocks (6 g): its names come from its targets file (checked at the run). The one market order of the controls: a sell of
            // a part below one share in a close, with its own id (`-mpart-`). Each buy at most 5% of the sleeve capital.
            if name == SLEEVE_DCF {
                let market_part = is_market_part_id(&o.cid) && o.side == Side::Sell && o.qty_units < UNITS_PER_SHARE && o.kind == "market";
                if !(o.kind == "limit" || market_part) {
                    breaches.push(format!("order {} has the type '{}': a limit order, or the market sell of a part below one share in a close (6 g)", o.cid, o.kind));
                }
                if !e.task.time_in_force.contains(&o.tif) {
                    breaches.push(format!("order {} has the time in force '{}', not day", o.cid, o.tif));
                }
                if let (Some(l), Some(c), true) = (o.limit, order_capital, o.side == Side::Buy) {
                    let sleeve_capital = c * sl.capital_share_pct / 100.0;
                    let value = o.qty_units as f64 / UNITS_PER_SHARE as f64 * l;
                    if value > sleeve_capital * e.caps.max_order_pct_of_sleeve / 100.0 {
                        breaches.push(format!("order {} is worth {value:.2} USD, over {}% of the sleeve capital {sleeve_capital:.2} USD", o.cid, e.caps.max_order_pct_of_sleeve));
                    }
                }
                continue;
            }
            if is_close_id(&o.cid, name) {
                if o.side == Side::Buy {
                    breaches.push(format!("order {} has the id of a close by a person and is a buy", o.cid));
                }
                if !notices.is_empty() {
                    lines.push(format!("  sleeve {name}: closing order {} by a person after the broker notice(s) {}: a note, not a breach", o.cid, notices.join(", ")));
                }
                // The option sleeve's sale of the shares that an exercise left: a stock sell of its underlying, at most its ledger (checked at the send).
                if !is_opt && o.side == Side::Sell && sl.underlyings.as_ref().is_some_and(|u| u.contains(&o.symbol)) {
                    if o.kind != "limit" || !e.task.time_in_force.contains(&o.tif) {
                        breaches.push(format!("order {} is not a limit day order", o.cid));
                    }
                    continue;
                }
            }
            if o.kind != "limit" || !e.task.order_types.contains(&o.kind) {
                breaches.push(format!("order {} has the type '{}', not limit", o.cid, o.kind));
            }
            if !e.task.time_in_force.contains(&o.tif) {
                breaches.push(format!("order {} has the time in force '{}', not day", o.cid, o.tif));
            }
            if !sl.instruments.iter().any(|i| i == if is_opt { "option" } else { "stock" }) {
                breaches.push(format!("order {} is {} but sleeve {name} allows {:?}", o.cid, if is_opt { "an option order" } else { "a stock order" }, sl.instruments));
            }
            let checked = if is_opt {
                sl.underlyings.as_ref().map(|u| (e.options.max_contracts, e.options.allowed && option::parse_occ(&o.symbol).is_some_and(|x| x.call && u.contains(&x.underlying) && e.options.underlyings.contains(&x.underlying))))
            } else {
                sl.symbols.as_ref().zip(sl.max_qty).map(|(sym, q)| (q, sym.contains(&o.symbol)))
            };
            let Some((max_qty, ok_symbol)) = checked else {
                breaches.push(format!("order {} is in sleeve {name}, whose limits this code cannot check", o.cid));
                continue;
            };
            if !ok_symbol {
                breaches.push(format!("order {} is for {}, which sleeve {name} does not allow (a long call of SPY or SPY shares)", o.cid, o.symbol));
            }
            if o.qty < 1 || o.qty > max_qty {
                breaches.push(format!("order {} has the quantity {}, sleeve {name} allows 1 to {max_qty}", o.cid, o.qty));
            }
            match (o.limit, order_capital) {
                (Some(l), Some(c)) => {
                    // The capital of the percent limit is the sleeve capital: the share of the sleeve times the account equity at the close before the day.
                    let sleeve_capital = c * sl.capital_share_pct / 100.0;
                    let value = o.qty as f64 * l * mult as f64;
                    if o.side == Side::Buy && value > sleeve_capital * e.caps.max_order_pct_of_sleeve / 100.0 {
                        breaches.push(format!("order {} is worth {value:.2} USD, over {}% of the sleeve capital {sleeve_capital:.2} USD", o.cid, e.caps.max_order_pct_of_sleeve));
                    }
                }
                _ => breaches.push(format!("order {}: the limit price or the sleeve value is not known, so the 5% cap cannot be checked", o.cid)),
            }
        }
    }
    // Long only: the running net of the filled orders up to the end of the date never goes below zero. The broker events count too (at the start of
    // their date: an exercise brings the shares that a person may then sell) and the adjustments (at the end of their date).
    let mut steps: Vec<(String, i64, String, i64, String)> = d.orders.iter().filter(|o| o.date.as_str() <= date).map(|o| (o.date.clone(), o.submitted_secs.unwrap_or(0), o.symbol.clone(), o.side.sign() * o.filled_units, o.cid.clone())).collect();
    let as_ledger: Vec<LedgerOrder> = d.orders.iter().filter_map(|o| Some(LedgerOrder { cid: o.cid.clone(), sleeve: known_sleeve_of(&o.cid)?, symbol: o.symbol.clone(), side: o.side, filled_units: o.filled_units })).collect();
    if let Ok(led) = build_ledger(&as_ledger, &d.events, &d.adjustments) {
        for x in led.iter().filter(|x| !x.cid.starts_with("fa-")) {
            let day = x.cid.get(3..13).unwrap_or("").to_string();
            if day.as_str() <= date {
                steps.push((day, if x.cid.starts_with("ev-") { i64::MIN } else { i64::MAX }, x.symbol.clone(), x.side.sign() * x.filled_units, x.cid.clone()));
            }
        }
    }
    steps.sort_by(|a, b| (&a.0, a.1, &a.4).cmp(&(&b.0, b.1, &b.4)));
    let mut net: std::collections::BTreeMap<String, i64> = Default::default();
    for (_, _, sym, q, cid) in &steps {
        let n = net.entry(sym.clone()).or_insert(0);
        *n += q;
        if *n < 0 {
            breaches.push(format!("a short position in {sym} after order {cid} (long only)"));
            *n = 0;
        }
    }
    // The daily loss and the sleeve stop.
    let at_date = d.history.iter().find(|(h, _)| h == date).map(|(_, x)| *x);
    let prev = d.history.iter().rfind(|(h, _)| h.as_str() < date).map(|(_, x)| *x);
    let (cur, base) = match (at_date, date == today) {
        (Some(c), _) => (Some(c), prev),
        (None, true) => (d.equity, d.last_equity.or(prev)),
        (None, false) => (None, None),
    };
    // The base of the account limits is the sum of the capitals of the sleeves that run on the date (Quality and Risk, 2026-11-30 and 2026-12-31).
    let running_pct = match running_sleeves(d, date) {
        Ok(r) => {
            lines.push(format!("  {}", r.line()));
            lines.extend(r.alerts().into_iter().map(|a| format!("  {a}")));
            Some(r.pct()).filter(|p| *p > 0.0)
        }
        Err(why) => {
            breaches.push(format!("the account limits cannot be checked: {why}"));
            None
        }
    };
    match (cur, base, running_pct) {
        (Some(_), Some(_), None) => lines.push("  no sleeve is known to run on this date: the account daily loss has no base and is not checked".into()),
        (Some(c), Some(b), Some(running_pct)) => {
            let loss = b - c;
            let sum = b * running_pct / 100.0;
            lines.push(format!("  equity {c:.2} USD against {b:.2} USD before: {:+.2} USD ({:+.2}%); the daily loss stop is {}% of {sum:.2} USD, the sum of the capitals of the sleeves that run ({running_pct}% of the equity)", c - b, (c - b) / b * 100.0, e.stops.daily_loss_pct));
            if loss > sum * e.stops.daily_loss_pct / 100.0 {
                breaches.push(format!("the daily loss {loss:.2} USD of the account is over {}% of {sum:.2} USD, the sum of the capitals of the sleeves that run", e.stops.daily_loss_pct));
            }
        }
        _ if !day.is_empty() => breaches.push("the daily loss cannot be checked: the equity of the day is not in the broker history".into()),
        _ => lines.push("  no order on this date: the daily loss is not checked".into()),
    }
    if let Some(c) = cur {
        let peak = d.history.iter().filter(|(h, _)| h.as_str() <= date).map(|(_, x)| *x).fold(c, f64::max);
        if c <= peak * (1.0 - e.stops.sleeve_drawdown_pct / 100.0) {
            breaches.push(format!("the equity {c:.2} USD is {}% or more below the peak {peak:.2} USD (the sleeve stop)", e.stops.sleeve_drawdown_pct));
        }
    }
    // The stops of each sleeve from its own history (the daily loss of 2% of its value at the previous close and the fall of 10% from its own peak
    // value), the same path
    // as the stops of the run. An account move without a sleeve move does not change them.
    for name in KNOWN_SLEEVES {
        let Some(h) = sleeve_history(d, e, name, date) else { continue };
        let Some(cap) = h.start_capital else {
            breaches.push(format!("sleeve {name}: its start capital is not known (no account equity in the broker history on or before {}; never today's equity)", h.start));
            continue;
        };
        // (Gate cycle 1, MAJ 2) A held name with no price for the date, or a failed price read, makes the stop NOT CHECKABLE, never a silent price. It is a
        // STOP of that sleeve only (Head of Staff, 2026-12-22): the breach gate refuses the start of this sleeve, and the other sleeves start.
        if !h.unpriced.is_empty() && stop_checkable_on(d, date) {
            not_checkable.push(name);
            let price = if last_bar(name) { "last bar value (at least 15 minutes old)" } else { "close" };
            stops.push(format!("sleeve {name}: STOP NOT CHECKABLE on {date}: no {price} for the held name(s) {}{}", h.unpriced.join(","), if d.price_errors.is_empty() { String::new() } else { format!(" (price reads that failed: {})", d.price_errors.join("; ")) }));
            continue;
        }
        if stop_checkable_on(d, date) {
            for (sym, from) in &h.last_price {
                lines.push(format!("  sleeve {name}: {sym} has no trade on {date} in the price source: it is valued at its {from}"));
            }
        }
        let Some(now) = h.path.iter().find(|(dd, _)| dd == date).map(|(_, x)| *x) else { continue };
        // ONE basis with the run (`sleeve_stop_numbers`).
        let n = sleeve_stop_numbers(cap, &h.path, now, date, 0.0);
        lines.push(format!("  sleeve {name}: its own P&L {now:+.2} USD, its value {:.2} USD (at the previous close {:.2} USD; its peak {:.2} USD) from a start capital of {cap:.2} USD ({}){}", n.value, n.prev_value, n.peak_value, h.start, if last_bar(name) && !h.marked.is_empty() { format!("; the price of {date} for {} is the last bar value (at least 15 minutes old)", h.marked.join(",")) } else { String::new() }));
        // A sleeve stop on a market move is a STOP of that sleeve only (item 2); an order of the sleeve after its stop is a BREACH (below).
        if n.day_stop() {
            stops.push(format!("sleeve {name}: the daily loss {:.2} USD is over {}% of its value at the previous close {:.2} USD", n.prev_value - n.value, e.stops.daily_loss_pct, n.prev_value));
        }
        if n.drawdown_stop() {
            stops.push(format!("sleeve {name}: its value {:.2} USD is {:.2} USD below its peak {:.2} USD, at least {}% of the peak (the sleeve stop)", n.value, n.peak_value - n.value, n.peak_value, e.stops.sleeve_drawdown_pct));
        }
        // The fall of 10% at the previous close holds the whole date: a buy of the sleeve on the date is an order after its stop.
        let prev_n = h.path.iter().rfind(|(dd, _)| dd.as_str() < date).map(|(dd, x)| sleeve_stop_numbers(cap, &h.path, *x, dd, 0.0));
        if let Some(p) = prev_n.filter(StopNumbers::drawdown_stop) {
            for o in day.iter().filter(|o| sleeve_of_cid(&o.cid, e).as_deref() == Some(name) && o.side == Side::Buy) {
                breaches.push(format!("sleeve {name}: order {} on {date} after its sleeve stop (its value {:.2} USD at the previous close was at least {}% below its peak {:.2} USD)", o.cid, p.value, e.stops.sleeve_drawdown_pct, p.peak_value));
            }
        }
    }
    // Control 4 (item 2): a stop holds its sleeve (an account stop: every sleeve) for the rest of its New York day. An order that opens or adds (a buy:
    // the sleeves are long only), submitted after the stop, is a BREACH. An order with no submit time counts as after (fail closed).
    for m in d.stop_marks.iter().filter(|m| m.date == date) {
        lines.push(format!("  stop of {} on {date} at {:02}:{:02}:{:02} New York ({})", m.scope, m.second / 3600, m.second % 3600 / 60, m.second % 60, m.source));
    }
    for o in day.iter().filter(|o| o.side == Side::Buy) {
        let Some(sleeve) = sleeve_of_cid(&o.cid, e) else { continue };
        let Some(m) = stop_mark_for(&d.stop_marks, &sleeve, date) else { continue };
        let after = o.submitted_secs.is_none_or(|t| {
            let (od, os) = crate::market::alpaca::ny_day(t);
            od.as_str() > date || (od == date && os > m.second)
        });
        if after {
            let at = o.submitted_secs.map(|t| crate::market::alpaca::ny_day(t).1).map_or("an unknown time".to_string(), |x| format!("{:02}:{:02}:{:02}", x / 3600, x % 3600 / 60, x % 60));
            breaches.push(format!("sleeve {sleeve}: order {} submitted at {at} New York on {date}, after the stop of {} at {:02}:{:02}:{:02} ({}): no order opens or adds after a stop on its day", o.cid, m.scope, m.second / 3600, m.second % 3600 / 60, m.second % 60, m.source));
        }
    }
    // Control 6 e: an exercise or assignment notice on this date (a notice with no date counts for today).
    if d.notices.iter().any(|n| n.as_str() == date) || (date == today && d.notices.iter().any(|n| n.is_empty())) {
        breaches.push(format!("an expiry, exercise or assignment notice on {date} (or one with no date)"));
    }
    // Control 6 e, the close window (2026-12-02): a call of the option sleeve that is still held at the end of a date on which its close window was
    // open (the date of T-1 or later) is a BREACH. The position at the end of the date comes from the ledger (the orders, the broker events and the
    // adjustments up to the date), so it is right for a past date too.
    for (sym, units) in held_options_at_end(d, SLEEVE_OPTION, date) {
        let Some(occ) = option::parse_occ(&sym) else { continue };
        let (from, from_secs) = option::close_window_from(&occ.expiry, &d.calendar);
        if option::close_window_open_at_end_of(&occ.expiry, date, &d.calendar) {
            let calendar_note = if d.calendar.span().is_none() { "; the market calendar was not read, so the window is counted from 7 days before the expiry" } else { "" };
            breaches.push(format!("6 e: the call {sym} is still held at the end of {date}, inside its close window (expiry {}): close it before the expiry (the window opened {from} {:02}:{:02} New York{calendar_note}; {} held)", occ.expiry, from_secs / 3600, from_secs % 3600 / 60, fmt_units(units)));
        }
    }
    // The reconcile of the sleeve ledgers (G5; the state now: it belongs to the report of today): for each symbol the broker total equals the sum of
    // the ledgers of the known sleeves (the net fills of their orders of the whole history, by the client id prefix), and no sleeve is short.
    // The adjustments of the date (a manual close outside the program, from the file on main).
    for a in d.adjustments.iter().filter(|a| a.date == date) {
        lines.push(format!("  adjustment of {date} ({ADJUSTMENTS_FILE}): sleeve {} removes {} {} (a manual close outside the program), valued at the {} {date}; reason: {}; by {}", a.sleeve, a.qty, a.symbol, if last_bar(&a.sleeve) { "last bar value (at least 15 minutes old) of" } else { "close of" }, a.reason, a.by_whom));
    }
    for ev in d.events.iter().filter(|x| x.date == date) {
        lines.push(format!("  broker event of {date}: {} {} x {} (the ledger gives it to the sleeve that holds the contract)", ev.kind, ev.qty, ev.symbol));
    }
    if date == today {
        let mut ours: std::collections::BTreeMap<String, i64> = Default::default();
        let mut by_sleeve: std::collections::BTreeMap<(String, String), i64> = Default::default();
        let orders: Vec<LedgerOrder> = d.orders.iter().filter_map(|o| Some(LedgerOrder { cid: o.cid.clone(), sleeve: known_sleeve_of(&o.cid)?, symbol: o.symbol.clone(), side: o.side, filled_units: o.filled_units })).collect();
        match build_ledger(&orders, &d.events, &d.adjustments) {
            Ok(led) => {
                for o in &led {
                    *ours.entry(o.symbol.clone()).or_insert(0) += o.side.sign() * o.filled_units;
                    *by_sleeve.entry((o.symbol.clone(), o.sleeve.to_string())).or_insert(0) += o.side.sign() * o.filled_units;
                }
            }
            Err(err) => breaches.push(err),
        }
        for (sym, q) in &d.positions {
            if ours.get(sym).copied().unwrap_or(0) != *q {
                breaches.push(format!("position not ours: the account holds {} {sym}; the sleeve ledgers (our orders of the whole history, the broker events and the adjustments) sum to {} (a position that no order of ours made)", fmt_units(*q), fmt_units(ours.get(sym).copied().unwrap_or(0))));
            }
        }
        for ((sym, sl), n) in &by_sleeve {
            if *n < 0 {
                breaches.push(format!("the ledger of sleeve {sl} is short {} {sym} (long only by sleeve)", fmt_units(*n)));
            }
        }
        for (sym, n) in &ours {
            if *n != 0 && !d.positions.iter().any(|(s, _)| s == sym) {
                breaches.push(format!("our orders net {} {sym} but the account holds none (closed, exercised or assigned by someone else)", fmt_units(*n)));
            }
        }
    }
    // The orders, with the journal when it exists.
    let pairs: Vec<Value> = journal.map(|j| j.lines().filter_map(|l| serde_json::from_str::<Value>(l).ok()).collect()).unwrap_or_default();
    let count_kind = |k: &str| pairs.iter().filter(|v| v["kind"] == k).count();
    if journal.is_some() {
        lines.push(format!("  journal of the day: refused {}, errors {}, stops {} (the stop reasons are in the journal)", count_kind("paper_refused"), count_kind("paper_error"), count_kind("paper_stop")));
    } else {
        lines.push("  no journal of the day on this machine: the lines below are the broker fields only".into());
    }
    for o in &day {
        let mut line = format!("  order {} {} {} {} limit {} status {}", o.cid, format!("{:?}", o.side).to_lowercase(), o.qty, o.symbol, o.limit.map_or("none".into(), |l| format!("{l:.2}")), o.status);
        if o.filled_qty > 0 {
            line.push_str(&format!(", broker fill {} at {:.4}", o.filled_qty, o.filled_avg));
        }
        if let Some(p) = pairs.iter().find(|v| v["kind"] == "paper_pair" && v["client_order_id"] == o.cid.as_str()) {
            let sim = p["simulator"]["fill_price"].as_f64();
            let (bid, ask) = (p["decision"]["bid"].as_f64(), p["decision"]["ask"].as_f64());
            match sim {
                Some(x) => line.push_str(&format!("; simulator fill {x:.4}")),
                None => line.push_str("; no simulator fill"),
            }
            if let (Some(b), Some(a)) = (bid, ask) {
                let mid = (a + b) / 2.0;
                if o.filled_qty > 0 && mid > 0.0 {
                    let paid = (o.filled_avg - mid) * o.side.sign() as f64;
                    line.push_str(&format!("; spread paid against the decision mid {mid:.4}: {paid:.4} per share ({:.2}% of the mid){}", paid / mid * 100.0, if option::parse_occ(&o.symbol).is_some() { " (option prices are indicative)" } else { "" }));
                }
            }
        }
        lines.push(line);
    }
    // The scorecard of each sleeve that the code runs (a measurement: it never makes a BREACH).
    let mut started = 0;
    for name in [SLEEVE_STOCK, SLEEVE_OPTION] {
        let Some(sl) = e.sleeve.iter().find(|x| x.name == name) else { continue };
        let fills: Vec<scorecard::SleeveFill> = d
            .orders
            .iter()
            .filter(|o| o.filled_qty > 0 && o.date.as_str() <= date && sleeve_of_cid(&o.cid, e).as_deref() == Some(name))
            .map(|o| scorecard::SleeveFill { date: o.date.clone(), symbol: o.symbol.clone(), qty: o.side.sign() * o.filled_qty, price: o.filled_avg, mult: order_mult(&o.symbol) })
            .collect();
        let Some(start) = fills.iter().map(|f| f.date.as_str()).min() else {
            lines.push(format!("  scorecard {name}: no fill yet, so no sleeve start"));
            continue;
        };
        started += 1;
        // The start capital: the account equity of the broker history on or before the start, never today's equity.
        let equity = d.history.iter().rfind(|(h, _)| h.as_str() <= start).map(|(_, x)| *x);
        let Some(equity) = equity else {
            lines.push(format!("  scorecard {name}: the account equity at the start ({start}) is not in the broker history, so the start capital is not known (today's equity is never used)"));
            continue;
        };
        let costs = journal.map(|_| {
            day.iter()
                .filter(|o| o.filled_qty > 0 && sleeve_of_cid(&o.cid, e).as_deref() == Some(name))
                .filter_map(|o| {
                    let p = pairs.iter().find(|v| v["kind"] == "paper_pair" && v["client_order_id"] == o.cid.as_str())?;
                    let mid = (p["decision"]["bid"].as_f64()? + p["decision"]["ask"].as_f64()?) / 2.0;
                    Some((o.filled_avg - mid) * o.side.sign() as f64 * o.filled_qty as f64 * order_mult(&o.symbol) as f64)
                })
                .sum::<f64>()
        });
        lines.extend(scorecard::scorecard(name, equity * sl.capital_share_pct / 100.0, &fills, &d.prices, date, costs).lines);
    }
    // S3: the scorecard of dcf-stocks (the build days, the forward test from the complete build, the benchmark lists of rule 6).
    if !d.targets.is_empty() {
        let fills: Vec<scorecard::UnitFill> = d.orders.iter().filter(|o| o.filled_units > 0 && o.date.as_str() <= date && known_sleeve_of(&o.cid) == Some(SLEEVE_DCF)).map(|o| (o.date.clone(), o.symbol.clone(), o.side.sign() * o.filled_units, o.filled_avg)).collect();
        let share = e.sleeve.iter().find(|x| x.name == SLEEVE_DCF).map_or(0.0, |x| x.capital_share_pct);
        // A targets file that no run used (no order, and replaced before its order days ended) is shown once and is not a build.
        let order_dates: Vec<String> = d.orders.iter().filter(|o| o.date.as_str() <= date && is_dcf_rule_id(&o.cid)).map(|o| o.date.clone()).collect();
        let (used, unused) = super::targets::used_targets(&d.targets, &order_dates, date);
        for (f, by) in &unused {
            lines.push(format!("  dcf-stocks: the targets file of {f} was not used (no order of the rule; the file of {by} replaced it): it is not a build"));
        }
        let first = used.iter().map(|(t, _)| t.as_str()).min().unwrap_or(date);
        // Fail closed: the first build that the report finds must be the one of the order task; else the start capital and the start of the forward
        // test would move with no note.
        let approved = d.first_build_date.as_deref();
        match d.history.iter().rfind(|(h, _)| h.as_str() <= first).map(|(_, x)| *x * share / 100.0) {
            _ if approved.is_some_and(|a| date < a) => lines.push(format!("  scorecard {SLEEVE_DCF}: the first build of the order task is {}, after this date: no scorecard", approved.unwrap_or_default())),
            _ if approved != Some(first) => lines.push(format!(
                "  scorecard {SLEEVE_DCF}: NO SCORECARD: the first build of the report is {first}, and first_build_date of the order task is {} ({ORDER_TASKS_FILE}): a person reads why they differ",
                approved.unwrap_or("not set or not readable")
            )),
            Some(cap) => {
                started += usize::from(!fills.is_empty());
                lines.extend(scorecard::dcf_scorecard(cap, &fills, &used, &d.benchmarks, &d.prices, date));
            }
            None => lines.push(format!("  scorecard {SLEEVE_DCF}: the account equity at the first build ({first}) is not in the broker history, so the start capital is not known (today's equity is never used)")),
        }
    }
    lines.push(format!("  sleeves with a record so far: {started} (with many sleeves one false 'better than the benchmark' is likely; a read needs 120 days and 30 closed trades)"));
    // The market days with no evidence of a run (12-01: the platform refused whole firings): a measurement, never a BREACH.
    for name in KNOWN_SLEEVES {
        if let Some((days, none)) = run_evidence(d, e, name, date) {
            lines.push(format!("  run evidence {name} (an order of the sleeve on the day; a firing refused by the platform leaves no broker trace, so the run log of the firings is the source for 'no run'):"));
            lines.extend(days.into_iter().map(|(dd, run)| format!("    {dd}: {}", if run { "run" } else { "no run or no signal (not distinguishable from the broker)" })));
            lines.push(format!("  scorecard {name}: {none} market day(s) with no evidence of a run (no order and no fill), counted apart from the scored days"));
        }
    }
    Report { lines, breaches, stops, not_checkable }
}

/// The option contracts that a sleeve holds at the end of the New York date `date`, from the ledger of the orders, the broker events and the
/// adjustments dated up to it: `(OCC symbol, units)`, only a long position. A ledger that cannot be built gives none (the other checks of the
/// report breach on it).
pub fn held_options_at_end(d: &ReportData, sleeve: &str, date: &str) -> Vec<(String, i64)> {
    let orders: Vec<LedgerOrder> = d.orders.iter().filter(|o| o.date.as_str() <= date).filter_map(|o| Some(LedgerOrder { cid: o.cid.clone(), sleeve: known_sleeve_of(&o.cid)?, symbol: o.symbol.clone(), side: o.side, filled_units: o.filled_units })).collect();
    let events: Vec<OptEvent> = d.events.iter().filter(|x| x.date.as_str() <= date).cloned().collect();
    let adjustments: Vec<Adjustment> = d.adjustments.iter().filter(|a| a.date.as_str() <= date).cloned().collect();
    let Ok(led) = build_ledger(&orders, &events, &adjustments) else { return vec![] };
    ledger_positions(&led).into_iter().filter(|(sym, _)| option::parse_occ(sym).is_some()).filter_map(|(sym, m)| m.get(sleeve).copied().filter(|q| *q > 0).map(|q| (sym, q))).collect()
}
