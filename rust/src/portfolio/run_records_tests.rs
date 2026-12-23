//! Tests of the list of the run records: fixed texts in a temporary folder.

use super::*;

#[test]
fn the_sha_of_a_record_does_not_depend_on_the_line_end() {
    assert_eq!(record_sha(b"a\r\nb\r\n"), record_sha(b"a\nb\n"));
    assert_eq!(record_sha(b"a\nb\n"), sha256_hex(b"a\nb\n"));
    assert_ne!(record_sha(b"a\rb"), record_sha(b"ab"), "a lone CR is text");
}

#[test]
fn a_bad_row_and_a_path_with_two_rows_are_errors() {
    let sha = record_sha(b"x");
    let good = format!("# comment\n\n{}\r\n", row("trading/runs/a/1.json", &sha));
    assert_eq!(parse_rows(&good).unwrap().get("trading/runs/a/1.json"), Some(&sha));
    for bad in ["abc  trading/runs/a/1.json", "no-space", &format!("{sha}  "), &format!("{}  p", "g".repeat(64))] {
        assert!(parse_rows(bad).unwrap_err().contains("not a row"), "{bad}");
    }
    let two = format!("{0}\n{0}\n", row("p", &sha));
    assert!(parse_rows(&two).unwrap_err().contains("two rows for p"));
}

#[test]
fn a_row_is_added_at_the_end_and_the_row_of_a_finished_record_is_set_in_its_place() {
    let repo = std::env::temp_dir().join(format!("fa-run-records-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&repo);
    std::fs::create_dir_all(repo.join("rust")).unwrap();
    // no list: refused, and no list is made
    assert!(open_list(&repo).unwrap_err().starts_with("refused:"));
    assert!(!repo.join(RECORD_LIST).exists());
    let (a, b, c) = (record_sha(b"a"), record_sha(b"b"), record_sha(b"c"));
    // a last line with no line end stays a line of its own
    std::fs::write(repo.join(RECORD_LIST), "# head").unwrap();
    add_row(&mut open_list(&repo).unwrap(), "p/1.json", &a).unwrap();
    add_row(&mut open_list(&repo).unwrap(), "p/11.json", &a).unwrap();
    set_row(&repo, "p/1.json", &b).unwrap();
    set_row(&repo, "p/2.json", &c).unwrap();
    let text = std::fs::read_to_string(repo.join(RECORD_LIST)).unwrap();
    assert_eq!(text, format!("# head\n{b}  p/1.json\n{a}  p/11.json\n{c}  p/2.json\n"));
    let _ = std::fs::remove_dir_all(&repo);
}
