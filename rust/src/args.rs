//! Small helpers that read the command arguments. One copy for the whole `fa` crate (RF stage 2).

/// The value after `name` in `args`: the word after the first `name`, or `None` when `name` is missing or is the last word.
pub fn opt<'a>(args: &'a [String], name: &str) -> Option<&'a str> {
    args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).map(String::as_str)
}

#[cfg(test)]
mod tests {
    use super::opt;

    /// The body of the six old copies (`dcf/calib_report.rs`, `dcf/auto_returns.rs`, `dcf/wf_power.rs`, `dcf/walkforward.rs`,
    /// `dcf/auto_pit.rs`, `portfolio/cli.rs`), letter for letter, before RF stage 2.
    fn old_opt<'a>(args: &'a [String], name: &str) -> Option<&'a str> {
        args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).map(String::as_str)
    }

    fn v(words: &[&str]) -> Vec<String> {
        words.iter().map(|w| w.to_string()).collect()
    }

    #[test]
    fn opt_gives_the_same_output_as_the_old_copies_on_the_old_inputs() {
        let cases: Vec<(Vec<String>, &str, Option<&str>)> = vec![
            (v(&["--cache", "data/raw"]), "--cache", Some("data/raw")),
            (v(&["x", "--seed", "7", "--seed", "8"]), "--seed", Some("7")),
            (v(&["--cuts"]), "--cuts", None),
            (v(&["--a", "--b"]), "--a", Some("--b")),
            (v(&["--a", "1"]), "--b", None),
            (v(&[]), "--a", None),
            (v(&["--a", ""]), "--a", Some("")),
            (v(&["--A", "1"]), "--a", None),
        ];
        for (args, name, want) in &cases {
            assert_eq!(opt(args, name), *want, "{args:?} {name}");
            assert_eq!(opt(args, name), old_opt(args, name), "{args:?} {name}");
        }
    }
}
