use super::*;

// ---------------------------------------------------------------- the approved order task (a session may send only this)

/// The committed file with the order tasks that a person approved, under the repo folder.
pub const ORDER_TASKS_FILE: &str = "trading/algo/order-tasks.toml";

/// The committed kill file of the repo checkout: a firing that finds it stops at its start. A person makes it from the GitHub app.
pub const KILL_FILE: &str = "trading/algo/KILL";

/// The first words of the refusal of a session. A test compares them.
/// The value of `CLAUDE_CODE_ENTRYPOINT` in a scheduled firing.
pub(super) const SCHEDULED_ENTRYPOINT: &str = "remote_trigger";

pub(super) const SESSION_REFUSAL: &str = "orders are sent only from the laptop or the order host, not from a Claude Code or cloud session";

/// One entry of `trading/algo/order-tasks.toml`: the exact command that a person approved, and until when.
#[derive(Debug, Clone, PartialEq, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OrderTask {
    pub name: String,
    /// The date of the owner word (`YYYY-MM-DD`).
    pub owner_word: String,
    /// The last day of the permission (`YYYY-MM-DD`, included). A new review renews it.
    pub end: String,
    pub strategy: String,
    /// The symbol of the task; empty for the sleeve dcf-stocks (the names of its targets file).
    #[serde(default)]
    pub symbol: String,
    pub broker: String,
    /// The latest `--until` (`HH:MM`, New York). Without it the task gets the envelope time (the full session, 15:55).
    #[serde(default)]
    pub latest_until: Option<String>,
    /// The reason of a window that is shorter than the full session (a latest_until before 15:55). `admit` refuses a shorter window without it.
    #[serde(default)]
    pub window_reason: Option<String>,
    /// The program closes our position between 15:45 and 15:55 (limit at the bid, day order). Default false: the position may stay overnight.
    #[serde(default)]
    pub flat_at_close: bool,
    pub poll_secs: f64,
    /// `stock` (step A, the default) or `option` (step B).
    #[serde(default = "default_instrument")]
    pub instrument: String,
    /// The sleeve of the envelope (`spy-a`, `spy-opt-b`, ...). It is part of each client order id.
    pub sleeve: String,
    /// S3: the first-build day of the sleeve dcf-stocks (a person sets it). A targets file of this date is valid (6 g), and `--send` of a
    /// targets task is refused while it is not set.
    #[serde(default)]
    pub first_build_date: Option<String>,
    /// The report form of the backtest of this task (`report_form`), a path from the repository root. When it is there,
    /// the task is admitted only with a good form (`check_task_report`). Without it nothing changes.
    #[serde(default)]
    pub report: Option<String>,
}

impl OrderTask {
    /// The latest `--until` of the task: its own, else the envelope time.
    pub fn latest(&self) -> &str {
        self.latest_until.as_deref().unwrap_or(LATEST_UNTIL_NEW_YORK)
    }
}

fn default_instrument() -> String {
    "stock".into()
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct TaskFile {
    #[serde(default)]
    task: Vec<OrderTask>,
}

pub fn parse_order_tasks(text: &str) -> Result<Vec<OrderTask>, String> {
    toml::from_str::<TaskFile>(text).map(|f| f.task).map_err(|e| format!("{ORDER_TASKS_FILE}: {e}"))
}

/// The arguments of the command that asks for a task.
pub struct TaskRequest<'a> {
    pub name: &'a str,
    pub strategy: &'a str,
    pub symbol: &'a str,
    pub broker: Option<&'a str>,
    pub poll_secs: f64,
    pub until: &'a str,
    pub instrument: Instrument,
    pub sleeve: &'a str,
}

/// The command is the approved one: the name is in the file, the day is inside the dates, and the arguments equal the entry (`--until` at most
/// `latest_until`). `today` is the New York date.
pub fn check_order_task(req: &TaskRequest, tasks: &[OrderTask], today: &str) -> Result<(), String> {
    let t = tasks.iter().find(|t| t.name == req.name).ok_or_else(|| format!("--order-task {}: no such task in {ORDER_TASKS_FILE}", req.name))?;
    if t.strategy == STRATEGY_TARGETS && t.first_build_date.is_none() {
        return Err(format!("order task {}: first_build_date is not set: no --send of the sleeve {SLEEVE_DCF} until a person sets it in {ORDER_TASKS_FILE}", t.name));
    }
    let date = |what: &str, v: &str| crate::trading::calendar::parse_iso(v).ok_or_else(|| format!("order task {}: {what} '{v}' is not a date", t.name));
    let (word, end, now) = (date("owner_word", &t.owner_word)?, date("end", &t.end)?, date("today", today)?);
    if now < word {
        return Err(format!("order task {}: the owner word is dated {}, after today ({today})", t.name, t.owner_word));
    }
    if now > end {
        return Err(format!("order task {} ended on {}: it needs a new review and a new end date in {ORDER_TASKS_FILE}", t.name, t.end));
    }
    let mut wrong = vec![];
    let mut same = |name: &str, ok: bool, got: String, want: String| {
        if !ok {
            wrong.push(format!("{name} is {got}, the task allows {want}"));
        }
    };
    same("--strategy", req.strategy == t.strategy, req.strategy.to_string(), t.strategy.clone());
    same("--symbol", req.symbol == t.symbol, req.symbol.to_string(), t.symbol.clone());
    same("--broker", req.broker == Some(t.broker.as_str()), req.broker.unwrap_or("not set").to_string(), t.broker.clone());
    same("--instrument", req.instrument == Instrument::parse(&t.instrument).unwrap_or(Instrument::Stock) && matches!(t.instrument.as_str(), "stock" | "option"), format!("{:?}", req.instrument).to_lowercase(), t.instrument.clone());
    same("sleeve", req.sleeve == t.sleeve, req.sleeve.to_string(), t.sleeve.clone());
    same("--poll-secs", (req.poll_secs - t.poll_secs).abs() < 1e-9, req.poll_secs.to_string(), t.poll_secs.to_string());
    match (super::cli::until_secs(req.until), super::cli::until_secs(t.latest())) {
        (Ok(u), Ok(l)) => same("--until", u <= l, req.until.to_string(), format!("at most {}", t.latest())),
        (Err(e), _) | (_, Err(e)) => wrong.push(e),
    }
    if wrong.is_empty() {
        Ok(())
    } else {
        Err(format!("order task {}: the arguments are not the approved ones: {}", t.name, wrong.join("; ")))
    }
}
