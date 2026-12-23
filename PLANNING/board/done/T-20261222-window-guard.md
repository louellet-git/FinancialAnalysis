---
id: T-20261222-window-guard
title: "A backtest that reaches a registered test window refuses to run unless the call names the window"
area: trading
status: done
merged: https://github.com/louellet-git/FinancialAnalysis/pull/611
owner: louellet-git
requested_by: louellet-git
head: technology
order: 0.5
story: E4.S1
branch: claude/window-guard
created: 2026-12-22
acceptance: "A backtest command whose dates reach a registered window stops before it reads a price, prints each window and the option that names it, and writes nothing; with the window named it runs and writes the read record as today; with no --end the run ends the day before the first such window and says so; a hypothesis run of record works as before; tests with fixed inputs show each case."
---
Order of the Head of Staff, 2026-12-22. Cause: on 2026-12-22 at 20:41 UTC an exploratory `fa portfolio backtest --strategy value-rank` of the Head of Technology had no `--end`,
so it ran to the last day and read three registered windows (records of `window-read-20261222T204139Z.json` in `trading/runs/`). The harness
only warned after the run ("GATE: BREACH registered_window_read"). A rule that a person or an agent must remember is a fault.
Merge it before the next stock backtest.

**Second read, 2026-12-22, 21:21 UTC.** A test backtest of an agent (new option `--live-closes`, 9 tickers, 2026-11-02 to 2026-12-21) read the same three windows. It held no
position and printed no result. Then the agent tried to delete the three read records (`rm trading/runs/*/window-read-20261222T212114Z.json`). **The permission system stopped the
deletion, not a control of this repo.** Cause: the brief asked for a real run and did not forbid a registered window; no control of ours protected the records.

**Added to this ticket** (Head of Staff, 21:30 UTC): the records of `trading/runs/` are append-only, with a test; the rule is in `docs/QUALITY-STANDARDS.md` section 1 and in
the agent files of the Technology team. Until this is on main, no head and no agent starts a backtest of a stock strategy.
Limit: a pull request that changes only `trading/runs/` starts no check on GitHub (path filter). The next check of a code change then fails, because the list in `rust/` still
has the row.

**Built, 2026-12-22.** One guard (`guard_windows` in `rust/src/portfolio/harness.rs`) for the commands below. It reads only the arguments and the hypothesis files.

| Command | Windows that it guards |
|---|---|
| `fa portfolio backtest` (value-rank, value-rank-weekly) | the signal "P50 of the model over the price": `value-rank` (v1, v2 and `dcf-sleeve-paper-v1`) and `value-rank-weekly` |
| `fa portfolio backtest` (momentum) | `momentum` |
| `fa portfolio backtest --strategy dcf-sleeve` | the same signal |
| `fa portfolio calibrate` | the same signal |
| `fa portfolio trades` (new option `--end`) | `trade-walkforward` and the same signal |
| `fa portfolio walkforward` | `trade-walkforward` and the same signal, by the latest signal or exit day of the trades file |

Not guarded, with the reason: `fa portfolio panel` (no column has a price after its date), `fa dcf returns` and `fa dcf walkforward` (own blind-year guards), `fa trade backtest` (no
registered window), `fa trade insurer` (runs only its committed file).
The records: `rust/run_records.txt`, one row (sha256, path) for each json file of `trading/runs/`; the harness adds the row; `rust/tests/run_records.rs` fails when a record or a
row is removed or changed. Not in the list: `blind_read_log.tsv` and `data_checks.csv` (they get a new row at each write, so a sha256 of the file cannot protect them): `T-20261223-row-logs-append-only`.
The scope by signal and the guard of `trades` are the two changes of the gate (Quality and Risk, 2026-12-23).

A hypothesis file with another strategy name does not stop a run; one line names it. (The first version refused each unknown name. On the same day a new idea file,
`low-net-issues-french-v1`, would have stopped all backtests.) A name that differs by at most 2 letters from a strategy of the command is refused as a wrong spelling.
