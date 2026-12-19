use std::fs;
use std::path::PathBuf;
use std::process::{self, Command};
use std::sync::atomic::{AtomicUsize, Ordering};

const EXAMPLE: &str = include_str!("../src/altersift.example.yml");

struct Project(PathBuf);

impl Project {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!("altersift-init-{}-{id}", process::id()));
        fs::create_dir(&root).unwrap();
        Self(root)
    }

    fn config(&self) -> PathBuf {
        self.0.join("altersift.yml")
    }

    fn init(&self, code: i32) -> String {
        let output = Command::new(env!("CARGO_BIN_EXE_altersift"))
            .arg("init")
            .env_clear()
            .env("PATH", "")
            .current_dir(&self.0)
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(code), "{output:?}");
        if code == 0 {
            assert!(output.stderr.is_empty());
            String::from_utf8(output.stdout).unwrap()
        } else {
            assert!(output.stdout.is_empty());
            let message = String::from_utf8(output.stderr).unwrap();
            assert!(message.contains("altersift.yml"));
            assert!(!message.contains("SELECT") && !message.contains("private_value"));
            message
        }
    }

    fn reject(&self, yaml: &str, reason: &str) {
        fs::write(self.config(), yaml).unwrap();
        let error = self.init(2);
        assert!(error.contains(reason), "expected {reason:?} in {error:?}");
        assert_eq!(fs::read_to_string(self.config()).unwrap(), yaml);
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

#[test]
fn creates_a_valid_example_and_preserves_existing_edits() {
    let project = Project::new();
    assert!(project.init(0).contains("Created"));
    let original = fs::read_to_string(project.config()).unwrap();
    assert_eq!(original, EXAMPLE);
    assert!(project.init(0).contains("unchanged"));
    assert_eq!(fs::read_to_string(project.config()).unwrap(), original);

    let custom = format!("# keep this comment\n{original}")
        .replace("120s", "2m")
        .replace("2s", "500ms")
        .replace("db/migrations", "./custom/migrations");
    fs::write(project.config(), &custom).unwrap();
    let modified = fs::metadata(project.config()).unwrap().modified().unwrap();
    assert!(project.init(0).contains("unchanged"));
    assert_eq!(fs::read_to_string(project.config()).unwrap(), custom);
    assert_eq!(
        fs::metadata(project.config()).unwrap().modified().unwrap(),
        modified
    );
    assert_eq!(fs::read_dir(&project.0).unwrap().count(), 1);
}

#[test]
fn rejects_unknown_keys_at_every_level_without_printing_values() {
    let project = Project::new();
    for key in [
        "version",
        "major",
        "directory: db/migrations",
        "file",
        "required_services",
        "sql",
        "fail_on",
        "lock_timeout",
    ] {
        let line = EXAMPLE
            .lines()
            .find(|line| line.trim_start().starts_with(key))
            .unwrap();
        let indent = &line[..line.len() - line.trim_start().len()];
        let yaml = EXAMPLE.replacen(line, &format!("{indent}typo: private_value\n{line}"), 1);
        project.reject(&yaml, "unknown field 'typo'");
    }
    project.reject(&EXAMPLE.replace("Q002", "Q999"), "policy.overrides");
}

#[test]
fn rejects_duplicate_keys_checks_and_services() {
    let project = Project::new();
    project.reject(&format!("{EXAMPLE}version: 1\n"), "duplicate YAML key");
    project.reject(
        &EXAMPLE.replace("Q002: warning", "Q002: warning\n    Q002: error"),
        "duplicate YAML key",
    );
    project.reject(
        &EXAMPLE.replace("no_negative_totals", "invoice_count"),
        "duplicate checks.id",
    );
    project.reject(
        &EXAMPLE.replace("reporting", "billing"),
        "duplicate service",
    );
}

#[test]
fn rejects_invalid_documents_and_unsupported_values() {
    let project = Project::new();
    project.reject("version: [private_value", "line");
    project.reject(&format!("{EXAMPLE}---\n{EXAMPLE}"), "one YAML document");
    project.reject(&EXAMPLE.replace("version: 1", "version: 2"), "version");
    project.reject(&EXAMPLE.replace("major: 17", "major: 16"), "postgres.major");
    project.reject(&EXAMPLE.replace("per_file", "off"), "transaction");
    project.reject(
        &EXAMPLE.replace("unchanged", "private_value"),
        "checks.expect",
    );
    project.reject(
        &EXAMPLE.replace("fail_on: error", "fail_on: ignore"),
        "policy.fail_on",
    );
    project.reject(
        &EXAMPLE.replace("  run_timeout: 120s\n", ""),
        "missing field 'run_timeout'",
    );
    project.reject(&"#".repeat(1024 * 1024 + 1), "1 MiB");
}

#[test]
fn does_not_coerce_strings_to_integers_or_null_to_an_empty_collection() {
    let project = Project::new();
    project.reject(&EXAMPLE.replace("version: 1", "version: '1'"), "version");
    project.reject(
        &EXAMPLE.replace("major: 17", "major: '17'"),
        "postgres.major",
    );
    project.reject(
        &EXAMPLE.replace("expect: 0", "expect: '0'"),
        "checks.expect",
    );

    let checks = EXAMPLE
        .split_once("checks:")
        .unwrap()
        .1
        .split_once("policy:")
        .unwrap()
        .0;
    let empty = EXAMPLE
        .replace(checks, " []\n")
        .replace("[billing, reporting]", "[]")
        .replace("overrides:\n    Q002: warning", "overrides: {}");
    fs::write(project.config(), &empty).unwrap();
    project.init(0);
    for field in ["checks: []", "required_services: []", "overrides: {}"] {
        let name = field.split_once(':').unwrap().0;
        project.reject(&empty.replace(field, &format!("{name}: null")), "line");
    }
}

#[test]
fn rejects_nonlocal_paths_even_if_the_files_do_not_exist() {
    let project = Project::new();
    for (path, bad, field) in [
        ("db/migrations", "../outside", "migrations.directory"),
        ("db/fixtures/base.sql", "/tmp/base.sql", "fixtures.file"),
        ("db/queries", "db/../../queries", "contracts.directory"),
        ("db/queries", r"C:\queries", "contracts.directory"),
        ("db/migrations", "''", "migrations.directory"),
        ("reporting", "../reporting", "required_services"),
    ] {
        project.reject(&EXAMPLE.replace(path, bad), field);
    }
}

#[test]
fn rejects_invalid_timeouts_in_each_limit() {
    let project = Project::new();
    for (field, bad) in [
        ("run_timeout: 120s", "0s"),
        ("statement_timeout: 10s", "-1s"),
        ("lock_timeout: 2s", "2weeks"),
        ("lock_timeout: 2s", "1.5s"),
        ("run_timeout: 120s", "18446744073709551615h"),
    ] {
        let name = field.split_once(':').unwrap().0;
        project.reject(&EXAMPLE.replace(field, &format!("{name}: {bad}")), name);
    }
    project.reject(&EXAMPLE.replace("120s", "120"), "line");
}

#[cfg(unix)]
#[test]
fn refuses_symlinks_including_dangling_links_and_service_directories() {
    use std::os::unix::fs::symlink;
    let outside = Project::new();
    let project = Project::new();
    symlink(outside.config(), project.config()).unwrap();
    assert!(project.init(2).contains("symlink"));
    assert!(!outside.config().exists());
    fs::write(outside.config(), EXAMPLE).unwrap();
    assert!(project.init(2).contains("symlink"));
    assert_eq!(fs::read_to_string(outside.config()).unwrap(), EXAMPLE);

    fs::remove_file(project.config()).unwrap();
    symlink(&outside.0, project.0.join("db")).unwrap();
    assert!(project.init(2).contains("symlink"));
    assert!(!project.config().exists());
    fs::remove_file(project.0.join("db")).unwrap();
    fs::create_dir_all(project.0.join("db/queries")).unwrap();
    symlink(&outside.0, project.0.join("db/queries/billing")).unwrap();
    project.reject(EXAMPLE, "contracts.required_services");
}
