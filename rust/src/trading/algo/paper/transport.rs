use super::*;

/// The order host. A constant: no variable, option or file changes it.
pub const PAPER_HOST: &str = "https://paper-api.alpaca.markets";

/// The only variables that the order code reads for the keys.
pub const KEY_ID_VAR: &str = "ALPACA_PAPER_KEY_ID";

pub const SECRET_VAR: &str = "ALPACA_PAPER_SECRET_KEY";

/// Step A: one symbol. Options are not allowed (control 6).
pub const SYMBOLS: [&str; 1] = ["SPY"];

// ---------------------------------------------------------------- transport

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Method {
    Get,
    Post,
    Delete,
    /// The replacement of an open order (`PATCH /v2/orders/{id}`): only the limit of the working order of the program close of 6 e.
    Patch,
}

impl Method {
    pub fn name(self) -> &'static str {
        match self {
            Method::Get => "GET",
            Method::Post => "POST",
            Method::Delete => "DELETE",
            Method::Patch => "PATCH",
        }
    }
}

#[derive(Debug)]
pub struct Reply {
    pub status: u16,
    pub body: String,
}

/// The HTTP calls of the broker. The real one is `RealTransport`; the tests use a mock. A transport gets a full URL, and the
/// keys are its own business: the broker never sees a key.
pub trait Transport {
    fn send(&mut self, method: Method, url: &str, body: Option<&str>) -> Result<Reply, String>;
}

/// Is the URL on the paper host? The parsed host must equal the host of `PAPER_HOST`, exactly.
pub fn host_is_paper(url: &str) -> bool {
    let want = PAPER_HOST.strip_prefix("https://").unwrap_or("");
    exact_host(url) == Some(want)
}

/// The URL of an API path. The host is the constant. The path must be a `/v2/` path with no second host in it.
pub fn paper_url(path: &str) -> Result<String, String> {
    if !path.starts_with("/v2/") || path.contains("://") || path.contains("//") || path.contains('\\') || path.chars().any(|c| c.is_whitespace()) {
        return Err(format!("refused: '{path}' is not a /v2/ path of the paper API"));
    }
    let url = format!("{PAPER_HOST}{path}");
    if !host_is_paper(&url) {
        return Err("refused: the URL is not on the paper host".into());
    }
    Ok(url)
}

/// The keys of the paper account. No `Debug`: a key never goes to a log by a format string.
pub struct PaperKeys {
    pub(super) id: String,
    pub(super) secret: String,
}

impl PaperKeys {
    /// Keys from values that a caller already has (a test).
    pub fn new(id: &str, secret: &str) -> PaperKeys {
        PaperKeys { id: id.to_string(), secret: secret.to_string() }
    }
    /// Reads `ALPACA_PAPER_KEY_ID` and `ALPACA_PAPER_SECRET_KEY` (environment, else `<repo>/.env`). No other name.
    pub fn read(repo: &Path) -> Option<PaperKeys> {
        Some(PaperKeys { id: read_key(repo, KEY_ID_VAR)?, secret: read_key(repo, SECRET_VAR)? })
    }
    pub fn secrets(&self) -> Vec<String> {
        vec![self.id.clone(), self.secret.clone()]
    }
}

/// The real HTTPS transport: the paper host only, the keys in headers, no redirect.
pub struct RealTransport {
    keys: PaperKeys,
    client: mapcheck::http::Client,
}

impl RealTransport {
    pub fn new(keys: PaperKeys) -> RealTransport {
        RealTransport { keys, client: mapcheck::http::Client::no_redirect(crate::hostnet::USER_AGENT, 30) }
    }
}

impl Transport for RealTransport {
    fn send(&mut self, method: Method, url: &str, body: Option<&str>) -> Result<Reply, String> {
        if !host_is_paper(url) {
            return Err("refused: the URL is not on the paper host".into());
        }
        let headers = [("APCA-API-KEY-ID", self.keys.id.as_str()), ("APCA-API-SECRET-KEY", self.keys.secret.as_str())];
        match self.client.request(method.name(), url, &headers, body) {
            Ok((status, bytes)) => Ok(Reply { status, body: String::from_utf8_lossy(&bytes).to_string() }),
            Err(e) => Err(scrub_all(&e.to_string(), &[&self.keys.id, &self.keys.secret])),
        }
    }
}

// ---------------------------------------------------------------- mode

pub enum Mode {
    /// No transport: the hook cannot make a request.
    DryRun,
    Send(Box<dyn Transport>, Vec<String>),
}

/// Choose the mode. Without `--send` the keys are not used and no transport is made. With `--send` and no keys the run is refused.
pub fn choose_mode(send: bool, keys: Option<PaperKeys>, make: impl FnOnce(PaperKeys) -> Box<dyn Transport>) -> Result<Mode, String> {
    if !send {
        return Ok(Mode::DryRun);
    }
    let keys = keys.ok_or_else(|| format!("--send needs {KEY_ID_VAR} and {SECRET_VAR} (the paper account keys; no other variable is used). No request was made"))?;
    let secrets = keys.secrets();
    Ok(Mode::Send(make(keys), secrets))
}

// ---------------------------------------------------------------- the request budget

/// One Alpaca request budget for the process: the trading requests count inside it. `limit` is the share that the trading host
/// gets (the whole limit of `fa algo` minus the requests of the data poll).
pub struct Budget {
    limit: usize,
    pub(super) times: VecDeque<i64>,
}

impl Budget {
    pub fn new(limit: usize) -> Budget {
        Budget { limit, times: VecDeque::new() }
    }
    fn prune(&mut self, now: i64) {
        while self.times.front().is_some_and(|t| *t <= now - 60_000) {
            self.times.pop_front();
        }
    }
    pub fn left(&mut self, now: i64) -> usize {
        self.prune(now);
        self.limit.saturating_sub(self.times.len())
    }
    /// A request that must go (a cancel at a stop): it is counted, also above the limit.
    pub fn force(&mut self, now: i64) {
        self.prune(now);
        self.times.push_back(now);
    }
    pub fn take(&mut self, now: i64) -> bool {
        if self.left(now) == 0 {
            return false;
        }
        self.times.push_back(now);
        true
    }
}

/// A transport that sends GET only. A dry run that reads the state uses it: a POST or a DELETE is an error before it leaves.
pub struct GetOnly(pub Box<dyn Transport>);

impl Transport for GetOnly {
    fn send(&mut self, method: Method, url: &str, body: Option<&str>) -> Result<Reply, String> {
        if method != Method::Get {
            return Err(format!("refused: a read-only transport sends GET only, not {}", method.name()));
        }
        self.0.send(method, url, body)
    }
}
