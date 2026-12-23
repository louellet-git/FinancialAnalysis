---
id: T-20261202-gone-return-hole
title: "The last return of a company that left: how many company-years of the cuts 2009 to 2013 have no later float, and what a filing gives for them"
area: data
status: done
owner: louellet-git
requested_by: louellet-git
head: technology
order: 2
story: E1.S1
branch: claude/f-gone-1223
created: 2026-12-02
acceptance: "A measurement on a sample of SEC filers of the cut years 2009 to 2013 (the paced SEC client, the `fa universe` cache, no bulk download): the share and the estimated count of company-years whose 1-year or 3-year window ends after the last 10-K of the company, by exit reason (bought: 8-K item 2.01, failed: 8-K item 1.03, delisted: Form 25, deregistered: Form 15, none found), and for each reason what a filing gives (a deal price in an 8-K or a merger proxy DEFM14A, a bankruptcy filing). One page in docs/research. Quality and Risk validates."
---
Decision of the Head of Staff (2026-12-02): with the SEC cover proxy, a company that leaves after its last 10-K has no
later float fact, so its last return (from the last float date to the exit) is not observed. That is the return that the
survivor bias is about. The design can run with two bounds for these returns (M5 base rates); this ticket measures the
size of the hole and what the filings give for it.

Board update 2026-12-05 (Head of Staff): back to `backlog`. A part is merged (PR 427) and its branch is gone; the open parts are in the text above. The head sets `in-progress` with a new branch when work starts again.

Board note 2026-12-23: Fundamental Research does this ticket for Technology (order of the Head of Staff, 2026-12-23).

Done 2026-12-23 (Head of Fundamental Research, lent by Technology): `docs/research/gone-return-hole.md`, section 2026-12-23. The hole is 9.8% of the company-years at 1 year and 26.1% at 3 years (cuts 2009 to 2013). 29 of 29 purchases in a sample give the payment. Quality and Risk: PASS.
