---
id: T-20261025-v3-reproducibility-drift
title: Resolve IBM v3 reproducibility drift
area: ticker:IBM
status: done
merged: with the Rust version of `fa dcf scenarios` (on main before PR 499)
owner: louellet-git
head: fundamental
order: 12
story: E3.S4
branch:
created: 2026-10-25
acceptance: analysis.IBM.dcf_scenarios prints the signed-off $37/$141/$232 again, or its output carries a reproduces-as-of note.
---
`docs/HIDDEN-ASSUMPTIONS.md` #24: `dcf_scenarios` calculates margins from the re-imported store and now prints $43/$149/$243. Pin the v3 inputs as constants, or add a note to the output.
Also: `analysis/IBM/dcf_scenarios.py` line 46 reads `raw_extras["us-gaap/InterestIncomeOther"]`. This tag is an alias of the standard variable `interest_income`, thus it is not in `raw_extras` and the script gets 0. Use `p.interest_income` when the v3 inputs are pinned.

**Closed 2026-12-23 by the Head of Fundamental Research.** The Python script is deleted, and the version 3 inputs are pinned in `rust/src/dcf/scenarios.rs` (`ibm_v3`; trap 132). `fa dcf scenarios IBM` on store 385e6c48e prints P50 37.00 / 141.54 / 231.80 (bear / base / bull);
the signed-off record is $37 / $141 / $232. The store does not change these inputs.
