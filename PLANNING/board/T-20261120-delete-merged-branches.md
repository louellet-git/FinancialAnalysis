---
id: T-20261120-delete-merged-branches
title: Delete the merged branches of the remote repo
area: planning
status: backlog
owner: louellet-git
head: owner
order: 1
story: E6.S3
branch:
created: 2026-11-20
acceptance: `git branch -r --merged origin/main` lists only `origin/main`, and no branch with work that is not in `main` was deleted.
---
The remote repo has about 48 branches. Most are merged. Delete each branch that is fully in `main`. For a
branch that is not merged, ask its owner before the deletion.

This is necessary before step 2 of `T-20261025-keep-private-frameworks-out-of-the-public-repo` (the
history rewrite of `main`).

State, 2026-11-20 (Head of Technology). The repo deletes a branch after its merge (48 branches became 17). The
git proxy of a cloud session refuses a branch delete (HTTP 403), so this is work for the owner now. On
GitHub, delete these 6 branches; each one is fully in `main` and no head uses it:
`claude/agent-teams`, `claude/bank-utility-study`, `claude/bond-recon`, `claude/dcf-conventions-study`,
`claude/report-rust`, `claude/volatility-study`. GitHub did not delete them because they were merged inside a
different pull request (the batch of 2026-11-20), not through their own pull request.
The 9 branches that are not merged belong to the work of the heads. Keep them.

Do not delete, 2026-12-01 (Head of Staff). Keep the branch `claude/sleeve-v1-eligible-out`. Its head, commit
`515ad217f0a8446a9114e0c63319a539137ec773`, is the list build of the paper sleeve `dcf-sleeve-paper-v1` (the
pinned engine b6109ad plus `--eligible-out`). It is not in `main` and it will not be merged. Quality and Risk
accepted it as the source of the benchmark list. The git proxy of a cloud session refuses a tag push, so the
owner makes the tag: `git fetch origin && git tag sleeve-v1-eligible-515ad21 515ad217f0a8446a9114e0c63319a539137ec773
&& git push origin sleeve-v1-eligible-515ad21`. After the tag exists, the branch can go.
