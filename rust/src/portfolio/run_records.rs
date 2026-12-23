//! The list of the run records (`rust/run_records.txt`): one row for each `trading/runs/<id>/*.json`, with the sha256 of its
//! text. The records are append-only. The harness writes the row when it writes a record, and `tests/run_records.rs` fails when
//! a record or a row is removed or changed. The list is in `rust/` on purpose: the GitHub check starts for a change under `rust/`.

use super::harness::sha256_hex;
use std::collections::BTreeMap;
use std::fs::{File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::Path;

/// The list, from the repository root.
pub const RECORD_LIST: &str = "rust/run_records.txt";

/// The sha256 of the text of a record, with each CRLF as LF (a checkout on Windows gives the same value).
pub fn record_sha(text: &[u8]) -> String {
    let mut plain = Vec::with_capacity(text.len());
    for (i, b) in text.iter().enumerate() {
        if !(*b == b'\r' && text.get(i + 1) == Some(&b'\n')) {
            plain.push(*b);
        }
    }
    sha256_hex(&plain)
}

/// The row of a record: `<sha256>  <path from the repository root>`.
pub fn row(path: &str, sha: &str) -> String {
    format!("{sha}  {path}")
}

/// The rows of the text of the list: path -> sha256. An empty line and a line that starts with `#` are comments. A bad row and a
/// path with two rows are errors.
pub fn parse_rows(text: &str) -> Result<BTreeMap<String, String>, String> {
    let mut rows = BTreeMap::new();
    for line in text.lines().filter(|l| !l.trim().is_empty() && !l.starts_with('#')) {
        let (sha, path) = line.split_once("  ").ok_or_else(|| format!("{RECORD_LIST}: not a row: '{line}'"))?;
        if sha.len() != 64 || !sha.bytes().all(|b| b.is_ascii_hexdigit()) || path.is_empty() {
            return Err(format!("{RECORD_LIST}: not a row: '{line}'"));
        }
        if rows.insert(path.to_string(), sha.to_string()).is_some() {
            return Err(format!("{RECORD_LIST}: two rows for {path}"));
        }
    }
    Ok(rows)
}

/// The list, open to add a row. It must exist. Open it BEFORE a record is made and before a price is read: a run whose row cannot
/// be written is refused.
pub fn open_list(repo: &Path) -> Result<File, String> {
    OpenOptions::new()
        .read(true)
        .append(true)
        .open(repo.join(RECORD_LIST))
        .map_err(|e| format!("refused: the row of the run record cannot be written: {RECORD_LIST}: {e}. No result was computed."))
}

/// Add the row of a new record at the end of the list.
pub(super) fn add_row(list: &mut File, path: &str, sha: &str) -> Result<(), String> {
    let fail = |e: std::io::Error| format!("{RECORD_LIST}: {e} (add this row: {})", row(path, sha));
    let mut old = Vec::new();
    list.seek(SeekFrom::Start(0)).and_then(|_| list.read_to_end(&mut old)).map_err(fail)?;
    let lead = if old.last().is_some_and(|b| *b != b'\n') { "\n" } else { "" };
    // one write: two runs that add a row at the same time do not mix their lines
    list.write_all(format!("{lead}{}\n", row(path, sha)).as_bytes()).map_err(fail)
}

/// Set the sha256 of the row of a record that the same run has finished ("started" to "done" or "failed"). The value has a fixed
/// length, so it is written in its place and no other row is touched. A record with no row gets one.
pub(super) fn set_row(repo: &Path, path: &str, sha: &str) -> Result<(), String> {
    let fail = |e: std::io::Error| format!("{RECORD_LIST}: {e} (set this row: {})", row(path, sha));
    let mut file = OpenOptions::new().read(true).write(true).open(repo.join(RECORD_LIST)).map_err(fail)?;
    let mut text = Vec::new();
    file.read_to_end(&mut text).map_err(fail)?;
    let mut at = 0;
    for line in text.split_inclusive(|b| *b == b'\n') {
        let body = line.strip_suffix(b"\n").unwrap_or(line);
        let body = body.strip_suffix(b"\r").unwrap_or(body);
        if body.len() == sha.len() + 2 + path.len() && body.ends_with(format!("  {path}").as_bytes()) {
            return file.seek(SeekFrom::Start(at)).and_then(|_| file.write_all(sha.as_bytes())).map_err(fail);
        }
        at += line.len() as u64;
    }
    add_row(&mut open_list(repo)?, path, sha)
}

#[cfg(test)]
#[path = "run_records_tests.rs"]
mod tests;
