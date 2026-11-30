#!/bin/sh
# usage: prep.sh STORE REPO WORKDIR   (one-time; writes derived working files to WORKDIR, not to the repo)
S="$1"; R="$2"; W="$3"; mkdir -p "$W"
# SPY closes: date close (Yahoo file, then Nasdaq file for the days after its last date)
awk -F, 'NR>1{print substr($1,1,10), $5}' "$S/trading/SPY_1d.csv" > "$W/spy.txt"
last=$(tail -1 "$W/spy.txt" | cut -d' ' -f1)
jq -r --arg l "$last" '.[]|select(.date>$l)|"\(.date) \(.close)"' "$S/SPY/prices.json" >> "$W/spy.txt"
# GSW: date, then SVENY01..SVENY30 (percent; NA = none); columns found from the header line
awk -F, '/^Date,/{for(i=1;i<=NF;i++){if($i ~ /^SVENY[0-9][0-9]$/){k=substr($i,6)+0; col[k]=i}} h=1; next} h&&$1~/^[0-9]/{o=$1; for(k=1;k<=30;k++)o=o " " $col[k]; print o}' "$S/rates/gsw_feds200628.csv" > "$W/gsw.txt"
# World Bank monthly
"$(dirname "$0")/wb_extract.sh" "$S/commodity/worldbank/CMO-Historical-Data-Monthly_2026-11-26.xlsx" 2>/dev/null | grep -v '^month' > "$W/wb.csv"
# Nasdaq closes: ticker date close, for the four funds and the members
: > "$W/closes.txt"
for t in GLD UUP QQQ SMH; do jq -r --arg t "$t" '.[]|"\($t) \(.date) \(.close)"' "$S/$t/prices.json" >> "$W/closes.txt"; done
# members: ticker sector (sp500.txt; the sector is the text between "# " and ":")
awk '!/^#/ && NF{t=$1; s=$0; sub(/^[^#]*# */,"",s); sub(/:.*/,"",s); print t "|" s}' "$R/rust/mapcheck/universe/sp500.txt" > "$W/members.txt"
: > "$W/closes_m.txt"
while IFS='|' read -r t sec; do
  f="$S/$t/prices.json"; [ -f "$f" ] || { echo "no file $t" >&2; continue; }
  jq -r --arg t "$t" '.[]|select(.close!=null)|"\($t) \(.date) \(.close)"' "$f" >> "$W/closes_m.txt"
done < "$W/members.txt"
# QQQ Yahoo daily bars (from 1999-03-10): date close
awk -F, 'NR>1{print substr($1,1,10), $5}' "$S/trading/QQQ_1d.csv" > "$W/qqq_y.txt"
