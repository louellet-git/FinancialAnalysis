# With many independent holdings the sum goes to the sum of the means, not of the medians

*Trap:* The model values have a long right tail, so the mean is above the P50. A band for independent holdings that is
built around the sum of the P50 is wrong: in the first run of IVV the sum of the means (0.815) was above that band
(0.604 to 0.788), while the sum of the P50 was 0.652.

*What to do:* Centre an independence limit on the sum of the means. Say that the headline (sum of P50) is not the
median of the fund value under independence.

*Evidence:* `rust/src/dcf/fund_value.rs` (`value`); `analysis/priors/fund_lookthrough_result_2026-12-23.md`.
