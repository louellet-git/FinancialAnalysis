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

## Content of a file

The code commit and a flag for uncommitted changes in the code, the commit of the binary (build time), the commit of the data store (null if the
cache is not a git repository; no path of a machine is logged), the SHA-256, the commit and the commit time of the hypothesis file, the full config, the
flags `oos_read` and `oos_clean` (with the reasons), the parameter table (path, SHA-256, fit window) and the SHA-256 of the tickers file, the results at 0x, 1x and 2x cost (total, annual return, volatility, maximum drawdown), the result of
the poison check if it ran, the variant counts, and the labels "universe: names of today (survivor bias)" and
"market prices (closes), not a model price".

## The report form (schema 1)

The report form is one format for the backtest of an option bot and of a stock rule. It is not a run log.

These commands write it:

```bash
fa trade backtest --bot ID [--trials N] --report-out FILE
fa portfolio backtest --strategy dcf-sleeve --panel FILE --start D --report-out FILE
```

The code is `rust/src/trading/algo/report_form.rs`.

### Rules

- Do not write a form as `.json` in `trading/runs/<id>/`. Each such file counts as a variant. The commands refuse this path.
- A command does not replace a file.
- The form copies the numbers of a run. It calculates no new result. `excess_pct_yr` is the annual return of the sleeve less
  that of the benchmark. The page of the sleeve report prints the same difference.
- A number that the run does not have is `null`. NaN and infinity are not in the file.

### Fields

| Field | Content |
|---|---|
| `schema` | 1 |
| `kind` | `option-bot` or `stock-rule` |
| `strategy`, `hypothesis` | The strategy, and the id of the hypothesis (or `null`) |
| `prices` | `market`, `model` or `mixed`. `mixed` needs at least one line of each kind |
| `start`, `end`, `oos_start` | The window, and the first out-of-sample day (or `null`) |
| `lines` | `name`, `prices`, `total_pct`, `annual_pct`, `max_dd_pct` (zero or negative), `sharpe`. The first line is the strategy |
| `excess_pct_yr`, `trades`, `trials` | Percentage points a year, and two counts |
| `dsr`, `psr` | The deflated or the probabilistic Sharpe ratio. One of them at most |
| `code` | `commit`: the commit of the binary. `dirty`: the binary or the repository had a change that was not committed |
| `store_commit` | The commit of the data store, or `null` if the store is not a clean git repository |
| `verdict` | `result` (`pass`, `fail` or `none`) and a short `reason` |

### Optional parts

A form that does not have one of these parts does not have its key. No command of this repository writes them now. An
unknown field is an error at each level.

| Part | Content |
|---|---|
| `insurance` | `premium_taken_usd`, `claims_paid_usd`, `costs_usd`, `max_capital_usd` |
| `worst_month` | `month` (`YYYY-MM`), `pct` |
| `windows` | A list: `name`, `start`, `end`, `total_pct`, `worst_drawdown_pct` (zero or negative) |
| `price_gap` | The model price against the real price of the same contract and date: `count`, `median_pct`, `p05_pct`, `p95_pct` |

The check finds a window that ends before it starts, a `count` of 0 with values, and `p05_pct` above `p95_pct`.

An untracked file in the repository makes `dirty` true. This includes a form of an earlier run.

The log line (`log_line`) is the same form as one JSON line.

The two commands write the verdict `none`, because a run makes no verdict. The form of an option bot has `hypothesis: null`.

### An order task with a report

A task of `trading/algo/order-tasks.toml` can name a form: `report = "PATH"`. The path starts at the repository root. Then
the task is admitted only if all of these are true:

1. The file is in the repository (no absolute path, no `..`, no link that leads out), it is on `origin/main`, the checkout has the same
   text, and it parses.
2. The check of the form finds no fault.
3. `strategy` is equal to the strategy of the task. A task of the sleeve `dcf-stocks` runs the strategy `targets`; its report must
   have the strategy `dcf-sleeve`.
4. `code.dirty` is false.
5. `hypothesis` is not `null`.
6. `verdict.result` is `pass`.

This check runs at `fa algo admit`, at each `--send` start, and at each dry run with `--order-task`. It does not run for `fa algo close`
and for a `--close-only` run: a bad report must never stop a close.
A task with no `report` does not change. A form on main went through a pull request. The check still cannot prove that a
command wrote it, so examine a form in the review.
