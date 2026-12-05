---
id: T-20261121-trade-level-backtest
title: Trade-level backtest engine in Rust: DCF signals on many stocks and dates, buy or short, exit at a target or a time, walk-forward rule choice
area: engine
status: done
merged: PR 395 (the pull request that closed the ticket on the board)
owner: louellet-git
requested_by: louellet-git
head: fundamental
story: V5
order: 0.01
branch: claude/trade-level-backtest-v5
created: 2026-11-21
acceptance: (1) A Rust signal panel gives, for each ticker and each week, the point-in-time DCF output (P10, P25, P50, P75, P90, mean, price, filing accession) from facts and prices known at that date only, computed once and cached; (2) a Rust trade simulator turns each signal into a long or a short trade, entered at the open of the next trading day, closed at a price target, a stop or a time limit, with costs and a short borrow fee, and writes a trade log; (3) a walk-forward run chooses the rule at each date from a grid fixed before the run, using only trades closed before that date, and its P&L is the reported expected return; (4) a grid of 500 rules over 2018-2026 runs in under one minute after the panel exists; (5) the truncation and k-tests of the earlier work pass for the panel.
---
Owner words, 2026-11-21 14:25 UTC: "We need a backtesting engine, then we will need to use our DCF engine across a variety
of stocks and different points in time in combination with our backtesting engine until we find a positive expected
return, any questions? We need rust for this in particular so that we can optimize our run times". Answers: the data
rule is "Any data that is ahead of the point in time, since we are dealing with stochastic processes they must be F_t
adapted. If we're simulating a DCF in 2004, we don't use info from 2005"; the measure is "We effectively just need to
know if the stock is a buy or a short, and for how long or until what price point, then we sell or buy back accordingly
and that's our profit over that time period. Accounting for reality after trade would have supposedly been placed".

Design (Head of Fundamental Research, written before any run):
1. **Signal panel** (`fa portfolio panel`): each Friday, each ticker of the list: the automatic model (split basis,
   vintages filed before the date, the curve and the beta of the day before) gives P10, P25, P50, P75, P90 and the mean
   per share; the close of the day before; the filing accession. Computed once in parallel and stored as a binary or
   CSV cache keyed by the store commit and the code commit. It is the costly part (about 150,000 models).
2. **Trade simulator** (`fa portfolio trades`): a rule reads only the panel row of date t and the prices before t.
   - Signal: long if the close is at or below a chosen quantile of the value (for example P25); short if it is at or
     above another (for example P75).
   - Entry: the open of the next trading day (the order is placed after the signal).
   - Exit: the first of: a price target (for example the P50 of the entry row); a stop (a loss of x%); a time limit
     (n weeks), at the close. A target is tested on the daily high (long) or low (short).
   - Cost: a spread and commission in bp on each side; a short pays a borrow fee a year (general collateral, stated).
   - Output: one row a trade (ticker, side, entry and exit dates and prices, reason of exit, return after cost).
3. **Walk-forward choice (F_t-adapted at the rule level).** The grid of rules is fixed before the first run. At each
   date t, the rule in use is the one with the best mean return of the trades of each rule that CLOSED before t (with a
   minimum count; before that, no trade). The reported expected return is the P&L of these walk-forward trades. The
   in-sample best rule of the whole period is shown only as a label "chosen with later data, not a result".
4. **Speed:** Rust, rayon, the panel read once; the rules run on the cached panel.
5. **Checks:** the panel passes the truncation test and the split k-test; a planted read of a later price changes a
   decision (the test of the test); the simulator has fixed-answer tests for each exit reason, the next-open entry,
   the costs and the borrow fee.
Limits: prices from 2016-11 and SEC facts from about 2009 (no stock run before about 2018); today's lists
(survivorship; no delisted names); price returns (a short also pays no dividend in the test).

**Status at the pause (2026-11-21 15:15 UTC; owner word: "hold off on other work for now", for the S&P 100 week
attribution).** The work of the build agent is committed as is, with no review: `rust/src/portfolio/panel.rs`,
`trades.rs`, `walkforward.rs` (new, about 1,800 lines) and changes in `portfolio/cli.rs`, `harness.rs`, `mod.rs`,
`strategies.rs` and `dcf/auto_returns.rs`. The agent stopped while it wrote the tests of the panel and of the walk-forward
step. Not done: those tests, a build and test check of this commit, the code gate, the hypothesis file (rule grid and
walk-forward, written before any run), the run of record. No run of the new commands was made. Next step: run
`cargo test --manifest-path rust/Cargo.toml --locked`, complete the tests of item 5 of the design, then the gate.

**Board note (2026-11-21 about 20:50 UTC):** paused by the owner word "hold off on other work for now" (the week attribution is first); back to the backlog, with the work kept on its branch (see the status at the pause above).

**Restart (2026-11-30, chain row V5).** B2 (PR 339) gave part (1), the signal panel; `fa-panel v2` of Technology adds
P10, P25, P75, P90 and the mean a share (branch claude/panel-ratios-shuffle). This branch ports `trades.rs` and
`walkforward.rs` of the paused branch onto that panel, completes the tests of design item 5, and adds the hypothesis
file of the rule grid (written before any run; gate of Quality and Risk). The paused branch stays as it is.

**Run of record (2026-12-01):** TOTAL FAIL (P1 t 0.51), report `analysis/priors/trade_walkforward_2026-12-01.md`;
validation of Quality and Risk PASS-WITH-NOTES on the numbers (byte-identical page). Later points of that validation
(code, not a block of the merge): MIN-A the panel sha256 includes the `splits_commit` header field, which differs between
clones of the same store commit (hash the body, or record the rule); MIN-B `walkforward.rs` prints "fitted on all years of
the cache" also for a cut-table run (read the table hash from the trades header); MIN-D the deflated Sharpe text in
`risk.rs` says "daily" for weekly series.

Closed 2026-12-01: chain row V5 done, PR 388 (da131f0); the run of record is TOTAL FAIL (no rule of the grid goes to a sleeve). The later code points MIN-A, MIN-B and MIN-D stay listed above for a later change.
