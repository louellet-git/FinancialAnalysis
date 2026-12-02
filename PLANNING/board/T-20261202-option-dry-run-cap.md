---
id: T-20261202-option-dry-run-cap
title: The dry run of the option sleeve applies the debit cap and the strike search of --send
area: trading
status: backlog
owner: louellet-git
head: quant
story: E4.S5
order: 3
created: 2026-12-02
requested_by: louellet-git
acceptance: A dry run of paper-spy-option-b reads the account (GET only) and runs the same strike search as --send (up to 15% above the spot, the debit at most 5% of the sleeve, 6c on each candidate), so that it shows the strike that --send would choose, or "no order"; it differs from --send only by the POST. A test compares the dry run and a mock --send on the same fixture. Required before any change of the option rules (Quality and Risk, 2026-12-02).
---
Found in the option dry run of 2026-12-02: the preview chose a call with a debit of 999 to 1,068 USD, which --send can never send (the cap is about 250 USD).
