use super::*;

/// The name of this machine, for the run log. No shell command: the environment, else the kernel file.
pub fn host_name() -> String {
    for var in ["HOSTNAME", "COMPUTERNAME"] {
        if let Ok(v) = std::env::var(var) {
            if !v.trim().is_empty() {
                return v.trim().to_string();
            }
        }
    }
    for f in ["/proc/sys/kernel/hostname", "/etc/hostname"] {
        if let Ok(t) = std::fs::read_to_string(f) {
            if !t.trim().is_empty() {
                return t.trim().to_string();
            }
        }
    }
    "unknown".into()
}

pub(super) fn order_view(v: &Value) -> Value {
    let keep = ["id", "client_order_id", "status", "symbol", "side", "qty", "type", "time_in_force", "limit_price", "filled_qty", "filled_avg_price", "created_at", "submitted_at", "filled_at", "updated_at", "canceled_at", "expired_at", "failed_at"];
    let mut m = serde_json::Map::new();
    for k in keep {
        m.insert(k.to_string(), v[k].clone());
    }
    Value::Object(m)
}

pub(super) fn is_terminal(status: &str) -> bool {
    matches!(status, "filled" | "canceled" | "expired" | "rejected" | "done_for_day" | "replaced" | "stopped")
}

pub(super) fn cents(x: f64) -> f64 {
    (x * 100.0).round() / 100.0
}

// ---------------------------------------------------------------- the log of the firing (stdout)

/// The text with the value of each `account_number` field taken out (a reply that is copied into an error text). The program never keeps the
/// number; this is the second guard.
pub fn strip_account_numbers(text: &str) -> String {
    let (mut out, mut rest) = (String::new(), text);
    while let Some(i) = rest.find("account_number") {
        let (head, tail) = rest.split_at(i + "account_number".len());
        out.push_str(head);
        let skip = tail.find(|c: char| c.is_ascii_alphanumeric()).unwrap_or(tail.len());
        if skip > 6 || skip >= tail.len() {
            rest = tail;
            continue;
        }
        out.push_str(&tail[..skip]);
        let value = tail[skip..].find(|c: char| !(c.is_ascii_alphanumeric() || c == '-' || c == '_')).unwrap_or(tail.len() - skip);
        out.push_str("***");
        rest = &tail[skip + value..];
    }
    out.push_str(rest);
    out
}

/// A writer for a journal that also prints each complete line to `out` with the prefix `JOURNAL ` (the transcript of a cloud firing is its log,
/// control 7). The printed line has the keys and any account number taken out. The inner writer gets the line as it is.
pub struct JournalTee {
    inner: Box<dyn Write>,
    out: Box<dyn Write>,
    secrets: Vec<String>,
    partial: Vec<u8>,
}

/// The prefix of each printed journal line.
pub const JOURNAL_PREFIX: &str = "JOURNAL ";

impl JournalTee {
    pub fn new(inner: Box<dyn Write>, out: Box<dyn Write>, secrets: Vec<String>) -> JournalTee {
        JournalTee { inner, out, secrets, partial: vec![] }
    }
    fn emit(&mut self, line: &str) {
        let refs: Vec<&str> = self.secrets.iter().map(String::as_str).collect();
        let text = scrub_all(&strip_account_numbers(line), &refs);
        let _ = writeln!(self.out, "{JOURNAL_PREFIX}{text}");
        let _ = self.out.flush();
    }
}

impl Write for JournalTee {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        let n = self.inner.write(buf)?;
        self.partial.extend_from_slice(&buf[..n]);
        while let Some(i) = self.partial.iter().position(|b| *b == b'\n') {
            let line: Vec<u8> = self.partial.drain(..=i).collect();
            let text = String::from_utf8_lossy(&line[..line.len() - 1]).to_string();
            if !text.trim().is_empty() {
                self.emit(&text);
            }
        }
        Ok(n)
    }
    fn flush(&mut self) -> std::io::Result<()> {
        self.inner.flush()
    }
}

/// The start gate without the paper keys (no request is possible): the New York hours rule, weekdays 09:30 to 16:00.
/// A holiday is not known without the clock. `Some(text)` means closed.
pub fn ny_hours_gate(utc_secs: i64) -> Option<String> {
    let (date, tod) = crate::market::alpaca::ny_day(utc_secs);
    let weekend = crate::trading::calendar::parse_iso(&date).is_some_and(|d| crate::trading::calendar::weekday(d) >= 5);
    if weekend || !(9 * 3600 + 30 * 60..16 * 3600).contains(&tod) {
        return Some(format!("market closed (New York hours rule, weekdays 09:30 to 16:00; holidays are not known without the clock): it is {date} {:02}:{:02} New York", tod / 3600, tod % 3600 / 60));
    }
    None
}

// ---------------------------------------------------------------- the market clock (read only)

/// The result of `GET /v2/clock` on the paper host constant.
#[derive(Debug, Clone, PartialEq)]
pub enum Clock {
    Open,
    Closed { next_open: String },
}

/// Reads the market clock (a read, no order). It fails closed: any error is an `Err`, and the caller refuses to start.
pub fn read_clock(t: &mut dyn Transport) -> Result<Clock, String> {
    let url = paper_url("/v2/clock")?;
    let r = t.send(Method::Get, &url, None).map_err(|e| format!("the market clock call failed: {e}"))?;
    if !(200..300).contains(&r.status) {
        return Err(format!("the market clock call gave HTTP {}", r.status));
    }
    let v: Value = serde_json::from_str(&r.body).map_err(|_| "the market clock reply is not JSON".to_string())?;
    match v["is_open"].as_bool() {
        Some(true) => Ok(Clock::Open),
        Some(false) => Ok(Clock::Closed { next_open: v["next_open"].as_str().unwrap_or("unknown").to_string() }),
        None => Err("the market clock reply has no is_open field".into()),
    }
}

/// The start gate of `fa algo run`: `Ok(None)` the market is open, `Ok(Some(text))` it is closed (print the text, exit 0, no loop),
/// `Err` the clock could not be read (refuse to start).
pub fn market_gate(t: &mut dyn Transport) -> Result<Option<String>, String> {
    Ok(match read_clock(t)? {
        Clock::Open => None,
        Clock::Closed { next_open } => Some(format!("market closed (Alpaca clock): next open {next_open}")),
    })
}
