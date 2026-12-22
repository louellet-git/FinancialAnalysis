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
