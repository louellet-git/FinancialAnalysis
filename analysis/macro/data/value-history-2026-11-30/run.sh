#!/bin/sh
# M4: the high-minus-low spread of the Kenneth French portfolios (CF/P, E/P, BE/ME), by window, regime and drawdown.
# Usage: run.sh FRENCHDIR REPO OUTDIR. FRENCHDIR holds Portfolios_Formed_on_CF-P.csv, _E-P.csv and _BE-ME.csv (unzipped CSV files of
# https://mba.tuck.dartmouth.edu/pages/faculty/ken.french/data_library.html). Writes OUTDIR/spread.csv.
set -e
F=$1; R=$2; O=$3; H=$(dirname "$0"); mkdir -p "$O"
grep -v '^#' "$R/analysis/macro/calendar/regimes.csv" > "$O/regimes.csv"
grep -v '^#' "$R/analysis/macro/calendar/catastrophes.csv" > "$O/catastrophes.csv"
echo "file,weight_section,group,first,last,months,ann_mean_pct,t_stat,share_years_positive,max_dd_pct,dd_peak,dd_trough,dd_months_to_recover,legs" > "$O/spread.csv"
for f in CF-P E-P BE-ME; do
  for sec in "Value Weight Returns -- Monthly" "Equal Weight Returns -- Monthly"; do
    awk -f "$H/spread.awk" -v NAME=$f -v SECTION="$sec" -v LO=3 -v HI=5 "$O/regimes.csv" "$O/catastrophes.csv" "$F/Portfolios_Formed_on_$f.csv" | sed 's/$/,Hi30-Lo30/' >> "$O/spread.csv"
    awk -f "$H/spread.awk" -v NAME=$f -v SECTION="$sec" -v LO=11 -v HI=20 "$O/regimes.csv" "$O/catastrophes.csv" "$F/Portfolios_Formed_on_$f.csv" | sed 's/$/,Hi10-Lo10/' >> "$O/spread.csv"
  done
done
