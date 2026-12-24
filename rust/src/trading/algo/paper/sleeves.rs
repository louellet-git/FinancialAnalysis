use super::*;

/// The known sleeve of a client id: `fa-<date>-<sleeve>-...` for a sleeve of `KNOWN_SLEEVES`, or the old form without the sleeve
/// (`fa-<date>-<strategy>-<tag>-NNNN`: the stock tag is the sleeve spy-a, the option tag the sleeve spy-opt-b). `None`: no known prefix.
pub fn known_sleeve_of(cid: &str) -> Option<&'static str> {
    let tail = id_tail(cid)?;
    if let Some(sl) = KNOWN_SLEEVES.iter().find(|sl| tail.starts_with(&format!("-{sl}-"))) {
        return Some(sl);
    }
    // The old form of step A and step B (before the sleeves were in the id) is of the strategy demo only.
    ["demo"].iter().find_map(|st| {
        let t = tail.strip_prefix(&format!("-{st}-"))?;
        SYMBOLS.iter().find_map(|u| if t.starts_with(&format!("{}-", option_tag(u))) { Some(SLEEVE_OPTION) } else if t.starts_with(&format!("{u}-")) { Some(SLEEVE_STOCK) } else { None })
    })
}

/// Is this a client id of the sleeve, the strategy and the tag (on any day)? `fa-<date>-<sleeve>-<strategy>-<tag>-NNNN`, or the old form of the
/// same sleeve.
pub fn is_sleeve_id(cid: &str, sleeve: &str, strategy: &str, tag: &str) -> bool {
    let Some(tail) = id_tail(cid) else { return false };
    tail.starts_with(&format!("-{sleeve}-{strategy}-{tag}-")) || (tail.starts_with(&format!("-{strategy}-{tag}-")) && known_sleeve_of(cid) == Some(sleeve))
}

/// The strategy part of the client id of a close by a person (`fa algo close`): `fa-<date>-<sleeve>-close-<tag>-NNNN`. It has the sleeve prefix, so
/// the ledger of the sleeve keeps it, and a run of the sleeve counts it (the cap, the next counter, the orders that it knows).
pub const CLOSE_ID: &str = "close";

/// The same for the one closing order of a day that `fa algo close` may send above the cap of the sleeve: `fa-<date>-<sleeve>-closecap-<tag>-NNNN`.
/// The report shows it as a note, not as a BREACH; a second one is refused.
pub const CLOSE_CAP_ID: &str = "closecap";

/// Is this the client id of a closing order above the cap of the sleeve (`fa-<date>-<sleeve>-closecap-...`)?
pub fn is_close_cap_id(cid: &str, sleeve: &str) -> bool {
    id_tail(cid).is_some_and(|t| t.starts_with(&format!("-{sleeve}-{CLOSE_CAP_ID}-")))
}

/// The id segment of the one market order of the controls (6 g): the sell of a part below one share in a close of the sleeve dcf-stocks.
pub const MARKET_PART_ID: &str = "mpart";

/// Is this the id of the market sell of a part below one share (`fa-<date>-dcf-stocks-mpart-...`)?
pub fn is_market_part_id(cid: &str) -> bool {
    id_tail(cid).is_some_and(|t| t.starts_with(&format!("-{SLEEVE_DCF}-{MARKET_PART_ID}-")))
}

/// The cap of a day of the sleeve dcf-stocks (6 g) in the report: the latest targets file on main on or before the date (`ReportData::targets`)
/// makes the date an order day or not; on an order day the cap is the formula of `targets::order_day_cap` on the names of the file and the names
/// that the sleeve held before the date (an upper bound of the names whose target is not the held position). `Err(reason)`: not an order day.
pub fn dcf_cap_of_day(d: &ReportData, date: &str) -> Result<usize, String> {
    let Some((tdate, _)) = d.targets.iter().filter(|(t, _)| t.as_str() <= date).max_by(|a, b| a.0.cmp(&b.0)) else {
        return Err("no targets file on main on or before it".into());
    };
    let k = super::targets::order_day(tdate, date).ok_or_else(|| format!("the targets of {tdate} allow their date and the next {} market days", super::targets::EXTRA_ORDER_DAYS))?;
    // 6 g: n = the names whose target is not the held position: on the order day, the names that got an order of the rule; on an extra day, the
    // names of the order day that are not filled before it (`dcf_remaining`, the same count as the run).
    let n = if k == 0 {
        d.orders.iter().filter(|o| o.date == date && is_dcf_rule_id(&o.cid)).map(|o| o.symbol.as_str()).collect::<std::collections::BTreeSet<_>>().len()
    } else {
        dcf_remaining(&d.orders, tdate, date).len()
    };
    Ok(super::targets::order_day_cap(n))
}

/// The cap of a day with a close by a person in dcf-stocks (control 6; gate cycle 2 NEW-2 and cycle 3 item 3): max(the order-day cap of 6 g, the
/// 10 of a day). A person's close never runs the plan, so the cap of the rule can be 0 (another day) or small (an extra day with few names). The
/// ONE function of the run (`TargetsRun::person_cap`) and of the report; the one closing order above it (`-closecap-`, and its cancel) is on top.
pub fn dcf_person_cap(order_day_cap: Option<usize>) -> usize {
    order_day_cap.unwrap_or(0).max(LIMITS.orders_per_day)
}

/// Is this the id of an order of the rule of dcf-stocks (`fa-<date>-dcf-stocks-targets-...`)?
pub fn is_dcf_rule_id(cid: &str) -> bool {
    id_tail(cid).is_some_and(|t| t.starts_with(&format!("-{SLEEVE_DCF}-targets-")))
}

/// 6 g, the extra days: the names of the order day `day0` that are not filled before `before`, each with its side and remaining units. The last
/// order of the rule of a name on `day0` gives its quantity (the order day's plan; after a rejected fractional order, its whole-share order); the
/// fills of the orders of the rule of that name on the same side from `day0` up to the day before `before` reduce it. The run (from the broker
/// history, so a new container has it) and the report use this one function.
pub fn dcf_remaining(orders: &[ReportOrder], day0: &str, before: &str) -> std::collections::BTreeMap<String, (Side, i64)> {
    let mut last: std::collections::BTreeMap<&str, &ReportOrder> = Default::default();
    for o in orders.iter().filter(|o| o.date == day0 && is_dcf_rule_id(&o.cid) && o.status != "rejected") {
        let e = last.entry(o.symbol.as_str()).or_insert(o);
        if (o.submitted_secs, &o.cid) >= (e.submitted_secs, &e.cid) {
            *e = o;
        }
    }
    let mut out = std::collections::BTreeMap::new();
    for (sym, o) in last {
        let filled: i64 = orders.iter().filter(|x| x.symbol == sym && is_dcf_rule_id(&x.cid) && x.side == o.side && x.date.as_str() >= day0 && x.date.as_str() < before).map(|x| x.filled_units).sum();
        let left = o.qty_units - filled;
        if left > 0 {
            out.insert(sym.to_string(), (o.side, left));
        }
    }
    out
}

/// Is this the client id of a close by a person (`fa algo close`: `-close-` or `-closecap-`) of the sleeve?
pub fn is_close_id(cid: &str, sleeve: &str) -> bool {
    id_tail(cid).is_some_and(|t| [CLOSE_ID, CLOSE_CAP_ID].iter().any(|c| t.starts_with(&format!("-{sleeve}-{c}-"))))
}

/// Is this a client id of the sleeve and the tag, made by the strategy or by `fa algo close` (on any day)?
pub fn is_sleeve_or_close_id(cid: &str, sleeve: &str, strategy: &str, tag: &str) -> bool {
    is_sleeve_id(cid, sleeve, strategy, tag) || [CLOSE_ID, CLOSE_CAP_ID].iter().any(|c| id_tail(cid).is_some_and(|t| t.starts_with(&format!("-{sleeve}-{c}-{tag}-"))))
}

/// Is this client id one that this program makes for the strategy and the symbol tag, in the sleeve of that tag (`SPY`: spy-a, `SPYOPT`: spy-opt-b)?
pub fn is_our_id(cid: &str, strategy: &str, symbol: &str) -> bool {
    sleeve_for_tag(symbol).is_some_and(|sl| is_sleeve_id(cid, sl, strategy, symbol))
}

/// The sleeves of the code (`trading/algo/envelope.toml`, v2): the stock sleeve of step A and the option sleeve of step B.
pub const SLEEVE_STOCK: &str = "spy-a";

pub const SLEEVE_OPTION: &str = "spy-opt-b";

/// The third sleeve of the envelope: its rule is not built here (`admit` refuses its tasks), but its prefix is known to the ledger.
pub const SLEEVE_DCF: &str = "dcf-stocks";

/// Every sleeve whose client id prefix the ledger knows. The envelope must have exactly these sleeves (`check_envelope_constants`).
pub const KNOWN_SLEEVES: [&str; 3] = [SLEEVE_STOCK, SLEEVE_OPTION, SLEEVE_DCF];

pub const SLEEVE_DCF_SHARE_PCT: f64 = 20.0;

/// The capital of each of the two sleeves, percent of the paper account. It is the capital of every percent limit and the start capital of the scorecard.
/// The stock sleeve has 15% so that 1 SPY share is inside the 5% cap of one order (5% of 15% of 100,000 USD is 750 USD).
pub const SLEEVE_STOCK_SHARE_PCT: f64 = 15.0;

pub const SLEEVE_OPTION_SHARE_PCT: f64 = 5.0;

/// The capital share of a sleeve of the code, percent of the account equity.
pub fn sleeve_share_pct(sleeve: &str) -> Option<f64> {
    match sleeve {
        SLEEVE_STOCK => Some(SLEEVE_STOCK_SHARE_PCT),
        SLEEVE_OPTION => Some(SLEEVE_OPTION_SHARE_PCT),
        SLEEVE_DCF => Some(SLEEVE_DCF_SHARE_PCT),
        _ => None,
    }
}

/// The strategies of the code. A task of another name is not admitted.
pub const STRATEGIES: [&str; 2] = ["demo", STRATEGY_TARGETS];

/// S3: the strategy of the sleeve dcf-stocks: it trades toward the latest valid targets file (`targets.rs`).
pub const STRATEGY_TARGETS: &str = "targets";

/// The order task of the sleeve dcf-stocks, as it goes into `trading/algo/order-tasks.toml` with the sleeve-history scorecard (phase 3 of S3).
/// Not in the committed file now. `first_build_date` is set by a person.
pub const DCF_TASK_EXAMPLE: &str = r#"[[task]]
name = "paper-dcf-stocks"
owner_word = "2026-11-30"
end = "2027-03-02"
strategy = "targets"
broker = "alpaca-paper"
latest_until = "15:55"
poll_secs = 5
instrument = "stock"
sleeve = "dcf-stocks"
"#;

/// Do the sleeve stop and the daily loss line use the OWN value of a sleeve (its capital plus the cash flows of its fills plus the mark of its
/// positions)? The run: yes since G5 (`sleeve_pnl_path`). The report: yes since S3 phase 3 (`sleeve_history`: the same path, the start capital
/// of the sleeve, never today's equity). Only then is a task of `dcf-stocks` admitted (a condition of Quality and Risk, 2026-12-01).
pub const SLEEVE_OWN_VALUE_STOPS: bool = true;

pub fn sleeve_for(instrument: Instrument) -> &'static str {
    match instrument {
        Instrument::Stock => SLEEVE_STOCK,
        Instrument::Option => SLEEVE_OPTION,
    }
}

/// The sleeve of the symbol part of a client id: the stock symbol is the sleeve spy-a, the option tag is the sleeve spy-opt-b.
fn sleeve_for_tag(tag: &str) -> Option<&'static str> {
    SYMBOLS.iter().find_map(|u| if tag == *u { Some(SLEEVE_STOCK) } else if tag == option_tag(u) { Some(SLEEVE_OPTION) } else { None })
}

/// Our orders in a reply of `GET /v2/orders` (any status). `day` limits them to the ids of one New York date. A reply that is not a list, a
/// full page, or an order of ours that cannot be read is an error: the state is not known.
pub fn parse_our_orders(v: &Value, strategy: &str, symbol: &str, day: Option<&str>) -> Result<Vec<DayOrder>, String> {
    parse_orders_with(v, SLEEVE_STOCK, strategy, symbol, &|s| s == symbol, 1, day)
}
