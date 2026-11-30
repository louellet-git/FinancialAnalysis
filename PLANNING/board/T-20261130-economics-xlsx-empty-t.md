---
id: T-20261130-economics-xlsx-empty-t
title: The shared xlsx reader refuses an empty shared string (<t/>)
area: code
status: in-progress
owner: louellet-git
requested_by: louellet-git
head: economics
order: 1
branch: econ/xlsx-empty-t
created: 2026-11-30
acceptance: shared_strings in rust/src/futures/mpt.rs reads `<si><t/></si>` as an empty string, with a test; `fa dcf market --jst <JST R6 file> --r1-only` reads the real file.
---
The first real run of the JST reader (main 008b5d6) stopped with "sharedStrings.xml is damaged". The JST R6 file has
one empty shared string written as `<t/>`. The parser looks for `</t>` after it and does not find it. The SPF and
commodity readers use the same function.
