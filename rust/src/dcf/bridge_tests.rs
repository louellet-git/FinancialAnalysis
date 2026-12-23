//! Tests of the bridge check (rule R3): fixed answers for each reason of a FAIL, and the real files.

use super::bridge::{basket, check, command, render, warning};
use std::path::{Path, PathBuf};

/// A repo in a temporary folder with one model (net debt 8.0B) and one review record.
struct Repo(PathBuf);

impl Repo {
    fn new(name: &str) -> Repo {
        let root = std::env::temp_dir().join(format!("fa-bridge-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("analysis/ACME")).unwrap();
        let r = Repo(root);
        r.write("analysis/ACME/driver_model.toml", "net_debt = 8.0e9\n");
        r.write("analysis/ACME/REVIEW.md", "record\n");
        r
    }
    fn write(&self, path: &str, text: &str) {
        std::fs::write(self.0.join(path), text).unwrap();
    }
    /// The failures of ACME with this bridge file.
    fn failures(&self, text: &str) -> Vec<String> {
        self.write("analysis/ACME/bridge.toml", text);
        check(&self.0, "acme").failures
    }
}

impl Drop for Repo {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

const GOOD: &str = r#"
balance_date = "2025-12-31"
net_debt = 8.0e9
review = "reviewed"
review_record = "analysis/ACME/REVIEW.md"

[[lines]]
name = "debt"
amount = 10.0e9
sign = "+"
source = "10-K page 1"
reason = "interest is not in the margin"

[[lines]]
name = "cash"
amount = 2.0e9
sign = "-"
source = "10-K page 1"
reason = "interest income is not in the margin"

[[left_out]]
name = "operating leases"
reason = "the rent is in the margin"
"#;

fn with(old: &str, new: &str) -> String {
    assert!(GOOD.contains(old), "{old}");
    GOOD.replacen(old, new, 1)
}

#[test]
fn a_good_bridge_passes_and_gives_no_warning() {
    let r = Repo::new("good");
    assert_eq!(r.failures(GOOD), Vec::<String>::new());
    let c = check(&r.0, "ACME");
    assert_eq!((c.net_debt, c.lines_sum, c.lines), (Some(8.0e9), Some(8.0e9), 2));
    assert_eq!(warning(&r.0, "ACME"), None);
    assert_eq!(command(&r.0, &["ACME".to_string()]), 0);
    // with no ticker, the tickers of CAPITAL_OVERRIDES are examined too
    assert_eq!(command(&r.0, &[]), 3);
}

/// Specimen of rule R3: a test model with no bridge.
#[test]
fn a_model_with_no_bridge_fails() {
    let r = Repo::new("nofile");
    assert_eq!(basket(&r.0), ["ACME", "DUOL", "IBM"]);
    assert_eq!(check(&r.0, "ACME").failures, ["no file analysis/ACME/bridge.toml"]);
    assert_eq!(command(&r.0, &["ACME".to_string()]), 3);
    assert_eq!(
        warning(&r.0, "acme").unwrap(),
        "fa: warning: ACME: the net debt has no reviewed bridge, and rule R3 does not permit the value for a decision (fa dcf bridge ACME)."
    );
    // a ticker with no hand model is out of the scope of the rule: no warning, but the check itself fails
    assert_eq!(warning(&r.0, "MSFT"), None);
    assert!(!check(&r.0, "MSFT").passes());
}

/// Specimen of rule R3: a bridge that does not add up. The tolerance is 0.5% of the sum of the absolute
/// amounts: 0.05975B for 11.95B (difference 0.05B: pass), and 0.05965B for 11.93B (difference 0.07B: fail).
#[test]
fn lines_that_do_not_add_up_fail() {
    let r = Repo::new("sum");
    assert_eq!(r.failures(&with("amount = 2.0e9", "amount = 1.5e9"))[0], "the lines add up to 8.500B and the net debt of the file is 8.000B");
    assert_eq!(r.failures(&with("amount = 2.0e9", "amount = 1.95e9")), Vec::<String>::new());
    assert_eq!(r.failures(&with("amount = 2.0e9", "amount = 1.93e9")).len(), 1);
}

#[test]
fn a_net_debt_that_is_not_that_of_the_model_fails() {
    let r = Repo::new("model");
    r.write("analysis/ACME/driver_model_paths.toml", "net_debt = 9000000000\n");
    assert_eq!(r.failures(GOOD), ["the net debt of the file is 8.000B and that of driver_model_paths.toml is 9.000B"]);
    // the tolerance is 0.060B: 0.5% of 12.0B
    r.write("analysis/ACME/driver_model_paths.toml", "net_debt = 8.059e9\n");
    assert_eq!(r.failures(GOOD), Vec::<String>::new());
    r.write("analysis/ACME/driver_model_paths.toml", "net_debt = 8.061e9\n");
    assert_eq!(r.failures(GOOD).len(), 1);
    r.write("analysis/ACME/driver_model_paths.toml", "shares = 1\n");
    assert_eq!(r.failures(GOOD), ["driver_model_paths.toml: the file has no net_debt"]);
    // the override of a ticker counts too
    std::fs::create_dir_all(r.0.join("analysis/DUOL")).unwrap();
    r.write("analysis/DUOL/bridge.toml", GOOD);
    assert_eq!(check(&r.0, "DUOL").failures, ["the net debt of the file is 8.000B and that of CAPITAL_OVERRIDES is -1.175B"]);
}

#[test]
fn each_missing_part_of_a_bridge_fails() {
    let r = Repo::new("parts");
    let one = |text: String| {
        let f = r.failures(&text);
        assert_eq!(f.len(), 1, "{f:?}");
        f[0].clone()
    };
    assert_eq!(one(with("source = \"10-K page 1\"", "source = \" \"")), "line 'debt' has no source");
    assert_eq!(one(with("reason = \"interest is not in the margin\"\n", "")), "line 'debt' has no reason");
    assert_eq!(one(with("reason = \"the rent is in the margin\"", "reason = \"\"")), "item left out 'operating leases' has no reason");
    assert_eq!(one(with("review = \"reviewed\"", "review = \"not reviewed\"")), "not reviewed");
    assert_eq!(one(with("ACME/REVIEW.md", "ACME/NONE.md")), "the review record 'analysis/ACME/NONE.md' does not exist");
    // a record outside the repo does not count, also when the file exists
    let outside = r.0.join("analysis/ACME/REVIEW.md").display().to_string();
    assert!(one(with("analysis/ACME/REVIEW.md", &outside)).ends_with("is not a relative path inside the repo"));
    assert!(one(with("analysis/ACME/REVIEW.md", "analysis/../analysis/ACME/REVIEW.md")).ends_with("is not a relative path inside the repo"));
    assert_eq!(one(with("review_record = \"analysis/ACME/REVIEW.md\"\n", "")), "the review record '' does not exist");
    assert_eq!(one(with("balance_date = \"2025-12-31\"\n", "")), "no date of the balance sheet");
    assert_eq!(one(with("net_debt = 8.0e9\n", "net_debt = 8.0e9\nmissing = [\"the cash\"]\n")), "missing from the repo: the cash");
    assert!(one(with("review = \"reviewed\"", "review = \"yes\"")).starts_with("the bridge file cannot be read"));
    assert!(one(with("sign = \"-\"", "sign = \"-\"\nsing = 1")).starts_with("the bridge file cannot be read"));
    assert!(r.failures(&with("amount = 2.0e9\nsign = \"-\"", "amount = -2.0e9\nsign = \"+\"")).iter().any(|f| f.starts_with("line 'cash': the amount")));
    assert!(!r.failures(&with("amount = 2.0e9", "amount = nan")).is_empty());
    assert_eq!(r.failures("net_debt = 8.0e9\nreview = \"not reviewed\"\nbalance_date = \"2025-12-31\"\n"), ["no line", "not reviewed"]);
}

#[test]
fn a_bad_argument_is_not_a_fail() {
    let r = Repo::new("arg");
    assert_eq!(command(&r.0, &["--json".to_string()]), 64);
    assert_eq!(command(&r.0, &["../ACME".to_string()]), 64);
}

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

/// The tickers whose bridge did not pass a review. A review of a bridge removes a ticker from this list. A new
/// ticker with a hand model needs a bridge file, and this list or a review.
const NOT_REVIEWED: [&str; 4] = ["ANT", "DUOL", "JNJ", "NVDA"];

#[test]
fn the_real_files_ibm_passes_and_each_basket_ticker_has_a_bridge() {
    let repo = repo();
    let tickers = basket(&repo);
    assert_eq!(tickers, ["ANT", "DUOL", "IBM", "JNJ", "NVDA"]);
    for t in &tickers {
        assert!(repo.join("analysis").join(t).join("bridge.toml").is_file(), "{t} has no bridge file");
        let c = check(&repo, t);
        assert_eq!(c.passes(), !NOT_REVIEWED.contains(&t.as_str()), "{t}: {:?}", c.failures);
        // DUOL: the repo does not give its lines. The others add up and only the review is absent.
        if NOT_REVIEWED.contains(&t.as_str()) && t != "DUOL" {
            assert_eq!(c.failures, ["not reviewed"], "{t}");
        }
    }
    let ibm = check(&repo, "IBM");
    assert_eq!((ibm.net_debt, ibm.lines), (Some(54.0e9), 3));
    assert!((ibm.lines_sum.unwrap() - 54.0e9).abs() < 1.0);
    assert!(check(&repo, "DUOL").failures.iter().any(|f| f.starts_with("missing from the repo")));
}

#[test]
fn each_output_that_names_ant_has_the_disclosure() {
    let repo = repo();
    let line = "Anthropic makes Claude";
    assert!(warning(&repo, "ANT").unwrap().contains(line));
    assert_eq!(warning(&repo, "ANT").unwrap().lines().count(), 1);
    assert!(render(&[check(&repo, "ANT")]).contains(line));
    assert!(!render(&[check(&repo, "IBM")]).contains(line));
    // also when the bridge of ANT passes
    let r = Repo::new("ant");
    std::fs::create_dir_all(r.0.join("analysis/ANT")).unwrap();
    r.write("analysis/ANT/driver_model.toml", "net_debt = 8.0e9\n");
    r.write("analysis/ANT/bridge.toml", GOOD);
    assert!(check(&r.0, "ANT").passes());
    assert!(warning(&r.0, "ANT").unwrap().starts_with("ANT: Claude models"));
}
