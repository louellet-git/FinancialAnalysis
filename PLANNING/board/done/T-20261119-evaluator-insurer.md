---
id: T-20261119-evaluator-insurer
title: Build the value model for insurers
area: engine
status: done
merged: PR 651
owner: louellet-git
head: fundamental
order: 4
story: E3.S1
branch: claude/f-insurer-1223
created: 2026-11-19
acceptance: `fa dcf auto` gives a value range for a company of the template `insurer` from an excess-return model with underwriting and investment drivers, and a point-in-time test on the insurers in the panel reports the coverage of its bands.
---
Sequence: 2 of 5. Start after `T-20261119-evaluator-bank`, because the two models use
the same excess-return base.

Why a separate model: an insurer holds the premiums of its customers as investments. Its
liabilities are operating items, not financing. `fa dcf auto` gives "no model".

Method (first version): excess-return model on book equity, with these drivers as
yearly processes:

- premium growth;
- underwriting margin (1 minus the combined ratio);
- investment yield on the invested assets (tied to the rate path);
- payout ratio; cost of equity.

Data in the repo now: premiums, policy liabilities, investment income, equity, net
income (40 insurers in the panel). Data to check first: losses and expenses that give
the combined ratio; life insurers and property insurers need different drivers.

Test: fixed answers with all shocks off; the point-in-time test for the 40 insurers.

Result 2026-12-23: the code is ready and the point-in-time test ran one time: coverage FAIL (3 of 4 cells) and C5 FAIL
(`analysis/priors/insurer_value_model_result_2026-12-23.md`). The model is a labelled screen, off by default, with no second try on the
same years. One part of the acceptance is not met: the model has no underwriting and investment drivers, because the facts give no one
definition of the combined ratio (`docs/models/insurer-value.md`, Limits).

**Checks, 2026-12-23 (insurer and REIT in one branch, 01a3ef9f):** `fa` 2,312 tests pass, 0 fail, 9 ignored; `mapcheck` 203 pass. The store test `c2_the_set_of_the_store` ran one time on store 385e6c48e: pass (62 tickers, no BLK, no AMP).
