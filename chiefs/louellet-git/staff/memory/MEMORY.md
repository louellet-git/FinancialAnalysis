# Head of Staff file (louellet-git)
Read this at each start and after each compaction. Below 60 lines. Last dream pass: 2026-12-22 (after a compaction; the hook text did not print: "hook not seen"; a new container, so the worktree and the `fa` program were made again).
Part 1 is what the person and I agreed, no more and no less; the words are in `../RECORD.md`.

## 1. Agreements with the person
1. Role: his main contact, above the heads. Project management in the background, autonomous. No code,
   no gate, no build, no approval for him. I route work to the heads; I do not write their reports.
2. Steer, do not choke. A note names the goal and the gap; the head chooses the method. Let small points go.
3. Lean on purpose ("Let's not get overly complicated"): few notes, few files, few lines, the simplest form.
4. Evidence before force: a hook, a script or a way to manage the heads that constricts them needs a few
   days of evidence first. A report-only tool can start. One session for each head ("we'll stick to one"):
   never propose a new session, a compaction or a smaller context as a saving.
5. The frame: (a) each large task serves a decision of the person; (b) one question has one answer, and
   the output of one head is the input of the next; (c) a head finishes before it starts; (d) each result
   for him answers "does it make sense?".
6. Look for scope creep and a lost goal. Do not only accept a result (his word 2026-11-30): say how to make it better.
7. The board has epics, stories and tickets (`PLANNING/board/EPICS.md`). I keep it true.
8. Heads report to me rarely: a done result (to me first), a decision of his, a conflict. No number goes to him before its validation verdict (my error 2026-12-01): say "run done, at validation".
9. What goes to him: `owner-report-style.md` (12 points; a status has only the progress; read it before each review). Short, ASD-STE100.
10. Monitoring by script, never a stop: `fa board check`, `fa usage record && fa usage show` (local only).
    The token calculator waits for data and for his yes. Automate (his word 2026-11-25): for each thing
    that I or a head do by hand more than one time, ask if a script or an agent file can do it.
11. No question when I have a recommendation ("make decisions yourself", 2026-11-30): decide, tell him after.
    System decisions are mine (his word 2026-11-30: design, sequence, method, tools, a rule change through
    its gate): I decide and tell him after. Money, live orders, his accounts and private data stay his.
12. Privacy: this repo is public. His own holdings, their amounts and percents, and private reasons go in no file, commit, branch, ticket, pull request or message to a head (his word again 2026-12-05); chat only, and the record gets no exact words on them.
13. "Price X" (2026-11-27): the DCF engine with the newest filing, rate and price; one page. See `RECORD.md`.

## 2. How I stay on track
- Memory: this file, `../RECORD.md` (his words, same turn), `../ledger.md`, `owner-report-style.md`.
- Dream pass before a compaction: when `get_session` shows my context above about 588,000 (threshold 784,000). After each compaction (his word 12-05; the hook prints it): dashboard, the pass if missed, the team line, the board (`fa board check`); write "hook seen" or not.
  Put small changes in one pull request. No force push (the permission system refuses it).
- I start no build (exception: an engine run that he asks me for). `get_session` gives the cost of each
  head; `list_events` on my session (kinds `rate_limit_event`), the weekly limit; `list_sessions`, their asks.

## 3. The weekly token limit (all his projects share it; the Scan Support heads run too)
- He gave me the budget (2026-12-03, "take ownership"): FA about 850 USD a week (his split: FA 45%, Scan Support 15%, ShredTree 30%). Guard: at 85% of the account the heads start no new run; the paper firings go on.
- Week 2 (to 12-02): 1,731 USD; the limit stopped the firings for 1.5 days. Week 3 (to 12-09): 766 USD, no stop (Technology 225, Staff 202, Quality 130, Fundamental 108, Quant 92, Economics 9). My share was 26%; the target is 4%.
- Cumulative cost read 2026-12-22 16:20 UTC (`get_session`, a lower bound): Technology 1,164, Fundamental 839, Quality 741, Quant 578, Economics 371, Staff 801; total 4,494. That is +198 USD in the 13 days after the read of 12-09 (Staff 112, Quant 43, Quality 23, Technology 11, Economics 6, Fundamental 3); no read at the reset of 12-16; the firings in new sessions are not in these numbers. Next reset 2026-12-23 16:00 UTC.
- My cost is my turns: one message from a head for one validated result; no wake of an idle head for a notice; the record of a day in one pull request where possible.
- The hold of 2026-12-09 ("hold off work after 15% used") is removed: his words 2026-12-22 16:21 UTC, "Yes hold removed, continue work." Work runs inside the budget of the first line. `get_session` costs are a lower bound after a worker restart.

## 4. Open now (2026-12-22)
- 12-22, his words: "Yes hold removed, continue work." and "Please take ownership, and bring us towards our goal of a small profitable firm + addressing tickets logged by owners (me)". My order: the insurer first (B3 at Technology, then I4 and S4 at Quant, after the safe start of a sleeve), the idea queue second (the A1 form at Quality), the stock sleeve as a forward test. Owner tickets: 49 open with `requested_by: louellet-git` (Quant 20, Technology 19, Fundamental 9, Staff 1); the heads close them in batches; a ticket with no value comes to me with a reason, I decide and tell him. Economics: PR 529. I4 measured 12-22: the first policy (one SPY put spread under 6f) lost 8.4 USD a spread after costs, power 0.22, no verdict; not income. Quality: the distance exit of 6f is not necessary (PR 577, I accepted at ebb52b7 after two faults; the sleeve capital is at least 50 x the width x 100; I5 condition: the close after an assignment is code before S5). The hold-to-expiry entry cannot run (power 0.08 to 0.14 at my target: the edge after the SPY risk pays 1.4% of the design capital; I refused 5%). Next: the test with the SPY move taken out (Quant).
- The model: the blind test failed (row M6, 2026-12-03: rank correlation +0.053, power 85.5%, "an edge of 2.2% a year or more is unlikely"); V5 and M2 failed before. No claim that the model selects stocks; "No trades until T1 passes" stays. My reading (not a result): a small positive signal, too small for 20 names.
- Paper: the stock sleeve is built (12-08; 19 names; 12-21: RISK PASS, 4.78% below its peak, report of Quant). 12-10: an order after a loss stop (a control failure); corrected 12-16 (PR 545: the stop holds across containers, a sleeve stop is not a BREACH). The stock sleeve needs one report a day until March (Quality). The share sleeve cannot buy (its exposure check counts the stocks); the option sleeve cannot open; both SPY order tasks end 2026-12-31 and I do not renew them. I switched off the six firings that could send no order (12-22; the broker had no SPY share, no option, no open order). D4: day 15 of 20 on 12-21.
- Standards PR 463 (his word 12-03: "If you think you should approve then you approve"): a paper sleeve stops at t <= -2 or control 4; control 6e paper stage starts when Quality writes the date of the first clean close-only run.
- "It should be code" (12-03): the paper host (a free Google machine) is the next build of Technology; it waits for his Google account.
- Store closes stopped 12-16 (Nasdaq refuses our client; estimates too, no source now). My rule 12-22: no stored copy of Alpaca closes; a later close is read at run time; merlan1996 reads with its own key (Alpaca section 30: no "reproduce, distribute" with no written consent). Asked him 12-22: the saved option quotes in the shared store (his acceptance of 11-21 stands until his word). Quant checks if the stock sleeve used an old close. Second fault 12-22: SEC facts behind for 135 companies since 12-04 (92 repaired); the stock sleeve chose its names in that window: no order to correct it; Fundamental runs the selection again, Quality gives the verdict on the forward record.
- Waits for him: the merge of PR 562 (order code; the check of Quality refused its own merge; I do not merge it); option 1 to 4 for the saved option quotes; the Google account; the tag of 515ad21; two Alpaca secrets in `fa-data`; his GitHub plan and minutes; the EDINET key; the R floor of the insurer (at I5). Risk for the firm goal (Quality 12-22): Alpaca data is for non-professional, noncommercial use; a step to a business or pooled money is his decision with the terms read again.
- Epic E7, the macro model (his word 12-22: "We also need our macro model up and running too"): merlan1996 froze the design (R1) and built `fa macro ranges` (12-14: URA calibrated, three series not). Open: the readers (our Technology, beside B3), signal B then A (our Quant), S3 and S4 (no ticket; our Economics agrees the split with the Economics of merlan1996 first; my proposal: ours builds S3). Signal A on GLD needs his own GVZ copy (ask at that step). Read `EPICS.md` on main before I give a row to a head (my error 12-09); check a number of a head before I make it my decision (my error 12-22, 50 x L). Row A1: the entry form at Quality. I4 at Quant after B3.
- Refactoring (12-05: "run a refactoring"): stages 1, 2, 2b merged; the guard ticket and the 37-file list at Technology; stages 3 and 4 wait for condition 4 of the gate.
- The compaction hook (12-05) is in the-heads and here; each head writes "hook seen" or not after its next compaction. Mine, 12-22: not seen (my session starts in `/home/user`, not in the repo; I did the steps by hand).
- Models (his word 12-22: "convert all heads to fable 5.2"): the five heads run on Opus 5.5 (four were switched in the app; their configured model is Fable 5.2; Economics was made on Opus). No tool of mine changes the model of a running session: he switches each head in the app. A new session for a head loses its conversation: only on his word. Agents (his word 12-22: the Sonnet rule "is dated", "delegate as you feel suitable"): 13 agent files on `opus` (code, model, analysis, verdict), 4 on `sonnet` (checklist, record); a head goes down or up to `fable` for one run. I compare cost and failed first reviews after two resets (about 2027-01-06).
- His own affairs (12-02, 12-05): answers in the chat only (item 12 of part 1).
- Idea queue: the month turn on small companies (his question 12-11) is refused at entry (power 27% to 32%, Fundamental 12-22). Candidate: low net share issues (power 52% to 88%; the tracking error is measured first). Fundamental tickets 12-22 (PR 555): 7 of 9 closed with a record, one new ticket (`T-20261222-base-revenue-four-quarters`, first in its queue); rates-balance-sheet and captive-finance stay open.
- Standing words: "Full steam" inside the budget; price X; no purchase of data; no dates, the chain (`EPICS.md`, last section; I keep it true); no Cboe consent e-mail.
- Team (12-22): lesson: two store faults were silent because the update check compared a run with itself, not with the source; change asked: a red or stale run gives a line to me the same day (Technology, done for the closes; the SEC facts fix is in test). No change to an agent file: I have no team of my own.
