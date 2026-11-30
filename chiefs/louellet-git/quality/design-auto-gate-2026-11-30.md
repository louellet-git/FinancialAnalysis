# The Automatic Gate for Paper Algo Trading

*How a paper order task can go to `--send` with no gate cycle for each task, and what a person still checks.*

Owner word (2026-11-30, about 13:45 UTC, relayed by the Head of Staff): "Quality and risk needs to create an automated
model of some kind to expedite its allowance of algo trading. It should verify the code being deployed fine but it
can't gate every trade where continuity is prized". Paper only: section 8 "No live order" does not change.

**The answer.** The order code is verified one time, by the normal code gate. After that, an order task that is
inside one committed envelope is admitted by code, at each run and in each test run. A breach stops the run and
blocks the next start until a person clears it. The Head of Quality and Risk samples the record each week.

**Table 1: The five parts.** See the column "Who acts": a person acts only on a breach or on a change of the envelope.

| Part | What it is | Who acts |
|---|---|---|
| 1. The envelope | `trading/algo/envelope.toml`: the limits of section 8 as data. Paper host only; symbols (SPY); order types (limit, day); size (1 share, 1 contract); caps (10 orders a day for each sleeve, 5% of the sleeve for one order, one open option position); stops (2% a day, 10% of the sleeve); the option rules of control 6 (a to e: long call or put only, debit x 100 inside the cash, quote age, spread and open interest, expiry 7 to 45 days); a time window (latest 15:30 New York); the longest task life (92 days) | A change of the file: a gate of this head, with the weight of the first order gate |
| 2. The admission | One function `admit(task, envelope)` in the order code. It refuses a task with a field outside the envelope, with a past `end`, or with an `end` more than 92 days after its `owner_word`. It runs (a) at each `fa algo run --send` before any key is read, and (b) in `cargo test`, over each task of `order-tasks.toml`, so the existing CI run refuses a pull request that adds a task outside the envelope. `fa algo admit <file>` prints the same result | Nobody, while it passes |
| 3. The run-time checks | Controls 3 to 6 in each loop (they exist, each with a test). New: the envelope is read once at the start and every limit comes from it, not from a second constant; a test shows that the code refuses to start when a limit of the envelope and of the code differ | Nobody: a breach stops the run (tested) |
| 4. The daily report | `fa algo report --date D`, at the end of each firing: the orders, fills, refusals and errors of the day from the broker (GET only), against the envelope and the stops; one line PASS or BREACH. On BREACH, the firing ends with BREACH in its last message (the scheduled task is set to send a push notice to the owner), and the next start refuses until a file `trading/algo/CLEARED-<date>` is on main | A person, on BREACH only |
| 5. My role | Each week: a sample of 3 reports and their journal lines, the envelope, and the admission tests. No gate inside the envelope | This head, weekly |

**Changes to the frame of the Head of Staff, and why.**
- No new CI step. `CLAUDE.md` says that the workflow does not change (the owner pays for the runs). The admission
  runs inside `cargo test`, which CI already runs, and inside the order code itself, so a task cannot be sent
  without it even if CI does not run.
- The pause on a breach is a refusal at the next start (a rule in code), not a call to pause the scheduled task:
  a firing cannot change a scheduled task or message a session. The push notice of the scheduled task carries
  the BREACH line to the owner.
- No log goes to a file or to the data store (it is public). The report reads the broker records each day; the
  transcript of the firing keeps the lines.

**Step B (1 long SPY option).** It is inside the first envelope (control 6, a to e). Its order code is new, so it
gets one normal code gate (the code that is deployed). After that, its task is admitted by part 2, with no gate
cycle. I do not add a rule of "clean paper days": the envelope already bounds the loss of one order (the debit x 100,
inside 5% of the sleeve and inside the cash), and a count of clean days needs a private log, which does not exist
while the store is public.

**What does not change.** Paper account only, the host fixed in the code, no secret in a file or a log, the
permission system, the scheduled-firing guard, KILL and the fast stop.

**Size.** My part: this page, the envelope file, the text of sections 5 and 8, one code gate of the admission and
the report (about 20 to 30 USD). Quant Research builds parts 2 to 4 (its estimate).
