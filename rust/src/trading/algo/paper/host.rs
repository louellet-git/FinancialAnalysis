use super::*;

// ---------------------------------------------------------------- where an order run may start

/// The quote of a stock close by a person (`fa algo close`): the latest quote is read, not crossed (the ask at least the bid), with a positive bid,
/// at most `STALE_SECS` old and not after the read. Returns `(bid, ask)`.
pub fn check_close_quote(q: Result<(i64, f64, f64), String>, now_ms: i64) -> Result<(f64, f64), Vec<String>> {
    let (t, bid, ask) = q.map_err(|e| vec![format!("the quote is not readable: {e}")])?;
    let mut no = vec![];
    if !(bid.is_finite() && bid > 0.0) {
        no.push(format!("the quote has no valid bid ({bid})"));
    }
    if !(ask.is_finite() && ask >= bid) {
        no.push(format!("the quote is crossed (bid {bid:.2}, ask {ask:.2})"));
    }
    if now_ms - t > super::source::STALE_SECS * 1000 {
        no.push(format!("the quote is {} s old (the limit is {} s)", (now_ms - t) / 1000, super::source::STALE_SECS));
    }
    if t - now_ms > 5_000 {
        no.push("the quote time is after the read time".into());
    }
    if no.is_empty() {
        Ok((bid, ask))
    } else {
        Err(no)
    }
}

/// Is an error text the broker's refusal of a possible wash trade (an order opposite to an open order of the account in the same symbol)?
pub fn is_wash_refusal(e: &str) -> bool {
    e.starts_with("HTTP 403") && e.to_lowercase().contains("wash trade")
}

/// The facts about the machine and the session, as data. Tests give their own; `from_process` reads the real ones.
pub struct OrderEnv {
    /// The names of the environment variables (the values are not needed).
    pub vars: Vec<String>,
    /// The order host file, outside the repo: `$HOME/.config/fa/order-host` (Windows: `%APPDATA%\fa\order-host`).
    pub host_file: Option<PathBuf>,
    pub hostname: String,
    pub windows: bool,
    /// The value of `CLAUDE_CODE_ENTRYPOINT` (`remote_trigger` in a scheduled firing).
    pub entrypoint: Option<String>,
}

impl OrderEnv {
    pub fn from_process() -> OrderEnv {
        let windows = cfg!(windows);
        let host_file = if windows {
            std::env::var_os("APPDATA").map(|a| PathBuf::from(a).join("fa").join("order-host"))
        } else {
            std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config").join("fa").join("order-host"))
        };
        OrderEnv { vars: std::env::vars_os().map(|(k, _)| k.to_string_lossy().to_string()).collect(), host_file, hostname: host_name(), windows, entrypoint: std::env::var("CLAUDE_CODE_ENTRYPOINT").ok() }
    }
}

/// The one command that makes the order host file on this machine.
pub fn order_host_command(env: &OrderEnv) -> String {
    if env.windows {
        format!("mkdir %APPDATA%\\fa & echo {}> %APPDATA%\\fa\\order-host", env.hostname)
    } else {
        format!("mkdir -p ~/.config/fa && echo {} > ~/.config/fa/order-host", env.hostname)
    }
}

/// The path with symlinks, `..` and relative parts resolved. A path that does not exist yet: the longest existing parent is resolved
/// and the rest is added.
pub fn canonical(p: &Path) -> PathBuf {
    let abs = if p.is_absolute() { p.to_path_buf() } else { std::env::current_dir().map(|d| d.join(p)).unwrap_or_else(|_| p.to_path_buf()) };
    let mut rest: Vec<std::ffi::OsString> = vec![];
    let mut cur = abs.clone();
    loop {
        if let Ok(c) = std::fs::canonicalize(&cur) {
            return rest.iter().rev().fold(c, |acc, part| acc.join(part));
        }
        match (cur.file_name().map(|n| n.to_os_string()), cur.parent().map(Path::to_path_buf)) {
            (Some(name), Some(parent)) => {
                if name == ".." {
                    return abs; // cannot resolve a missing path with ..
                }
                rest.push(name);
                cur = parent;
            }
            _ => return abs,
        }
    }
}

/// `--send` is allowed only on the laptop or the order host, never in a Claude Code or cloud session: a session can hold real paper keys.
/// (a) no variable `CLAUDECODE` or `CCR_*`; (b) the order host file, outside the repo, whose first line is the host name of this machine.
pub fn check_order_host(env: &OrderEnv, repo: &Path) -> Result<(), String> {
    if env.vars.iter().any(|v| v == "CLAUDECODE" || v.starts_with("CCR_")) {
        return Err(SESSION_REFUSAL.into());
    }
    let help = format!("--send needs the order host file; make it on this machine with: {}", order_host_command(env));
    let Some(file) = &env.host_file else {
        return Err(format!("no home folder is known. {help}"));
    };
    if canonical(file).starts_with(canonical(repo)) {
        return Err(format!("the order host file {} is inside the repo: it must be outside. {help}", file.display()));
    }
    let text = std::fs::read_to_string(file).map_err(|_| format!("the order host file {} is missing. {help}", file.display()))?;
    if text.lines().next().map(str::trim) != Some(env.hostname.as_str()) {
        return Err(format!("the first line of {} is not the host name of this machine. {help}", file.display()));
    }
    Ok(())
}

/// Is this a Claude Code or cloud session (the variable `CLAUDECODE` or `CCR_*`)?
pub fn in_session(env: &OrderEnv) -> bool {
    env.vars.iter().any(|v| v == "CLAUDECODE" || v.starts_with("CCR_"))
}

/// May `--send` run here? A task name that is given must be the approved command. In a session the approved task is the only way: no other
/// argument and no host file is needed (the session has none). On the laptop and the order host the order host file rule stays.
/// `tasks` reads the committed file. `today` is the New York date.
pub fn check_send_permission(env: &OrderEnv, repo: &Path, task: Option<&TaskRequest>, tasks: impl FnOnce(&Path) -> Result<String, String>, today: &str) -> Result<(), String> {
    if task.is_some() && in_session(env) && env.entrypoint.as_deref() != Some(SCHEDULED_ENTRYPOINT) {
        return Err(format!("the order task sends only from a scheduled firing (CLAUDE_CODE_ENTRYPOINT={SCHEDULED_ENTRYPOINT}); this session is not one"));
    }
    match task {
        Some(req) => {
            let text = tasks(&repo.join(ORDER_TASKS_FILE))?;
            check_order_task(req, &parse_order_tasks(&text)?, today)?;
        }
        None if in_session(env) => return Err(format!("{SESSION_REFUSAL}. In a session only the approved order task may send: add --order-task NAME with the arguments of {ORDER_TASKS_FILE}")),
        None => {}
    }
    if in_session(env) {
        Ok(())
    } else {
        check_order_host(env, repo)
    }
}

/// May `fa algo close` run here? A person runs it by hand: never in a scheduled firing (`CLAUDE_CODE_ENTRYPOINT=remote_trigger`), also not a dry run.
/// `--send` keeps the rule of a run: never in a Claude Code or cloud session, and only on a machine with the order host file.
pub fn check_close_permission(env: &OrderEnv, repo: &Path, send: bool) -> Result<(), String> {
    if env.entrypoint.as_deref() == Some(SCHEDULED_ENTRYPOINT) {
        return Err(format!("fa algo close is run by a person by hand, never from a scheduled firing (CLAUDE_CODE_ENTRYPOINT={SCHEDULED_ENTRYPOINT})"));
    }
    if !send {
        return Ok(());
    }
    if in_session(env) {
        return Err(format!("{SESSION_REFUSAL}: a person runs fa algo close --send on the laptop or the order host"));
    }
    check_order_host(env, repo)
}

/// The committed kill file of the repo checkout (`FA_REPO`).
pub fn kill_path(repo: &Path) -> PathBuf {
    repo.join(KILL_FILE)
}
