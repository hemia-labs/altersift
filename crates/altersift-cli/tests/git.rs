mod support;

use std::fs;
use std::process::Command;
use support::Repo;

fn compare(repo: &Repo, args: &[&str]) -> String {
    compare_with_path(repo, args, std::env::var_os("PATH").unwrap())
}

fn compare_with_path(repo: &Repo, args: &[&str], path: impl AsRef<std::ffi::OsStr>) -> String {
    let output = Command::new(env!("CARGO_BIN_EXE_altersift"))
        .current_dir(&repo.0)
        .env_clear()
        .env("PATH", path)
        .args(args)
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2), "{args:?}: {output:?}");
    assert!(output.stdout.is_empty());
    String::from_utf8(output.stderr).unwrap()
}

#[test]
fn unavailable_git_is_not_reported_as_a_missing_revision() {
    let repo = Repo::new();
    let error = compare_with_path(&repo, &["check", "--base", "v1", "--head", "HEAD"], "");
    assert!(error.contains("cannot run Git"), "{error}");
    assert!(!error.contains("cannot resolve"));
}

#[test]
fn comparisons_pin_commits_without_touching_branch_index_or_worktree() {
    let repo = Repo::billing();
    let config = repo.0.join("altersift.yml");
    repo.commit("deployed");
    repo.git(&["tag", "-a", "v1", "-m", "deployed"]);
    let base = repo.git(&["rev-parse", "HEAD"]);
    repo.git(&["rm", "altersift.yml"]);
    repo.git(&["commit", "-qm", "candidate"]);
    let head = repo.git(&["rev-parse", "HEAD"]);

    fs::write(&config, "staged contents").unwrap();
    repo.git(&["add", "altersift.yml"]);
    fs::write(&config, "local contents").unwrap();
    fs::write(repo.0.join("untracked"), "keep").unwrap();
    let status = repo.git(&["status", "--porcelain"]);
    let index = fs::read(repo.0.join(".git/index")).unwrap();
    let cases: &[&[&str]] = &[
        &[
            "diff",
            "--base",
            "v1",
            "--head",
            "HEAD",
            "--out-dir",
            "reports",
        ],
        &["check", "--base", &base, "--head", "main"],
        &[
            "check",
            "--base",
            "HEAD~1",
            "--head",
            &head,
            "--app-first",
            "--out-dir",
            "reports",
        ],
    ];
    for args in cases {
        let error = compare(&repo, args);
        assert!(
            error.contains(&format!("--base {base} --head {head}")),
            "{error}"
        );
        assert!(error.contains(&format!("'altersift {}' is not implemented", args[0])));
        assert!(!error.contains("No altersift.yml") && !error.contains("contents"));
        assert_eq!(repo.git(&["symbolic-ref", "HEAD"]), "refs/heads/main");
        assert_eq!(repo.git(&["rev-parse", "HEAD"]), head);
        assert_eq!(fs::read(repo.0.join(".git/index")).unwrap(), index);
        assert_eq!(fs::read_to_string(&config).unwrap(), "local contents");
        assert_eq!(
            fs::read_to_string(repo.0.join("untracked")).unwrap(),
            "keep"
        );
        assert!(!repo.0.join("reports").exists());
    }
    assert_eq!(repo.git(&["status", "--porcelain"]), status);
    let error = compare(&repo, &["diff", "--base", "HEAD", "--head", "v1"]);
    assert!(
        error.contains("No altersift.yml in the base revision"),
        "{error}"
    );
    assert!(error.contains("altersift init") && !error.contains("not implemented"));
}

#[test]
fn check_requires_the_base_services_even_if_head_changes_the_list_and_adds_queries() {
    let repo = Repo::billing();
    let file = repo.0.join("db/queries/reporting/get_total.sql");
    let nearby = repo.0.join("db/queries/reporting-extra");
    fs::create_dir(&nearby).unwrap();
    fs::rename(&file, nearby.join("get_total.sql")).unwrap();
    fs::write(file.with_extension("txt"), "private_value").unwrap();
    repo.commit("reporting has no contracts");

    fs::rename(nearby.join("get_total.sql"), &file).unwrap();
    let config = repo.0.join("altersift.yml");
    let candidate = fs::read_to_string(&config)
        .unwrap()
        .replace("[billing, reporting]", "[billing]");
    fs::write(config, candidate).unwrap();
    repo.commit("drop the requirement and add a candidate-only contract");

    let error = compare(&repo, &["check", "--base", "HEAD~1", "--head", "HEAD"]);
    assert!(
        error.contains("--base contracts.required_services[1]"),
        "{error}"
    );
    assert!(!error.contains("not implemented") && !error.contains("private_value"));
    let diff = compare(&repo, &["diff", "--base", "HEAD~1", "--head", "HEAD"]);
    assert!(
        diff.contains("'altersift diff' is not implemented"),
        "{diff}"
    );
    let control = compare(&repo, &["check", "--base", "HEAD", "--head", "HEAD~1"]);
    assert!(
        control.contains("'altersift check' is not implemented"),
        "{control}"
    );
}

#[test]
fn invalid_base_inputs_never_fall_back_to_a_repaired_candidate() {
    let repo = Repo::billing();
    let yaml = repo.0.join("altersift.yml");
    let valid = fs::read(&yaml).unwrap();
    fs::write(&yaml, b"\xff").unwrap();
    repo.commit("invalid encoding");
    fs::write(&yaml, [valid.as_slice(), b"typo: private_value\n"].concat()).unwrap();
    repo.commit("unknown setting");
    fs::write(&yaml, &valid).unwrap();
    let fixture = repo.0.join("db/fixtures/base.sql");
    let original = fs::read(&fixture).unwrap();
    fs::remove_file(&fixture).unwrap();
    repo.commit("missing data");
    fs::write(&fixture, vec![b'x'; 1024 * 1024 + 1]).unwrap();
    repo.commit("oversized data");
    fs::write(&fixture, original).unwrap();
    repo.commit("repaired candidate");

    for (base, expected) in [
        ("HEAD~4", "--base altersift.yml must be UTF-8"),
        ("HEAD~3", "--base altersift.yml: unknown field 'typo'"),
        ("HEAD~2", "--base fixtures.file is missing"),
        ("HEAD~1", "--base fixtures.file: Git blob exceeds"),
    ] {
        for command in ["diff", "check"] {
            let error = compare(&repo, &[command, "--base", base, "--head", "HEAD"]);
            assert!(error.contains(expected), "{error}");
            assert!(!error.contains("not implemented") && !error.contains("private_value"));
            assert!(!error.contains("SELECT") && !error.contains("Cliente demo"));
        }
    }
}

#[cfg(unix)]
#[test]
fn committed_fixture_links_are_rejected_even_if_the_worktree_is_safe() {
    use std::os::unix::fs::symlink;

    let repo = Repo::billing();
    let directory = repo.0.join("db/fixtures");
    let file = directory.join("base.sql");
    fs::rename(&file, directory.join("real.sql")).unwrap();
    symlink("real.sql", &file).unwrap();
    repo.commit("linked fixture");
    fs::remove_file(&file).unwrap();
    fs::rename(directory.join("real.sql"), &file).unwrap();
    fs::rename(&directory, repo.0.join("db/real")).unwrap();
    symlink("real", &directory).unwrap();
    repo.commit("linked parent");
    fs::remove_file(&directory).unwrap();
    fs::rename(repo.0.join("db/real"), &directory).unwrap();
    repo.commit("regular file and directory");
    for base in ["HEAD~1", "HEAD~2"] {
        let error = compare(&repo, &["check", "--base", base, "--head", "HEAD"]);
        assert!(
            error.contains("--base fixtures.file") && error.contains("expected a"),
            "{error}"
        );
    }
}

#[test]
fn migration_limits_and_names_use_the_committed_base_directory() {
    let repo = Repo::billing();
    let dir = repo.0.join("db/migrations");
    let file = dir.join("2_limit.up.sql");
    repo.commit("base");
    fs::write(&file, vec![b' '; 1024 * 1024]).unwrap();
    repo.commit("at the limit");
    fs::write(&file, vec![b' '; 1024 * 1024 + 1]).unwrap();
    repo.commit("over the limit");
    fs::rename(&file, dir.join("private_value.up.sql")).unwrap();
    let yaml = repo.0.join("altersift.yml");
    let changed = fs::read_to_string(&yaml)
        .unwrap()
        .replace("db/migrations", "other");
    fs::write(yaml, changed).unwrap();
    repo.commit("ambiguous version and redirected candidate");

    for command in ["diff", "check"] {
        let valid = compare(&repo, &[command, "--base", "HEAD~3", "--head", "HEAD~2"]);
        assert!(
            valid.contains("Up migrations: --base 1 --head 2"),
            "{valid}"
        );
        assert!(valid.contains("not implemented"));
        for (base, head, side, reason) in [
            ("HEAD~3", "HEAD~1", "--head", "1048576 bytes"),
            ("HEAD~1", "HEAD~3", "--base", "1048576 bytes"),
            ("HEAD~3", "HEAD", "--head", "numeric version"),
        ] {
            let error = compare(&repo, &[command, "--base", base, "--head", head]);
            assert!(
                error.contains(&format!("{side} migrations.directory")),
                "{error}"
            );
            assert!(error.contains(reason), "{error}");
            assert!(!error.contains("private_value") && !error.contains("not implemented"));
        }
    }
}

#[cfg(unix)]
#[test]
fn migration_links_cannot_disappear_from_either_history() {
    use std::os::unix::fs::symlink;

    let repo = Repo::billing();
    let dir = repo.0.join("db/migrations");
    repo.commit("base");
    symlink("0001_invoices.up.sql", dir.join("2_link.up.sql")).unwrap();
    repo.commit("linked migration");
    fs::rename(&dir, repo.0.join("db/real")).unwrap();
    symlink("real", &dir).unwrap();
    repo.commit("linked directory");
    for (base, head, side, reason) in [
        ("HEAD~2", "HEAD~1", "--head", "symbolic links"),
        ("HEAD~1", "HEAD~2", "--base", "symbolic links"),
        ("HEAD~2", "HEAD", "--head", "expected a directory"),
        ("HEAD", "HEAD~2", "--base", "expected a directory"),
    ] {
        let error = compare(&repo, &["check", "--base", base, "--head", head]);
        assert!(
            error.contains(&format!("{side} migrations.directory")),
            "{error}"
        );
        assert!(
            error.contains(reason) && !error.contains("not implemented"),
            "{error}"
        );
    }
}

#[test]
fn missing_and_non_commit_revisions_identify_the_failed_argument() {
    let repo = Repo::new();
    // Git treats everything after ':' as a literal path, including a peel suffix.
    fs::create_dir(repo.0.join("nested^{commit}")).unwrap();
    fs::write(repo.0.join("nested^{commit}/demo"), "synthetic").unwrap();
    repo.git(&["add", "."]);
    repo.git(&["commit", "-qm", "one"]);
    for command in ["diff", "check"] {
        for (base, head, flag) in [
            ("missing-private-value", "HEAD", "--base"),
            ("HEAD", "missing-private-value", "--head"),
            ("HEAD^{tree}", "HEAD", "--base"),
            ("HEAD:nested", "HEAD", "--base"),
            (":staged", "HEAD", "--base"),
            ("HEAD", "--help", "--head"),
        ] {
            let error = compare(
                &repo,
                &[
                    command,
                    &format!("--base={base}"),
                    &format!("--head={head}"),
                ],
            );
            assert!(error.contains(&format!("cannot resolve {flag}")), "{error}");
            assert!(error.contains("fetch") && error.contains("history"));
            assert!(!error.contains("missing-private-value") && !error.contains("not implemented"));
        }
    }
}

#[test]
fn a_shallow_clone_stays_shallow_when_the_deployed_commit_is_missing() {
    let origin = Repo::new();
    origin.git(&["commit", "--allow-empty", "-qm", "base"]);
    let base = origin.git(&["rev-parse", "HEAD"]);
    origin.git(&["commit", "--allow-empty", "-qm", "head"]);
    // Use the local transport so Git respects depth without contacting a server.
    origin.git(&[
        "clone",
        "--no-local",
        "--depth=1",
        "--no-checkout",
        ".",
        "shallow",
    ]);
    let shallow = Repo(origin.0.join("shallow"));
    let error = compare(&shallow, &["check", "--base", &base, "--head", "HEAD"]);
    assert!(
        error.contains("cannot resolve --base") && error.contains("shallow"),
        "{error}"
    );
    assert_eq!(
        shallow.git(&["rev-parse", "--is-shallow-repository"]),
        "true"
    );
    assert_eq!(shallow.git(&["rev-list", "--count", "HEAD"]), "1");
    assert!(!shallow.0.join(".git/FETCH_HEAD").exists());
}
