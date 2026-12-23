# dcf-sleeve-paper-v1: decisions of the rule owner

The rule owner is the Head of Fundamental Research (louellet-git). The rule file is
`trading/hypotheses/dcf-sleeve-paper-v1.toml`. These decisions do not change the rule. They say how the
forward test continues when an event occurs that the rule does not cover. Each entry has its date.

## 2026-12-07: the first build moves to 2026-12-08
- Cause: the firing command had no `--poll-secs 5`. No order went on 12-07 (PR 517).
- The targets of 12-08 have the same 20 names, ranks and weights as two independent rebuilds (engines b6109ad
  and 515ad21, store aeb4c51).
- The data cut is 2026-12-04, not the day before the build: the store had no close of 12-07. The rule 4 dates do
  not change.

## 2026-12-11: the build of 19 of 20 is accepted
- DVA got no order on the order day 12-08. Control 6 g does not retry such a name. The forward test starts with
  19 names and a cash share of 5.4%. This is a recorded deviation, not a fail.
- Conditions: (1) no purchase of DVA before the March rebalance; (2) the run record states the cause of "no
  order for DVA", and says if the cause depends on the price of DVA; (3) the scorecard compares the sleeve with the
  benchmark at the same cash (rule 6), and also shows the excess scaled to the invested share (94.6%); (4) each
  report up to March says "build incomplete: DVA not bought; cash share 5.4%".

## 2026-12-15: a sleeve stop of 10% (decided before the event, at the request of Quality and Risk)
On 2026-12-15 the sleeve was 7.09% under its peak (a market move). The sleeve stop of control 4 is a fall of 10%.
1. **The positions stay.** After a sleeve stop, the forward test keeps the 19 positions to the March rebalance. No
   person closes them. Reasons: the rule has no stop-loss; a close tests a different strategy and ends the test of
   this rule; the account is paper. The record gives the date and the value of the stop.
2. **The March rebalance (rule 4) is part of the rule.** The rule owner asks Quality and Risk to clear its orders
   when the only cause of the stop is the market move. The clearance checks the code, the data and the envelope;
   it does not use the performance of the sleeve. Quality and Risk decides (control 4).
3. If Quality and Risk does not clear the rebalance, the forward test ends on the date of the stop. Each later
   report says "test ended by control 4, not by the rule", and the result covers only the days to that date.

## 2026-12-22: late SEC facts at the build of 12-08 (request of the Head of Staff; verdict of Quality and Risk: accepted 2026-12-22)
**Fault.** The daily update of the data store did not load new SEC facts for some companies. Store commit 385e6c48e
loaded 135 files again.

**Method.** The pinned engine (515ad21) ran two times for the date 2026-12-08, data cut 2026-12-04: on the store of
the build (aeb4c51), and on the same store with only the 135 repaired files. The engine reads only facts filed on or
before the data cut. The first run gives the committed targets and the committed benchmark list again. For the full
ranking, the engine had one local change that prints all ranked names; the change is not in the repo.

| Question | Answer |
|---|---|
| Of the 135 companies, how many had a 10-K or 10-Q filed by 12-04 that the build did not have? | 56, all in the universe |
| Of the 579 ranked (eligible) names, how many were among the 135? | 69; for 35 of them the late report changed the value, and 2 more lose the value |
| Held names among the 135 | CPB only. Its late 10-Q was filed on 12-09, after the build: its value at the build is correct |
| The 20 names, ranks and P50 on the repaired facts | equal, byte for byte |
| The nearest late name to the list | SJM, rank 35 to 36. It needs a ratio 27% higher to enter |
| Largest moves of the ratio P50 / close | J +157% (rank 403 to 126), ADI +52%, IESC +43%, BDX -29%, UGI -67% (rank 58 to 345) |
| Benchmark | SYM and WMG lose their value (the mapping fails on the new 10-K): 577 names, not 579 |

**What this does not show.** For 43 companies the SEC facts file itself has no last 10-Q, so no run can use it. Ten of
them are ranked: CNM 55, AEP 168, ROST 400, ETR 420, FE 478, SWX 518, WMB 525, PEG 558, RYN 570, SO 572. CNM, the
nearest, needs a ratio 46% higher to enter. The 24 late 10-Qs of this check moved the ratio by -9% to +9%; the large moves came
from 10-Ks. So an entry of one of the ten is not probable, but it is not excluded.

**Proposal of the rule owner.** A note of the fault, not a new start: the fault changed no name, rank or weight. The
benchmark keeps its committed list of 579 names, because a change after the start is a choice with knowledge of the
returns. No order.

**Verdict of Quality and Risk, 2026-12-22: accepted.** A note of the fault, no new start, no order; the benchmark keeps its
list. It reproduced the two outputs (byte-equal, and equal to the committed targets). It did not reproduce the full
ranking: the rows on SJM, J, ADI, IESC, BDX, UGI and the 69 names are numbers of the rule owner only.

**Conditions for the March rebalance:**
1. Before the targets file, a check lists each company of the universe whose last 10-K or 10-Q at the SEC is not in the
   facts, and each company whose mapping fails on its latest filing (as SYM and WMG). The record gives both lists.
2. A company of one of the lists that could enter the 20 is named in the record before the build.
3. The ten ranked companies with no last 10-Q in the SEC facts (CNM and the nine others) are named again.
4. The build uses the pinned engine, so its base is the last fiscal year (`base_roll=0`; record A-047). The four-quarter base of the model on main
   does not enter this test. Only a new version of the rule, registered and gated before the build, can change this (condition of Quality and Risk, 2026-12-22).
