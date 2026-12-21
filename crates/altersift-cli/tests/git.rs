mod support;

use std::fs;
use std::process::Command;
use support::Repo;

const NO_DOCKER: &str = "cannot start temporary PostgreSQL 17";

fn compare(repo: &Repo, args: &[&str]) -> String {
    compare_with_status(repo, args, 2)
}

fn compare_with_status(repo: &Repo, args: &[&str], status: i32) -> String {
    compare_with_path(repo, args, std::env::var_os("PATH").unwrap(), status)
}

fn compare_with_path(
    repo: &Repo,
    args: &[&str],
    path: impl AsRef<std::ffi::OsStr>,
    status: i32,
) -> String {
    let output = Command::new(env!("CARGO_BIN_EXE_altersift"))
        .current_dir(&repo.0)
        .env_clear()
        .env("PATH", path)
        .env("DOCKER_HOST", "unix:///missing-altersift-test/docker.sock")
        .args(args)
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(status), "{args:?}: {output:?}");
    assert!(output.stdout.is_empty());
    String::from_utf8(output.stderr).unwrap()
}

fn billing_demo(parent: &Repo) -> Command {
    let mut prepare = Command::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../examples/billing/prepare.sh"
    ));
    prepare
        .current_dir(&parent.0)
        .env_clear()
        .env("PATH", std::env::var_os("PATH").unwrap())
        .env("GIT_DIR", parent.0.join(".git"))
        .env("GIT_WORK_TREE", &parent.0);
    prepare
}

#[test]
fn rejects_remote_docker_without_echoing_the_endpoint() {
    let repo = Repo::billing();
    repo.commit("deployed");
    let output = Command::new(env!("CARGO_BIN_EXE_altersift"))
        .current_dir(&repo.0)
        .args(["diff", "--base", "HEAD", "--head", "HEAD"])
        .env("DOCKER_HOST", "tcp://private-value.invalid:2375")
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2));
    let log = String::from_utf8(output.stderr).unwrap();
    assert!(log.contains("local Docker Unix socket"));
    assert!(!log.contains("private-value"));
}

#[test]
fn billing_demo_compares_both_candidates_to_the_same_deployed_commit() {
    let parent = Repo::new();
    let output = billing_demo(&parent).arg("billing demo").output().unwrap();
    assert!(output.status.success(), "{output:?}");
    assert!(parent.git(&["tag", "--list"]).is_empty());
    let demo = Repo(parent.0.join("billing demo"));
    let base = demo.git(&["rev-parse", "v1.0.0"]);
    let query = "db/queries/billing/get_customer.sql";
    let migration = "db/migrations/0002_invoice_fields.up.sql";
    assert_eq!(demo.git(&["rev-list", "--count", "HEAD"]), "2");
    assert_eq!(
        demo.git(&["diff", "--name-status", "v1.0.0", "HEAD"]),
        format!("A\t{migration}\nM\t{query}")
    );
    assert_eq!(
        demo.git(&["diff", "--name-status", "v1.0.0", "queries-only"]),
        format!("M\t{query}")
    );
    let change = demo.git(&["show", &format!("HEAD:{migration}")]);
    assert!(change.contains("RENAME COLUMN customer_name TO display_name"));
    assert!(change.contains("ALTER COLUMN total_cents TYPE bigint"));
    for (reference, projection) in [
        ("v1.0.0", "customer_name"),
        ("HEAD", "display_name"),
        ("queries-only", "customer_name AS display_name"),
    ] {
        let sql = demo.git(&["show", &format!("{reference}:{query}")]);
        assert!(sql == format!("SELECT {projection} FROM public.invoices WHERE id = $1;"));
    }

    for (reference, count) in [("HEAD", 1), ("queries-only", 0)] {
        let head = demo.git(&["rev-parse", reference]);
        assert_eq!(demo.git(&["rev-parse", &format!("{reference}^")]), base);
        for mode in ["diff", "check"] {
            let log = compare(&demo, &[mode, "--base", "v1.0.0", "--head", reference]);
            assert!(
                log.contains(&format!("--base {base} --head {head}")),
                "{log}"
            );
            assert!(log.contains(&format!("New up migrations: {count}\n")));
            let versions: Vec<_> = log
                .lines()
                .filter_map(|line| line.strip_prefix("New migration version: "))
                .collect();
            assert_eq!(versions, vec!["2"; count]);
            assert_eq!(
                log.contains("Query contracts: --base 2 --head 2"),
                mode == "check"
            );
            assert!(log.contains(NO_DOCKER) && !log.contains("H00"));
            assert!(!log.contains("SELECT") && !log.contains("ALTER TABLE"));
        }
    }
    assert!(demo.git(&["status", "--porcelain"]).is_empty());
}

#[test]
fn billing_demo_refuses_to_reuse_an_existing_directory() {
    let parent = Repo::new();
    let file = parent.0.join("altersift.yml");
    fs::write(&file, "keep").unwrap();
    let output = billing_demo(&parent).arg(".").output().unwrap();
    assert!(!output.status.success());
    assert_eq!(fs::read_to_string(file).unwrap(), "keep");
    assert_eq!(parent.git(&["status", "--porcelain"]), "?? altersift.yml");
    assert!(parent.git(&["tag", "--list"]).is_empty());
}

#[test]
fn unavailable_git_is_not_reported_as_a_missing_revision() {
    let repo = Repo::new();
    let error = compare_with_path(&repo, &["check", "--base", "v1", "--head", "HEAD"], "", 2);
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
        assert!(error.contains(&format!("altersift {}: {NO_DOCKER}", args[0])));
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
    assert!(error.contains("altersift init") && !error.contains(NO_DOCKER));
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
    assert!(!error.contains(NO_DOCKER) && !error.contains("private_value"));
    let diff = compare(&repo, &["diff", "--base", "HEAD~1", "--head", "HEAD"]);
    assert!(
        diff.contains(&format!("altersift diff: {NO_DOCKER}")),
        "{diff}"
    );
    let control = compare(&repo, &["check", "--base", "HEAD", "--head", "HEAD~1"]);
    assert!(
        control.contains(&format!("altersift check: {NO_DOCKER}")),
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
            assert!(!error.contains(NO_DOCKER) && !error.contains("private_value"));
            assert!(!error.contains("SELECT") && !error.contains("Demo customer"));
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
        assert!(valid.contains(NO_DOCKER));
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
            assert!(!error.contains("private_value") && !error.contains(NO_DOCKER));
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
            error.contains(reason) && !error.contains(NO_DOCKER),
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
            assert!(!error.contains("missing-private-value") && !error.contains(NO_DOCKER));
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

#[test]
fn history_blocks_edits_renames_and_removals_in_both_modes() {
    let repo = Repo::billing();
    let dir = repo.0.join("db/migrations");
    let file = dir.join("0001_invoices.up.sql");
    let original = fs::read(&file).unwrap();
    repo.commit("deployed");
    fs::write(&file, "private_value").unwrap();
    repo.commit("modified");
    fs::write(&file, original).unwrap();
    let renamed = dir.join("1_private_value.up.sql");
    fs::rename(&file, &renamed).unwrap();
    repo.commit("renamed");
    fs::remove_file(renamed).unwrap();
    repo.commit("removed");

    for command in ["diff", "check"] {
        for (head, reason) in [
            ("HEAD~2", "modified"),
            ("HEAD~1", "renamed"),
            ("HEAD", "removed"),
        ] {
            let error =
                compare_with_status(&repo, &[command, "--base", "HEAD~3", "--head", head], 1);
            assert!(error.contains("H001") && error.contains(reason), "{error}");
            assert!(error.contains("corrective migration"));
            assert!(!error.contains("H002") && !error.contains("New up migrations"));
            assert!(!error.contains(NO_DOCKER) && !error.contains("private_value"));
        }
    }
}

#[test]
fn history_distinguishes_insertions_and_duplicates_from_a_valid_suffix() {
    let repo = Repo::billing();
    let dir = repo.0.join("db/migrations");
    repo.commit("base");
    fs::write(dir.join("10_later.up.sql"), "SELECT 10;").unwrap();
    repo.commit("append");
    fs::write(dir.join("2_inserted.up.sql"), "synthetic").unwrap();
    repo.commit("interleave");
    fs::write(dir.join("0002_extra.up.sql"), "synthetic").unwrap();
    repo.commit("repeat");

    for command in ["diff", "check"] {
        let valid = compare(&repo, &[command, "--base", "HEAD~3", "--head", "HEAD~2"]);
        assert!(
            valid.contains("New up migrations: 1\nNew migration version: 10\n"),
            "{valid}"
        );
        assert!(valid.contains(NO_DOCKER) && !valid.contains("H00"));
        for (base, head, side, cause) in [
            ("HEAD~2", "HEAD~1", "--head", "inserted"),
            ("HEAD~1", "HEAD", "--head", "repeated"),
            ("HEAD", "HEAD~1", "--base", "repeated"),
        ] {
            let error = compare_with_status(&repo, &[command, "--base", base, "--head", head], 1);
            assert!(
                error.contains(&format!("H002 ({side})")) && error.contains(cause),
                "{error}"
            );
            assert!(!error.contains("H001") && !error.contains(NO_DOCKER));
        }
    }
}

#[test]
fn an_expired_base_deadline_preserves_history_findings_without_starting_docker() {
    let repo = Repo::billing();
    let yaml = repo.0.join("altersift.yml");
    let original = fs::read_to_string(&yaml).unwrap();
    fs::write(&yaml, original.replace("120s", "1ms")).unwrap();
    repo.commit("short run limit");
    fs::write(&yaml, original).unwrap();
    fs::write(
        repo.0.join("db/migrations/0001_invoices.up.sql"),
        "private_value",
    )
    .unwrap();
    repo.commit("change deployed migration and raise the limit");

    for mode in ["diff", "check"] {
        let log = compare(&repo, &[mode, "--base", "HEAD~1", "--head", "HEAD"]);
        assert!(log.contains("H001") && log.contains("run timeout exceeded"));
        assert!(!log.contains(NO_DOCKER) && !log.contains("private_value"));
    }
}

#[test]
fn history_findings_survive_incomplete_contract_coverage() {
    let repo = Repo::billing();
    fs::remove_dir_all(repo.0.join("db/queries/reporting")).unwrap();
    repo.commit("missing required service");
    fs::write(
        repo.0.join("db/migrations/0001_invoices.up.sql"),
        "private_value",
    )
    .unwrap();
    fs::write(repo.0.join("db/migrations/0_early.up.sql"), "private_value").unwrap();
    repo.commit("rewrite and insert");
    let check = compare(&repo, &["check", "--base", "HEAD~1", "--head", "HEAD"]);
    assert!(
        check.contains("--base contracts.required_services[1]"),
        "{check}"
    );
    assert!(check.contains("H001") && check.contains("H002"));
    assert!(!check.contains("private_value") && !check.contains(NO_DOCKER));
    let diff = compare_with_status(&repo, &["diff", "--base", "HEAD~1", "--head", "HEAD"], 1);
    assert!(diff.contains("H001") && diff.contains("H002"));
    assert!(!diff.contains("contracts"));
}

#[test]
fn check_keeps_base_contracts_without_new_migrations_and_limits_each_git_blob() {
    let repo = Repo::billing();
    let file = repo.0.join("db/queries/billing/get_customer.sql");
    fs::write(&file, vec![b' '; 1024 * 1024]).unwrap();
    repo.commit("at the limit");
    fs::write(&file, vec![b' '; 1024 * 1024 + 1]).unwrap();
    repo.commit("over the limit");
    fs::remove_dir_all(repo.0.join("db/queries")).unwrap();
    repo.commit("delete all queries");

    let valid = compare(&repo, &["check", "--base", "HEAD~2", "--head", "HEAD"]);
    assert!(valid.contains("New up migrations: 0"), "{valid}");
    assert!(valid.contains("Query contracts: --base 2 --head 0"));
    assert!(valid.contains(NO_DOCKER) && !valid.contains("SELECT"));
    for (base, head, side) in [("HEAD~2", "HEAD~1", "--head"), ("HEAD~1", "HEAD", "--base")] {
        let error = compare(&repo, &["check", "--base", base, "--head", head]);
        assert!(
            error.contains(&format!("{side} contracts.directory")),
            "{error}"
        );
        assert!(error.contains("1048576 bytes") && !error.contains(NO_DOCKER));
        let diff = compare(&repo, &["diff", "--base", base, "--head", head]);
        assert!(diff.contains(NO_DOCKER) && !diff.contains("contracts"));
    }
}

#[cfg(unix)]
#[test]
fn check_rejects_contract_links_in_either_commit_even_with_a_regular_query() {
    use std::os::unix::fs::symlink;

    let repo = Repo::billing();
    repo.commit("regular queries");
    let link = repo.0.join("db/queries/billing/extra.sql");
    symlink("get_customer.sql", &link).unwrap();
    repo.commit("add a linked contract");
    fs::remove_file(link).unwrap();
    for (base, head, side) in [("HEAD~1", "HEAD", "--head"), ("HEAD", "HEAD~1", "--base")] {
        let error = compare(&repo, &["check", "--base", base, "--head", head]);
        assert!(
            error.contains(&format!("{side} contracts.directory")),
            "{error}"
        );
        assert!(error.contains("symbolic links") && !error.contains(NO_DOCKER));
    }
}

#[test]
fn invalid_delta_is_rejected_from_the_committed_bytes_before_docker() {
    let repo = Repo::billing();
    repo.commit("deployed");
    repo.git(&["tag", "deployed"]);
    let path = repo.0.join("db/migrations/2_change.up.sql");
    for (bytes, reason) in [
        (
            b"-- altersift:transaction=off\nSELECT 1; SELECT 'private_value';".as_slice(),
            "single-statement",
        ),
        (b"SELECT 1;\n-- altersift:transaction=off", "first line"),
        (b"BEGIN; SELECT 1; COMMIT;", "transaction control"),
        (b"\\quit", "valid UTF-8 SQL"),
        (b"SELECT 1;\xff", "valid UTF-8 SQL"),
    ] {
        fs::write(&path, bytes).unwrap();
        repo.commit("invalid delta");
        fs::write(&path, "SELECT 1;").unwrap();
        for mode in ["diff", "check"] {
            let log = compare(&repo, &[mode, "--base", "deployed", "--head", "HEAD"]);
            assert!(log.contains(reason), "{log}");
            assert!(!log.contains("private_value") && !log.contains(NO_DOCKER));
        }
    }
}

#[test]
fn a_fixture_cannot_opt_out_of_its_transaction() {
    let repo = Repo::billing();
    fs::write(
        repo.0.join("db/fixtures/base.sql"),
        "-- altersift:transaction=off\nSELECT 1;",
    )
    .unwrap();
    repo.commit("invalid fixture");
    let log = compare(&repo, &["check", "--base", "HEAD", "--head", "HEAD"]);
    assert!(log.contains("single-statement migration") && !log.contains(NO_DOCKER));
}
