use super::super::tests::{cache, git, monthly};
use super::*;
use crate::portfolio::run_records::{parse_rows, record_sha, RECORD_LIST};

const BUILD: &str = "1111111111111111111111111111111111111111";

fn hashes(cache: &Path) -> BTreeMap<String, String> {
    ["macro/french/F-F_Research_Data_5_Factors_2x3_CSV_2000-01-01.zip", "macro/french/F-F_Research_Data_Factors_daily_CSV_2000-01-01.zip", FIXED_FILES[0], FIXED_FILES[1]]
        .iter()
        .map(|f| (f.to_string(), harness::sha256_hex(&std::fs::read(cache.join(f)).unwrap())))
        .collect()
}

fn text(limits: &str, files: &BTreeMap<String, String>) -> String {
    let mut t = format!("id = \"t-1\"\nlimits = {limits}\ncode_commit = \"{BUILD}\"\ncolumns = {COLUMNS:?}\n\n[files]\n");
    for (f, sha) in files {
        t += &format!("\"{f}\" = \"{sha}\"\n");
    }
    t
}

/// A repository with an empty record list and a committed registration.
fn repo_with(name: &str, registration: &str) -> (PathBuf, PathBuf) {
    let dir = std::env::temp_dir().join(format!("fa_base_limits_{}_{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("trading/runs/t-1")).unwrap();
    std::fs::create_dir_all(dir.join("rust")).unwrap();
    std::fs::write(dir.join(RECORD_LIST), "# list\n").unwrap();
    let file = dir.join("trading/runs/t-1/registration.toml");
    std::fs::write(&file, registration).unwrap();
    git(&dir, &["init", "-q"]);
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "-qm", "register"]);
    (dir, file)
}

fn records(dir: &Path) -> Vec<PathBuf> {
    std::fs::read_dir(dir.join("trading/runs/t-1")).unwrap().map(|e| e.unwrap().path()).filter(|p| p.extension().is_some_and(|x| x == "json")).collect()
}

#[test]
fn each_limit_has_its_row_with_the_share_of_the_rule() {
    // one fall of 50% and then a rise: at w the fall is about w * 50%
    let s = monthly(&[0.0, -0.5, 0.0, 0.1]);
    let stress = monthly(&[0.0, -0.8, 0.0]);
    let (text, rows) = page(&[s.clone(), s.clone(), stress], &[10.0, 27.0, 33.0, 60.0]).unwrap();
    let lines: Vec<&str> = text.lines().rev().take(4).collect::<Vec<_>>().into_iter().rev().collect();
    assert_eq!(lines[0], format!("| 10% | none |{}", " - |".repeat(13)));
    // the cost of the start allocation is in the value at the peak: 50% has a fall of 25.0%, 60% of 30.0%, 70% of 35.0%
    assert!(lines[1].starts_with("| 27% | 50% | 25.0% | 25.0% |"), "{}", lines[1]);
    assert!(lines[2].starts_with("| 33% | 60% | 30.0% | 30.0% |"), "{}", lines[2]);
    assert!(lines[3].starts_with("| 60% | 100% | 50.0% | 50.0% |") && lines[3].ends_with("| 80.0% |"), "{}", lines[3]);
    assert!(lines.iter().all(|l| l.matches('|').count() == COLUMNS.len() + 1), "{lines:?}");
    assert_eq!(rows[0]["w_percent"], Value::Null);
    assert_eq!(rows[2], json!({ "limit_percent": 33.0, "w_percent": 60 }));
    // the row of a limit gives the same share as the page of that limit
    let one = report(&[s.clone(), s.clone(), s], 0.33).unwrap();
    assert_eq!(one.1, Some(60));
}

#[test]
fn a_bad_registration_is_refused() {
    let files = BTreeMap::new();
    assert_eq!(parse(&text("[20, 25.5]", &files)).unwrap().limits, vec![20.0, 25.5]);
    for limits in ["[]", "[0.35]", "[35, 100]", "[35, 30]", "[35, 35]", "[nan]"] {
        assert!(parse(&text(limits, &files)).unwrap_err().contains("in rising order"), "{limits}");
    }
    assert!(parse(&text("[35]", &files).replace("\"trades, series 1\", ", "")).unwrap_err().contains("columns"));
    assert!(parse(&text("[35]", &files).replace("t-1", "../t")).unwrap_err().contains("the id"));
    assert!(parse("id = \"x\"").is_err());
}

#[test]
fn a_run_writes_its_record_and_its_row_and_no_file_of_l() {
    let data = cache("limits_run", &|_| true, 0, 0, 0);
    let (dir, file) = repo_with("run", &text("[20, 35]", &hashes(&data)));
    let out = run_with(&dir, &data, &file, BUILD, false).unwrap();
    assert!(out.contains("| 20% | 100% |") && out.contains("| 35% | 100% |"), "{out}");
    let recs = records(&dir);
    assert_eq!(recs.len(), 1);
    let bytes = std::fs::read(&recs[0]).unwrap();
    let v: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!((v["status"].as_str(), v["family"].as_str(), v["oos_read"].as_bool()), (Some("done"), Some("base-sleeve"), Some(false)));
    assert_eq!((v["rows"].as_array().unwrap().len(), v["series"].as_array().unwrap().len(), v["series"][0].as_array().unwrap().len()), (2, 3, 7));
    let list = parse_rows(&std::fs::read_to_string(dir.join(RECORD_LIST)).unwrap()).unwrap();
    assert_eq!(list.values().collect::<Vec<_>>(), vec![&record_sha(&bytes)]);
    assert!(!dir.join(LIMIT_FILE).exists());
    std::fs::remove_dir_all(dir).unwrap();
    std::fs::remove_dir_all(data).unwrap();
}

#[test]
fn a_run_that_does_not_match_the_registration_makes_no_record() {
    let data = cache("limits_bad", &|_| true, 0, 0, 0);
    let (dir, file) = repo_with("bad", &text("[35]", &hashes(&data)));
    let refused = |build: &str, dirty: bool, want: &str| {
        let e = run_with(&dir, &data, &file, build, dirty).unwrap_err();
        assert!(e.contains(want), "{e}");
        assert!(records(&dir).is_empty());
    };
    refused("2222", false, "not of the registered commit");
    refused("", false, "not of the registered commit");
    refused(BUILD, true, "with changes");
    let tb = data.join(FIXED_FILES[1]);
    let old = std::fs::read_to_string(&tb).unwrap();
    std::fs::write(&tb, format!("{old}1963-01-01,1.2\n")).unwrap();
    refused(BUILD, false, "the data files are not those of the registration");
    std::fs::write(&tb, old).unwrap();
    let t = std::fs::read_to_string(&file).unwrap();
    std::fs::write(&file, t.replace("[35]", "[40]")).unwrap();
    refused(BUILD, false, "not committed");
    std::fs::remove_dir_all(dir).unwrap();
    std::fs::remove_dir_all(data).unwrap();
}

#[test]
fn a_run_that_fails_keeps_its_record() {
    let data = cache("limits_fail", &|_| true, 200_003, 0, 0);
    let (dir, file) = repo_with("fail", &text("[35]", &hashes(&data)));
    assert!(run_with(&dir, &data, &file, BUILD, false).unwrap_err().contains("2000-03 is missing"));
    let v: Value = serde_json::from_slice(&std::fs::read(&records(&dir)[0]).unwrap()).unwrap();
    assert_eq!(v["status"], "failed");
    std::fs::remove_dir_all(dir).unwrap();
    std::fs::remove_dir_all(data).unwrap();
}
