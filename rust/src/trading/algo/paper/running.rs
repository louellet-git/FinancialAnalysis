use super::*;

// ---------------------------------------------------------------- the sleeves that run (the base of the two account limits)

/// Why a sleeve counts in the account limits on a date.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum RunsBy {
    /// Its order task is active on the date.
    Task,
    /// No order task of it is active, but it holds a position or has an order on the date: it stays in the sum, with an ALERT.
    Position,
}

/// The sleeves that run on a date and the sum of their capital shares: the base of the account gross limit (control 3) and of the account daily loss
/// stop (control 4). The list comes from the order tasks (`ORDER_TASKS_FILE`), never from a fixed list (Quality and Risk, 2026-12-31): with a fixed
/// list the two limits stay as wide as before when a task ends.
#[derive(Debug, Clone, PartialEq)]
pub struct Running {
    pub date: String,
    pub sleeves: Vec<(&'static str, RunsBy)>,
}

impl Running {
    /// The sum of the capital shares, percent of the account equity.
    pub fn pct(&self) -> f64 {
        self.sleeves.iter().filter_map(|(s, _)| sleeve_share_pct(s)).sum()
    }

    pub fn has(&self, sleeve: &str) -> bool {
        self.sleeves.iter().any(|(s, _)| *s == sleeve)
    }

    /// The line of the start gate and of the report.
    pub fn line(&self) -> String {
        let each: Vec<String> = self.sleeves.iter().map(|(s, _)| format!("{s} {}%", sleeve_share_pct(s).unwrap_or(0.0))).collect();
        format!("account limits: the sleeves that run on {}: {} = {}% of the account equity", self.date, if each.is_empty() { "none".to_string() } else { each.join(" + ") }, self.pct())
    }

    /// One line for each sleeve that holds a position or has an order with no active task.
    pub fn alerts(&self) -> Vec<String> {
        self.sleeves.iter().filter(|(_, by)| *by == RunsBy::Position).map(|(s, _)| format!("ALERT: sleeve {s} has a position or an order on {}, and no order task of it is active: it stays in the account limits until a person closes it", self.date)).collect()
    }
}

/// The sleeves of the tasks that are active on `date`: from the later of `owner_word` and `first_build_date` up to `end`, both included. An empty
/// list, an unknown sleeve, a date that is not valid and a targets task with a bad first date are errors (fail closed: no start).
pub fn active_sleeves(tasks: &[OrderTask], date: &str) -> Result<Vec<&'static str>, String> {
    if tasks.is_empty() {
        return Err(format!("{ORDER_TASKS_FILE} has no order task: the sleeves that run are not known"));
    }
    let day = |t: &OrderTask, what: &str, v: &str| crate::trading::calendar::parse_iso(v).ok_or_else(|| format!("order task {}: {what} '{v}' is not a date", t.name));
    let now = crate::trading::calendar::parse_iso(date).ok_or_else(|| format!("'{date}' is not a date"))?;
    let mut active = std::collections::BTreeSet::new();
    for t in tasks {
        let name = KNOWN_SLEEVES.iter().find(|s| **s == t.sleeve).ok_or_else(|| format!("order task {}: the sleeve '{}' is not known", t.name, t.sleeve))?;
        let (word, end) = (day(t, "owner_word", &t.owner_word)?, day(t, "end", &t.end)?);
        let first = t.first_build_date.as_deref().map(|v| day(t, "first_build_date", v)).transpose()?;
        // A targets task with no first-build day cannot send (`check_order_task`), so it does not run.
        if t.strategy == STRATEGY_TARGETS && first.is_none() {
            continue;
        }
        if first.map_or(word, |f| f.max(word)) <= now && now <= end {
            active.insert(*name);
        }
    }
    Ok(KNOWN_SLEEVES.into_iter().filter(|s| active.contains(s)).collect())
}

/// The sleeves that run on `date`: those of the active tasks, and each sleeve that holds a position before or at the end of the date, or has an order
/// on it. `Err`: the task file is not readable or empty, or the ledger cannot be built.
pub fn running_sleeves(d: &ReportData, date: &str) -> Result<Running, String> {
    let active = active_sleeves(d.order_tasks.as_ref().map_err(|e| e.clone())?, date)?;
    let orders: Vec<LedgerOrder> = d.orders.iter().filter_map(|o| Some(LedgerOrder { cid: o.cid.clone(), sleeve: known_sleeve_of(&o.cid)?, symbol: o.symbol.clone(), side: o.side, filled_units: o.filled_units })).collect();
    let ledger = build_ledger(&orders, &d.events, &d.adjustments)?;
    let holds = |sleeve: &str, before: bool| {
        let mut net: std::collections::BTreeMap<&str, i64> = Default::default();
        for x in ledger.iter().filter(|x| x.sleeve == sleeve && x.cid.get(3..13).is_some_and(|t| if before { t < date } else { t <= date })) {
            *net.entry(x.symbol.as_str()).or_insert(0) += x.side.sign() * x.filled_units;
        }
        net.values().any(|u| *u != 0)
    };
    let sleeves = KNOWN_SLEEVES
        .into_iter()
        .filter_map(|s| {
            if active.contains(&s) {
                return Some((s, RunsBy::Task));
            }
            let ordered = d.orders.iter().any(|o| o.date == date && known_sleeve_of(&o.cid) == Some(s));
            (ordered || holds(s, true) || holds(s, false)).then_some((s, RunsBy::Position))
        })
        .collect();
    Ok(Running { date: date.to_string(), sleeves })
}

/// May the sleeve start today? Its own order task must be active: a sleeve that only holds a position after its task ended does not start.
pub fn sleeve_may_start(r: &Running, sleeve: &str) -> Result<(), String> {
    match r.sleeves.iter().find(|(s, _)| *s == sleeve) {
        Some((_, RunsBy::Task)) => Ok(()),
        _ => Err(format!("no order task of sleeve {sleeve} is active on {}: no start ({ORDER_TASKS_FILE})", r.date)),
    }
}

/// The percent of the sleeves that run when a caller did not give it: not known in production (a start then refuses); in the tests the three sleeves.
#[cfg(not(test))]
pub(in crate::trading::algo) fn default_running_pct() -> Option<f64> {
    None
}
#[cfg(test)]
pub(in crate::trading::algo) fn default_running_pct() -> Option<f64> {
    Some(SLEEVE_STOCK_SHARE_PCT + SLEEVE_OPTION_SHARE_PCT + SLEEVE_DCF_SHARE_PCT)
}

/// The refusal of a start that does not know the sleeves that run.
pub const RUNNING_NOT_KNOWN: &str = "the sleeves that run are not known (the order tasks were not read): the account limits cannot be calculated, so no start";
