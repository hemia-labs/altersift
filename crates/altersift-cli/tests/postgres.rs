mod support;

use std::fs;
use std::process::Command;
use support::Repo;

#[test]
#[ignore = "requires Docker and the pinned PostgreSQL image"]
fn comparisons_verify_the_live_server_in_their_own_container() {
    let repo = Repo::billing();
    repo.commit("deployed");
    fs::write(
        repo.0.join("db/migrations/0002_new.up.sql"),
        "CREATE TABLE synthetic (id integer);",
    )
    .unwrap();
    repo.commit("candidate");

    for mode in ["diff", "check"] {
        let output = Command::new(env!("CARGO_BIN_EXE_altersift"))
            .current_dir(&repo.0)
            .args([mode, "--base", "HEAD~1", "--head", "HEAD"])
            .env("PGHOST", "/missing-altersift-test")
            .env("PGPORT", "invalid")
            .env("DATABASE_URL", "invalid-external-target")
            .output()
            .unwrap();
        let log = String::from_utf8(output.stderr).unwrap();
        assert_eq!(output.status.code(), Some(2), "{log}");
        assert!(output.stdout.is_empty());
        assert!(log.contains("New up migrations: 1"));
        assert!(log.contains(concat!(
            "PostgreSQL 17.12 (server_version_num 170012), image: ",
            "postgres:17.12-bookworm@sha256:b05ed042e6779f57c6a9b67eb475035c254a7ac8b6dfb1280491aa5bd83da3b8"
        )), "{log}");
        assert!(log.contains("SQL checks are pending"));
        assert!(!log.contains("invalid-external-target") && !log.contains("CREATE TABLE"));
    }
    assert!(repo.git(&["status", "--porcelain"]).is_empty());
}
