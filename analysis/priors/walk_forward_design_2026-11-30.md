# Walk-Forward Test of the Automatic Model: Design (M2)

*One command that calibrates the automatic model to each year Y, scores the years after Y, and writes one page. Chain row
M2; needs M1 (the universe of each date, with total returns) and B2 (the signal panel). Nothing is built or run before
the gate of Quality and Risk. Owner word of 2026-11-30 (relayed): "Not just for stocks we're interested in but for all,
we need an efficient low token cost way to do so/calibrate and test. For S&P500 stocks across time. We need more than
only 20 years of data."*

## 1. What the command does

`fa dcf walkforward --cuts Y1..Y2 --cache DIR --out PAGE` (one command, no agent). For each cut year Y:

1. **Calibrate (section 6 of the standards: no fit to the price).** The parameter table from the fiscal years with a
   label year up to Y only (`fa dcf pit --cut Y`, the existing rule: 6 fiscal years or more). The other rules of the
   model stay at the defaults of the engine commit. No price, return or value / price enters the table.
2. **Universe of the date.** The companies that were in the universe of M1 on the first trading day after the last
   10-K of the base year (the S&P 500 members of that date as one group, the rest of M1 as the other), with the
   companies that later failed or were bought. Their exit reason and their total return to the last price come from M1.
3. **Score the bands** (the `fa dcf pit` rows): revenue and free cash flow, T+1 to T+3, below P10 / inside / above P90,
   the row of record and the like-for-like diagnostic row of V2. The utilities have their own rows (V3).
4. **Score the value** (the `fa dcf returns` rows): the rank correlation of P50 / price with the total return at 1 and
   3 years; the quintiles of P50 / price; the top quintile against the equal weight of all scored names of the same
   date. The price of the date is the close of the first trading day after the filing of the base year (it only ranks;
   it is not an input of the value).
5. **By group:** size (the five revenue buckets of the panel) and sector (Fama-French 12 of the SIC code). Reported, no
   pass rule (many cells; multiple testing).

The scheduled run (Technology) calls the command once a month and writes the page; no agent reads it unless a cell
changes its state.

## 2. The page

First lines, in this order: the store commit and the code commit; **the survivorship state** ("M1 universe with exits"
or "SURVIVOR BIAS: names of today; not a test"); the first and the last cut and the years of data (with M3: "data from
YEAR"); for each base year, the count of companies in the universe, with facts, with a price, with an exit; the run
time and the token cost (0 agents); the count of variants of the family (the hypothesis file, as the harness counts
them). Then the pass table (section 3), then the bands, then the value tests, then the groups.

## 3. Pass and fail (written before the first run)

Every read is a description of years that were seen (the defaults were chosen on 2017 to 2026). The page says "not
blind" for each cut whose scored years are before the date of this design; only the years after it are blind.

| Part | Pass | Fail |
|---|---|---|
| S. Survivorship | The universe is M1 with exits for every cut | Any cut on "names of today": the page prints SURVIVOR BIAS and NO part can pass |
| B. Bands | In at least 80% of the cells (cut x series x horizon, row of record, all sizes), inside is 75% to 85% and each tail is 5% to 15% | Fewer than 80%; the page lists each failing cell |
| V1. Rank | The mean over the cuts of the rank correlation of P50 / price with the 3-year total return is above 0, with a t of 2.0 or more on non-overlapping cuts (every third cut, so the 3-year windows do not overlap) | Mean at or below 0, or t below 2.0 |
| V2. Spread | The top quintile beats the equal weight of all scored names of the same date in at least 60% of the cuts, at 1 year (each cut is its own year) | Below 60% |

The total of the page is PASS only if S, B, V1 and V2 pass. A PASS is "consistent with" an edge on seen years, not a
proof. The groups (size, sector) never change the total. "Calibrate" means the table of step 1 only: a change of a
rule after a read of this page is a new variant and goes through the model-change gate with the count of variants.

## 4. Cost

One process; the models of each cut are built once and kept by (store commit, code commit, cut), so a second run with
no change reads the cache. Expected time on the S&P 500 and the next 500 with 2,000 paths: a few minutes for each cut
(the pit and returns runs of today take 30 to 60 s each). No agent and no network in the run.

## 5. What it needs and what stays open

- M1 (Technology): the universe of each date with exits and total returns. Without it the page prints SURVIVOR BIAS.
- B2 (Technology): the signal panel, so that the P50 / price of each company and date is computed once and cached.
- M3 (Technology): the years before 2009 from the free SEC archive. Until then the first cut is 2014 (6 fiscal years
  from 2009); the page says so.
- The bands of the utilities and of the other templates have their own rows; their pass rules are those of their
  model documents.

Status: a design only; no code and no run. Author: the Head of Fundamental Research, 2026-11-30.
