# Notes on the records of `a009-weekly-hold-v1`

## 2026-12-22: the data of COP had a scale error in 2017 to 2019 (ruling 5 of Quality and Risk)
COP tagged its diluted shares 1,000 times too small in its filings for 2017 to 2019, so the model gave about US$39,733 a share. In a panel of 1,003
names, COP was rank 1 by P50 over price on 165 of its 319 dates and in the top fifth on 196 (2019-02-22 to 2022-02-11). The rule refuses
a share count outside 0.01 to 100 times, but the help text of the command says that the share-count guard is not in the backtest. So COP can be in the
recorded runs (not looked at).
The recorded results stay as they are: they are what ran. A run with the corrected data is a new variant and counts in the family. It needs a hypothesis
file and the gate of Quality and Risk.
