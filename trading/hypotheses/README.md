# Hypotheses

A hypothesis file states what a backtest must show, before the first run. The command
`fa portfolio backtest --hypothesis trading/hypotheses/<id>.toml` reads it. Without the file, the command
runs as an exploratory run: no run log, no variant is counted, and the result is not usable for a decision. The command
refuses an exploratory run that reaches the out-of-sample window of a registered hypothesis of the same signal. The call
can name the window and give a reason (`--read-window ID --read-reason TEXT`). The full rule is in
`trading/runs/README.md`, "The windows and an exploratory run".

**Who uses it.** The harness is for a head whose result a person uses for a decision (for example a trade recommendation
of the gate of `docs/QUALITY-STANDARDS.md`). Other heads do not need it: exploration before the windows runs as before (word
of the person, 2026-11-21: "The backtest harness and the hypothesis file are more for the heads that require it").

**Cloud sessions.** A repo clone of a cloud session is often shallow. A hypothesis run then stops with an error; run
`git fetch --unshallow origin` first.

## Rules

- Register before the first run. Commit the file first: the command refuses a file that is not in HEAD or that differs from
  HEAD. The commit hash and the commit time of the file go into the run log (the proof of order).
- Do not change a file after its first run. A change is a new id (and a new file). Name the old id in `parent`.
- The file name is `<id>.toml`. The id has letters, digits, `-`, `_` and `.` only.
- `prior_variants` is needed: the number of variants that were tried before this file (exploratory runs, other start dates,
  other parameters). Write how you counted. Do not write 0 unless it is true.
- The variant count does not reset with a new id: the run log counts the variants of the id and of the family (all ids with
  the same `family`, found in the git history of all branches and in the working tree). A deleted run file stays in the count.
  The count is a warning for the reader, not a multiple-testing control: the deflated Sharpe ratio is part 2.
- The window: write `oos_start` before the first run. A child hypothesis (`parent`) uses the window of the oldest ancestor,
  also if its own `oos_start` is later. The run prints and logs `oos-read` (the run ends on or after the window start) and
  `oos_clean`. The window is not clean if `oos_prior_exposure = true`, if `oos_inherits` is set, if an earlier run of the
  family read it, or if the strategy is value-rank (the parameter table is fitted on all years through 2025).

## The entry of the idea queue (row A1)

Each idea enters the queue with an entry before any run on its data. The entry is the `[entry]` table of the hypothesis
file (the form below) and one row in `QUEUE.md`. Write it before you look at the result of the idea on our data. A number
that you found with a run on the test data is not an entry value.

The entry has six parts:

1. **The reason for the edge, and who pays.** Why can the edge exist (a risk premium, a constraint of other traders, a
   behavior, a structure of the market), and which trader loses the money that we get. If no trader pays, write that the
   edge is a risk premium and name the risk. An idea with no reason does not enter the queue.
2. **The target edge, from a decision rule.** The smallest effect that changes what we do, and the rule that gives it. For
   example: "we trade the idea if its net excess return is at least 2% a year at the design capital, because a smaller
   edge does not pay for the work and the risk of a model error". The target comes from the rule, not from a result or a
   paper.
3. **The power on our data.** The probability that the test finds the target edge if it is real, on the data that we have,
   at the significance level of the test. Write the inputs: the count of independent observations `n`, the noise `sd` of
   one observation, the target `d`, the level (two-sided 5% unless you write a reason). For a test of a mean:
   power = Φ(d·√n / sd − 1.96). The `n` for a power of 0.8 is 7.84·sd²/d². If the observations overlap or depend on
   each other, use the count of independent ones.
4. **The cost.** The cost of the test in USD (sessions and data), and the time to a verdict.
5. **The live record.** Before the entry, look for a live fund or index that follows the rule or a near rule. Write its
   result against the benchmark of the entry, with its period, its fee and its source. If you find none, write "none
   found" and the places where you looked.
6. **The evidence class.** One of: (a) an own test with a power of 0.5 or more on the years after the publication of the
   idea, or, for an idea with no publication, on data that nobody looked at before the entry; (b) the live record of a fund or an index; (c) published evidence only. A paper sleeve from class (c) is a test of
   the order pipe, and no page calls its result an edge.

Parts 5 and 6 were added on 2026-12-22 (decision of the Head of Staff; reason: `trading/research/2026-12-22-queue-candidates.md`).

Power rules:
- A hypothesis run with no power line is refused (the harness reads `entry.power` and `entry.power_value`). Only the five files
  that were on main before 2026-12-22 are exempt, by their id (`ENTRY_EXEMPT` in `rust/src/portfolio/harness.rs`). The date in
  the file does not give an exemption. An entry that is there is checked in every file.
- A test that does not go through the harness (another command, for example a signal or an insurer backtest) puts the same
  `[entry]` table in its design or its file, and its trials go into the total of `QUEUE.md` by hand.
- Power below 0.5: the run is refused. A result of such a test cannot support a decision: a miss says nothing, and a hit
  overstates the edge. Get more data, or choose a larger target with a reason from the decision rule.
- Power from 0.5 to 0.8: the run is permitted. The verdict says "low power" and gives the value.
- For a published idea, the power of 0.5 or more must hold on the years after the publication. A test on the years before
  the publication is a replication: the entry and the verdict call it that, and it does not give class (a).

The queue order is the expected value for each unit of cost:
`prior_real × value_if_real × power_value / cost_usd`. `prior_real` is your probability that the edge is real before the
test (from the reason and from published work, not from our data). `value_if_real` is the value in USD a year at the design
capital if the edge is real and at the target. The best value is first.

One trial count covers all families. `QUEUE.md` keeps the total of the variants of all ideas, also of the ideas that failed.
Each verdict gives this total next to its result.

## Form

```toml
id = "value-rank-sp500-v1"
date = "2026-11-21"            # the registration date
hypothesis = "text: what must the run show, and against which line"
strategy = "value-rank"        # value-rank or momentum
universe = "rust/mapcheck/universe/sp500.txt"   # a tickers file (path from the repository root)
oos_start = "2023-01-01"       # the first day of the out-of-sample window
prior_variants = 5             # needed: the variants tried before this file

# optional
parent = "value-rank-sp500-v0" # the id that this one changes
family = "value-rank-sp500"    # the family of the variants (default: the family of the parent, else the strategy name)
oos_prior_exposure = true      # results of the window were seen before this file
oos_inherits = "value-rank-sp500-v0"   # the window of the parent (it must be the parent)
start = "2018-01-01"           # test period; then --start and --end are taken from the file
end = "2022-12-31"
success = "text: the criterion, written before the run"

[params]                       # optional; keys: paths, seed, table, rebalance, cost_bp
paths = 300
seed = 7
rebalance = "monthly"
cost_bp = 10

[entry]                        # needed in each new file (row A1)
edge_reason = "text: why the edge can exist"
who_pays = "text: which trader loses the money, or the risk of the premium"
target_edge = "text: the smallest effect that changes what we do, and the decision rule that gives it"
power = "text: n, sd, d, the level, the formula"
power_value = 0.81             # 0 to 1; below 0.5 the run is refused
cost_usd = 40                  # the cost of the test
prior_real = 0.3               # 0 to 1, before the test
value_if_real = 4000           # USD a year at the design capital
live_record = "text: the fund or index, its result against the benchmark, its period and source; or none found and where"
evidence_class = "a"           # a, b or c (part 6)
```

The harness and `fa trade insurer` do not read `live_record` and `evidence_class` yet, and they refuse an unknown field
of `[entry]`. Until they read them, a file that one of these commands checks writes the two parts in its `choices` text;
a file that no command checks puts them in `[entry]`.

The run uses the strategy, the params and the universe of the file. A value on the command line that differs from
the file is an error. `--start` and `--end` stay on the command line unless the file has them.

Until point-in-time index members exist, each result carries the label "universe: names of today (survivor bias)".

## The poison check

`--poison-check D1,D2` runs the strategy again with each close and each fact from D on multiplied by a factor that differs by
ticker. The target weights of each rebalance up to D (D included) and the trades before D must stay equal. D must be a
rebalance day. Use two days: one in the 10-K season (Feb to Mar) and one in the second half of the year. The check samples the given days only: a leak on another rebalance day escapes it. A look-ahead of a few days is caught only close to a given day, so give days that are near the filing seasons of the test period. It does not cover the
GSW curve, the parameter table and the tickers file.

A pull request that adds a strategy to the harness (`HARNESS_STRATEGIES`) names the hypothesis files that it implements, and it goes through the gate of
Quality and Risk (2026-12-23).
