# The company facts can miss most loans of a lender

*Trap:* A lender can give its largest assets with company tags, or hold loans in consolidated securitization trusts. The loan tags
of the company facts then show only a small part. RITM (fiscal year 2025) gives its loans and most of its balance sheet lines with
company tags. STWD (fiscal years 2013 to 2021) has loan tags below 25% of its total assets; its trusts are most of the assets.

*What to do:* Do not read a small loan tag as "no loans". For a rule on a share of loans, test it on past years also, and name
the years that it misses.

*Evidence:* `mapcheck filing RITM` (company tags `nrz_*` on the balance sheet); `mapcheck::checks::is_lender`;
`analysis/priors/lender_refusal_design_2026-12-23.md`.
