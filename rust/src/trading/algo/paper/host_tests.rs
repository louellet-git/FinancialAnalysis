use super::*;
use super::test_support::*;

    #[test]
    fn the_inside_the_repo_check_resolves_dots_symlinks_and_relative_paths() {
        let dir = tmp("canon");
        let repo = dir.join("repo");
        std::fs::create_dir_all(repo.join("sub")).unwrap();
        std::fs::create_dir_all(dir.join("other")).unwrap();
        let mk = |file: PathBuf| OrderEnv { vars: vec![], host_file: Some(file), hostname: "laptop-7".into(), windows: false, entrypoint: None };
        // The file exists inside the repo; the repo is named with "..".
        let inside = repo.join("sub").join("order-host");
        std::fs::write(&inside, "laptop-7\n").unwrap();
        let dotted = dir.join("other").join("..").join("repo");
        assert!(check_order_host(&mk(inside.clone()), &dotted).unwrap_err().contains("inside the repo"));
        // The file path has ".." too, and the file does not exist yet (its parent does).
        let new_file = dir.join("other").join("..").join("repo").join("sub").join("new-order-host");
        assert!(check_order_host(&mk(new_file), &repo).unwrap_err().contains("inside the repo"));
        // A relative repo path.
        let cwd = std::env::current_dir().unwrap();
        // Relative to the current folder: go up to the root, then down to the repo.
        let mut rel = PathBuf::new();
        for _ in cwd.components().filter(|c| matches!(c, std::path::Component::Normal(_))) {
            rel.push("..");
        }
        for c in canonical(&repo).components().filter(|c| matches!(c, std::path::Component::Normal(_))) {
            rel.push(c);
        }
        assert!(rel.is_relative() && check_order_host(&mk(inside.clone()), &rel).unwrap_err().contains("inside the repo"), "{}", rel.display());
        // A symlink to the repo.
        #[cfg(unix)]
        {
            let link = dir.join("link");
            std::os::unix::fs::symlink(&repo, &link).unwrap();
            let via = link.join("sub").join("order-host");
            assert!(check_order_host(&mk(via), &repo).unwrap_err().contains("inside the repo"));
        }
        // A file outside the repo is fine, and `canonical` keeps the missing tail.
        let outside = dir.join("other").join("order-host");
        std::fs::write(&outside, "laptop-7\n").unwrap();
        assert!(check_order_host(&mk(outside), &repo).is_ok());
        assert!(canonical(&dir.join("nope").join("deeper")).ends_with("nope/deeper") || cfg!(windows));
    }

    #[test]
    fn send_is_refused_in_a_claude_code_or_cloud_session() {
        for var in ["CLAUDECODE", "CCR_SESSION_PROFILE", "CCR_X"] {
            // The host file is right: the session check refuses anyway.
            let (env, repo) = host_env(&format!("cloud-{var}"), Some("laptop-7\n"), &["PATH", var]);
            let e = check_order_host(&env, &repo).unwrap_err();
            assert_eq!(e, "orders are sent only from the laptop or the order host, not from a Claude Code or cloud session");
        }
        let (env, repo) = host_env("not-cloud", Some("laptop-7\n"), &["PATH", "CLAUDE_CODE_X", "CCRX"]);
        assert!(check_order_host(&env, &repo).is_ok(), "only CLAUDECODE and CCR_* count");
    }

    #[test]
    fn send_needs_the_order_host_file_with_this_host_name() {
        let (env, repo) = host_env("hostfile-missing", None, &["PATH"]);
        let e = check_order_host(&env, &repo).unwrap_err();
        assert!(e.contains("is missing") && e.contains("mkdir -p ~/.config/fa && echo laptop-7 > ~/.config/fa/order-host"), "{e}");
        let (env, repo) = host_env("hostfile-other", Some("another-box\n"), &["PATH"]);
        assert!(check_order_host(&env, &repo).unwrap_err().contains("not the host name of this machine"));
        let (env, repo) = host_env("hostfile-empty", Some(""), &["PATH"]);
        assert!(check_order_host(&env, &repo).is_err());
        let (env, repo) = host_env("hostfile-ok", Some("laptop-7\nsecond line is ignored\n"), &["PATH"]);
        assert!(check_order_host(&env, &repo).is_ok());
        // The file must be outside the repo.
        let (mut env, _) = host_env("hostfile-inside", Some("laptop-7\n"), &["PATH"]);
        let repo = env.host_file.clone().unwrap().parent().unwrap().to_path_buf();
        assert!(check_order_host(&env, &repo).unwrap_err().contains("inside the repo"));
        env.host_file = None;
        assert!(check_order_host(&env, Path::new("/x")).is_err());
        // The Windows command.
        let (mut env, _) = host_env("hostfile-win", None, &[]);
        env.windows = true;
        assert!(order_host_command(&env).contains("%APPDATA%"));
    }

    #[test]
    fn without_the_paper_keys_the_start_gate_uses_the_new_york_hours_and_no_request() {
        assert_eq!(ny_hours_gate(T0 / 1000), None, "Monday 10:13 New York");
        let sat = ny_hours_gate(T0 / 1000 + 5 * 86_400).unwrap();
        assert!(sat.contains("holidays are not known without the clock") && sat.contains("2026-09-26"), "{sat}");
        assert!(ny_hours_gate(T0 / 1000 - 44 * 60 - 20).is_some(), "09:29:00 is before the open");
        assert!(ny_hours_gate(T0 / 1000 - 43 * 60 - 20).is_none(), "09:30:00 is open");
        assert!(ny_hours_gate(T0 / 1000 + 5 * 3600 + 46 * 60 + 39).is_none(), "15:59:59 is open");
        assert!(ny_hours_gate(T0 / 1000 + 5 * 3600 + 46 * 60 + 40).is_some(), "16:00:00 is closed");
    }
