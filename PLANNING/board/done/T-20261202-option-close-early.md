---
id: T-20261202-option-close-early
title: Two machine controls for the close of a long option (close window one trading day earlier; a separate close-only firing)
area: trading
status: done
merged: PR 441
owner: louellet-git
head: quant
branch: claude/quant-option-close-early
story: E4.S5
order: 1
created: 2026-12-02
requested_by: louellet-git
acceptance: (1) The program close of 6 e starts at 14:30 (30 minutes before the deadline; on an early close, before its deadline) of the trading day before the last trading day before the expiry, and goes on to the expiry; the report of a date has a BREACH line when the sleeve holds a call of ours at the end of a day on which its close window was open. (2) A close-only mode of the run (no opening order, ever) that a separate firing runs: it reads the sleeve, prints "no option held" and ends when the sleeve holds none, and otherwise runs the gated program close of 6 e; two processes of the sleeve in two containers cannot send two closes (a deterministic client id of the first close of a day, and no new close while an order of the sleeve is open). Tests with fixed answers for both. Gate of Quality and Risk before the merge. Needed before the first expiry of the option sleeve (about 2026-12-21).
---
Request of the Head of Staff, 2026-12-02 (Quality and Risk agreed that the build can start: it only adds safety). Reason: a missed close costs no money on paper, but the broker would exercise the call, and 100 SPY shares in the shared account break the sleeves spy-a and dcf-stocks. The text of control 6 e in docs/QUALITY-STANDARDS.md stays as written (only Quality and Risk changes it); `fa algo close` stays a close by a person.

Done 2026-12-03: PR 441 (0eaf825), gate of Quality and Risk PASS-WITH-NOTES (the notes fixed in ca22d2b). Smoke test: the close-only firing (trig_01MBQqMbJtkJSJUKZrciusrB) ran on 2026-12-03 at 11:35 New York on main 8b41b23: "close-only: the sleeve spy-opt-b holds no option", exit 0, no order request.
Not the first clean run of control 6 e (no option held; section 8, PR 463). The first clean run needs a held call, CLOSE FILLED before the deadline, no BREACH, no error exit and a RISK PASS.
