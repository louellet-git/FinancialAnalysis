# Sources and calculation for "IBM: Grade of the July Watch List Against Q2 and Q3" (2026-11-30)

The releases are exhibit 99.1 of the IBM form 8-K, item 2.02, read from SEC EDGAR (CIK 51143) with the SEC contact of
`sec_contact.toml`. The facts are the SEC company facts in the data store fa-data 2d4619d (`IBM/company_facts.json.gz`).

## 1. The releases

| Filing | Date | Exhibit | What it gives |
|---|---|---|---|
| 0000051143-26-000004 | 2026-01-28 | `ibm-20260128xex991.htm` | Q4 2025: Software US$9.0B, Consulting US$5.3B, Infrastructure US$5.1B; FY2025 free cash flow US$14.7B |
| 0000051143-26-000036 | 2026-04-22 | `ibm-20260422xex991.htm` | Q1 2026: Software US$7.1B (+11%), Consulting US$5.3B (+4%), Infrastructure US$3.3B (+15%) |
| 0000051143-26-000077 | 2026-07-22 | `ibm-20260722xex991.htm` | Q2 2026: Software US$7.8B (+5%), Consulting US$5.3B (flat), Infrastructure US$3.8B (-7%). "The company continues to expect full-year free cash flow to increase by about $1 billion year-over-year". "now expects full-year constant currency revenue growth in the range of four-to-five percent" |
| 0000051143-26-000093 | 2026-10-21 | `ibm-20261021xex991.htm` | Q3 2026: revenue US$17.1B (+5%, +6% at constant currency); Software US$7.8B (+8%), Consulting US$5.3B (flat), Infrastructure US$3.7B (+4%). Operating (non-GAAP) pre-tax margin 19.3%, up 70 basis points. Free cash flow: Q3 US$3.0B, nine months US$7.8B (2025: US$7.2B). "now expects full-year free cash flow to increase by more than $1 billion year-over-year". Revenue growth guide kept at 4% to 5% |

The word "deal" for the slipped deals of Q2 is not in the Q2 or the Q3 release. The earnings calls were not read.

## 2. The facts (US$ million)

| Fact | Value | Form, filed |
|---|---:|---|
| Revenue FY2024 | 62,753 | 10-K |
| Revenue 9M 2024 | 45,199 | 10-Q |
| Revenue 9M 2025; FY2025 | 47,849; 67,535 | 10-Q 2025-10-23; 10-K 2026-02-24 |
| Revenue 6M 2026; 9M 2026 | 33,079; 50,182 | 10-Q 2026-07-23; 10-Q 2026-10-22 |
| Operating cash flow 9M 2025; 9M 2026 | 9,153; 11,791 | 10-Q |
| Capital spending 9M 2025; 9M 2026 | 709; 793 | 10-Q |
| RPO 2025-09-30; 2025-12-31; 2026-06-30; 2026-09-30 | 64,000; 71,000; 68,000; 69,000 | 10-Q, 10-K |

## 3. The calculation

- Item 3: (11,791 - 793) / 50,182 = 21.9%; (9,153 - 709) / 47,849 = 17.6%.
- Item 4: trailing revenue to 2026-09-30 = 67,535 + 50,182 - 47,849 = 69,868; 69,000 / 69,868 = 98.8%. To
  2025-09-30 = 62,753 + 47,849 - 45,199 = 65,403; 64,000 / 65,403 = 97.9%. Change of RPO: 69,000 / 64,000 - 1 = 7.8%.
  FY2025 coverage of the report: 71,000 / 67,535 = 105.1%.
- Item 5 (audit of 2026-11-30): from the unrounded millions of the releases, Software +8.05%, Consulting +1.45%,
  Infrastructure +2.66%; nine-month Infrastructure 10,868; FY2025 Infrastructure 15,718; the pin of 14.6 needs Q4
  2026 = 3,732, 27% below Q4 2025. The rounded calculation below differs by under 0.2 points.
- Item 5, nine months 2026 against nine months 2025 (rounded billions) (the 2025 quarters from the growth of each release):
  Software 7.1 + 7.8 + 7.8 = 22.7 against 7.1/1.11 + 7.8/1.05 + 7.8/1.08 = 21.05: +7.9%. Consulting 15.9 against
  5.3/1.04 + 5.3 + 5.3 = 15.70: +1.3%. Infrastructure 10.8 against 3.3/1.15 + 3.8/0.93 + 3.7/1.04 = 10.51: +2.7%.
  FY2025 Infrastructure about 10.51 + 5.1 = 15.6. The pin of US$14.6B needs Q4 2026 = 14.6 - 10.8 = 3.8, which is
  25% below Q4 2025 (5.1).
- Table 2: 67,535 x 1.04 = 70,236 and x 1.05 = 70,912. Q4 for the P50: 70,300 - 50,182 = 20,118; Q4 2025 = 67,535 -
  47,849 = 19,686.
- Consensus: `IBM/estimates/2026-11-19.json` of the store (Nasdaq site): FY2026 average 70,567 (23 analysts, low
  70,025, high 70,930).
- Price: US$224.44, the close of 2026-11-20 in the store.
- The July numbers of the ticket (FY2026 revenue P50 US$70.3B, consensus US$71.1B) are not in the repo or the frozen
  report; the audit found no source. They are not on the page.
