#!/bin/sh
# usage: run.sh STORE REPO WORKDIR  -> writes REPO/analysis/macro/calendar/crash_lines.csv (rows; header from header.txt)
S="$1"; R="$2"; W="$3"; D="$(dirname "$0")"
"$D/prep.sh" "$S" "$R" "$W" || exit 1
git -C "$R" show origin/main:analysis/macro/calendar/catastrophes.csv > "$W/cat.csv" 2>/dev/null || cp "$R/analysis/macro/calendar/catastrophes.csv" "$W/cat.csv"
awk -v W="$W" -f "$D/lines.awk" "$W/cat.csv" | LC_ALL=C sort -t, -k1,1 -k2,2 -k5,5 > "$W/rows.csv"
{ cat "$D/header.txt"; echo "event_id,window,start,end,line,return_pct,vs_index_pp,basis,source,known_from"; cat "$W/rows.csv"; } > "$R/analysis/macro/calendar/crash_lines.csv"
