---
id: T-20261121-missing-price-files
title: Price files for dash-class and missing listings; check three possible missing splits and one gap
area: importer
status: done
owner: louellet-git
requested_by: louellet-git
head: technology
order: 3
story: E5.S1
branch: claude/split-rows-source
created: 2026-11-21
merged: pull request 640
acceptance: BF-B, MOG-A, ET, SUN, CFR and DDS have a price file or a stated reason; QXO 2024-07-30, CORT 2025-12-31 and CRDO 2023-02-15 are checked against SEC facts (a split row or a real event); the SUPN 2026-01-23 gap is explained or filled.
---
From the data audit (T-20261121-data-audit). The Nasdaq source does not give BF-B and MOG-A (a dash class: try
BF/B or BF.B forms) or ET, SUN, CFR, DDS. QXO fell 80% on 2024-07-30 after a split row on 2024-06-06; CORT and
CRDO fell about 50% on one day with no split row.

## Result, 2026-12-23 (the store is not changed)

**The six tickers have a price file in the store.** Source of each: Yahoo, stored before the stop. BF-B ends 2026-12-21.
MOG-A, ET, SUN, CFR and DDS end 2026-12-11. No source adds rows to the store now.
`--live-closes` (branch `claude/live-closes`, not on main) can add rows in memory for all six: each has a last store row, and
the code sends `BF-B` as `BF.B`. It refuses a ticker when the overlap days differ by more than 0.5%. The Yahoo files are
adjusted for splits and dividends, the run-time rows for splits only: a dividend ex date in the overlap days can cause that
refusal. Read from the code; not run.

**The three falls are not missing splits** (SEC company facts of the store):

| Ticker, day | Share counts | Filing near the day (list read at the SEC; text not read) | Result |
|---|---|---|---|
| QXO, 2024-07-30 | 5.3 million (2024-05-03) to 409 million (2024-08-07); 18 of 20 recast periods change by 1/8, the reverse split of June 2024; none by 1/5 | 8-K item 8.01 `0001104659-24-083598` and S-3ASR `0001104659-24-083578`, both 2024-07-29 | no second split; a price fall |
| CORT, 2025-12-31 | 105.2 million to 106.4 million; 29 of 29 periods unchanged | 8-K item 8.01 `0001193125-25-338184`, 2025-12-31 | no split; a price fall |
| CRDO, 2023-02-15 | 146.8 million to 148.0 million; 45 of 45 periods unchanged | 8-K item 7.01 `0001628280-23-003504`, 2023-02-14 | no split; a price fall |

The public cause of each fall is not yet read (SEC stop, HTTP 429).

**SUPN, 2026-01-23.** The stored file (source Nasdaq) has 2026-01-22 and 2026-01-26, and no row for Friday 2026-01-23. Of
1,015 Nasdaq files with both days, only this one has no row. The cause is not known. The store takes no new price, so the gap
stays. No correction is proposed. The folder `SUPN` is Indivior Pharmaceuticals (CIK 1625297, `universe/next500.txt`), not
Supernus. Its rows have very small volume (often 0) up to 2023-06; the cause is not checked.
