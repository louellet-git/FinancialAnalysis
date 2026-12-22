---
id: T-20261202-option-dry-run-cap
title: The dry run of the option sleeve applies the debit cap and the strike search of --send
area: trading
status: done
merged: closed 2026-12-22 (no value now)
owner: louellet-git
head: quant
story: E4.S5
order: 3
created: 2026-12-02
requested_by: louellet-git
acceptance: A dry run of paper-spy-option-b reads the account (GET only) and runs the same strike search as --send (up to 15% above the spot, the debit at most 5% of the sleeve, 6c on each candidate), so that it shows the strike that --send would choose, or "no order"; it differs from --send only by the POST. A test compares the dry run and a mock --send on the same fixture. Required before any change of the option rules (Quality and Risk, 2026-12-02).
---
Found in the option dry run of 2026-12-02: the preview chose a call with a debit of 999 to 1,068 USD, which --send can never send (the cap is about 250 USD).

Closed 2026-12-22 by the Head of Staff, no value now: the code path belongs to the two SPY demo tasks, which end 2026-12-31 and are not renewed. It is
the dry run of the one-call sleeve. Its lesson (a dry run applies the same caps and the same strike search as --send) is in the acceptance of `T-20261222-insurer-order-code`.
