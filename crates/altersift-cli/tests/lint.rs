use std::fs;
use std::path::PathBuf;
use std::process::{self, Command};
use std::sync::atomic::{AtomicUsize, Ordering};

struct Project(PathBuf);

impl Project {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!("altersift-lint-{}-{id}", process::id()));
        fs::create_dir(&root).unwrap();
        Self(root)
    }

    fn write(&self, name: &str, data: impl AsRef<[u8]>) {
        fs::write(self.0.join(name), data).unwrap();
    }

    fn lint(&self, files: &[&str], code: i32) -> String {
        let output = Command::new(env!("CARGO_BIN_EXE_altersift"))
            .current_dir(&self.0)
            .env_clear()
            .env("PATH", "")
            .arg("lint")
            .args(files)
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(code), "{output:?}");
        assert!(output.stdout.is_empty());
        let report = String::from_utf8(output.stderr).unwrap();
        assert!(!report.contains("private_marker"));
        assert!(!report.contains("not implemented"));
        let label = ["pass", "fail", "incomplete"][code as usize];
        assert!(report.contains(&format!("lint: {label}.")), "{report}");
        report
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

#[test]
fn checks_files_without_git_configuration_or_external_commands() {
    let project = Project::new();
    let sql = "CREATE TABLE t (note text DEFAULT 'private_marker; DROP TABLE t;');";
    project.write("new table.sql", sql);
    let report = project.lint(&["new table.sql"], 0);
    assert!(report.contains("Static SQL checks only"));
    assert!(!report.contains("S00"));
    assert_eq!(fs::read_dir(&project.0).unwrap().count(), 1);
    assert_eq!(
        fs::read_to_string(project.0.join("new table.sql")).unwrap(),
        sql
    );
}

#[test]
fn billing_warnings_pass_without_reading_local_policy() {
    let project = Project::new();
    project.write("altersift.yml", "private_marker: [");
    project.write(
        "billing.sql",
        include_str!("../../../examples/billing/changes/0002_invoice_fields.up.sql"),
    );
    let report = project.lint(&["billing.sql"], 0);
    assert!(report.contains("billing.sql:1: warning S005 [public.invoices.customer_name]"));
    assert!(report.contains("billing.sql:2: warning S006 [public.invoices.total_cents]"));
}

#[test]
fn column_drop_blocks_at_the_statement_line_after_a_quoted_semicolon() {
    let project = Project::new();
    project.write(
        "drop.sql",
        "CREATE TABLE t (note text DEFAULT 'a;b');\r\n-- café\r\nALTER TABLE t DROP COLUMN note;",
    );
    let report = project.lint(&["drop.sql"], 1);
    assert!(report.contains("drop.sql:3: error S003 [t.note]"));
    assert!(report.contains("Remove references"));
    assert_eq!(report.matches("S00").count(), 1);
}

#[test]
fn invalid_syntax_blocks_but_valid_unsupported_sql_is_incomplete() {
    let project = Project::new();
    project.write(
        "bad.sql",
        "DROP TABLE t;\nALTER TABLE t DROP COLUMN 'private_marker';",
    );
    project.write("valid.sql", "-- comment\nSELECT 'private_marker;';");
    let bad = project.lint(&["bad.sql"], 1);
    assert!(bad.contains("bad.sql:1: error S001"));
    assert!(!bad.contains("S002") && !bad.contains("unsupported"));
    let valid = project.lint(&["valid.sql"], 2);
    assert!(valid.contains("valid.sql:2: incomplete"));
    assert!(valid.contains("unsupported operation"));
    assert!(!valid.contains("S001"));
}

#[test]
fn incomplete_files_preserve_all_findings_in_stable_path_order() {
    let project = Project::new();
    project.write("a.sql", "DROP TABLE a;");
    project.write(
        "mixed.sql",
        "ALTER TABLE b DROP x, DROP CONSTRAINT c, ALTER y SET DEFAULT 1;\nTRUNCATE b;",
    );
    project.write("z.sql", "ALTER TABLE z RENAME TO w;");
    let report = project.lint(&["z.sql", "mixed.sql", "missing.sql", "a.sql"], 2);
    assert_eq!(
        report,
        project.lint(&["a.sql", "missing.sql", "mixed.sql", "z.sql"], 2)
    );
    assert!(report.contains("a.sql:1: error S002"));
    assert!(report.contains("missing.sql: incomplete"));
    assert!(report.contains("mixed.sql:1: error S003"));
    assert!(report.contains("mixed.sql:2: error S004"));
    assert!(report.contains("z.sql:1: warning S005"));
    assert_eq!(report.matches("mixed.sql:1: incomplete").count(), 1);
    assert!(report.find("mixed.sql:1: incomplete").unwrap() < report.find("mixed.sql:2:").unwrap());
    assert!(!report.contains("S001"));
    assert!(project.lint(&["mixed.sql"], 2).contains("S003"));
    assert!(project.lint(&["missing.sql", "a.sql"], 2).contains("S002"));
    project.write("z.sql", "DROP TABLE z;");
    assert!(project.lint(&["missing.sql", "z.sql"], 2).contains("S002"));
}

#[test]
fn rejects_invalid_input_without_converting_it_to_syntax_errors() {
    let project = Project::new();
    project.write("bytes.sql", b"private_marker\xff");
    project.write("nul.sql", b"private_marker\0");
    project.write("limit.sql", vec![b' '; 1024 * 1024]);
    project.lint(&["limit.sql"], 0);
    project.write("large.sql", vec![b' '; 1024 * 1024 + 1]);
    for (file, reason) in [
        ("bytes.sql", "UTF-8"),
        ("nul.sql", "NUL"),
        ("large.sql", "1 MiB"),
        (".", "regular file"),
    ] {
        let report = project.lint(&[file], 2);
        assert!(report.contains(reason), "{report}");
        assert!(!report.contains("S001"));
    }
}

#[cfg(unix)]
#[test]
fn refuses_file_symlinks_and_escapes_control_characters_in_paths() {
    let project = Project::new();
    project.write("actual.sql", "DROP TABLE t;");
    std::os::unix::fs::symlink("actual.sql", project.0.join("link.sql")).unwrap();
    let report = project.lint(&["link.sql", "absent\nfile.sql"], 2);
    assert!(report.contains("symlink"));
    assert!(!report.contains("S002"));
    assert!(report.contains(r"absent\nfile.sql"));
}
