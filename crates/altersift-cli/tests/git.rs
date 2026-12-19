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
    let repo = Repo::new();
    let config = repo.0.join("altersift.yml");
    fs::write(&config, "base contents").unwrap();
    repo.git(&["add", "altersift.yml"]);
    repo.git(&["commit", "-qm", "deployed"]);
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
