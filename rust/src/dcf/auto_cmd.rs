//! `fa dcf auto`: the command of the automatic model of one ticker. Moved unchanged from `auto_cli.rs` (RF stage 2b), so
//! that the score (which reads `auto_cli.rs` for `load_table`) does not reach the old-data warning of `sync` and the paths command.

use super::auto::*;
use super::auto_cli::*;
use super::process::PathsSpec;
use super::DcfError;
use mapcheck::registry::Registry;
use std::path::Path;
use std::time::Instant;

type R<T> = Result<T, DcfError>;

fn print_rows(rows: &[ExplainRow]) {
    println!("\nTHE NUMBERS OF THE MODEL (value, source, rule)");
    for r in super::assumptions::tag_rows(rows) {
        println!("  {}: {}\n      source: {}\n      rule:   {}", r.input, r.value, r.source, r.rule);
    }
}

fn parse_price(text: &str) -> R<f64> {
    let p: f64 = text.parse().map_err(|_| DcfError(format!("bad --price '{text}'")))?;
    if !(p.is_finite() && p > 0.0) {
        return e(format!("--price must be a positive number, got {p}"));
    }
    Ok(p)
}

/// `fa dcf auto`. Returns the exit code: 0 a value, 2 an error, 3 no value (a refusal).
pub fn auto(repo: &Path, args: &[String]) -> u8 {
    match auto_inner(repo, args) {
        Ok(code) => code,
        Err(x) => {
            eprintln!("fa: {x}");
            2
        }
    }
}

fn auto_inner(repo: &Path, args: &[String]) -> R<u8> {
    if args.iter().any(|a| a == "-h" || a == "--help") {
        println!("{AUTO_USAGE}");
        return Ok(0);
    }
    let o = Opts::parse(args, &["--cache", "--price", "--write", "--table", "--as-of", "--seed", "--sims", "--rules"], &["--explain", "--no-attribution", "--json", "--time"])?;
    let ticker = o.positional.first().ok_or_else(|| DcfError("auto needs a ticker".into()))?.to_uppercase();
    if o.positional.len() > 1 {
        return e(format!("auto takes one ticker, got {}", o.positional.len()));
    }
    // One line when the cached data that the model reads is older than its maximum age (not for a past date or another cache).
    if o.get("--as-of").is_none() && cache_dir(repo, &o) == repo.join("data").join("raw") {
        use crate::sync::dataset::DataSet;
        let mut sets = vec![DataSet::Sec, DataSet::Estimates];
        if o.get("--price").is_none() {
            sets.push(DataSet::Prices);
        }
        if let Some(w) = crate::sync::old_data_warning(repo, &ticker, &sets) {
            eprintln!("fa: {w}");
        }
    }
    let cache = cache_dir(repo, &o);
    let (table, fade) = load_table(&table_path(repo, &o))?;
    let (as_of, as_of_day) = as_of_of(&o)?;
    let price = o.get("--price").map(parse_price).transpose()?;
    let rules = super::auto_pit::parse_rules(o.get("--rules").unwrap_or(""))?;
    let json = o.flag("--json");
    let say = |s: &str| {
        if !json {
            println!("{s}");
        }
    };

    // with --as-of, the facts and the price close are those of the date (as for `fa dcf implied`)
    let cut = o.get("--as-of");
    if cut.is_some() {
        eprintln!("{}", as_of_note(&as_of, Some(&table_path(repo, &o))));
    }
    let t0 = Instant::now();
    let registry = Registry::embedded().map_err(DcfError)?;
    let report = mapcheck::run::check_ticker_filed(&registry, &cache, &ticker, MAP_PERIODS, as_of_day, true, cut);
    let splits = super::share_basis::load_or_warn(&cache);
    // `to`: the last date of the price file (with no price file: today, with a warning)
    let to = super::share_basis::basis_to(&cache, &ticker, true);
    let mut inputs = inputs_from_report(&registry, &report, &splits, &to);
    super::debt_market::attach(std::slice::from_mut(&mut inputs), &cache);
    // a utility needs the class numbers of the utilities on the date (computed from the facts filed on or before it)
    super::auto_utility::attach_class(std::slice::from_mut(&mut inputs), &cache, as_of_day, None);
    // a bank needs the set rules and the class numbers of the banks on the date
    super::auto_bank::attach_bank(std::slice::from_mut(&mut inputs), &cache, as_of_day, None);
    // an insurer needs the same, only with `insurer_model` on
    if rules.insurer_model {
        super::auto_insurer::attach_insurer(std::slice::from_mut(&mut inputs), &cache, as_of_day, None);
    }
    let map_ms = t0.elapsed().as_secs_f64() * 1000.0;
    say(&format!("{ticker} automatic model - {BANNER}"));
    say(&format!("  company: {}; mapping status {}; template {}; {} fiscal years", if inputs.name.is_empty() { "(unknown)" } else { &inputs.name }, inputs.status, inputs.template, inputs.years.len()));
    let curve = match load_curve(&cache, &as_of) {
        Ok(c) => Some(c),
        Err(x) => {
            eprintln!("fa: no yield curve ({x})");
            None
        }
    };
    let index = index_from_cache(&cache);
    let market = market_at(&cache, &ticker, &as_of, price, cut, &rules, curve.as_ref(), index.as_deref());
    // a REIT with `reit_model` on: the dividend model of `auto_reit.rs`. No screen, list or premium reads it.
    if rules.reit_model && inputs.template == "reit" {
        return reit_auto(&ticker, &cache, &as_of, &market, &rules, (o.num("--sims", 10_000)?, o.num("--seed", 7)?), json);
    }
    for line in super::outside_owners::check_lines(std::slice::from_ref(&inputs), &rules) {
        eprintln!("fa: {line}");
    }
    let model = match build(&inputs, &table, &fade, &market, &rules, BuildOptions::default()) {
        Ok(m) => m,
        Err(r) => {
            println!("NO VALUE: {r}");
            if matches!(&r, Refusal::Template(t) if ["bank", "insurer", "reit", "fund"].contains(&t.as_str())) {
                println!("  next step: a bank, an insurer, a reit and a fund need other models (excess return, dividends, FFO); see the ticket T-20261119-dcf-auto-model.");
            }
            if let (Refusal::NoData(_), Some(d)) = (&r, cut) {
                println!("  With --as-of {d}, only the facts filed on or before {d} are read: a company whose facts are all of a later date has no data here.");
            }
            if matches!(r, Refusal::NoData(_)) {
                println!("  The automatic model reads the SEC company facts of the cache ({}). {ticker} has none there (a company with no XBRL facts, for example a private company): use a hand model.", cache.join(&ticker).display());
            }
            if inputs.years.is_empty() && !matches!(r, Refusal::NoData(_) | Refusal::Currency(_)) {
                println!("  {ticker} has no fiscal year with values in the company facts of the cache ({} fiscal years): the automatic model needs the facts of at least 3 years. Use a hand model.", inputs.years.len());
            }
            return Ok(3);
        }
    };
    if model.utility.is_some() {
        // the excess-return model of a utility or a bank: no model file, no path engine
        let (sims, seed): (usize, u64) = (o.num("--sims", 10_000)?, o.num("--seed", 7)?);
        if o.get("--write").is_some() {
            say(&format!("  --write: a {} has no model file (the excess-return model has no path model TOML)", model.summary.size));
        }
        say(&format!("  model time: mapping {:.0} ms", t0.elapsed().as_secs_f64() * 1000.0));
        super::auto_utility_cli::print_auto(&ticker, &model, market.price, sims, seed, json, o.flag("--explain"))?;
        return Ok(0);
    }
    if let Some(path) = o.get("--write") {
        std::fs::write(path, &model.toml).map_err(|x| DcfError(format!("{path}: {x}")))?;
        say(&format!("  model written to {path}"));
    }
    if o.flag("--explain") && !json {
        print_rows(&model.rows);
    }
    if !model.warnings.is_empty() {
        say("\nWARNINGS");
        for w in &model.warnings {
            say(&format!("  - {w}"));
        }
    }
    say(&format!("  model time: mapping {map_ms:.0} ms"));
    // the engine output of the model file
    let mut run_args: Vec<String> = vec![ticker.clone()];
    for k in ["--seed", "--sims"] {
        if let Some(v) = o.get(k) {
            run_args.extend([k.to_string(), v.to_string()]);
        }
    }
    if let Some(p) = market.price {
        run_args.extend(["--price".into(), format!("{p}")]);
    }
    for k in ["--no-attribution", "--json", "--time"] {
        if o.flag(k) {
            run_args.push(k.to_string());
        }
    }
    super::paths_cli::run(&model.toml, &run_args)?;
    if let (Some(p), false) = (market.price, json) {
        let n: usize = o.num("--sims", 10_000)?;
        let seed: u64 = o.num("--seed", 7)?;
        let spec = PathsSpec::from_toml(&model.toml)?;
        print_implied(&spec, p, n, seed, false)?;
    }
    Ok(0)
}


/// `fa dcf auto` for a REIT with `reit_model` on. Exit code 3: no value.
fn reit_auto(ticker: &str, cache: &Path, as_of: &str, market: &Market, rules: &Rules, (sims, seed): (usize, u64), json: bool) -> R<u8> {
    let built = super::auto_reit::build(cache, ticker, as_of, market, rules).and_then(|m| m.evaluate(sims, seed).map(|v| (m, v)));
    match built {
        Ok((m, v)) if json => println!("{}", serde_json::json!({
            "ticker": ticker, "model": "reit_ffo_dividend", "screen": true, "value_at_means": v.at_means, "p10": v.p10, "p50": v.p50, "p90": v.p90, "mean": v.mean,
            "terminal_share": v.terminal_share, "ffo_per_share": m.form.f0, "payout": m.form.payout, "k": m.form.k, "g": m.form.g_terminal,
            "value_k_minus_1": v.k_minus.as_ref().ok(), "value_k_plus_1": v.k_plus.as_ref().ok(), "nav": m.nav.as_ref().map(|n| n.rows.clone()), "implied_cap_rate": m.nav.as_ref().and_then(|n| n.implied),
            "price": market.price, "seed": seed, "paths": sims, "warnings": m.warnings,
        })),
        Ok((m, v)) => print!("{}", super::auto_reit::render(&m, &v, market.price, sims, seed)),
        Err(why) => {
            println!("NO VALUE: no REIT value: {why}");
            return Ok(3);
        }
    }
    Ok(0)
}
