#!/bin/sh
# X3: the margin of an option seller (VIX against the realised volatility of SPY). Usage: run.sh STORE REPO OUTDIR
# Reads the local cache (the store bars and a personal copy of the Cboe VIX history at vix/VIX_History.csv); writes OUTDIR/monthly.csv and OUTDIR/variance_margin.csv to a local folder only. Neither file is committed: both are VIX-derived (Cboe terms, owner decision 2026-11-30, no consent).
set -e
S=$1; R=$2; O=$3; mkdir -p "$O"
awk -F, 'NR>1{print substr($1,1,10)","$5}' "$S/trading/SPY_1d.csv" > "$O/spy.csv"
last=$(tail -1 "$O/spy.csv" | cut -d, -f1)
jq -r --arg l "$last" '.[]|select(.date>$l)|"\(.date),\(.close)"' "$S/SPY/prices.json" >> "$O/spy.csv"
awk -F, 'NR>1{split($1,a,"/"); print a[3]"-"a[1]"-"a[2]","$5}' "$S/vix/VIX_History.csv" > "$O/vix.csv"
grep -v '^#' "$R/analysis/macro/calendar/regimes.csv" | awk -F, 'NR>1 && $2=="stress_vix"{print $3","($4==""?"9999-12-31":$4)}' > "$O/stress.csv"
grep -v '^#' "$R/analysis/macro/calendar/catastrophes.csv" | awk -F, 'NR>1 && $3!=""{print $1","$3","$4","$7}' > "$O/events.csv"
awk -f "$(dirname "$0")/margin.awk" -v O="$O" "$O/vix.csv" "$O/stress.csv" "$O/events.csv" "$O/spy.csv"
