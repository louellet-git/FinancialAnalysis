//! The cache-only switch: `FA_CACHE_ONLY=1` (environment) or `--cache-only` (flag of `fa`).
//!
//! With the switch on, no command of `fa` sends a request and no command writes a cache file. The check is in two
//! places:
//!
//! - the HTTP client (`mapcheck::http`): each request gives an error at once (no network call). This covers every
//!   fetch path, also a path that is added later;
//! - the loaders that read a cache file first (rates, bonds, futures, NY Fed data): a file that exists is used,
//!   old or not. A file that does not exist gives an error that names the file and the command that fetches it
//!   (`missing`).
//!
//! The switch does not stop `git`: the KILL check of the order task (`trading/algo/cli.rs`) still runs `git fetch
//! origin main`, and an order run under cache-only stops at its first broker call (the guard refuses it). The other git
//! calls of `fa` are local.
//!
//! `fa sync` (with requests) and the commands that fetch on purpose (`get`, `fetch`) refuse with the same error from
//! the HTTP client, or earlier with `refuse_fetch`.

use std::path::Path;

/// Is the switch on? (`FA_CACHE_ONLY` with a value other than "", "0", "false", "no"; or the flag `--cache-only`.)
pub fn cache_only() -> bool {
    mapcheck::http::cache_only()
}

/// Turn the switch on for this process.
pub fn set(on: bool) {
    mapcheck::http::set_cache_only(on);
}

/// Take `--cache-only` out of the arguments and turn the switch on when it was there.
pub fn take_flag(args: &mut Vec<String>) -> bool {
    let before = args.len();
    args.retain(|a| a != "--cache-only");
    let found = args.len() != before;
    if found {
        set(true);
    }
    found
}

/// The error text of a cache file that is missing with the switch on. `command` is the command that fetches the file.
pub fn missing(path: &Path, command: &str) -> String {
    format!(
        "cache-only: the file {} is not in the cache, and the switch FA_CACHE_ONLY / --cache-only forbids a download. \
         Fetch it without the switch: `{command}` (or ask the Head of Technology).",
        path.display()
    )
}

/// An error for a command that fetches on purpose, when the switch is on. `Ok` when the switch is off.
pub fn refuse_fetch(command: &str) -> Result<(), String> {
    if cache_only() {
        return Err(format!(
            "cache-only: `{command}` fetches data, and the switch FA_CACHE_ONLY / --cache-only forbids a request. \
             Run it without the switch."
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_flag_is_taken_out_of_the_arguments() {
        let mut args: Vec<String> = ["rates", "--cache-only", "--date", "2025-11-20"].iter().map(|s| s.to_string()).collect();
        let found = take_flag(&mut args);
        mapcheck::http::set_cache_only(false);
        assert!(found);
        assert_eq!(args, ["rates", "--date", "2025-11-20"]);
    }

    #[test]
    fn the_missing_file_error_names_the_file_and_the_command() {
        let text = missing(Path::new("data/raw/rates/treasury_nominal_2025.csv"), "fa sync --only rates");
        assert!(text.contains("data/raw/rates/treasury_nominal_2025.csv"));
        assert!(text.contains("`fa sync --only rates`"));
    }

    #[test]
    fn a_fetching_command_refuses_with_the_switch_on() {
        mapcheck::http::set_cache_only_for_thread(Some(true));
        let on = refuse_fetch("fa sync");
        mapcheck::http::set_cache_only_for_thread(Some(false));
        let off = refuse_fetch("fa sync");
        mapcheck::http::set_cache_only_for_thread(None);
        assert!(on.unwrap_err().contains("`fa sync` fetches data"));
        assert!(off.is_ok());
    }
}
