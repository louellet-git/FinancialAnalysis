---
id: T-20261127-current-debt-two-times
title: The quarter balance sheet counts the current debt two times when the two tags differ by a small amount
area: importer
status: done
owner: louellet-git
requested_by: louellet-git
head: technology
story: E3.S6
order: 4
branch: claude/current-debt-two-times
created: 2026-11-27
acceptance: For IBM on the balance sheet of 2026-09-30, `fa dcf auto IBM --cache data/raw --explain` shows total debt of $63.81B (not $70.83B), a test with a fixed answer covers the case, and the count of S&P 500 tickers that the change moves is in the pull request.
merged: pull request 271 (branch claude/current-debt-two-times)
---
Found by the Head of Staff on 2026-11-27, in a price check of IBM for the owner.
The 10-Q of 2026-09-30 has `ShortTermBorrowings` $7.013B and `LongTermDebtAndCapitalLeaseObligationsCurrent`
$7.009B. These are one amount. The rule "same value, counted one time" needs equal values, so the two
values were added: debt $70.83B. The tag `LongTermDebtAndCapitalLeaseObligationsIncludingCurrentMaturities`
gives $63.81B. The effect on IBM is about $7 a share in the automatic model.
Second item, small: `fa verdict IBM --rf-date today` stops with an error when the BLS source refuses the
request (daily limit). The inflation lines are not necessary for the verdict. Make the verdict continue
without them and say so in the output.

Result (2026-11-30, after two gate REVISE cycles): rule in mapcheck (`current_debt_inside_short_line`): DebtCurrent wins
(unchanged); equal values merge (unchanged); else the short-term line S contains the current long-term tag C only when
all hold: S > C; the tie-out long_term_debt_total - long_term_debt = C (1M rounding); the four values in one filing;
S - C at most 1% of S; the filer shows the two tags with one value in a filing within 400 days; no neighbour period
(130 days) with S < C. Then S counts; else they are added. A 1% value window and an unlimited filer proof were
rejected by the gate (they merged separate lines of AEE, ATO, D, ETR, DOW, ELV, HWM).
Changes against main: 9 total_debt periods of 2 filers (DOV 10-Q 2025-03/06/09; IBM 10-K 2024-12 and 10-Q 2025-03 to
2026-09 except 2026-03). S&P 500 latest period: 1 ticker moves (IBM +4.2% of P50). IBM 2026-09-30 debt 63.82B
(7.013 + 56.804). Not caught: IBM 2019 to 2023 and 2026-03. Panel unchanged (82/419/0).
Item 2: `fa verdict --rf-date` continues without the CPI lines when BLS refuses.
