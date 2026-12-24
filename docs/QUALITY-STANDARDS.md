# Quality standards

These standards bind all agents and persons. `CLAUDE.md` has the rules of the repo; this
file does not change them and cites them. The teams are in `docs/TEAMS.md`.
Status: new, 2026-11-20 (ticket `T-20261120-agent-teams`).

The aim is lean work of good quality. A check is here only if it finds real errors. A
small style point is a note. It does not block.

## 1. Evidence

1. A claim has a command with its output, a file and line, or a named source with an
   address and a date.
2. "Tested" means that the real command ran and its output was read (`CLAUDE.md`, "Smoke
   test").
3. A number in a document can be made again: write the command, the seed, the model file
   and the date of the data.
4. A reviewer runs the commands again. A reviewer does not accept pasted output.
5. The code is more correct than a document (`CLAUDE.md`, "Which source is correct").
6. Say what you did not check.

**Records are append-only** (2026-12-22). No person and no agent removes or changes a record of a read, of a run or of an error, also when a
test made it. Report the error; do not clean it. A test in `rust/tests/` fails when a run or read record of `trading/runs/` is removed or changed.
The same test compares two logs with main and permits only new rows at the end: `analysis/priors/blind_read_log.tsv` and
`trading/runs/dcf-sleeve-paper-v1/data_checks.csv`.

## 2. Independence

The quality assurance (QA) agents never review work from their own context.

1. The orchestrator starts a QA agent in a fresh context. It gives the work (branch,
   files, commands), not the conclusion of the author.
2. The validator and the auditor run the commands themselves.
3. A QA agent does not edit the work. It reports. The author fixes.
4. An author never reviews its own output.

## 3. Findings and verdicts

| Level | Meaning | Blocks |
|---|---|---|
| CRIT | A wrong number or rule in a result that a person can use; a secret in a file; code that sends a live order, or a paper order outside the controls of section 8; an input set from the price; a fabricated source | Merge and publication |
| MAJ | A defect that changes a value or hides a risk; new logic with no test; a claim with no evidence; a binding rule broken | Merge and publication |
| MIN | A defect with no effect on a value (a weak test, an unclear sentence, a style point) | Nothing. List it with an owner. |

Verdicts: **PASS** (no open CRIT or MAJ), **PASS-WITH-NOTES** (the same, with MIN items
listed), **REVISE** (a MAJ is open), **REJECT** (a CRIT is open). "Pass" means PASS or
PASS-WITH-NOTES. A reviewer passes work that is correct and usable.

**Proportion** (owner word, 2026-11-20). Give the level from the realistic effect, not from
the worst possible effect. In an internal process or document, a risk that is only possible
is a note (MIN). The condition: no value, data or trade can change. Do not slow the work for
it. A defect that is present keeps the level of the table. Apply the levels strictly to a
result that a person can use for a decision or a trade. A hard limit of section 8 or a rule
of `CLAUDE.md` keeps the level that this table gives it.

Review cycles: at most two for one piece of work. After the second cycle the
orchestrator decides, and writes the decision in the pull request.

## 4. Definition of done

All kinds: the ticket is `in-progress` before the work; one branch from `origin/main`;
a row in the ledger of your own folder; no `data/`, `.env` or secret in the commit.

| Kind | Done when |
|---|---|
| Code change | New logic has tests with fixed answers. Both suites pass. The real command ran. The IBM numbers are the same, or the change is the aim of the ticket. Documents that name commands are right; no document names a test count. |
| Data source | Terms read and noted. Honest client name. Fixture tests pass. One real run with a date. Row in `docs/DATA-SOURCES.md`. Traps in `docs/HIDDEN-ASSUMPTIONS.md`. |
| Model change | The reason does not use the price. Fixed-answer tests pass. The IBM numbers are the same: $83.84 / $151.84 / $258.03 (`fa dcf drivers IBM`, seed 7). The model document and the assumption records are current. |
| Investigation | One findings file (skill `investigation-report`). Each number was calculated again by the auditor. |
| Valuation report | The four steps of `CLAUDE.md` were done in order (skill `valuation-report-review`). Luc approved a new ticker. |
| Backtest (owner word, 2026-11-21 04:30 UTC, relayed by the Head of Fundamental Research: "Backtesting is integral to our work here") | A strategy, a trade rule and the value behind a trade recommendation have a point-in-time backtest (skill `point-in-time-test`) before a merge or a trade. A model change that moves a value (a data mapping included) has one too, or its model document says "Backtest: none applies, because ...". Commit the test before its first run. Count each run and each variant, and give the count. Fit the parameter table only on years before the scoring period. Cut the data at a date, run again, and show that no earlier decision moves. |
| Trade recommendation | Less than 3 pages (owner word, 2026-11-21). It rests on a value that passed the four steps of a valuation report. Its trade fields follow the form in `trading/journal/README.md`. The journal write-up of the trade (row below) stays a separate file of at most 2 pages. |
| Trade (paper or live) | A write-up of at most 2 pages in `trading/journal/` (form in its `README.md`): the logic, the trade, the steps taken, the risks; the result after the close. |
| Document | The text is about 85% STE (`CLAUDE.md`, "Language"). Each command and path exists. Each number has a source. |

Each model has a model document (`docs/models/`, at most 120 lines). Each assumption has
a record (`docs/assumptions/`, at most 60 lines). A code change that moves an assumption
value changes its record in the same pull request. The code and the TOML files stay the
correct source.

## 5. Gates

The orchestrator does not merge before the listed QA agents pass the work.

| Kind of work | Author | QA agents that must pass | What they check |
|---|---|---|---|
| Code change | `rust-engineer` | `code-reviewer` | Correct, tested, repo rules |
| Data source or mapping | `data-engineer` | `data-quality-analyst`, `code-reviewer` | Cross-check, freshness, terms, keys |
| Model change (DCF, rates, volatility) | the quant of the area | `model-validator`, `code-reviewer` | Numbers reproduced; no fit to the price; records current; the Backtest row of section 4 |
| Strategy or backtest | `strategy-researcher` | `model-validator` | Costs, out of sample, model prices, no live orders; the Backtest row of section 4 |
| Investigation | the researcher who owns it | `auditor` | Numbers calculated again |
| Valuation report | `equity-analyst` | `model-validator`, `document-reviewer`, `auditor` | The four steps, in order |
| Trade recommendation | the head of the sleeve | `model-validator`, `auditor`, `risk-compliance-officer` | The value supports the side and the size. The auditor calculates each number again. The price is not an input. The recommendation sends no order; a paper order follows section 8. |
| Order code (paper only) | `rust-engineer`, `strategy-researcher` | `code-reviewer`, `risk-compliance-officer` | The controls 0 to 8 of section 8, each with a test |
| Paper order envelope (`trading/algo/envelope.toml`) | Head of Quality and Risk | `code-reviewer`, `risk-compliance-officer` | Each limit is inside section 8; the admission and the run-time checks read it; a test for each limit |
| Document or model record | the author, `model-documenter` | `document-reviewer` | Purpose, evidence, STE |

A small change (a typing error, a count, a ticket, a ledger row) has no gate: the
orchestrator examines it. `test-engineer` is not in any gate. `risk-compliance-officer` is in
the gate of a trade recommendation. For other work, the orchestrator adds `test-engineer` or
`risk-compliance-officer` when the work needs it (`docs/TEAMS.md`, "Main flows").

**Regime dates in the model-change gate** (lesson of PR 361: a change that was correct at the rates of today broke the
premium search at the low rates of 2019 to 2021). Before the merge of a change to the engine, the automatic model or
its calibration (`rust/src/dcf/`), the author runs the screen and the implied-premium search on these dates, on the
branch and on main, from the same store commit:
- 2019-01-11 (low rates; the cut-2016 table), 2020-04-17 (short rates near zero, after a crash), 2023-10-20 (high
  rates), and the last date of the store. The dates come from the regimes of `analysis/macro/calendar/regimes.csv`.
- For each date: the count of companies with a value, the count with no value (by reason), the count of failed or
  non-monotone searches, and the list premium. A rise in a no-value count or a failed count needs a reason in the
  record of the change.

A refusal is never a number. A refused or missing value never enters a median, a mean, a sum or a search as 0. Each
engine change keeps a test that shows this for the code it changes.

## 6. No fit to the price

The price measures and ranks. No input is set from the price. Each correction has a
reason that does not use the price (ticket `dcf-investigation`,
`analysis/priors/dcf_investigation_2026-11-20.md`). A market-implied value is a
measurement and not an input. A test set does not select the rule that it scores. A
backtest with model prices is not a result with market prices.

**What a document may claim from the run of record of 2026-11-30** (`analysis/priors/auto_returns_2026-11-30.txt`,
the automatic model against the later returns), until the walk-forward test M2 replaces it:
- The run is in sample. The rules of the model were chosen with runs on the same years (2017 to 2026; 22 earlier
  variants), the companies are today's members (survivorship), and the returns are price only.
- A claim quotes the mean over the years with its standard error and the words "in sample, not blind", not the
  pooled number alone. For the 1-year return: the mean rank correlation over 9 years is +0.066 (standard error 0.042,
  t 1.6), negative in 2 of 9 years. That is not a significant result. The top-less-bottom quintile (t 1.3) is not
  significant either.
- No claim of a proven signal, of an excess return, or of out-of-sample skill. No claim of a size effect: the size
  groups were read after the run, and a group with t near 2 among several groups is what chance gives.
- Windows longer than 1 year overlap. A document gives no t value or standard error for them unless it corrects for
  the overlap.
- A paper sleeve that uses the signal is "a forward test, not blind" (section 8, sleeve dcf-stocks).

**A result before its validation** (Quality and Risk, 2026-12-01, after an unvalidated M2 result reached the owner): a
message that carries a result of a run that needs a validation of this head starts with "NOT VALIDATED, DO NOT PASS ON"
until the verdict, and the Head of Staff reports only "run done, at validation", with no number, to the owner.

**The market gauge (the list premium series).** Proposed by Fundamental Research after the list premium of
2026-11-20 moved from 2.83% to 3.07% to 3.19% through engine changes in one day:
- G1. Each list premium carries the engine commit, the store commit, the table, the list file, and the count of
  companies in the median, with the reasons for the companies that are not in the list.
- G2. A series has one engine version from its first row to its last. After an engine change it is made again in
  full; it is never joined from two versions. The page prints the engine commit once, for the whole series.
- G3. A change of a model class that changes the value of members of the list (a new model for a class, or a class
  that moves from no value to a value) shows the premium of the last date three ways: the old engine, the new engine,
  and the new engine without the members of that class. The series page records the three numbers.
- G4. A member valued by a labelled screen (today: the utilities) is counted, and the page always prints the premium
  without the members of a screen beside it. When the two differ by 0.25 points or more (a convention), the page
  says so in its first lines.

## 7. Numbers and language

- A number has a unit, a date, and a way to get it again. A test count has its command.
- A document does not state a status that the board owns (`CLAUDE.md`, "Where the status
  is"). A first pass is labelled "no review".
- The language is ASD-STE100 (`CLAUDE.md`, "Work rules"; skill `ste-writing`). Frozen
  documents keep their text.

## 8. Hard limits

Orders are allowed on paper only (owner word, 2026-11-21: "programs can and will place orders"; the
owner chose "paper orders first"). A program may send orders to the Alpaca paper account only. Each control
below has a test. The gate "Order code (paper only)" of section 5 passes before the first order.
Automatic admission (owner word, 2026-11-30: "It should verify the code being deployed fine but it can't gate every
trade where continuity is prized"; design `chiefs/louellet-git/quality/design-auto-gate-2026-11-30.md`):
- The gate "Order code (paper only)" verifies the order code: one time for new order code, and again for each
  change of it. It does not gate a task, a day or a trade.
- An order task in `trading/algo/order-tasks.toml` that is inside the envelope `trading/algo/envelope.toml` is
  admitted by code, with no gate request: the order code refuses a task outside the envelope before any key is
  read, and `cargo test` refuses it in the pull request. A task lives at most 92 days.
- The envelope holds the limits of controls 3 to 8 as data. Only the Head of Quality and Risk changes it, through
  the gate "Paper order envelope" of section 5. The run-time checks read their limits from it.
- After each run, `fa algo report` gives PASS or BREACH against the envelope and the stops. A BREACH blocks each
  later start until the file `trading/algo/CLEARED-<date>` is on main. Only the Head of Quality and Risk writes that
  file, after reading the breach; the head that runs the strategy does not.
- The Head of Quality and Risk samples three reports, the envelope and the admission tests each week.

Trading window (owner word, 2026-11-30, about 17:10 UTC: "It's not a daily task run it'll be an all day affair unless
the algo strat explicitly states otherwise. Full steam."):
- By default a paper strategy trades the full session of each trading day. A shorter window applies only when the
  hypothesis file of the strategy states it, with its reason.
- No order before 09:35 New York (the opening quotes are not settled). No order that opens or adds to a position
  after 15:45. A closing order may go until 15:55. All orders are day orders, so the broker cancels what is open at
  16:00. On an early-close day each time moves with the close (the broker's calendar).
- The position may stay open overnight, unless the hypothesis file says to be flat at the close; then the program
  closes it between 15:45 and 15:55. The daily stop marks the position at the last quote of the day.
- The limits do not change with the window: 10 orders a day for each sleeve (a cancel counts; the cap of 6g for a
  stock sleeve on a rule calendar), the size, the stops,
  KILL and the end date of the task.
- One session can be many firings. Firings never overlap. Each firing reads the open orders and the positions
  before its first order (control 5) and refuses to start while an order of the sleeve from an earlier firing is
  still open. The order counter continues from the broker state, not from the firing.
0. Terms: the Alpaca terms of the Trading API and of the paper account (automated orders, rate limits) are
   read and noted with the date and the address in `docs/DATA-SOURCES.md` before the first order.
1. Endpoint: the order host is the constant `https://paper-api.alpaca.markets`. The order code does not read
   `APCA_API_BASE_URL` or any other setting for the host. It compares the parsed host exactly, and it
   follows no redirect. A test sets that variable to the live host and to a lookalike host; the order is refused.
2. Keys: the order code reads only its own variables `ALPACA_PAPER_KEY_ID` and `ALPACA_PAPER_SECRET_KEY`.
   Before the first order it checks the account on the paper host and refuses if it is not a paper account.
   No key, token or account number goes to a file, a log or the output (skill `secrets-and-privacy`).
3. Limits: the paper limits of `chiefs/louellet-git/quality/proposal-sleeve-limits.md` (not its live-pilot
   table) are copied, with their source and date, into one code constant or one committed config file. The
   code checks them before each order. It refuses an order that breaks a limit, or that needs an input that
   it does not have (price, volume, position).
4. Stops: the daily loss stop is 2% of the sleeve capital (one New York trading day, marked to the last
   quote). The sleeve stop is a fall of 10% from its peak. The kill file has a path fixed in the code; the
   code reads it before each order and in each loop. At a stop or a kill, the code cancels all open orders,
   keeps the positions, writes the log line and sends no new order. A person closes a position, by hand or with
   `fa algo close` (run by a person, never by a scheduled firing; refused while the kill file exists unless the person
   passes --after-kill, which the log records; at the cap of 10 it may still send one closing order, and that order
   and its cancel may pass the cap: the report shows them as a note, not a BREACH; a second such order is a BREACH). A close by hand outside the program is recorded in `trading/algo/adjustments.toml`, which
   only the Head of Quality and Risk merges. The one
   exception is the put credit spread of 6f: at a daily loss stop or a sleeve stop, the code sends its one
   closing order of 6f. At a kill, it sends no order.
5. Duplicates and errors: each order has a `client_order_id` made from the sleeve, the signal date and the
   symbol. After a restart or a timeout, the code reads the open orders and the positions before it sends
   an order, and it does not send an order whose id exists. It does not retry an order with a new id.
   Three API errors in a row end the run.
6. Caps: at most 10 orders a day for each sleeve (6g gives the cap of a stock sleeve on a rule calendar), and one
   order at most 5% of the sleeve capital. These are
   constants in the code, checked with control 3. Day orders only; no margin. A cancel or a replacement counts
   as an order. Options: the owner permits options on the Alpaca paper account, 1 contract, defined risk only,
   after the gate of step A (2026-11-25). Only these:
   a. A long SPY call or put, 1 contract, bought to open with a limit order. At most one open option position
      for each sleeve. No short option leg and no multi-leg order except the spread of f; no index option; no
      exercise by the program.
   b. The maximum loss is the debit times 100. It is the order value for the 5% cap, and it counts in the 10%
      position limit and the gross exposure of the paper table. It is at most the cash of the account, not the
      buying power. The code refuses the order if the debit, the cash or the quote is not known.
   c. The limit price is at most the ask. The code refuses the order if the quote is missing, crossed or older
      than 15 seconds, if the spread is more than 10% of the mid, or if the open interest is below 500
      (constants, not fitted). The quote comes from the Alpaca options feed in `docs/DATA-SOURCES.md`, never
      from a model price.
   d. The expiry is 7 to 45 calendar days after the order date (a convention, not fitted).
   e. Each option position is closed before 15:00 New York on the last trading day before the expiry (or one hour
      before an early close). Who closes it:
      - Before the paper-stage rule below is in effect, and always for a live order: a named person closes it, and
        that person has a tested close on that person's own computer.
      - Paper stage (decision of the Head of Staff, 2026-12-03, under the owner's word of that day: "If you think you
        should approve then you approve"; record of the Head of Staff): two program controls replace the named
        person. (1) The program close of the main run starts at 14:30 New York (30 minutes before the deadline; on
        an early close, before its deadline) on the trading day before the last trading day before the expiry, and
        the report of a date has a BREACH line when the sleeve holds an option at the end of a day inside its close
        window. (2) A separate close-only firing (`fa algo run ... --close-only`) runs on each trading day; it can
        only sell the held option to close. Its schedule is not in the repo: it is the cloud scheduled task "Quant
        paper order task: option close-only firing 11:35-15:55 (paper-spy-option-b)", weekdays at 11:35 New York.
        When the rule takes effect: after the first clean run. A clean run is one close-only firing on the paper
        account that holds an option call and ends with CLOSE FILLED before the deadline, with no BREACH, no error
        exit and a RISK PASS; a run with no option held does not count. Quality and Risk writes the date of that
        run as a dated line here and in the ticket T-20261202-option-close-early. Until that line exists, the named
        person stays.
        The backstop if the program fails: the ALERT of this control stays (on the last two trading days before the
        expiry, in each loop while a position is open; the report of a firing puts each ALERT line first). On an
        ALERT, a person closes the position (`fa algo close`). The paper-stage rule removes only the need to name
        that person before the start.
        Date of the first clean run: (not yet).
      The program may close the single long option of a at any time of the
      session, also after that deadline and on the expiry day, with a limit sell of the held quantity at least at the
      bid, on a fresh, uncrossed quote that has a bid; for the close before the deadline it keeps one working day
      order (repriced at most every 5 minutes) rather than many short orders. This sell never
      opens a short (control 8), it counts in the cap of 10 orders, and it is never sent after a stop or a kill
      (control 4). It never applies to a leg of the spread of f. On the last two trading days before the expiry (the
      broker's calendar, with early closes; the code refuses to start when it cannot read it), the code writes an
      ALERT line in each loop while a position is open. The code opens no position whose expiry is after the end
      date in the task record. An exercise or assignment notice, or a position that no order of the program made,
      is a stop of control 4. For the daily stop, a long option is marked at its bid, and at zero when it has no
      bid.
   f. One put credit spread on SPY (owner request 2026-11-30, the first policy of the option insurer; gate I3 of
      the Head of Quality and Risk, 2026-11-30, with a risk-compliance review). It is in force only when all of
      these are on main: the code of f with its tests, after a code gate of this head; the envelope with the
      spread keys (gate "Paper order envelope"); the control 0 records below. Until then, a is the only option
      order. The values 3%, 0.10 USD, 5 USD and 50 x the width x 100 are conventions, not fitted. The distance close (SPY at or below
      the short strike plus 1%) was removed on 2026-12-22 (review of Quality and Risk with a risk-compliance review,
      `chiefs/louellet-git/quality/RECORD.md`): it is a choice that cuts losses, not a control of a risk.
      Entry:
      - One short put and one long put, the same expiry, the long strike below the short strike, 1 contract
        each, sent as ONE multi-leg order. The code never sends a leg alone. A leg that fails a check of c
        refuses the whole order (a far long leg often fails the open interest check; that is the correct result).
      - The short strike is at least 3% below the SPY price at entry. The width (short strike less long strike)
        is at most 5 USD.
      - The net credit is a positive number, at least the natural price (short bid less long ask) and at most the
        mid. The code refuses a zero or negative credit.
      - The maximum loss is (the width less the credit) times 100. It is the order value for the 5% cap. The code
        refuses the order if the cash of the account (not the buying power) is less than the short strike times
        100 (the cash for an assignment). This cash test holds each day while the spread is open, not only at the
        entry. A failed test is a stop of the close list below: the code sends the one closing order of the
        spread, writes an ALERT, and opens no new spread.
      - The spread is in its own sleeve of the envelope, with a capital of at least 50 x the width x 100. The daily
        loss stop of control 4 measures the fall from the value at the previous close, and the largest fall of one
        spread in one day is the width x 100 (a quote that is missing marks it at the width). So one spread cannot
        reach the daily loss stop of 2% of the sleeve. No spread order before that sleeve is in the envelope (gate
        "Paper order envelope").
      - Before the first order, the code reads the option level of the account and refuses if the level does not
        permit the spread.
      - The expiry is 7 to 45 calendar days out (d). The code opens no spread on a Friday or on the trading day
        before a market holiday. At most one open spread and one new spread in a calendar week for each sleeve.
        The spread counts as the one open option position of a. No other short option.
      Mark and close:
      - For the stops of control 4, the spread is marked at the cost to close (the short put ask less the long
        put bid), and at the width when a quote is missing.
      - The code closes the spread with ONE multi-leg order (buy the short put, sell the long put, limit at most
        the lower of the natural price and the width) at the first of: 12:00 New York on the last trading day
        before the expiry; the extrinsic value of the short put below 0.10 USD while it is in the money; a daily
        loss stop or a sleeve stop of control 4. The extrinsic value is the put mid less (the strike less the SPY
        price). A stale or missing SPY price meets this trigger. A stale or missing quote of the put meets it
        while a fresh SPY price is below the short strike.
      - The code never closes the long leg while the short leg is open. A closing order that has not filled at
        15:00 New York on the last trading day before the expiry is cancelled. The code then writes an ALERT line
        in each loop and a person closes the spread. No market order, and no limit above the lower of the natural
        price and the width.
      Stops with no order:
      - A reply or a position that shows one leg only (a part fill or a short leg without its long leg), an
        exercise or assignment notice, or a kill: a stop of control 4. The code sends no order, also no closing
        order, until a person has read the account. After an assignment, the long put stays (it is the hedge of
        the stock) until a person decides, at the latest by 15:00 New York on the last trading day before the
        expiry of the long put. If the stock and the long put are still held then, the code writes an ALERT in each
        loop and an account stop of control 4 holds every sleeve until a person has acted.
      Control 0 adds, before the first spread: the Alpaca rule for multi-leg orders (all legs or none, part
      fills), the option level of the paper account for spreads, the broker requirement for a spread and for an
      assignment, the exercise cut-off time, the automatic exercise rule at expiry, and whether the paper account
      simulates an early assignment. The close time of f is at
      least 24 hours before the cut-off.
   g. A stock sleeve on a rule calendar (dcf-stocks; decision of the Head of Quality and Risk, 2026-12-01). It
      does not use the cap of 10 orders a day. In its place:
      - On an order day the cap is 2 times the count of names whose target is not the held position, plus 4, and
        at most 44. An order day is a rebalance date of a targets file on origin/main, the first-build day, or one
        of the next 3 market days after it, for the names that did not fill (the same formula on those names). The
        code reads the date from the targets file on origin/main, not from its own state.
      - On all other days the sleeve sends no new order. It may cancel its own open orders and act on a stop of
        control 4, and a person may use `fa algo close`.
      - One order for each name each day (a cancel counts), one order at most 5% of the sleeve capital, and at most
        6 orders a minute stay.
      - The targets file holds no price and no broker id. The code refuses a file with more than 20 names, a
        weight above 5%, a sum above 100%, a short, a name outside the universe file, or a date that is not a
        rebalance date of the rule file.
      - Fractional quantity: only in a limit day order, long only, for a name with `fractionable = true`, the
        quantity rounded down to 4 decimals. If the broker rejects a fractional order as fractional (any other reject
        is a refusal), the same firing sends the whole-share order for that name at once, and whole shares for all
        its remaining names. Both count in the cap; this is the only case of two orders for one name in one day.
        A firing has no memory of an earlier one, so the fallback is never left to the next day. A name that is not fractionable gets whole shares, never
        above 5% of the sleeve. A name that is not fractionable and whose one share is above 5% of the sleeve is
        replaced when the list is made (rule 1(e) of the rule file: a name that fails an envelope limit is skipped
        and the next name enters), with the reason and the date in the data checks of the rule and no price value.
        The order code never picks a replacement: it refuses a targets name that fails at order time, with an
        ALERT.
      - Close of a fractional position (a stop, `fa algo close` or a sell of the rule): a limit sell of the held
        quantity at least at the bid. If the broker rejects a fractional limit sell, the code sells the whole
        shares with a limit sell, and the part below one share with one market day order between 09:35 and 15:55.
        This is the only market order that the controls permit, and only for a part below one share in a close.
        A part that does not close is an ALERT, and a person closes it.
      - Control 0 adds the Alpaca rules for fractional orders (`docs/fractional-trading`, read 2026-12-01). The
        page says that fractional limit day orders are possible, and its last note says that fractional shares
        are traded with market orders only. The JOURNAL of the first build records which rule applies.
   Each of a to g has a test with a fixture (for g: the cap on an order day and on another day, the date check of
   the targets file, a fractional reject that becomes whole shares in the same firing, the close of a fractional position after a
   rejected fractional limit sell; for f also: a reply with one leg filled, a closing order that does not
   fill, a stale quote at the extrinsic trigger, an assignment notice). Control 0 adds the Alpaca terms for
   options (the options feed and the exercise cut-off time).
7. Log: the code writes the intent before each call and the answer or the error after it, append only, with
   the time. It holds no key and no account number. The client name is honest. The log is in a folder that git
   ignores, or in the private data store (`louellet-git/fa-data`, folder `trading-log/<login>/`; decision of the Head
   of Quality and Risk, 2026-11-30, after the store became private). The store copy holds only our own journal
   fields: the time, the task, the sleeve, our `client_order_id`, the intent (symbol, side, quantity, order type,
   limit), the result of each check as pass or fail with our derived ratio (no bid, ask or other quote value), the
   reason of a refusal or a stop, our simulator fill, and the daily RISK PASS or BREACH line. No broker record goes
   to the store: not the Alpaca order id, the fill price or time, the positions, the balances or the activities.
   The report reads them from the broker at run time. Reason: the Alpaca terms count account data as Content that
   may not be copied to another server for publication or distribution (`docs/DATA-SOURCES.md`, Alpaca). Before
   each push, the code that writes the store copy checks that the store is private. It does not push when the
   store is public or when the check fails.
8. Shorts: the code refuses a short sale when its write-up has no borrow cost or no maximum loss. Alpaca
   paper does not model the borrow, so the written cost is the only cost.

A paper result is not evidence for a live result (simulated fills, no queue, no market impact).

Paper sleeve evaluation (owner word, 2026-11-30: "ensuring we do better than benchmark"; nobody can ensure a result,
so this rule makes the comparison honest and stops what does not work):
1. Before the start, one committed sleeve record fixes: the rule (code commit; for a DCF sleeve the engine commit),
   the universe, one benchmark (SPY total return, or the equal weight of the universe for a narrow universe), the
   paper capital and the start date. A change of any of these inside a record is a new sleeve,
   with a new start; the old record stays.
2. The measure, from the broker records only: the daily return of the sleeve after its real paper fills (and a
   written borrow cost for a short), less the daily return of the benchmark. "Better than the benchmark" needs all
   of: at least 120 trading days and at least 30 closed trades; a mean excess return with a t value of 2 or more
   (Newey-West, 5 lags); and a largest drawdown not more than 1.5 times that of the benchmark in the same days.
   Below the minimum counts, no conclusion is permitted. The report states the count of sleeves tested so far:
   with many sleeves, one false "better" is likely.
3. The reads come from the size of the record, not from a date (owner word, 2026-11-30, 15:00 UTC). Safety read,
   when the record has 60 trading days or 15 closed trades: the sleeve stops if its excess return is below -10% or a
   stop of control 4 was hit; no claim is made. Decision read, when the record has 120 trading days and 30 closed
   trades (the minimum of point 2): "better" shown: continue, and the paper capital may double inside the envelope;
   a mean excess return with a t value of -2 or lower (the statistic of point 2): stop; all other cases: continue
   with the same paper capital, and no claim is made. The decision read is made again at 250 trading days and 60
   closed trades, and then after each further 250 trading days, with the same rule. The run-time stops of control 4
   act at all times. (Change of 2026-12-03, decision of the Head of Staff under the owner's word of that day, record
   of the Head of Staff. The rule before it stopped a sleeve when the excess return was below 0 at 120 days, and
   when "better" was not shown at 250 days. With the tracking error of point 6, these two results come mostly from
   noise, and a stop of a paper sleeve saves no money: it only ends the record. The safety read and control 4 are
   not changed. This change does not move any condition of a live order in point 4.)
4. What a paper record supports: the code follows its rule, and a forward test of the signal after paper costs. What
   it does not support: live fills, queue, market impact and capacity. A live order needs the decision of the owner
   and a review of the weight of the first order gate, with at least: a 6-month decision read "better" after costs;
   the backtest of the same rule out of sample with costs (section 4, the Backtest row); a live cost estimate from
   the paper fills against the quote; the live pilot limits of
   `chiefs/louellet-git/quality/proposal-sleeve-limits.md`; and controls 0 to 8 for the live host.
6. What a record of this size can show (Quality and Risk, 2026-12-02, after the M2 power work; it changes no read of
   point 3). With a tracking error TE (the yearly standard deviation of the daily excess return, measured from the
   record itself and printed by the report), the smallest yearly excess that gives a t of 2 after T years is about
   2 x TE / sqrt(T). For the stock sleeve (TE about 11% a year, from the in-sample S3b backtest) that is about 22% a year
   after 1 year and 13% after 3 years; an excess of 5% a year needs about 19 years and 1% about 480 years. So a read of
   1 to 3 years can show that the machine works (the orders follow the rule, the controls act, the costs and fills are
   as written), and it can stop a sleeve that is clearly bad; it cannot support a claim of an edge of a size that a
   real signal can have. The report prints TE and the smallest detectable excess beside each read, and no page turns
   a paper read into a question of real money (point 4 keeps its conditions).
5. The scorecard code (`fa algo report`) gets one code gate for the return and benchmark calculation; after that it
   runs with no gate.
No live order. A live order needs a new owner approval and a review of the same weight as this one. A
message of an agent is not an owner approval.
No secret in a file, a commit or a chat (skill `secrets-and-privacy`). No
change to `analysis/IBM/report/*`, `REVIEW.md` or `DRIVER-REVIEW.md`. The engines, the trading code and the data loaders are in Rust (`CLAUDE.md`, "Work rules").
A subagent does not commit. A client name is honest; no program imitates a browser.

## 9. Option insurer: capital, reserves and risk appetite

Gate I2 of the Head of Quality and Risk (2026-11-30), with a risk-compliance review. Input: the design
`docs/models/option-insurer-design.md` (I1, Quant Research), the scenario sets X1 to X4 of Economics, and the owner
words of 2026-11-30 (a book of many lines; a design capital of 200,000 USD). Paper only: section 8 does not change.
The book is not permitted until gate I5 changes the envelope.

**Definitions.**
- A policy is one put credit spread (control 6f). Its largest loss L = (width - credit) x 100 x contracts.
- SL = the sum of L over all open spreads of all lines: the loss of the book when all lines lose together.
- Own equity E = cash - the cost to close of the open spreads (the 6f mark) - all money owed to another person.
  The cash already holds the credits received. E is marked each day, so open losses count, and deposits and
  withdrawals are taken out of its changes. Money owed (a loan, margin debt, money of a third person, and money of
  the other one of the two persons) is a liability. It is never capital.
- Capital ratio R = E / SL.

**1. Capital for one full-loss cycle.**
- A 34-year sample cannot give a 1-in-200 loss. The capital comes from the named scenarios: in 12 of 13 SPY events of
  X1, a spread at K/S 0.95 took its full loss, and all equity lines fell together (X2). So the capital for one cycle
  is SL. A year can lose more than SL: the book writes again after a loss (2008 in the design: 1.5 x SL).
- No diversification credit between equity lines (index, sectors, single companies). No credit for TLT, GLD or
  other lines until the variance margin of the line is measured and a gate of the Head of Quality and Risk accepts
  it (GLD fell more than SPY in 2026-11). A line can prove its margin in two ways, and both can count: (a) a local
  run that the gate reproduces itself, with the method and the result on main in words (the way for an index under
  the Cboe terms, for example GVZ for gold; the longer history); (b) the implied volatility of the line's own
  options, from our own calculation on broker prices (no Cboe terms; history from 2024-02 only; aggregates only,
  point 6). A margin alone does not give credit: the gate also reads how the line moved in the crashes (X2), and it
  sets the credit.
- Liquidity: cash (not buying power) is at least SL plus the assignment cash (strike x 100 x contracts) of the
  largest short leg, or of all short legs with the price within 1% of their strike if that is more. The test holds
  each day and at the Friday close. A failed liquidity test is a BREACH: no new spread, an ALERT, and a person
  decides.
- Risk outside SL is held by the stops of 6f, not by capital: an assignment, a one-leg fill, a quote that is
  missing or older than 15 seconds (marked at the width), a halt. A broker failure is an owner risk: all cash is at
  one broker. It is named before any real money.

**2. Risk appetite (at the design capital of 200,000 USD).**
- A = 10%: SL is at most 10% of E at all times (20,000 USD at the design capital). No new spread when SL after it
  would be above A x E. After a loss the book shrinks with no person in the loop.
- The stops of control 4 (2% a day, 10% of the sleeve from its peak) stay in force for the book until gate I5 sets
  values for the book. A drawdown stop of 15% of E (1.5 x A) is the value that I5 must justify against them. Neither
  stop makes the worst year a limit: a loss can be larger than any number of the design.
- Rule not to write: no spread when the natural credit is below 3 x the parallel model error of the credit (I1 6.3).
- Stop of a line: 2 spreads of the line that each lose the full L in 60 days stop new spreads of that line until a
  gate (a convention).
- Line limits, as shares of the loss budget A x E: index lines together at most 50% (SPY 40%, QQQ 10%); sectors 20%
  (each 4%); single companies 20% (each 2%, no expiry across an earnings date); TLT 5%; GLD 5%; oil 0%. A name whose
  L is above its limit (for example 2% of 20,000 = 400 USD) cannot enter. A line enters only after the data gate of I1
  section 5 passes on 5 separate days in one month (one morning of an indicative feed is not enough).
- An R floor below which the book stops: the owner sets it before I5.

**3. Facts for the owner (I1 7.1; model prices on 34 years of real SPY closes; one history, not a forecast).**
- At A = 10% with SPY only, at 100% of the budget (15 spreads), the expected result is 5.0% of capital a year. It is
  the excess over the yield of the cash that the book holds. With cash at 4.1% the total is about 9%; the cash yield
  of the paper account is not confirmed. The model-error band is +-2.5% of capital, half of the result. The worst
  year of the sample (2008) was -14.8%. The ratio of result to worst year is about 1 : 3 at every A.
- The 5.0% and the 15 spreads are for SPY only. No other line is measured. With the line limits and the 3 lines that
  pass the data gate today (SPY, QQQ, GLD: at most 55% of the budget), the result is smaller.
- Borrowed money: its interest is a cost, and the debt stays whole when the book loses. A book of borrowed money that
  has its worst year loses 14.8% of the lender's money (or more: -14.8% is not a limit), and the borrower repays it
  from other funds. So the appetite applies to own equity only.

**4. Reserving standard (marked each day by code).**
- Unearned premium UPR = credit x remaining variance time / total variance time.
- Claim reserve = cost to close (short ask - long bid; the width when a quote is missing or stale) - UPR, at least 0.
- The reserved liability of a spread is UPR + claim reserve = the larger of UPR and the cost to close. R and the
  drawdown stop use E as defined above (the cost to close). The daily report shows both.
- Report each day: premium written and earned, claims, loss ratio, expense ratio, combined ratio, SL, E, R, the
  liquidity test and the stops. Each week in the scorecard of G3.

**5. The five insurer functions.**
- Independent check: the daily report by code (PASS or BREACH) and the weekly sample of the Head of Quality and Risk.
- Single-risk limit: the line limits above and 1 contract for each spread until I5.
- Reinsurance: every short put has its long put (6f). No naked short option.
- Solvency report: E, R and the liquidity test each day; a BREACH when one fails.
- Run-off plan: at a stop, no new spread; each open spread closes by 6f (at most 45 days). No person is needed for
  the run-off; a person acts on an assignment or a one-leg state (6f).

**6. Which numbers may be public.**
- Model results in which a third-party series is one input may be in the public repo only as aggregates over a
  month or longer (premiums, claims, results, SL). A daily model value by date is not public: it can be inverted to
  the input series.
- Values of the VIX, of another Cboe index or of a quote feed, and simple transforms of them, stay in a local run
  until the source gives consent (section "Cboe files" of `docs/DATA-SOURCES.md`).
- Numbers of the paper account (premiums, claims, E, R from the broker) follow control 7: they stay local, or in
  the private store as our own derived fields only.

**7. Answers to the questions of I1 section 10.** (1) A is on SL, the loss of one cycle; a year can be 1.5 x SL. (2)
The first policy keeps the 6f cash rule. After I5 the book uses the liquidity rule of point 1. An index option (XSP,
cash settled, European) needs a change of 6a through a gate, and the broker does not confirm index options today. (3)
A = 10%. (4) The data gate, on 5 days. (5) As point 2. (6) I4 measures the model error of the spread (both legs on
the same day), not of one strike. Until then the parallel band applies. (7) As point 2. (8) The main driver of the
early exercise of a put is the interest on the strike, not the dividend; a dividend makes it less likely before the
ex-date. The extrinsic close of 6f acts first (the distance close was removed on 2026-12-22). A call spread
needs its own review.
