# Run logs

`fa portfolio backtest --hypothesis <file>` writes one file for each run: `trading/runs/<id>/<UTC time YYYYMMDDTHHMMSSZ>.json`.
One file for each run, so two heads never write the same file.

## Rules

- Add only. The command never creates a second file with the same name, and it changes a file only while its status is
  "started" (the same run writes its final record). Commit each run file, also a bad result and also a "started" file of a run
  that stopped: it is a variant.
- The record "started" is written before any result exists, and no result is printed before it. The final record has the
  status "done" or "failed" (a failed poison check or an error).
- The variant count is printed: "runs of this hypothesis: N (prior variants P + K logged runs); runs of family F: M". The
  logged runs are found in the working tree and in the git history of all branches (also deleted files). `prior_variants`
  of the hypothesis files is added. This count is a warning, not a multiple-testing control (the deflated Sharpe is part 2).
- A deleted file is a hidden variant. Do not delete or edit a run file. Correct an error with a new run.
- A run log is not a decision. A result is usable for a decision only after the gate of `docs/QUALITY-STANDARDS.md`.

## The records are append-only

No person and no agent removes or changes a run record or a window-read record, also when a test made it. Correct an error
with a new run or with a note in the `NOTES.md` file of the folder.

`rust/run_records.txt` has one row for each `trading/runs/<id>/*.json`: the sha256 of the text (CRLF as LF), two spaces
and the path.

- The command writes the row when it writes a record. It sets the sha256 of the row again when it finishes a "started"
  record.
- A run that cannot open the list is refused before it reads a price. It makes no record.
- Commit the record and the list together.
- In a merge conflict in the list, keep the rows of the two sides.

The test `rust/tests/run_records.rs` fails in these cases:

- A file of the list is missing, or has another sha256.
- A json file of `trading/runs/` that is in git has no row. The message shows the row to add.
- A row of the list of the main branch is missing or different. The test uses `origin/main`. On GitHub it gets `main` with
  `git fetch --depth=1`. A clone with no `origin/main` skips this check and says so.

A branch that is older than the list of the main branch also fails the third check. Merge `main` into the branch.

The list is in `rust/` because the check on GitHub starts for a change under `rust/`. A pull request that changes only
`trading/runs/` starts no check. The next check of a code change then fails.

## The windows and an exploratory run

A run with no `--hypothesis` is an exploratory run. The registered windows are the `oos_start` days of the files
`trading/hypotheses/*.toml`. A child file uses the window of its oldest ancestor.

These commands use the rule:

| Command | Windows that apply | Last day of the run |
|---|---|---|
| `fa portfolio backtest` | the hypotheses of the same strategy | `--end` |
| `fa portfolio backtest --strategy dcf-sleeve` | the hypotheses of the family `dcf-sleeve` | `--end` |
| `fa portfolio calibrate` | the hypotheses of `value-rank-weekly` | `--end` |
| `fa portfolio walkforward` | the hypotheses of `trade-walkforward` | the latest signal day or exit day of the trades files |

The rule:

- A run that reaches a window is refused. The command reads no price file and writes nothing. It prints each window (id,
  owner, start) and the option that names it.
- `--read-window ID` names a window. Give it one time for each window that the run reaches. An ID that does not exist, or
  that the run does not reach, is an error. With no `--end`, the run reaches the days up to today.
- `--read-reason TEXT` is necessary with `--read-window`.
- With no `--end`, the run ends on the day before the first window that the call does not name. The output says so in one
  line. If that day is before the start, the command refuses the run.
- The command refuses each exploratory run while one hypothesis file cannot be read, parsed or resolved. It names the file.
  A new strategy name in a hypothesis file must also go into `OTHER_STRATEGIES` or `HARNESS_STRATEGIES`
  (`rust/src/portfolio/harness.rs`).
- A hypothesis run reads the window of its file. It does not take these options.

A permitted read writes `trading/runs/<id>/window-read-<UTC time>.json`, one file for each window. The command writes it
before it reads the first price. The file stays if the run fails later. It has the code commit, the window, the run dates,
the command and the field `reason`. The run end is empty (`null`) if the call has no `--end` and names all windows. It is a
read and not a variant. A later hypothesis run of the family says that the window is not clean. Commit the file.

The other commands (`fa portfolio panel`, `fa portfolio trades`, `fa dcf returns`, `fa dcf walkforward`, `fa trade
backtest`) do not use this rule.

## Content of a file

The code commit and a flag for uncommitted changes in the code, the commit of the binary (build time), the commit of the data store (null if the
cache is not a git repository; no path of a machine is logged), the SHA-256, the commit and the commit time of the hypothesis file, the full config, the
flags `oos_read` and `oos_clean` (with the reasons), the parameter table (path, SHA-256, fit window) and the SHA-256 of the tickers file, the results at 0x, 1x and 2x cost (total, annual return, volatility, maximum drawdown), the result of
the poison check if it ran, the variant counts, and the labels "universe: names of today (survivor bias)" and
"market prices (closes), not a model price".
