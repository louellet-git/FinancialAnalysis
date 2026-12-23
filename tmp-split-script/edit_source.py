p='/home/user/wt-f/rust/src/trading/algo/source.rs'
s=open(p).read()
def rep(a,b,n=1):
    global s
    assert s.count(a)==n, (a, s.count(a)); s=s.replace(a,b)

a = s.index('    /// The one file that may hold order code: the paper broker.')
b = s.index('    /// The rules for the order file.')
s = s[:a] + '''    /// The folder of the paper broker. Each file of it has the rules of an order file.
    const PAPER_DIR: &str = "trading/algo/paper/";
    /// The order files: the files of the paper broker that hold order code, and the run of the sleeve dcf-stocks (S3, new
    /// order code: the gate "Order code (paper only)"). Each other file of `PAPER_DIR` also has the rules of each file of
    /// the repo, so order code in one more file is caught.
    const ORDER_FILES: [&str; 19] = [\n        "trading/algo/paper/broker_read.rs",\n        "trading/algo/paper/broker_state_tests.rs",\n        "trading/algo/paper/envelope_tests.rs",\n        "trading/algo/paper/helpers_tests.rs",\n        "trading/algo/paper/history.rs",\n        "trading/algo/paper/hook.rs",\n        "trading/algo/paper/hook_close.rs",\n        "trading/algo/paper/hook_option_tests.rs",\n        "trading/algo/paper/hook_orders.rs",\n        "trading/algo/paper/hook_start.rs",\n        "trading/algo/paper/hook_tests.rs",\n        "trading/algo/paper/report_tests.rs",\n        "trading/algo/paper/sleeves.rs",\n        "trading/algo/paper/stops_tests.rs",\n        "trading/algo/paper/tasks_tests.rs",\n        "trading/algo/paper/test_support.rs",\n        "trading/algo/paper/transport.rs",\n        "trading/algo/paper/transport_tests.rs",\n        "trading/algo/targets_run.rs",\n    ];
    /// The module list of the paper broker: it says which files of the folder are test modules.
    const PAPER_MOD: &str = include_str!("paper/mod.rs");

    /// The part of a file that the code rules of an order file read. In `PAPER_DIR` it is the whole file, or nothing for a
    /// file that `paper/mod.rs` declares as a test module. In another order file it is the text before the first `#[cfg(test)]`.
    fn order_code<'a>(rel: &str, raw: &'a str) -> &'a str {
        let Some(name) = rel.strip_prefix(PAPER_DIR).and_then(|f| f.strip_suffix(".rs")) else {
            return raw.split("#[cfg(test)]").next().unwrap_or("");
        };
        let lines: Vec<&str> = PAPER_MOD.lines().collect();
        let decl = [format!("mod {name};"), format!("pub mod {name};")];
        if lines.windows(2).any(|w| w[0] == "#[cfg(test)]" && decl.iter().any(|d| d == w[1])) { "" } else { raw }
    }

''' + s[b:]
rep('    /// - the code before `#[cfg(test)]` reads no', '    /// - the code (`order_code`) reads no')
rep('        let code = raw.split("#[cfg(test)]").next().unwrap_or("");\n', '        let code = order_code(rel, raw);\n')
rep('''        if ORDER_FILES.contains(&rel) {
            return order_file_violations(w, rel, raw);
        }
        let sq = squeeze(raw);
        let mut out = vec![];
''', '''        if ORDER_FILES.contains(&rel) {
            return order_file_violations(w, rel, raw);
        }
        let sq = squeeze(raw);
        let mut out = if rel.starts_with(PAPER_DIR) { order_file_violations(w, rel, raw) } else { vec![] };
''')

# the planted forms
a = s.index("        // The order file: the real one is clean;")
b = s.index("        // Order code in any other file is caught, also in a file next to the order file.")
s = s[:a] + '''        // The order files and each file of the paper broker: the real one is clean; a planted live host, a planted setting,
        // a planted other host and a planted post are caught.
        let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut paper = vec![];
        rs_files(&src.join(PAPER_DIR), &mut paper);
        let paper: Vec<String> = paper.iter().map(|p| p.strip_prefix(&src).unwrap().to_string_lossy().replace('\\\\', "/")).collect();
        for f in ORDER_FILES {
            assert!(src.join(f).is_file(), "{f}");
        }
        let live = ["api", "alpaca", "markets"].join(".");
        let var = ["APCA", "API", "BASE", "URL"].join("_");
        let mut code_files = 0;
        for f in ORDER_FILES.iter().copied().chain(paper.iter().map(String::as_str)) {
            let real = std::fs::read_to_string(src.join(f)).unwrap();
            assert!(violations(&w, f, &real).is_empty(), "{f}: {:?}", violations(&w, f, &real));
            let mut planted_order = vec![
                format!("{real}\\nconst L: &str = \\"https://{live}\\";\\n"),
                format!("{real}\\nconst L: &str = \\"https://{}\\" ;\\nconst M: &str = \\"{live}\\";\\n", w.paper_host),
            ];
            // A test module has no code part: only the live host rule reads it (as the test part of an order file).
            if !order_code(f, &real).is_empty() {
                code_files += 1;
                for line in [format!("fn f() {{ std::env::var(\\"{var}\\"); }}"), "const O: &str = \\"https://evil.example.com/x\\";".to_string(), format!("fn g() {{ {}(u, b, 1.0); }}", w.post)] {
                    // At the end of a file of the paper broker; before the tests of another order file.
                    planted_order.push(if f.starts_with(PAPER_DIR) { format!("{real}\\n{line}\\n") } else { real.replacen("#[cfg(test)]", &format!("{line}\\n#[cfg(test)]"), 1) });
                }
            }
            for text in &planted_order {
                assert!(!violations(&w, f, text).is_empty(), "{f} not caught: {}", &text[text.len().saturating_sub(120)..]);
            }
        }
        assert!(code_files > 20, "{code_files} files with code");
''' + s[b:]
rep('for other in ["trading/algo/engine.rs", "trading/algo/cli.rs", "market/alpaca.rs"] {', 'for other in ["trading/algo/engine.rs", "trading/algo/cli.rs", "market/alpaca.rs", "trading/algo/paper/planted.rs"] {')
open(p,'w').write(s)
