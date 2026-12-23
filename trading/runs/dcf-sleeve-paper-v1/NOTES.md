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

## 2026-12-23: a known fault of the value, found after the first orders (quant)
The model gives the part of outside owners to the listed shares (`trading/research/2026-12-23-dcf-outside-owners.md`, ticket `T-20261223-outside-owners`). Seven of the 20 names of `targets-2026-12-08.csv`
have it: RYAN, KNTK, VIRT, VNOM, DVA, PR and CF. Ruling of Quality and Risk, 2026-12-23: v1 goes on as registered. Its result page must name this fault and the seven names, and say that v1 was not
changed after the fact. A corrected model is a new version with its own entry.

## 2026-12-23, later: ten names, not seven (quant)
The test of Fundamental Research (`analysis/priors/outside_owners_result_2026-12-23.md`) counts ten of the 20 names with outside owners: CF, DVA, FNF, HESM, KNTK, MGM, PR, RYAN, VIRT and VNOM. The result page of v1 must
name these ten. v1 does not change. The test also shows that a cut by the past part of the profit is not a good correction, so no corrected model exists today.
