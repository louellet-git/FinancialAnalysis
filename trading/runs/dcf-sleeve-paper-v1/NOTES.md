# Notes on the records of `dcf-sleeve-paper-v1`

## 2026-12-22, 20:41 UTC: a read of the window by the Head of Technology (louellet-git)
One exploratory `fa portfolio backtest --strategy value-rank` with no `--end` ran to 2026-12-15 (`window-read-20261222T204139Z.json`). It was an error. No number of
that run is used. Ruling 2 of Quality and Risk: the forward test stays valid, because a different strategy ran, the rule of the sleeve is frozen
and runs on a fixed engine, and its own result was not calculated. Condition: before the end of the forward test, the Head of Technology of `louellet-git`
proposes no change to the rule, the list or the dates of the sleeve; any change that they propose in that time names this read.

## 2026-12-22, 21:21 UTC: a second read, by an agent of the Head of Technology (louellet-git)
A test backtest of the option `--live-closes` (value-rank, 9 tickers, 2026-11-02 to 2026-12-21) read this window (`window-read-20261222T212114Z.json`). It held no position
and printed no number. Quality and Risk: the ruling on the first read holds for this read too. The agent then tried to delete the record; the permission system
stopped it, not a control of this repo (incident in the record of Quality and Risk). See `T-20261222-window-guard`.
