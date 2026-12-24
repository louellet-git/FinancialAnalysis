#!/usr/bin/env bash
# run.sh: base, truncation, poison and control runs. One copy of the cache at a time.
cd /tmp/claude-0/s/367069581661/scratchpad/prempit
W=/home/user/wt-prem; C=/home/user/pit-cache
run() { # name D cache
  $W/rust/target/release/fa dcf premium-series --tickers-file $W/rust/mapcheck/universe/sp500.txt --start $(date -d "$2 - 7 day" +%F) --end $2 --cache $3 --table $W/trading/hypotheses/data/process_priors_cut2016.toml --rules base_roll=1 --bridge --out $1.csv --solution-out $1-sol.csv > $1.log 2>&1; echo "$1 rc $?"
}
for D in 2020-03-20 2022-06-17 2025-04-04; do
  [ $D != 2025-04-04 ] || run base_$D $D /home/user/fa-data-2b
  tail -1 base_$D.csv | grep -qxFf - series.csv && echo "base $D = row of series.csv" || echo "base $D DIFFERS from series.csv"
  for M in trunc poison; do
    bash make_cache.sh $M $D $C 2>&1 | tail -2; run ${M}_$D $D $C
    cmp base_$D.csv ${M}_$D.csv && echo "$M $D csv IDENTICAL"; cmp base_$D-sol.csv ${M}_$D-sol.csv && echo "$M $D solution IDENTICAL"
  done
done
bash make_cache.sh poison 2025-04-03 $C 2>&1 | tail -1; run control_2025-04-04 2025-04-04 $C
cmp base_2025-04-04.csv control_2025-04-04.csv && echo "control IDENTICAL (the test is empty)"; diff base_2025-04-04.csv control_2025-04-04.csv
rm -rf $C; git -C /home/user/fa-data-2b status -s | head -3; echo done
