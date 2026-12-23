# A filer can tag a value 1,000 or 1,000,000 times too large or too small

*Trap:* the SEC company facts hold what the filer tagged. A value can be 1,000 times its true size (WAT, diluted
shares 98,204,000,000 in the 10-Q filed 2026-08-11; BWXT, operating lease liabilities 44.221B) or 1/1000 of it
(a count in thousands with no scale). The tag and the period are correct, thus a test of the mapping does not see it.
The latest filing wins the selection: a wrong comparative in a later filing replaces a good older value.

*What to do:* `rust/mapcheck/src/scale.rs` judges the share counts and the parts of the `[[within]]` rules before the
selection. It uses only the facts of the same filing and of earlier filings (no look-ahead). A flagged value is
divided only when the cover count of the same filing agrees; else it is removed. `mapcheck <T> --detail` gives the
finding `scale_error`.

Limits:
- One source of evidence is not enough, and earlier filings alone are not enough: the older value can be the wrong
  one (LAMR). Thus some wrong values stay (BRK-B 2009 to 2012 in a later filing; a filing whose cover count has
  its own scale error, INOD 10-Q filed 2018-05-15).
- Other money values are not judged (only the parts of a `[[within]]` rule that are above their total), and a value
  from the 10-K files (`supplement.rs`) is not judged. The `dei` cover count that `fa` reads directly is not judged.
- A count of partnership units can be the count of a minority of a subsidiary (REG). The mapper still gives it as
  `shares_basic` for a period with no common-share tag.

*Evidence:* the tests in `rust/mapcheck/src/scale.rs`; `mapcheck WAT --detail`, `mapcheck BWXT --detail`.

*Effect:* COP (2017 to 2019) had P50 US$39,733 a share on 196 past dates, rank 1 by value over price on 165 of them. A rank by value puts such an error first,
so look at the top names of each backtest by hand.

*Fiscal-year label:* `Period::fy()` uses the newest 9 annual filings of the facts that it gets, so the label of one period can differ between a point-in-time copy and
the copy of today. No code joins rows of two store copies by `fiscal_year`; a join across copies uses `period_end`. (Checked 2026-12-22: `fa backtest` and the
report page use the label, each inside one store file.)

*Sample:* 40 rescaled values were read (seed 20261222; the rows are in `PLANNING/board/done/T-20261121-share-count-scale-guard.md`): 40 scale errors, no right number changed. 0 of the 30
rows in the two weaker groups leaves a false rate of up to about 10% possible, and 18 rows rest on a reference that is partly the same input. Before a rescaled value goes into a
published number, check that company by hand (Quality and Risk, 2026-12-22).
