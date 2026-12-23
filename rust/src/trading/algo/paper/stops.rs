use super::*;

// ---------------------------------------------------------------- the stop record of a day (control 4, item 2)

/// The name of a stop marker starts with this. A marker is a watchlist of the paper account with no symbol (`POST /v2/watchlists`, not an order):
/// `fa-stop-<sleeve or account>-<New York date>`. The local journal does not go to the next container; the marker does (Quality and Risk,
/// 2026-12-16). Markers are never deleted: they are the record.
pub const STOP_MARKER_PREFIX: &str = "fa-stop-";

/// The scope of the account stops: a marker of this scope stops every sleeve for the day.
pub const ACCOUNT_SCOPE: &str = "account";

/// The committed record of the stops of the days before the markers (from the logs of the firings). Only Quality and Risk merges a change.
pub const STOPS_FILE: &str = "trading/algo/stops.toml";

/// Writes of a marker before the run gives up (each write is checked with a read of the list).
pub const STOP_MARKER_TRIES: usize = 3;

/// One stop of a day: its scope (a sleeve, or `account`), its New York date and its New York second of that day, and its source.
#[derive(Debug, Clone, PartialEq)]
pub struct StopMark {
    pub scope: String,
    pub date: String,
    pub second: i64,
    pub source: String,
}

/// The name of the marker of a stop.
pub fn stop_marker_name(scope: &str, date: &str) -> String {
    format!("{STOP_MARKER_PREFIX}{scope}-{date}")
}

fn stop_scope_ok(scope: &str) -> bool {
    scope == ACCOUNT_SCOPE || KNOWN_SLEEVES.contains(&scope)
}

/// The stop markers of `GET /v2/watchlists` (a list of `{id, account_id, name, created_at, updated_at}`). Other watchlists are not ours and are
/// skipped. A reply that is not a list, or a marker with a bad name or no readable `created_at`, is an error (fail closed). The time is
/// `created_at`, and its New York date must be the date of the name.
pub fn parse_stop_markers(v: &Value) -> Result<Vec<StopMark>, String> {
    let list = v.as_array().ok_or("the watchlists: the reply is not a list")?;
    let mut out = vec![];
    for w in list {
        let name = w["name"].as_str().ok_or("the watchlists: an entry has no name")?;
        let Some(rest) = name.strip_prefix(STOP_MARKER_PREFIX) else { continue };
        let bad = || format!("the stop marker '{name}' is not {STOP_MARKER_PREFIX}<sleeve or {ACCOUNT_SCOPE}>-<YYYY-MM-DD> with a created_at of that New York date (fail closed)");
        let (scope, date) = rest.len().checked_sub(11).and_then(|k| Some((rest.get(..k)?, rest.get(k..)?.strip_prefix('-')?))).ok_or_else(bad)?;
        if !stop_scope_ok(scope) || crate::trading::calendar::parse_iso(date).is_none() {
            return Err(bad());
        }
        let utc = w["created_at"].as_str().and_then(crate::market::alpaca::parse_rfc3339).ok_or_else(bad)?;
        let (d, second) = crate::market::alpaca::ny_day(utc);
        if d != date {
            return Err(bad());
        }
        out.push(StopMark { scope: scope.into(), date: date.into(), second, source: format!("marker {name}") });
    }
    Ok(out)
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct StopsFile {
    #[serde(default)]
    stop: Vec<StopEntry>,
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct StopEntry {
    date: String,
    sleeve: String,
    /// New York time of the stop, `HH:MM` or `HH:MM:SS`.
    time: String,
    reason: String,
    by_whom: String,
}

/// The stops of `trading/algo/stops.toml`. An unknown field, a bad date or time, an unknown sleeve or an empty reason or name is an error
/// (fail closed: no run starts and the report has a BREACH).
pub fn parse_stops_file(text: &str) -> Result<Vec<StopMark>, String> {
    let list = toml::from_str::<StopsFile>(text).map_err(|e| format!("{STOPS_FILE}: {e}"))?.stop;
    let mut out = vec![];
    for x in list {
        let bad = |what: &str| format!("{STOPS_FILE}: the stop of {} for {}: {what} (fail closed)", x.date, x.sleeve);
        if crate::trading::calendar::parse_iso(&x.date).is_none() {
            return Err(bad("the date is not YYYY-MM-DD"));
        }
        if !stop_scope_ok(&x.sleeve) {
            return Err(bad(&format!("the sleeve is not one of {KNOWN_SLEEVES:?} or {ACCOUNT_SCOPE}")));
        }
        let parts: Vec<Option<i64>> = x.time.split(':').map(|p| (p.len() == 2).then(|| p.parse::<i64>().ok()).flatten()).collect();
        let second = match parts.as_slice() {
            [Some(h), Some(m)] if *h < 24 && *m < 60 => h * 3600 + m * 60,
            [Some(h), Some(m), Some(s)] if *h < 24 && *m < 60 && *s < 60 => h * 3600 + m * 60 + s,
            _ => return Err(bad("the time is not HH:MM or HH:MM:SS (New York)")),
        };
        if x.reason.trim().is_empty() || x.by_whom.trim().is_empty() {
            return Err(bad("the reason and by_whom must not be empty"));
        }
        out.push(StopMark { scope: x.sleeve, date: x.date, second, source: STOPS_FILE.into() });
    }
    Ok(out)
}

/// The first stop of `date` that holds sleeve `sleeve`: its own stop or an account stop.
pub fn stop_mark_for<'a>(marks: &'a [StopMark], sleeve: &str, date: &str) -> Option<&'a StopMark> {
    marks.iter().filter(|m| m.date == date && (m.scope == sleeve || m.scope == ACCOUNT_SCOPE)).min_by_key(|m| m.second)
}

/// The refusal of a start of `sleeve` when a stop of today holds it (no order that opens or adds; a close of 6 e or 6 f, or by a person, may run).
pub fn stop_mark_refusal(marks: &[StopMark], sleeve: &str, today: &str) -> Option<String> {
    stop_mark_for(marks, sleeve, today).map(|m| format!("a stop of {} at {:02}:{:02}:{:02} New York today ({}) holds sleeve {sleeve} for the rest of the day: no order that opens or adds (control 4)", m.scope, m.second / 3600, m.second % 3600 / 60, m.second % 60, m.source))
}

/// One call of the paper API: `(method, path, body)` to the JSON reply or an error text.
pub type PaperCall<'a> = dyn FnMut(Method, &str, Option<&str>) -> Result<Value, String> + 'a;

/// Write the marker of a stop of `scope` on `date`, then read the list and confirm it. A write that the broker refuses because the name is used
/// (HTTP 422: a second firing of the same day) counts as written when the list shows the marker. At most `STOP_MARKER_TRIES` tries; `Err` when the
/// marker is still not confirmed (the caller stays stopped and writes the ALERT line).
pub fn write_stop_marker(call: &mut PaperCall, scope: &str, date: &str) -> Result<(), String> {
    let body = json!({ "name": stop_marker_name(scope, date) }).to_string();
    let mut last = String::new();
    for _ in 0..STOP_MARKER_TRIES {
        let posted = call(Method::Post, "/v2/watchlists", Some(&body));
        match call(Method::Get, "/v2/watchlists", None).and_then(|v| parse_stop_markers(&v)) {
            Ok(m) if m.iter().any(|x| x.scope == scope && x.date == date) => return Ok(()),
            Ok(_) => last = posted.err().unwrap_or_else(|| "the marker is not in the list after the write".into()),
            Err(e) => last = e,
        }
    }
    Err(last)
}

/// The ALERT line of a marker that was not written (Quality and Risk sends it on the day).
pub fn stop_marker_alert(scope: &str, now_secs: i64, why: &str) -> String {
    let (d, s) = crate::market::alpaca::ny_day(now_secs);
    format!("ALERT STOP MARKER NOT WRITTEN {scope} {d} {:02}:{:02}:{:02} New York: {why}", s / 3600, s % 3600 / 60, s % 60)
}

/// The journal side of `start_day_cash_flow` with the replace chains of the broker: `journal` is `client id -> (cash, filled qty, average price)`.
/// The journal's fills of a chain are its raw views (a replacement carries the earlier fill), so they pass `follow_replace_chains` like the
/// broker's. Returns the client ids to compare (those of the journal and every order of a chain that has one of them) and the journal's cash.
pub(super) fn journal_cash_by_chain(chains: &[Value], journal: &std::collections::BTreeMap<&str, (f64, f64, f64)>) -> Result<(HashSet<String>, f64), String> {
    let cid = |o: &Value| o["client_order_id"].as_str().unwrap_or("").to_string();
    let mut ids: HashSet<String> = journal.keys().map(|k| k.to_string()).collect();
    loop {
        let before = ids.len();
        for o in chains {
            let Some(p) = chains.iter().find(|p| o["replaces"].as_str().is_some_and(|r| p["id"].as_str() == Some(r))) else { continue };
            let (a, b) = (cid(o), cid(p));
            if ids.contains(&a) || ids.contains(&b) {
                ids.extend([a, b]);
            }
        }
        if ids.len() == before {
            break;
        }
    }
    let mut list = chains.to_vec();
    let mut in_chain = HashSet::new();
    for o in &mut list {
        let id = cid(o);
        let (fq, avg) = journal.get(id.as_str()).map_or((0.0, 0.0), |x| (x.1, x.2));
        o["filled_qty"] = json!(format!("{fq}"));
        o["filled_avg_price"] = json!(format!("{avg}"));
        in_chain.insert(id);
    }
    let chain_cash: f64 = follow_replace_chains(list)?
        .iter()
        .map(|o| {
            let sign = if o["side"] == "buy" { 1.0 } else { -1.0 };
            -sign * num(&o["filled_qty"]).unwrap_or(0.0) * num(&o["filled_avg_price"]).unwrap_or(0.0) * order_mult(o["symbol"].as_str().unwrap_or("")) as f64
        })
        .sum();
    let single_cash: f64 = journal.iter().filter(|(id, _)| !in_chain.contains(**id)).map(|(_, x)| x.0).sum();
    Ok((ids, single_cash + chain_cash))
}
