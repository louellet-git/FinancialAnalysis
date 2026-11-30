# Regimes and Event Days for Backtests

*What each regime and event kind in `analysis/macro/calendar/` is, where its dates come from, and how a backtest uses them.*

The backtest harness of Technology reads two files with no network: `regimes.csv` (periods) and `events.csv` (days). Each backtest report can then show its result by regime, and Quant Research can test whether a strategy should trade on event days. This page gives no strategy advice.

## The regimes (`regimes.csv`)

**Table 1: The three kinds of regime.** See the column "Rule": each kind has one rule and one source.

| Kind | Rows | Rule | Source |
|---|---|---|---|
| recession | 6 (1980 to 2020) | An NBER US contraction: from the first day of the month after the peak to the last day of the trough month | NBER business cycle dates (no turning point announced after the trough of April 2020) |
| stress_vix | 13 (2016 to 2026; the last is open) | The VIX rule of record A-152: trigger at a close of 25 or more; start at the last close below 20; end at the first close below 20 | `analysis/macro/stress-windows.csv` (the same names and dates) |
| drawdown | 3 (2018, 2020, 2022) | An SPY closing fall of 20% or more, from the closing high to the closing low | the SPY closes of the data store (from 2016-11-18) |

The rows can overlap: for example, March 2020 is in a recession, a VIX window and a drawdown. A report shows each id and each kind. A day in no row is "normal".

**Known from.** Each row has a column `known_from`: the first date on which the whole row was public. For a recession it is the NBER announcement of the trough (for 2020: 2021-07-19); for a VIX window it is its end date; for a drawdown the end date is a lower bound (the low is known only after the price rises again); the open window has none. Rule: a regime is a description and a stress window, never an input of a strategy before its `known_from` date.

## The event days (`events.csv`)

**Table 2: The three kinds of event.** See the column "Moved": the 2020 emergency meetings and the 2025 and 2026 delays are marked.

| Kind | Rows (2015 to 2027) | Time (New York) | Moved (scheduled=false) | Source |
|---|---|---|---|---|
| FOMC decision | 105 (8 a year; 9 in 2020) | 14:00 | 2 (2020-03-03 and 2020-03-15, emergency cuts) | Federal Reserve calendars |
| CPI release | 155 (12 a year; 11 in 2025) | 08:30 | 3 (2025 and 2026 delays) | BLS release archive and schedules |
| Employment Situation | 155 (12 a year; 11 in 2025) | 08:30 | 3 (2025 and 2026 delays) | BLS release archive and schedules |

The October 2025 CPI and Employment Situation were cancelled by BLS, so they have no row. The rows after 2026-11-30 come from the published 2026 and 2027 schedules (note "future"): they can still move.

## Rules for the use

- The harness maps each date to a trading session. For a release on a day with no session, it uses the next session. An 08:30 release comes before the open of its session.
- The file gives the date of each release, not its content (no surprise, no data values).
- A "future" row (a published schedule) can still move: a harness must not score it.
- The owner of the files is the Head of Economics. A change of a row goes through a pull request with its source. The `version` line in each header changes with the file.

## Limits

| Limit | What it does | Who | When |
|---|---|---|---|
| (a) The drawdown rows start in 2016 (the SPY closes of the store) | No drawdown row before 2016 | Economics | with a longer index series |
| (b) The VIX windows start in 2016 (rule A-152) | Earlier stress shows only as a recession | Economics | with a longer VIX series |
| (c) The future dates can move (shutdowns, emergency meetings) | A backtest of a future period must read the file again | Economics | each new schedule |
| (d) The 2015 FOMC statements give no time | 14:00 is used, the later practice | Economics | stated |
| (e) The 2027 FOMC calendar is tentative (last update 2026-11-18): its last meeting is 2027-11-17, and the October meeting is a strategy meeting | Read twice by two agents with the same dates; each date is confirmed only at the meeting before it | Economics | each Fed update |
