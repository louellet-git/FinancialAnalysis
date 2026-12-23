use super::*;

// ---------------------------------------------------------------- the sleeve ledger (G5: the sleeves run at the same time on one account)

/// The orders of the ledger are read from this time on, in pages: the whole history of the program's orders (the first paper order was after it).
pub const LEDGER_FROM: &str = "2026-11-01T00:00:00Z";

/// At most this many pages of the order history; more is an error (fail closed).
pub const MAX_HISTORY_PAGES: usize = 200;

/// Every order of the account from `from` on (any status, oldest first), read in pages of `MAX_ORDER_LIST`. A full page is followed by the next
/// one from one second before the last submission time (an order is kept once, by its id). Any read error, a page that is not a list, or a full
/// page that brings no new order is an error: the ledger is then not known.
pub fn read_order_history(get: &mut dyn FnMut(&str) -> Result<Value, String>, from: &str) -> Result<Vec<Value>, String> {
    let (mut all, mut seen, mut after) = (vec![], HashSet::new(), from.to_string());
    for _ in 0..MAX_HISTORY_PAGES {
        let page = get(&format!("/v2/orders?status=all&after={after}&direction=asc&limit={MAX_ORDER_LIST}")).map_err(|e| format!("the order history: {e}"))?;
        let list = page.as_array().ok_or("the order history: a page is not a list")?;
        let (mut new, mut last) = (0, None::<i64>);
        for (i, o) in list.iter().enumerate() {
            let key = o["id"].as_str().or(o["client_order_id"].as_str()).map(String::from).unwrap_or_else(|| format!("{after}#{i}"));
            let t = o["submitted_at"].as_str().or(o["created_at"].as_str()).and_then(crate::market::alpaca::parse_rfc3339);
            last = last.max(t);
            if seen.insert(key) {
                all.push(o.clone());
                new += 1;
            }
        }
        if list.len() < MAX_ORDER_LIST {
            return Ok(all);
        }
        let t = last.ok_or("the order history: a full page has no submission time")?;
        if new == 0 {
            return Err("the order history: a full page brought no new order, so the next page cannot be read".into());
        }
        after = crate::usage::format_utc(t - 1);
    }
    Err(format!("the order history has more than {MAX_HISTORY_PAGES} pages"))
}

/// The replace chains (Quality and Risk, 2026-11-30: "a cancel or a replacement counts as an order", and the ledger counts each fill once). A
/// replacement (`PATCH /v2/orders/{id}`) is a new order with a new id; its `replaces` field names the order that it replaces, whose `replaced_by`
/// names it back. The documentation does not say whether a replacement of a partly filled order carries the earlier fills in its `filled_qty`
/// (read 2026-11-30). The quantity says it: a chain of total `Q` whose fills before an order are `F` carries `max(0, F - (Q - qty))` of them into
/// it (0 when the replacement has the rest, `qty = Q - F`; all of them when it has the whole `Q`). This function rewrites `filled_qty` and
/// `filled_avg_price` of each order of a chain to its OWN fills, so that every reader (the ledger, the orders of a sleeve, the report) counts each
/// fill once. A `replaces` of an order of a known sleeve that is not in the list, or a chain whose two fields do not agree, is an error (fail closed).
pub fn follow_replace_chains(mut list: Vec<Value>) -> Result<Vec<Value>, String> {
    let index: std::collections::HashMap<String, usize> = list.iter().enumerate().filter_map(|(i, o)| Some((o["id"].as_str()?.to_string(), i))).collect();
    let mut pred: Vec<Option<usize>> = vec![None; list.len()];
    for (i, o) in list.iter().enumerate() {
        let Some(p) = o["replaces"].as_str().filter(|p| !p.is_empty()) else { continue };
        let cid = o["client_order_id"].as_str().unwrap_or("");
        match index.get(p) {
            Some(&j) => {
                if o["id"].as_str().is_some_and(|me| list[j]["replaced_by"].as_str().is_some_and(|b| !b.is_empty() && b != me)) {
                    return Err(format!("the order history: order {cid} replaces {p}, whose replaced_by names another order (fail closed)"));
                }
                pred[i] = Some(j);
            }
            None if known_sleeve_of(cid).is_some() => return Err(format!("the order history: our order {cid} replaces {p}, which is not in the history (fail closed)")),
            None => {}
        }
    }
    // (chain quantity Q, own fills of the chain up to and including the order, their value)
    let mut info: Vec<Option<(f64, f64, f64)>> = vec![None; list.len()];
    for start in 0..list.len() {
        let mut path = vec![start];
        while let Some(p) = pred[*path.last().unwrap_or(&start)].filter(|p| info[*p].is_none()) {
            if path.contains(&p) || path.len() > 100 {
                return Err("the order history: a replace chain loops or is too long (fail closed)".into());
            }
            path.push(p);
        }
        for &i in path.iter().rev() {
            if info[i].is_some() {
                continue;
            }
            let o = &list[i];
            let qty = num(&o["qty"]).unwrap_or(0.0);
            let fq = if o["filled_qty"].is_null() { 0.0 } else { num(&o["filled_qty"]).unwrap_or(0.0) };
            let avg = num(&o["filled_avg_price"]).unwrap_or(0.0);
            let (q, before, value) = match pred[i].and_then(|p| info[p]) {
                None => (qty, 0.0, 0.0),
                Some(x) => x,
            };
            let carried = (before - (q - qty)).max(0.0).min(fq);
            let own = fq - carried;
            let own_value = fq * avg - if before > 0.0 { carried * value / before } else { 0.0 };
            info[i] = Some((q, before + own, value + own_value));
            if pred[i].is_some() && carried > 0.0 {
                let o = &mut list[i];
                o["filled_qty"] = json!(format!("{own}"));
                o["filled_avg_price"] = if own > 0.0 { json!(format!("{}", own_value / own)) } else { Value::Null };
            }
        }
    }
    Ok(list)
}

/// The cash flow of today at the start of a run. The broker's fills are the record. The local journal is a second record, but only of the orders
/// that it knows: a new cloud container of a later firing has the fills of its own firing only. So the journal is compared with the broker's fills
/// of the SAME client ids (`broker_cf_of_journal_ids`), and a lower journal figure (a larger loss) lowers the broker's day cash flow by the
/// difference. A journal with no fill of today is no record: the broker's cash flow is used alone.
/// Before 2026-12-04 the lower of the two whole figures was used also with no journal fill (a positive cash flow became 0: a false stop); until
/// 2026-12-08 it was used with a partial journal (2026-12-08, spy-a firing C: the journal had only buy 0008 at 724.05, the broker the whole day
/// at +0.55; the minimum dropped the fills of firings A and B and gave -1445.19 instead of -720.59: a false stop).
pub fn start_day_cash_flow(broker_cf: f64, broker_cf_of_journal_ids: f64, journal_cf: f64, journal_has_fills: bool) -> f64 {
    if journal_has_fills {
        broker_cf + (journal_cf - broker_cf_of_journal_ids).min(0.0)
    } else {
        broker_cf
    }
}
