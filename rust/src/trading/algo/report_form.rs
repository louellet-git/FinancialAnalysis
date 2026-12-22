//! `ReportForm`, schema 1: one report form for a backtest of an option bot and of a stock rule. `--report-out FILE` of
//! `fa trade backtest` and of `fa portfolio backtest --strategy dcf-sleeve` writes it, and the paper-order admission
//! (`paper::admit_open`) reads the form that an order task names. A close never reads it.
//!
//! The form only COPIES numbers that a run made. A number that the run does not have is `null`. NaN and infinity do not
//! reach a file: the builders make them `null` ([`finite`]), and `serde_json` also writes them as `null`.
//!
//! This file is in the folder that the key of the score code does not include (`rust/score_key_exclude.txt`).

use crate::portfolio::harness;
use crate::trading::calendar::parse_iso;
use serde::{Deserialize, Serialize};
use std::path::Path;

/// The only schema that this code knows.
pub const SCHEMA: u32 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Kind {
    OptionBot,
    StockRule,
}

/// The price kind of the whole form.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Prices {
    Market,
    Model,
    /// At least one line on market prices and one on model prices, for the same window.
    Mixed,
}

/// The price kind of one line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LinePrices {
    Market,
    Model,
}

/// One result series over the window of the form.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Line {
    pub name: String,
    pub prices: LinePrices,
    pub total_pct: Option<f64>,
    pub annual_pct: Option<f64>,
    /// Zero or negative.
    pub max_dd_pct: Option<f64>,
    pub sharpe: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Code {
    /// The commit of the binary (the build).
    pub commit: Option<String>,
    /// True: the binary was built from code with a change that was not committed, or the repository had one at the run.
    pub dirty: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum VerdictResult {
    #[serde(rename = "pass")]
    Pass,
    #[serde(rename = "fail")]
    Fail,
    #[serde(rename = "none")]
    NoVerdict,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Verdict {
    pub result: VerdictResult,
    pub reason: String,
}

/// The cash account of a rule that sells insurance (options).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Insurance {
    pub premium_taken_usd: Option<f64>,
    pub claims_paid_usd: Option<f64>,
    pub costs_usd: Option<f64>,
    pub max_capital_usd: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WorstMonth {
    /// `YYYY-MM`.
    pub month: String,
    pub pct: Option<f64>,
}

/// The result of the strategy in a named part of the time (for example a stress window).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Window {
    pub name: String,
    pub start: String,
    pub end: String,
    pub total_pct: Option<f64>,
    /// Zero or negative.
    pub worst_drawdown_pct: Option<f64>,
}

/// The model price against the real price of the same contract and date, in percent.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PriceGap {
    /// The number of pairs of prices.
    pub count: u64,
    pub median_pct: Option<f64>,
    pub p05_pct: Option<f64>,
    pub p95_pct: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReportForm {
    pub schema: u32,
    pub kind: Kind,
    pub strategy: String,
    pub hypothesis: Option<String>,
    pub prices: Prices,
    pub start: String,
    pub end: String,
    pub oos_start: Option<String>,
    /// The first line is the strategy; the others are benchmarks, or the strategy on the other price kind.
    pub lines: Vec<Line>,
    /// The annual return of the first line less the one of the benchmark of the run, in percentage points.
    pub excess_pct_yr: Option<f64>,
    pub trades: Option<u64>,
    pub trials: Option<u64>,
    /// The deflated Sharpe ratio (a probability), when the run computed one.
    pub dsr: Option<f64>,
    /// The probabilistic Sharpe ratio (a probability; not deflated), when the run computed that one.
    pub psr: Option<f64>,
    pub code: Code,
    /// The commit of the data store; `null` if the store is not a clean git repository.
    pub store_commit: Option<String>,
    pub verdict: Verdict,
    // The next four are optional. A form that does not have one does not have its key.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub insurance: Option<Insurance>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub worst_month: Option<WorstMonth>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub windows: Vec<Window>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub price_gap: Option<PriceGap>,
}

/// A number for the form: NaN and infinity are `null`.
pub fn finite(x: f64) -> Option<f64> {
    x.is_finite().then_some(x)
}

/// The code of this run: the commit of the binary, and dirty if the build or the repository had a change that was not
/// committed. With no repository the state is not known: dirty.
pub fn code_of_run(repo: Option<&Path>) -> Code {
    let commit = Some(harness::BUILD_COMMIT.to_string()).filter(|c| !c.is_empty());
    let dirty = harness::BUILD_DIRTY || repo.is_none_or(|r| harness::code_state(r).1);
    Code { commit, dirty }
}

/// The commit of the data store of `cache`, only when the store has no uncommitted change (else the commit does not name the data).
pub fn store_commit_of(cache: &Path) -> Option<String> {
    let (commit, dirty) = harness::store_state(cache);
    commit.filter(|_| dirty == Some(false))
}

/// May a form be written to `path`? Not over a file, and never as a `.json` file in `trading/runs/<id>/`: that folder counts
/// each such file as a variant of a hypothesis.
pub fn may_write(path: &Path) -> Result<(), String> {
    if path.exists() {
        return Err(format!("{}: the file exists (the command does not replace a file)", path.display()));
    }
    let parent = path.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
    let parent = parent.canonicalize().map_err(|e| format!("{}: the folder is not readable: {e}", parent.display()))?;
    let json = path.extension().is_some_and(|x| x.eq_ignore_ascii_case("json"));
    if json && parent.parent().is_some_and(|p| p.ends_with(Path::new("trading").join("runs"))) {
        return Err(format!("{}: a report form is not written as .json in trading/runs/<id>/ (each such file counts as a variant)", path.display()));
    }
    Ok(())
}

impl ReportForm {
    /// Read the text of a form. An unknown field, a second field of the same name or a missing field that is not optional is an error.
    pub fn parse(text: &str) -> Result<ReportForm, String> {
        serde_json::from_str(text).map_err(|e| format!("not a report form: {e}"))
    }

    /// The text of the file.
    pub fn to_json(&self) -> Result<String, String> {
        serde_json::to_string_pretty(self).map(|s| s + "\n").map_err(|e| e.to_string())
    }

    /// The form as one JSON line (no newline at the end): the format of a run log.
    pub fn log_line(&self) -> String {
        serde_json::to_string(self).expect("a report form is plain data")
    }

    /// Write the form to a new file. A file that exists is never replaced.
    pub fn write_new(&self, path: &Path) -> Result<(), String> {
        use std::io::Write;
        may_write(path)?;
        let text = self.to_json()?;
        std::fs::OpenOptions::new().write(true).create_new(true).open(path).and_then(|mut f| f.write_all(text.as_bytes())).map_err(|e| format!("{}: {e} (the command does not replace a file)", path.display()))
    }

    /// Each fault of the form, in plain words. Empty: the form is well made. A verdict of `fail` is not a fault.
    pub fn check(&self) -> Vec<String> {
        let mut f: Vec<String> = Vec::new();
        let blank = |s: &str| s.trim().is_empty();
        let date = |s: &str| (s.len() == 10).then(|| parse_iso(s)).flatten();
        if self.schema != SCHEMA {
            f.push(format!("schema is {}: only schema {SCHEMA} is known", self.schema));
        }
        if blank(&self.strategy) {
            f.push("the strategy is empty".into());
        }
        if self.hypothesis.as_deref().is_some_and(blank) {
            f.push("the hypothesis is empty text (use null)".into());
        }
        let (start, end) = (date(&self.start), date(&self.end));
        for (name, text, d) in [("start", &self.start, start), ("end", &self.end, end)] {
            if d.is_none() {
                f.push(format!("{name} '{text}' is not a date YYYY-MM-DD"));
            }
        }
        if start.zip(end).is_some_and(|(a, z)| z < a) {
            f.push(format!("end {} is before start {}", self.end, self.start));
        }
        if let Some(o) = &self.oos_start {
            match date(o) {
                None => f.push(format!("oos_start '{o}' is not a date YYYY-MM-DD")),
                Some(d) if start.is_some_and(|a| d < a) || end.is_some_and(|z| d > z) => f.push(format!("oos_start {o} is outside the window {} to {}", self.start, self.end)),
                Some(_) => {}
            }
        }
        match self.lines.first() {
            None => f.push("there is no line".into()),
            Some(l) if l.name != self.strategy => f.push(format!("the first line is '{}', not the strategy '{}'", l.name, self.strategy)),
            Some(_) => {}
        }
        for (i, l) in self.lines.iter().enumerate() {
            if blank(&l.name) {
                f.push(format!("line {} has no name", i + 1));
            }
            if self.lines[..i].iter().any(|x| x.name == l.name && x.prices == l.prices) {
                f.push(format!("line '{}' is there two times with the same price kind", l.name));
            }
            for (what, v) in [("total_pct", l.total_pct), ("annual_pct", l.annual_pct), ("max_dd_pct", l.max_dd_pct), ("sharpe", l.sharpe)] {
                if v.is_some_and(|x| !x.is_finite()) {
                    f.push(format!("line '{}': {what} is not a finite number", l.name));
                }
            }
            if l.max_dd_pct.is_some_and(|x| x > 0.0) {
                f.push(format!("line '{}': max_dd_pct is above 0 (a drawdown is zero or negative)", l.name));
            }
        }
        let has = |k: LinePrices| self.lines.iter().any(|l| l.prices == k);
        let labels_agree = match self.prices {
            Prices::Market => !has(LinePrices::Model),
            Prices::Model => !has(LinePrices::Market),
            Prices::Mixed => has(LinePrices::Market) && has(LinePrices::Model),
        };
        if !labels_agree {
            f.push(format!("prices is '{}' and the price kinds of the lines do not agree with it", match self.prices { Prices::Market => "market", Prices::Model => "model", Prices::Mixed => "mixed" }));
        }
        if self.excess_pct_yr.is_some_and(|x| !x.is_finite()) {
            f.push("excess_pct_yr is not a finite number".into());
        }
        for (what, v) in [("dsr", self.dsr), ("psr", self.psr)] {
            if v.is_some_and(|p| !(0.0..=1.0).contains(&p)) {
                f.push(format!("{what} is not a probability from 0 to 1"));
            }
        }
        if self.dsr.is_some() && self.psr.is_some() {
            f.push("both dsr and psr are set: the form has one of them".into());
        }
        if self.code.commit.as_deref().is_none_or(blank) {
            f.push("the code commit is not known".into());
        }
        if self.store_commit.as_deref().is_some_and(blank) {
            f.push("store_commit is empty text (use null)".into());
        }
        if blank(&self.verdict.reason) {
            f.push("the verdict has no reason".into());
        }
        let finite_all = |f: &mut Vec<String>, block: &str, values: &[(&str, Option<f64>)]| {
            for (what, v) in values {
                if v.is_some_and(|x| !x.is_finite()) {
                    f.push(format!("{block}: {what} is not a finite number"));
                }
            }
        };
        if let Some(i) = &self.insurance {
            finite_all(&mut f, "insurance", &[("premium_taken_usd", i.premium_taken_usd), ("claims_paid_usd", i.claims_paid_usd), ("costs_usd", i.costs_usd), ("max_capital_usd", i.max_capital_usd)]);
        }
        if let Some(m) = &self.worst_month {
            if m.month.len() != 7 || date(&format!("{}-01", m.month)).is_none() {
                f.push(format!("worst_month: '{}' is not a month YYYY-MM", m.month));
            }
            finite_all(&mut f, "worst_month", &[("pct", m.pct)]);
        }
        for w in &self.windows {
            let block = format!("window '{}'", w.name);
            if blank(&w.name) {
                f.push("a window has no name".into());
            }
            match (date(&w.start), date(&w.end)) {
                (Some(a), Some(z)) if z < a => f.push(format!("{block}: end {} is before start {}", w.end, w.start)),
                (Some(_), Some(_)) => {}
                _ => f.push(format!("{block}: start '{}' or end '{}' is not a date YYYY-MM-DD", w.start, w.end)),
            }
            finite_all(&mut f, &block, &[("total_pct", w.total_pct), ("worst_drawdown_pct", w.worst_drawdown_pct)]);
            if w.worst_drawdown_pct.is_some_and(|x| x > 0.0) {
                f.push(format!("{block}: worst_drawdown_pct is above 0 (a drawdown is zero or negative)"));
            }
        }
        if let Some(g) = &self.price_gap {
            finite_all(&mut f, "price_gap", &[("median_pct", g.median_pct), ("p05_pct", g.p05_pct), ("p95_pct", g.p95_pct)]);
            if g.count == 0 && [g.median_pct, g.p05_pct, g.p95_pct].iter().any(Option::is_some) {
                f.push("price_gap: the count is 0 and there are values".into());
            }
            if g.p05_pct.zip(g.p95_pct).is_some_and(|(a, z)| a > z) {
                f.push("price_gap: p05_pct is above p95_pct".into());
            }
        }
        f
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    fn line(name: &str, prices: LinePrices, total: f64) -> Line {
        Line { name: name.into(), prices, total_pct: Some(total), annual_pct: Some(2.5), max_dd_pct: Some(-10.0), sharpe: None }
    }

    /// A good form with each kind of value: the strategy on model and on market prices, one benchmark, and nulls.
    pub(crate) fn sample() -> ReportForm {
        ReportForm {
            schema: SCHEMA,
            kind: Kind::OptionBot,
            strategy: "demo".into(),
            hypothesis: Some("h-1".into()),
            prices: Prices::Mixed,
            start: "2024-01-02".into(),
            end: "2024-12-31".into(),
            oos_start: Some("2024-09-03".into()),
            lines: vec![line("demo", LinePrices::Model, 5.5), line("demo", LinePrices::Market, 4.25), line("SPY", LinePrices::Market, 23.0)],
            excess_pct_yr: Some(-1.25),
            trades: Some(24),
            trials: Some(3),
            dsr: Some(0.5),
            psr: None,
            code: Code { commit: Some("0123abcd".into()), dirty: false },
            store_commit: None,
            verdict: Verdict { result: VerdictResult::Pass, reason: "fixed test input".into() },
            insurance: None,
            worst_month: None,
            windows: Vec::new(),
            price_gap: None,
        }
    }

    /// `sample` with each of the four optional parts.
    fn full() -> ReportForm {
        ReportForm {
            insurance: Some(Insurance { premium_taken_usd: Some(1200.5), claims_paid_usd: Some(300.0), costs_usd: Some(13.0), max_capital_usd: None }),
            worst_month: Some(WorstMonth { month: "2024-08".into(), pct: Some(-7.5) }),
            windows: vec![Window { name: "august".into(), start: "2024-08-01".into(), end: "2024-08-01".into(), total_pct: Some(-3.0), worst_drawdown_pct: Some(-4.0) }],
            price_gap: Some(PriceGap { count: 40, median_pct: Some(1.5), p05_pct: Some(-9.0), p95_pct: Some(12.0) }),
            ..sample()
        }
    }

    const FULL_TAIL: &str = r#""verdict":{"result":"pass","reason":"fixed test input"},"insurance":{"premium_taken_usd":1200.5,"claims_paid_usd":300.0,"costs_usd":13.0,"max_capital_usd":null},"worst_month":{"month":"2024-08","pct":-7.5},"windows":[{"name":"august","start":"2024-08-01","end":"2024-08-01","total_pct":-3.0,"worst_drawdown_pct":-4.0}],"price_gap":{"count":40,"median_pct":1.5,"p05_pct":-9.0,"p95_pct":12.0}}"#;

    #[test]
    fn a_form_with_all_of_the_optional_parts_and_one_with_none() {
        let f = full();
        assert_eq!(f.check(), Vec::<String>::new());
        let head = GOLDEN_LINE.split_once(r#""verdict""#).unwrap().0;
        assert_eq!(f.log_line(), format!("{head}{FULL_TAIL}"));
        assert_eq!(ReportForm::parse(&f.log_line()).unwrap(), f);
        assert_eq!(ReportForm::parse(&f.to_json().unwrap()).unwrap(), f);
        // None of them: no key in the file, and the parse gives none.
        let none = sample().log_line();
        for key in ["insurance", "worst_month", "windows", "price_gap"] {
            assert!(!none.contains(key) && !sample().to_json().unwrap().contains(key), "{key}");
        }
        let back = ReportForm::parse(&none).unwrap();
        assert_eq!((back.insurance, back.worst_month, back.windows.len(), back.price_gap), (None, None, 0, None));
        // An unknown field is refused at each level of these parts too.
        for at in [r#""insurance":{"#, r#""worst_month":{"#, r#""windows":[{"#, r#""price_gap":{"#] {
            let text = f.log_line().replacen(at, &format!(r#"{at}"extra":1,"#), 1);
            assert_ne!(text, f.log_line());
            assert!(ReportForm::parse(&text).unwrap_err().contains("unknown field"), "{at}");
        }
    }

    #[test]
    fn each_fault_of_the_optional_parts_has_its_words() {
        let one = |edit: &dyn Fn(&mut ReportForm), word: &str| {
            let mut f = full();
            edit(&mut f);
            let faults = f.check();
            assert!(faults.len() == 1 && faults[0].contains(word), "{word}: {faults:?}");
        };
        one(&|f| f.insurance.as_mut().unwrap().costs_usd = Some(f64::NAN), "insurance: costs_usd is not a finite number");
        one(&|f| f.worst_month.as_mut().unwrap().month = "2024-13".into(), "'2024-13' is not a month");
        one(&|f| f.worst_month.as_mut().unwrap().pct = Some(f64::INFINITY), "worst_month: pct");
        one(&|f| f.windows[0].name = "".into(), "a window has no name");
        one(&|f| f.windows[0].end = "2024-07-31".into(), "end 2024-07-31 is before start 2024-08-01");
        one(&|f| f.windows[0].start = "x".into(), "is not a date");
        one(&|f| f.windows[0].total_pct = Some(f64::NAN), "total_pct is not a finite number");
        one(&|f| f.windows[0].worst_drawdown_pct = Some(2.0), "worst_drawdown_pct is above 0");
        one(&|f| f.price_gap.as_mut().unwrap().count = 0, "the count is 0 and there are values");
        one(&|f| f.price_gap.as_mut().unwrap().p05_pct = Some(13.0), "p05_pct is above p95_pct");
        one(&|f| f.price_gap.as_mut().unwrap().median_pct = Some(f64::NAN), "price_gap: median_pct");
        // A count of 0 with no value is not a fault.
        let mut f = full();
        f.price_gap = Some(PriceGap { count: 0, median_pct: None, p05_pct: None, p95_pct: None });
        assert_eq!(f.check(), Vec::<String>::new());
    }

    const GOLDEN_LINE: &str = r#"{"schema":1,"kind":"option-bot","strategy":"demo","hypothesis":"h-1","prices":"mixed","start":"2024-01-02","end":"2024-12-31","oos_start":"2024-09-03","lines":[{"name":"demo","prices":"model","total_pct":5.5,"annual_pct":2.5,"max_dd_pct":-10.0,"sharpe":null},{"name":"demo","prices":"market","total_pct":4.25,"annual_pct":2.5,"max_dd_pct":-10.0,"sharpe":null},{"name":"SPY","prices":"market","total_pct":23.0,"annual_pct":2.5,"max_dd_pct":-10.0,"sharpe":null}],"excess_pct_yr":-1.25,"trades":24,"trials":3,"dsr":0.5,"psr":null,"code":{"commit":"0123abcd","dirty":false},"store_commit":null,"verdict":{"result":"pass","reason":"fixed test input"}}"#;

    const GOLDEN_JSON: &str = r#"{
  "schema": 1,
  "kind": "option-bot",
  "strategy": "demo",
  "hypothesis": "h-1",
  "prices": "mixed",
  "start": "2024-01-02",
  "end": "2024-12-31",
  "oos_start": "2024-09-03",
  "lines": [
    {
      "name": "demo",
      "prices": "model",
      "total_pct": 5.5,
      "annual_pct": 2.5,
      "max_dd_pct": -10.0,
      "sharpe": null
    },
    {
      "name": "demo",
      "prices": "market",
      "total_pct": 4.25,
      "annual_pct": 2.5,
      "max_dd_pct": -10.0,
      "sharpe": null
    },
    {
      "name": "SPY",
      "prices": "market",
      "total_pct": 23.0,
      "annual_pct": 2.5,
      "max_dd_pct": -10.0,
      "sharpe": null
    }
  ],
  "excess_pct_yr": -1.25,
  "trades": 24,
  "trials": 3,
  "dsr": 0.5,
  "psr": null,
  "code": {
    "commit": "0123abcd",
    "dirty": false
  },
  "store_commit": null,
  "verdict": {
    "result": "pass",
    "reason": "fixed test input"
  }
}
"#;

    #[test]
    fn the_golden_file_and_the_golden_log_line_and_an_equal_round_trip() {
        let f = sample();
        assert_eq!(f.check(), Vec::<String>::new());
        assert_eq!(f.to_json().unwrap(), GOLDEN_JSON);
        assert_eq!(f.log_line(), GOLDEN_LINE);
        assert_eq!(ReportForm::parse(GOLDEN_JSON).unwrap(), f);
        assert_eq!(ReportForm::parse(GOLDEN_LINE).unwrap(), f);
    }

    #[test]
    fn an_unknown_or_repeated_field_and_a_bad_value_do_not_parse() {
        for (from, to) in [
            (r#""schema":1,"#, r#""schema":1,"extra":2,"#),
            (r#""name":"demo","#, r#""name":"demo","extra":2,"#),
            (r#""dirty":false"#, r#""dirty":false,"extra":2"#),
            (r#""reason":"fixed test input""#, r#""reason":"fixed test input","extra":2"#),
            (r#""schema":1,"#, r#""schema":1,"schema":1,"#),
            (r#""result":"pass""#, r#""result":"maybe""#),
            (r#""total_pct":5.5"#, r#""total_pct":NaN"#),
            (r#""total_pct":5.5"#, r#""total_pct":1e999"#),
            (r#","dirty":false"#, ""),
        ] {
            let text = GOLDEN_LINE.replacen(from, to, 1);
            assert_ne!(text, GOLDEN_LINE, "{from}");
            assert!(ReportForm::parse(&text).unwrap_err().starts_with("not a report form"), "{to}");
        }
    }

    #[test]
    fn nan_and_infinity_never_reach_the_file() {
        assert_eq!((finite(f64::NAN), finite(f64::INFINITY), finite(f64::NEG_INFINITY), finite(1.5)), (None, None, None, Some(1.5)));
        let mut f = sample();
        f.excess_pct_yr = Some(f64::NAN);
        f.lines[0].sharpe = Some(f64::INFINITY);
        let text = f.to_json().unwrap() + &f.log_line();
        assert!(!text.contains("NaN") && !text.contains("inf"), "{text}");
        let back = ReportForm::parse(&f.log_line()).unwrap();
        assert_eq!((back.excess_pct_yr, back.lines[0].sharpe), (None, None));
    }

    #[test]
    fn each_fault_of_check_has_its_words() {
        let one = |edit: &dyn Fn(&mut ReportForm), word: &str| {
            let mut f = sample();
            edit(&mut f);
            let faults = f.check();
            assert!(faults.len() == 1 && faults[0].contains(word), "{word}: {faults:?}");
        };
        one(&|f| f.schema = 2, "only schema 1 is known");
        one(&|f| f.hypothesis = Some("".into()), "the hypothesis is empty text");
        one(&|f| { f.start = "2024-13-01".into(); }, "start '2024-13-01' is not a date");
        one(&|f| f.end = "2024-12-31x".into(), "end '2024-12-31x' is not a date");
        one(&|f| { f.end = "2023-12-31".into(); f.oos_start = None; }, "is before start");
        one(&|f| f.oos_start = Some("soon".into()), "oos_start 'soon' is not a date");
        one(&|f| f.oos_start = Some("2025-01-02".into()), "outside the window");
        one(&|f| f.oos_start = Some("2023-01-03".into()), "outside the window");
        one(&|f| { f.lines.clear(); f.prices = Prices::Market; }, "there is no line");
        one(&|f| f.lines.swap(0, 2), "the first line is 'SPY', not the strategy");
        one(&|f| f.lines[2].name = "".into(), "line 3 has no name");
        one(&|f| f.lines.push(line("SPY", LinePrices::Market, 1.0)), "two times");
        one(&|f| f.lines[2].total_pct = Some(f64::NAN), "total_pct is not a finite number");
        one(&|f| f.lines[2].annual_pct = Some(f64::INFINITY), "annual_pct is not a finite number");
        one(&|f| f.lines[2].max_dd_pct = Some(f64::NEG_INFINITY), "max_dd_pct is not a finite number");
        one(&|f| f.lines[2].sharpe = Some(f64::NAN), "sharpe is not a finite number");
        one(&|f| f.lines[0].max_dd_pct = Some(3.0), "max_dd_pct is above 0");
        one(&|f| f.prices = Prices::Market, "prices is 'market'");
        one(&|f| f.prices = Prices::Model, "prices is 'model'");
        one(&|f| f.lines.truncate(1), "prices is 'mixed'");
        one(&|f| f.excess_pct_yr = Some(f64::NAN), "excess_pct_yr");
        one(&|f| f.dsr = Some(1.5), "dsr is not a probability");
        one(&|f| { f.dsr = None; f.psr = Some(f64::NAN); }, "psr is not a probability");
        one(&|f| f.psr = Some(0.5), "both dsr and psr");
        one(&|f| f.code.commit = None, "the code commit is not known");
        one(&|f| f.store_commit = Some(" ".into()), "store_commit is empty text");
        one(&|f| f.verdict.reason = "".into(), "the verdict has no reason");
        // An empty strategy: the first line has the same empty name, so there are two faults.
        let mut f = sample();
        (f.strategy, f.lines[0].name) = (" ".into(), " ".into());
        assert_eq!(f.check(), ["the strategy is empty", "line 1 has no name"]);
    }

    #[test]
    fn a_form_is_a_new_file_and_never_a_run_log() {
        let dir = std::env::temp_dir().join(format!("fa-report-form-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("trading/runs/h1")).unwrap();
        let file = dir.join("form.json");
        sample().write_new(&file).unwrap();
        assert_eq!(std::fs::read_to_string(&file).unwrap(), GOLDEN_JSON);
        let mut other = sample();
        other.trades = Some(1);
        assert!(other.write_new(&file).unwrap_err().contains("exists"));
        assert_eq!(std::fs::read_to_string(&file).unwrap(), GOLDEN_JSON, "not replaced");
        for bad in ["trading/runs/h1/x.json", "trading/runs/h1/x.JSON", "trading/runs/h1/../h1/x.json"] {
            let p = dir.join(bad);
            assert!(sample().write_new(&p).unwrap_err().contains("counts as a variant"), "{bad}");
            assert!(!p.exists());
        }
        assert!(may_write(&dir.join("no-such-folder/x.json")).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
