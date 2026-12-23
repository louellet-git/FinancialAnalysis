---
id: T-20261223-state-skip-not-reproducible
title: "fa macro state does not use a premium run that the store cannot repeat"
area: engine
status: done
owner: louellet-git
requested_by: louellet-git
head: economics
order: 1
story: E7.S3
branch: econ/state-skip-not-reproducible
created: 2026-12-23
acceptance: "A run whose meta.json says \"reproducible_from_store\": false is left out in the same way as a run with run-time closes; a test with a fixed answer shows it; the real command on the store gives the same rows as before."
---
Asked by Quality and Risk at the gate of pull request 648. The script of the store (`tools/premium_point.sh`, store commit f7ff8eb40)
writes `"reproducible_from_store":false` in the `meta.json` of a point that used closes read at run time. `fa macro state` reads this mark
as a third sign, after the column `live_closes` and the word `--live-closes` in the command.

merged: 661
