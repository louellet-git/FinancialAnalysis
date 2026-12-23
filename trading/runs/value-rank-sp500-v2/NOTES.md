# Notes on the records of `value-rank-sp500-v2`

## 2026-12-22, 20:41 UTC: a read of the window by the Head of Technology (louellet-git)
One exploratory `fa portfolio backtest --strategy value-rank` with no `--end` ran to 2026-12-15 (`window-read-20261222T204139Z.json`). It was an error. No number of
that run is used. Ruling 1 of Quality and Risk: the window was already exposed (six reads of 2026-11-21); this read adds one. No later test of
value-rank may call 2023 to 2026 a clean out-of-sample window.

## 2026-12-22: the data of COP had a scale error in 2017 to 2019 (ruling 5 of Quality and Risk)
COP tagged its diluted shares 1,000 times too small in its filings for 2017 to 2019, so the model gave about US$39,733 a share. In a panel of 1,003
names, COP was rank 1 by P50 over price on 165 of its 319 dates and in the top fifth on 196 (2019-02-22 to 2022-02-11). COP was about
1.2% of the portfolio on its dates (Head of Quant Research, not measured).
The recorded results stay as they are: they are what ran. A run with the corrected data is a new variant and counts in the family. It needs a hypothesis
file and the gate of Quality and Risk.

## 2026-12-22, 21:21 UTC: a second read, by an agent of the Head of Technology (louellet-git)
A test backtest of the option `--live-closes` (value-rank, 9 tickers, 2026-11-02 to 2026-12-21) read this window (`window-read-20261222T212114Z.json`). It held no position
and printed no number. Quality and Risk: the ruling on the first read holds for this read too. The agent then tried to delete the record; the permission system
stopped it, not a control of this repo (incident in the record of Quality and Risk). See `T-20261222-window-guard`.
