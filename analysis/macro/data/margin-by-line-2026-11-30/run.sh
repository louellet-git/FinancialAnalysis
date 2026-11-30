#!/bin/sh
# X4: the margin by line. Usage: run.sh STORE REPO OUTDIR
# Reads the local cache (each person's own copy of the offered Cboe files and the store bars). Writes OUTDIR/line_monthly.csv (NOT to be committed: it holds index values) and OUTDIR/margin_by_line.csv (aggregates).
set -e
S=$1; R=$2; O=$3; H=$(dirname "$0"); mkdir -p "$O/spx"
sh "$R/analysis/macro/data/variance-margin-2026-11-30/run.sh" "$S" "$R" "$O/spx" > /dev/null
echo "line,implied_index,fund,first_month,last_month,months,share_implied_above_rv,mean_diff_pts,median_diff_pts,p05_diff_pts,min_diff_pts,min_month,mean_diff_var,share_loss_over_2x_median,common_months_with_spx,corr_diff_with_spx,spx_worst_months,share_of_spx_worst_also_line_worst,line_median_diff_in_spx_worst,share_line_rich_in_spx_worst" > "$O/margin_by_line.csv"
echo "line,month,start,implied_start,rv_21d,diff_pts" > "$O/line_monthly.csv"
yahoo(){ awk -F, 'NR>1 && $5!=""{print substr($1,1,10)","$5}' "$1"; }
cboe(){ awk -F, 'NR>1{d=$1; if(d ~ /\//){split(d,a,"/"); d=a[3]"-"a[1]"-"a[2]} print d","$NF}' "$1"; }
fund(){ # $1 symbol: Yahoo bars if present, then the Nasdaq or Tiingo prices.json after the last Yahoo date
  : > "$O/$1.csv"; [ -f "$S/trading/$1_1d.csv" ] && yahoo "$S/trading/$1_1d.csv" > "$O/$1.csv"
  last=$(tail -1 "$O/$1.csv" | cut -d, -f1); [ -n "$last" ] || last=0000
  [ -f "$S/$1/prices.json" ] && jq -r --arg l "$last" '.[]|select(.date>$l)|"\(.date),\(.close)"' "$S/$1/prices.json" >> "$O/$1.csv"; true; }
line(){ # name index_file index_kind fund index_name
  [ -f "$2" ] || { echo "skip $1: no index file" >&2; return 0; }
  $3 "$2" > "$O/$1_iv.csv"; fund "$4"
  [ -s "$O/$4.csv" ] || { echo "skip $1: no fund prices" >&2; return 0; }
  awk -f "$H/line.awk" -v LINE="$1" -v IMP="$5" -v UND="$4" -v O="$O" "$O/spx/monthly.csv" "$O/$1_iv.csv" "$O/$4.csv"; }
line sp500 "$S/vix/VIX_History.csv" cboe SPY VIX
# RVX, VXTLT, VXXLE, VXSLV and VXGDX are not offered by Cboe (2026-11-30): never fetch them by a built address. GVZ, OVX and VXEEM are offered: local copy only (Cboe terms).
for spec in nasdaq100:VXN:QQQ small:RVX:IWM gold:GVZ:GLD oil:OVX:USO treasury20y:VXTLT:TLT energy:VXXLE:XLE emerging:VXEEM:EEM silver:VXSLV:SLV goldminers:VXGDX:GDX; do
  nm=${spec%%:*}; r=${spec#*:}; ix=${r%%:*}; f=${r#*:}
  if [ -f "$S/vix/${ix}_History.csv" ]; then line "$nm" "$S/vix/${ix}_History.csv" cboe "$f" "$ix"
  elif [ -f "$S/trading/_${ix}_1d.csv" ]; then line "$nm" "$S/trading/_${ix}_1d.csv" yahoo "$f" "$ix (Yahoo)"
  else echo "skip $nm: no $ix file in the store" >&2; fi
done
