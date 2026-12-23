# Statistics of the premium series for its page. Use: awk -f stats.awk series.csv solution.csv less.csv
# Inputs: the three files of `fa dcf premium-series` (--out, --solution-out, --less-out). Output: text tables.
function days(d,   y, m, dd, a, yy, mm) {  # days from the civil date (for the 7-day gap check)
  y = substr(d, 1, 4) + 0; m = substr(d, 6, 2) + 0; dd = substr(d, 9, 2) + 0
  a = int((14 - m) / 12); yy = y + 4800 - a; mm = m + 12 * a - 3
  return dd + int((153 * mm + 2) / 5) + 365 * yy + int(yy / 4) - int(yy / 100) + int(yy / 400)
}
BEGIN { FS = "," }
FNR == 1 { file++; next }
file == 1 {
  n++; d[n] = $1; s[n] = $6 + 0; nv[n] = $7 + 0; src[n] = $3
  if ($6 == "") empty++
  if (n > 1 && days($1) - days(d[n - 1]) != 7) gaps++
  if ($1 != $2) moved++
  y = substr($1, 1, 4); yn[y]++; ys[y] += $6; ynv[y] += $7
  if (!(y in ymin) || $6 + 0 < ymin[y]) ymin[y] = $6 + 0
  if ($6 + 0 > ymax[y]) ymax[y] = $6 + 0
  if (n > 1 && src[n] != src[n - 1]) sw = sw " " $1 " (" src[n - 1] " to " src[n] ")"
  if ($18 != "") { bn[y]++; for (i = 11; i <= 18; i++) { br[y, i] += $i; if ($1 <= "2026-11-20" && y == 2026) bp[i] += $i } }
}
file == 2 { y = substr($1, 1, 4); if ($6 == "FLAG") { fl++; yf[y]++ }; if ($4 + 0 > mp) mp = $4 + 0; if ($5 + 0 > mc) mc = $5 + 0; sol++ }
file == 3 { a = $3 - $4; if (a < 0) a = -a; b = $3 - $5; if (b < 0) b = -b; if (a > ma) { ma = a; da = $1 }; if (b > mb) { mb = b; db = $1 }; les++ }
END {
  printf "rows %d, first %s, last %s, gaps %d, empty s1 %d, anchor not the Friday %d, solution rows %d, less rows %d\n", n, d[1], d[n], gaps + 0, empty + 0, moved + 0, sol, les
  printf "curve source changes:%s\n", (sw == "" ? " none" : sw)
  for (i = 1; i <= n; i++) { v[i] = s[i]; if (i == 1 || s[i] < lo) { lo = s[i]; dlo = d[i] }; if (s[i] > hi) { hi = s[i]; dhi = d[i] }; if (s[i] < s[n]) below++; if (s[i] > s[n]) above++ }
  # sort a copy (insertion sort; 415 rows)
  for (i = 2; i <= n; i++) { x = v[i]; for (j = i - 1; j >= 1 && v[j] > x; j--) v[j + 1] = v[j]; v[j + 1] = x }
  med = (n % 2) ? v[(n + 1) / 2] : (v[n / 2] + v[n / 2 + 1]) / 2
  printf "last %.2f%% (%s); weeks with a higher value %d of %d (%.1f%%); weeks with a lower value %d\n", 100 * s[n], d[n], above, n, 100 * above / n, below
  printf "low %.2f%% (%s); high %.2f%% (%s); median %.2f%%; lower quartile %.2f%%; upper quartile %.2f%%\n", 100 * lo, dlo, 100 * hi, dhi, 100 * med, 100 * v[int(n / 4) + 1], 100 * v[n - int(n / 4)]
  printf "flagged weeks %d of %d; largest count in one week: equity not positive %d, no convergence %d\n", fl + 0, sol, mp, mc
  printf "largest change of s1 without one name: highest value/price %.3f points (%s), lowest %.3f points (%s)\n", 100 * ma, da, 100 * mb, db
  print "| Year | Weeks | Mean | Low | High | Companies with a value (mean) | Flagged weeks |"
  print "|---|---|---|---|---|---|---|"
  for (y = 2019; y <= 2026; y++) if (y in yn) printf "| %d | %d | %.2f%% | %.2f%% | %.2f%% | %.0f | %d |\n", y, yn[y], 100 * ys[y] / yn[y], 100 * ymin[y], 100 * ymax[y], ynv[y] / yn[y], yf[y] + 0
  print "Bridge, percent of the market value of the list, sums of the weekly parts:"
  print "| Year | Weeks | Change of value | Earnings facts | Time | Rates | Premium | Growth | Residual | No model |"
  print "|---|---|---|---|---|---|---|---|---|---|"
  for (y = 2019; y <= 2026; y++) if (y in bn) printf "| %d | %d | %+.1f | %+.1f | %+.1f | %+.1f | %+.1f | %+.1f | %+.1f | %+.1f |\n", y, bn[y], 100 * br[y, 18], 100 * br[y, 11], 100 * br[y, 12], 100 * br[y, 13], 100 * br[y, 14], 100 * br[y, 15], 100 * br[y, 16], 100 * br[y, 17]
  printf "| 2026 to 11-20 | | %+.1f | %+.1f | %+.1f | %+.1f | %+.1f | %+.1f | %+.1f | %+.1f |\n", 100 * bp[18], 100 * bp[11], 100 * bp[12], 100 * bp[13], 100 * bp[14], 100 * bp[15], 100 * bp[16], 100 * bp[17]
}
