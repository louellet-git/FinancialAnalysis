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

Result (2026-11-30, after the gate REVISE): rule in mapcheck (`current_debt_inside_short_line`): DebtCurrent wins when
reported (unchanged); equal values merge (unchanged); else the short-term line S contains the current long-term tag C
only when all hold: same accession, S >= C, the tie-out long_term_debt_total - long_term_debt = C (rounding 1M), and the
filer shows the two tags with the same value in some filing (IBM: 6.424B in the 10-K of 2025); then the containing line
S counts. Else they are added. A 1% value window was rejected: it merged separate utility lines (AEE, ATO, D, ETR).
Changes against main: 30 total_debt periods of 6 filers (IBM 21, DOV 3, DOW 1, ELV 2, GEHC 1, HWM 5). S&P 500 latest
period: 2 tickers move (IBM +4.2% of P50; GEHC 0.0%). IBM 2026-09-30 debt 63.82B (7.013 + 56.804). Panel unchanged
(82/419/0). Item 2: `fa verdict --rf-date` continues without the CPI lines when BLS refuses.
