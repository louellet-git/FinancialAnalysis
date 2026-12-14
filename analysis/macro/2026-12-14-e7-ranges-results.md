# E7 range engine: results of the run of record (1-month ranges of gold, uranium, GLD, URA)

Validated: Quality and Risk (merlan1996), gate E7.S5, PASS-WITH-NOTES, 2026-12-14 (reproduction identical; condition C-S1 closed).

Head of Economics (merlan1996), 2026-12-14. Ticket `T-20261214-e7-range-engine`. Design: the page
`analysis/macro/2026-12-06-e7-macro-model-design.md` (section 2), record R1, record R2. Model document
`docs/models/e7-ranges.md`, records A-230 to A-233.

**Answer first.** One series of four passes the rule of "calibrated": URA. Its range from the volatility of the
last weeks beats a fixed range on 70 test months (loss 5.9% lower; p = 0.003; 1 pass of 25 tests, limit
0.10 / 25 = 0.004), and its coverage is inside the band. The other three are not calibrated:
- Gold: its 50% range is too narrow (40.1% of the months inside, against 50%). The volatility scale adds nothing for
  gold (loss 0.01103 against 0.01105 for the fixed range).
- Uranium and GLD: no miscoverage above about 9 points (uranium) and 12 points (GLD) was found, but the range does
  not beat the fixed range.

This is a reading of past months. It is not a forecast and not a trade view.

## 1. The run

- Command: `rust/target/release/fa macro ranges --cache data/raw` (full mode; `data/raw` is the clone of the store, commit `64c699b8`). One run, 2026-12-14. Code at
  main `ba548510` (PR 537 and PR 536 merged). The output is in `analysis/macro/data/e7-ranges-2026-12-14/run-of-record.txt`.
- Data: the store at `data/raw`, commit `64c699b8`. Gold: World Bank file of 2026-11-26 (802 months). Uranium: IMF
  PCPS, read 2026-12-14, 419 months, SHA-256 of the canonical text `eb82f182...304f` (the same as both
  calibration runs, so the IMF values did not change between them).
- Order: before this run, the code ran only with `--calibration-only` (R2, "Proof of order"). This is the only
  full run. No value was changed after it.

## 2. Results

**Table 1: The test months.** See the last column: the verdict of rule 4 of the page (both coverages inside the band, and the primary loss below the static loss at p < 0.10).

| Series | Test months | N | 80% range (band) | 50% range (band) | Loss primary / static | p | Verdict |
|---|---|---|---|---|---|---|---|
| Gold, as published | 2010-01 to 2026-10 | 202 | 76.2% (74.5 to 85.5) | **40.1%** (43.1 to 56.9) | 0.01103 / 0.01105 | 0.39 | not calibrated (50% coverage below the band) |
| Gold, check to 2025-05 | 2010-01 to 2025-05 | 185 | 77.3% (74.2 to 85.8) | **41.6%** (42.8 to 57.2) | 0.01036 / 0.01040 | 0.32 | not calibrated (50% coverage below the band) |
| Uranium (IMF) | 2013-01 to 2026-10 | 166 | 78.9% (73.9 to 86.1) | 48.8% (42.4 to 57.6) | 0.01929 / 0.01932 | 0.40 | not calibrated (coverage inside the band; loss not better than static) |
| GLD | 2020-01 to 2026-10 | 82 | 78.0% (71.3 to 88.7) | 48.8% (39.2 to 60.8) | 0.01563 / 0.01597 | 0.21 | not calibrated (coverage inside the band; loss not better than static) |
| URA | 2021-01 to 2026-10 | 70 | 82.9% (70.6 to 89.4) | 48.6% (38.3 to 61.7) | 0.03524 / 0.03745 | **0.003** (1 pass of 25 tests; limit 0.10/25 = 0.004) | **calibrated** (loss 5.9% lower) |

The loss is the mean pinball loss over 9 deciles, in log-return units. p is one-sided, from a paired block
bootstrap (block 3, 10,000 draws, seed 20261206; R2, C4). The label "not calibrated" is the word of the page
(section 9) for a range that fails rule 4, for either reason.

**Table 2: The power of each coverage test.** See the column "Smallest miscoverage found": a smaller error can exist and not show.

| Series | N | Smallest miscoverage found, 80% / 50% (points) |
|---|---|---|
| Gold | 202 | 7.9 / 9.9 |
| Uranium | 166 | 8.7 / 10.9 |
| GLD | 82 | 12.4 / 15.5 |
| URA | 70 | 13.4 / 16.7 |

## 3. Does it make sense?

- **URA.** A reading, not tested: the volatility of URA moved far from its 2017 to 2020 level after 2021, when the
  uranium price rose, and a fixed range cannot follow this, while a range that follows the recent volatility can.
  The output does not measure this. The static window of URA (to 2020-12) holds March 2020, so it is not only calm
  months. The p of 0.003 also passes a strict limit for 25 tests (0.10 / 25 = 0.004). This
  is the same fact seen once: one fund, one period of change of volatility.
- **Gold.** The 50% range is too narrow. R2 recorded this before the test: on the calibration months, gold was
  exactly on the edge of its band (45.2%). So the test confirms a fact that was known. It is not a surprise of
  the test months. The check to 2025-05 gives the same result, so the change of the gold source in 2025-06 does not
  cause it. Gold is a monthly average, so neighbour months link. A reading, not tested: the shape from 1975 to 2009
  (large moves of the 1980s) is wider in the tails and thinner in the centre than the months after 2010.
- **Uranium and GLD.** No large miscoverage was found (Table 2). The gain against the fixed range is small (0.2% and
  2% of the loss). For GLD, the fixed range comes from 34 calm months; the page record said that a pass against it would be
  easy, and still there is no pass. With N = 82 the test is weak.
- What must be true if the URA result is correct: the volatility of URA changes in a way that the last weeks show,
  and this continues. It says nothing about the direction of URA.

## 4. What this opens and what it does not

- Signal A (the engine range against the option range) needs a calibrated range for its fund (page, section 4,
  rule 3). For GLD the range is not calibrated, so the rule of 3 of section 4 cannot pass on GLD: **signal A on GLD
  stops** before its test, by the stop rule of the page (section 9: "The ranges of a series are not calibrated: no
  signal A for it"). For URA signal A is "not decided" (R1, section 5, item 1).
  Thus no signal A is built in v1.
- Signal B (direction) does not use the range. This result does not stop it.
- The challenger (with the credit spread) and the driver test (Q1) wait for the readers of Technology. By the
  page record of 2026-12-14, a pass of the challenger against the primary is the reason for a v2 design page.
- Gold: a new shape or a new scale is a new design page with a new trial count (R2, section 3). This page
  proposes none.

## 5. Limits

| Limit | Effect |
|---|---|
| The history is seen (page, Table 11) | The windows were fixed before this run, but the heads know the path of gold and uranium |
| 25 tests on the page | One false pass in 25 at 10% is not rare. The URA p also passes 0.004 |
| Gold and uranium are monthly averages | Neighbour months link; the SE of the coverage is too small, so the band is too narrow |
| GLD and URA windows are short (branch 2) | The tests find only large errors (Table 2) |
| One IMF read | The IMF can revise uranium. The canonical hash identifies the values that were used |
