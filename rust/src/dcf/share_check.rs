//! `fa dcf sleeve --share-check`: the share count of the pinned engine of the paper sleeve against the count of the present
//! mapping (ticket `T-20261222-share-fault-follow-up`, part 1).
//!
//! The pinned engine does not have the scale guard (`mapcheck::scale`): a share count 1,000 times too small gives a value
//! a share 1,000 times too large. Its `fa dcf screen --out` writes the count that its model uses (column `shares`); this
//! check reads that file and calculates the present count with the same rule (`auto::share_count`). It changes no target
//! and no value.

use super::auto::{share_count, AutoInputs, Rules};
use super::DcfError;
use std::collections::HashMap;
use std::path::Path;

type R<T> = Result<T, DcfError>;

/// A ratio pinned / present outside this band (both ends are inside) stops the list. The band finds a split on one side
/// only: 2-for-1 gives 2.0 or 0.5, 3-for-2 gives 1.5 or 0.667. The largest true difference of the run of 2026-12-23 was
/// 0.964 (717 candidates).
pub const RATIO_LIMITS: (f64, f64) = (0.8, 1.25);

/// `(ticker, shares)` of each candidate of a screen CSV: the rows of the standard template with a share count (a row with
/// no value has none).
pub fn pinned_counts(text: &str) -> R<Vec<(String, f64)>> {
    let mut lines = text.lines().filter(|l| !l.starts_with('#') && !l.trim().is_empty());
    let header = crate::rates::split_csv_line(lines.next().unwrap_or(""));
    let col = |name: &str| header.iter().position(|h| h == name).ok_or_else(|| DcfError(format!("the pinned file has no column '{name}' (it must be the file of `fa dcf screen --out`)")));
    let (ticker, template, shares) = (col("ticker")?, col("template")?, col("shares")?);
    let mut out = Vec::new();
    for line in lines {
        let f = crate::rates::split_csv_line(line);
        let (Some(t), Some(tpl), Some(s)) = (f.get(ticker), f.get(template), f.get(shares)) else { return Err(DcfError(format!("the pinned file has a short line: {line}"))) };
        if tpl != "standard" || s.is_empty() {
            continue;
        }
        let n: f64 = s.parse().ok().filter(|n: &f64| n.is_finite() && *n > 0.0).ok_or_else(|| DcfError(format!("{t}: bad share count '{s}' in the pinned file")))?;
        out.push((t.clone(), n));
    }
    if out.is_empty() {
        return Err(DcfError("the pinned file has no candidate (a standard-template row with a share count)".into()));
    }
    Ok(out)
}

/// The count that the present model uses for these inputs (`None`: no balance or no count).
pub fn present_count(x: &AutoInputs) -> Option<f64> {
    let b = x.balance.as_ref().filter(|b| b.shares.is_some_and(|s| s.is_finite() && s > 0.0))?;
    Some(share_count(b, Rules::default().shares_latest, &mut Vec::new()))
}

/// The table (one row for each candidate) and the number of rows that stop the list.
pub fn table(pinned: &[(String, f64)], present: &HashMap<String, f64>) -> (String, usize) {
    let mut text = String::from("ticker,shares_pinned,shares_present,ratio,verdict\n");
    let mut stops = 0;
    for (t, p) in pinned {
        let (now, ratio, verdict) = match present.get(t) {
            Some(n) => {
                let r = p / n;
                (format!("{n:.0}"), format!("{r:.4}"), if (RATIO_LIMITS.0..=RATIO_LIMITS.1).contains(&r) { "ok" } else { "STOP" })
            }
            None => (String::new(), String::new(), "STOP: no present count"),
        };
        stops += usize::from(verdict != "ok");
        text.push_str(&format!("{t},{p:.0},{now},{ratio},{verdict}\n"));
    }
    (text, stops)
}

/// `Ok(true)`: pass; `Ok(false)`: stop.
pub(super) fn run(cache: &Path, pinned: &str, date: &str) -> R<bool> {
    let text = std::fs::read_to_string(pinned).map_err(|x| DcfError(format!("{pinned}: {x}")))?;
    let counts = pinned_counts(&text)?;
    let index = super::auto::index_from_cache(cache).ok_or_else(|| DcfError("no SPY series in the cache".into()))?;
    let cut = super::sleeve::data_cut(&index, date).ok_or_else(|| DcfError(format!("no trading day before {date} in the SPY series")))?;
    let cut_day = mapcheck::dates::parse(&cut).ok_or_else(|| DcfError(format!("bad cut {cut}")))?;
    let tickers: Vec<String> = counts.iter().map(|c| c.0.clone()).collect();
    let (inputs, _) = super::auto_cli::map_inputs_raw(cache, &tickers, cut_day, Some(&cut), super::auto_cli::MAP_PERIODS, None)?;
    let present: HashMap<String, f64> = inputs.iter().filter_map(|x| Some((x.ticker.clone(), present_count(x)?))).collect();
    let (rows, stops) = table(&counts, &present);
    print!("{rows}");
    eprintln!("# share check: rebalance {date}, data cut {cut}; pinned file {pinned}; {} candidates, {stops} that stop the list (limit: ratio {} to {})", counts.len(), RATIO_LIMITS.0, RATIO_LIMITS.1);
    if stops > 0 {
        eprintln!("STOP: a person decides about these names before the targets file is built");
    }
    Ok(stops == 0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dcf::auto::BalanceData;

    const CSV: &str = "ticker,status,template,refusal,shares\n\
        AAA,PASS,standard,,1000\n\
        BBB,PASS,standard,,\"2000\"\n\
        BNK,PASS,bank,,500\n\
        REF,PASS,standard,\"no value, a gap\",\n";

    #[test]
    fn share_check_reads_the_candidates_of_a_screen_file() {
        assert_eq!(pinned_counts(CSV).unwrap(), vec![("AAA".to_string(), 1000.0), ("BBB".to_string(), 2000.0)]);
        assert!(pinned_counts("ticker,template\nAAA,standard\n").unwrap_err().to_string().contains("'shares'"));
        assert!(pinned_counts("ticker,template,shares\nAAA,standard,x\n").is_err());
        assert!(pinned_counts("ticker,template,shares\nAAA,standard\n").is_err());
        assert!(pinned_counts("ticker,template,shares\nBNK,bank,5\n").is_err());
    }

    #[test]
    fn share_check_stops_a_split_on_one_side_and_a_name_with_no_present_count() {
        let pinned: Vec<(String, f64)> = [("HIGHEND", 125.0), ("LOWEND", 80.0), ("AT2", 200.0), ("ATH", 50.0), ("UP", 126.0), ("DOWN", 79.0), ("COP", 1.0), ("GONE", 100.0)].iter().map(|(t, n)| (t.to_string(), *n)).collect();
        let present: HashMap<String, f64> = [("HIGHEND", 100.0), ("LOWEND", 100.0), ("AT2", 100.0), ("ATH", 100.0), ("UP", 100.0), ("DOWN", 100.0), ("COP", 1000.0)].iter().map(|(t, n)| (t.to_string(), *n)).collect();
        let (text, stops) = table(&pinned, &present);
        assert_eq!(stops, 6);
        assert_eq!(
            text,
            "ticker,shares_pinned,shares_present,ratio,verdict\nHIGHEND,125,100,1.2500,ok\nLOWEND,80,100,0.8000,ok\nAT2,200,100,2.0000,STOP\nATH,50,100,0.5000,STOP\nUP,126,100,1.2600,STOP\nDOWN,79,100,0.7900,STOP\nCOP,1,1000,0.0010,STOP\nGONE,100,,,STOP: no present count\n"
        );
        assert_eq!(table(&pinned[..2], &present).1, 0);
    }

    #[test]
    fn share_check_present_count_is_the_count_of_the_model() {
        let inputs = |b: BalanceData| AutoInputs { balance: Some(b), ..Default::default() };
        // the count at the end of the period (110) plus the dilution (102 - 100)
        let b = BalanceData { shares: Some(102.0), shares_outstanding: Some(100.0), shares_basic: Some(100.0), ..Default::default() };
        assert_eq!(present_count(&inputs(b.clone())), Some(102.0));
        assert_eq!(present_count(&inputs(BalanceData { shares_outstanding: Some(95.0), ..b.clone() })), Some(97.0));
        // far from the weighted count: the weighted count
        assert_eq!(present_count(&inputs(BalanceData { shares_outstanding: Some(10.0), ..b.clone() })), Some(102.0));
        assert_eq!(present_count(&inputs(BalanceData { shares: None, ..b })), None);
        assert_eq!(present_count(&AutoInputs::default()), None);
    }
}
