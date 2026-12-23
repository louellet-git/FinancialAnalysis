    //! The report form of an order task (`check_task_report`): one test for each refusal, one for "admitted" and one for a
    //! task with no report.
    use super::*;
    use crate::trading::algo::report_form::tests::sample;

    const TODAY: &str = "2026-11-30";

    /// A repository folder with the committed envelope, one task `t` (demo, SPY) and the file `reports/r.json`.
    struct Repo {
        base: PathBuf,
        root: PathBuf,
    }

    impl Repo {
        fn new(name: &str) -> Repo {
            let base = std::env::temp_dir().join(format!("fa-admit-report-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&base);
            let root = base.join("repo");
            std::fs::create_dir_all(root.join("trading/algo")).unwrap();
            std::fs::create_dir_all(root.join("reports")).unwrap();
            std::fs::write(root.join(ENVELOPE_FILE), include_str!("../../../../../trading/algo/envelope.toml")).unwrap();
            let r = Repo { base, root };
            r.form(&sample());
            r.task(Some("reports/r.json"));
            r
        }
        fn form(&self, f: &ReportForm) {
            std::fs::write(self.root.join("reports/r.json"), f.to_json().unwrap()).unwrap();
        }
        fn tasks_text(report: Option<&str>) -> String {
            let line = report.map_or(String::new(), |r| format!("report = '{r}'\n"));
            format!("[[task]]\nname = \"t\"\nowner_word = \"2026-11-30\"\nend = \"2026-12-31\"\nstrategy = \"demo\"\nsymbol = \"SPY\"\nbroker = \"alpaca-paper\"\nlatest_until = \"15:55\"\npoll_secs = 5\nsleeve = \"spy-a\"\n{line}")
        }
        fn task(&self, report: Option<&str>) {
            std::fs::write(self.root.join(ORDER_TASKS_FILE), Self::tasks_text(report)).unwrap();
        }
        fn admit(&self) -> Result<(), String> {
            admit_open(&self.root, Some("t"), TODAY, &|p| std::fs::read_to_string(p).map_err(|e| e.to_string()), &mut self.main())
        }
        /// origin/main holds the same files as the checkout (a test of a difference gives its own text).
        fn main(&self) -> impl FnMut(&str) -> Result<String, String> + '_ {
            |f| std::fs::read_to_string(self.root.join(f)).map_err(|e| e.to_string())
        }
        /// The refusal of a run that can open and of `fa algo admit` for the same reason. The close commands are not refused.
        fn refused(&self, word: &str) {
            assert_eq!(admit_send(&self.root, Some("t"), TODAY, &|p| std::fs::read_to_string(p).map_err(|e| e.to_string())), Ok(()), "a bad report must not stop a close");
            let e = self.admit().unwrap_err();
            assert!(e.starts_with("task t is NOT admitted: report ") && e.contains(word), "{word}: {e}");
            let tasks = std::fs::read_to_string(self.root.join(ORDER_TASKS_FILE)).unwrap();
            let (lines, all) = admit_report(&self.root, include_str!("../../../../../trading/algo/envelope.toml"), &tasks, TODAY, &mut self.main()).unwrap();
            assert!(!all, "{lines:?}");
            assert_eq!(lines[1], "task t is NOT admitted: its report is refused");
            let report: Vec<&String> = lines.iter().filter(|l| l.starts_with("report: ")).collect();
            assert!(report.len() == 1 && report[0].contains("REFUSED: ") && report[0].contains(word), "{word}: {lines:?}");
        }
        fn edit(&self, edit: impl FnOnce(&mut ReportForm), word: &str) {
            let mut f = sample();
            edit(&mut f);
            self.form(&f);
            self.refused(word);
        }
    }

    impl Drop for Repo {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.base);
        }
    }

    #[test]
    fn a_task_with_a_good_report_is_admitted() {
        let r = Repo::new("good");
        assert_eq!(r.admit(), Ok(()));
        let (lines, all) = admit_report(&r.root, include_str!("../../../../../trading/algo/envelope.toml"), &Repo::tasks_text(Some("reports/r.json")), TODAY, &mut r.main()).unwrap();
        assert!(all);
        assert_eq!(lines[1..], ["task t (stock, SPY alpaca-paper): admitted".to_string(), "report: reports/r.json (task t): ok, strategy demo, hypothesis h-1, verdict pass (fixed test input)".to_string()]);
    }

    #[test]
    fn a_task_with_no_report_is_admitted_as_before() {
        let r = Repo::new("none");
        r.task(None);
        std::fs::remove_dir_all(r.root.join("reports")).unwrap();
        assert_eq!(r.admit(), Ok(()));
        let (lines, all) = admit_report(&r.root, include_str!("../../../../../trading/algo/envelope.toml"), &Repo::tasks_text(None), TODAY, &mut |f| panic!("the task names no report: {f}")).unwrap();
        assert!(all);
        assert_eq!(lines[1..], ["task t (stock, SPY alpaca-paper): admitted".to_string()]);
    }

    #[test]
    fn a_good_report_does_not_admit_a_task_that_the_envelope_refuses() {
        let r = Repo::new("envelope");
        let e = admit_open(&r.root, Some("t"), "2027-02-01", &|p| std::fs::read_to_string(p).map_err(|e| e.to_string()), &mut |f| panic!("the envelope refuses first: {f}")).unwrap_err();
        assert!(e.contains("is in the past") && !e.contains("report"), "{e}");
    }

    #[test]
    fn a_missing_file_a_folder_and_a_file_that_does_not_parse_are_refused() {
        let r = Repo::new("missing");
        std::fs::remove_file(r.root.join("reports/r.json")).unwrap();
        r.refused("missing or not readable");
        std::fs::create_dir(r.root.join("reports/r.json")).unwrap();
        r.refused("it is not a file");
        std::fs::remove_dir(r.root.join("reports/r.json")).unwrap();
        for bad in ["", "{", "{}", "[1]"] {
            std::fs::write(r.root.join("reports/r.json"), bad).unwrap();
            r.refused("not a report form");
        }
        std::fs::write(r.root.join("reports/r.json"), sample().log_line().replacen("{", "{\"extra\":1,", 1)).unwrap();
        r.refused("unknown field");
    }

    #[test]
    fn a_path_outside_the_repository_is_refused() {
        let r = Repo::new("outside");
        // A good form outside the repository: only the path refuses it.
        let out = r.base.join("out.json");
        std::fs::write(&out, sample().to_json().unwrap()).unwrap();
        for bad in [out.to_str().unwrap(), "../out.json", "reports/../reports/r.json", "", "/nope.json"] {
            r.task(Some(bad));
            r.refused("no absolute path, no '..'");
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_link_that_leads_out_is_refused() {
        let r = Repo::new("link");
        std::fs::write(r.base.join("out.json"), sample().to_json().unwrap()).unwrap();
        std::os::unix::fs::symlink(r.base.join("out.json"), r.root.join("reports/link.json")).unwrap();
        r.task(Some("reports/link.json"));
        r.refused("a link leads outside the repository");
        std::os::unix::fs::symlink(&r.base, r.root.join("up")).unwrap();
        r.task(Some("up/out.json"));
        r.refused("a link leads outside the repository");
        // A link that stays inside passes the path check (on a real main, git gives the text of the link, so the form is then refused).
        std::os::unix::fs::symlink(r.root.join("reports/r.json"), r.root.join("reports/inside.json")).unwrap();
        r.task(Some("reports/inside.json"));
        assert_eq!(r.admit(), Ok(()));
    }

    #[test]
    fn only_the_form_of_main_counts() {
        let r = Repo::new("main");
        let read = |p: &Path| std::fs::read_to_string(p).map_err(|e| e.to_string());
        let good = sample().to_json().unwrap();
        let run = |main: Result<String, String>, rel: &str| {
            r.task(Some(rel));
            let mut asked = Vec::new();
            let got = admit_open(&r.root, Some("t"), TODAY, &read, &mut |f| {
                asked.push(f.to_string());
                main.clone()
            });
            assert_eq!(asked, ["reports/r.json"], "the path from the root of the repository, one time");
            got
        };
        // Not on main (an untracked form with the verdict pass), or main is not readable.
        let e = run(Err("reports/r.json is not on origin/main (fail closed)".into()), "reports/r.json").unwrap_err();
        assert!(e.contains("not on origin/main") && e.contains("use fa algo close --order-task t"), "{e}");
        // Another text on main: refused, also when both forms are good.
        let mut other = sample();
        other.trades = Some(25);
        assert!(run(Ok(other.to_json().unwrap()), "reports/r.json").unwrap_err().contains("different from the one on origin/main"));
        // The same text: admitted; the line ends of a Windows checkout and a './' do not matter.
        assert_eq!(run(Ok(good.clone()), "./reports/r.json"), Ok(()));
        std::fs::write(r.root.join("reports/r.json"), good.replace('\n', "\r\n")).unwrap();
        assert_eq!(run(Ok(good), "reports/r.json"), Ok(()));
    }

    #[test]
    fn a_fault_of_check_is_refused() {
        Repo::new("fault").edit(|f| f.schema = 2, "only schema 1 is known");
    }

    #[test]
    fn a_report_of_another_strategy_is_refused() {
        Repo::new("strategy").edit(
            |f| {
                f.strategy = "targets".into();
                f.lines[0].name = "targets".into();
                f.lines[1].name = "targets".into();
            },
            "the report is of the strategy 'targets', the task needs a report of 'demo'",
        );
    }

    #[test]
    fn the_stock_sleeve_needs_the_report_of_its_rule() {
        let mut t = parse_order_tasks(&Repo::tasks_text(None)).unwrap().remove(0);
        assert_eq!(report_strategy(&t), "demo");
        (t.strategy, t.sleeve) = (STRATEGY_TARGETS.into(), SLEEVE_DCF.into());
        assert_eq!(report_strategy(&t), "dcf-sleeve");
        let r = Repo::new("sleeve");
        let read = |p: &Path| std::fs::read_to_string(p).map_err(|e| e.to_string());
        assert!(check_task_report(&r.root, &t, "reports/r.json", &read, &mut r.main()).unwrap_err().contains("needs a report of 'dcf-sleeve'"));
        let mut f = sample();
        f.strategy = "dcf-sleeve".into();
        f.lines.iter_mut().filter(|l| l.name == "demo").for_each(|l| l.name = "dcf-sleeve".into());
        r.form(&f);
        assert!(check_task_report(&r.root, &t, "reports/r.json", &read, &mut r.main()).is_ok());
    }

    #[test]
    fn a_report_of_dirty_code_is_refused() {
        Repo::new("dirty").edit(|f| f.code.dirty = true, "code.dirty is true");
    }

    #[test]
    fn a_report_with_no_hypothesis_is_refused() {
        Repo::new("hypothesis").edit(|f| f.hypothesis = None, "names no hypothesis");
    }

    #[test]
    fn a_verdict_that_is_not_pass_is_refused() {
        let r = Repo::new("verdict");
        r.edit(|f| f.verdict.result = VerdictResult::Fail, "the verdict is not pass: fail");
        r.edit(|f| f.verdict.result = VerdictResult::NoVerdict, "the verdict is not pass: none");
    }
