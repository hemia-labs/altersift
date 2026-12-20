use altersift_core::{Coverage, Revision, RunResult, RunStatus, Severity};
use altersift_parser::ParseError;
use altersift_rules::lint::{analyze, analyze_file};

const FILE: &str = "db/migrations/0002_invoice_fields.up.sql";

fn lint(sql: &str) -> RunResult {
    analyze(Revision::Head, FILE, sql).unwrap()
}

fn diagnostics(result: &RunResult) -> Vec<(&str, Severity, Option<&str>, usize)> {
    result
        .findings
        .iter()
        .map(|f| {
            assert_eq!(f.stage, "lint");
            assert_eq!(f.primary.path, FILE);
            assert_eq!(f.primary.revision, Revision::Head);
            assert!(f.service.is_none() && f.query_id.is_none() && f.sqlstate.is_none());
            assert!(f.related.is_empty());
            assert!(!f.message.is_empty() && !f.advice.is_empty());
            (f.code, f.severity, f.object.as_deref(), f.primary.line)
        })
        .collect()
}

#[test]
fn syntax_failure_is_a_single_file_error_without_sql_or_partial_results() {
    let result = lint("DROP TABLE old_rows;\nALTER TABLE invoices DROP COLUMN 'private_marker';");
    assert_eq!(diagnostics(&result), [("S001", Severity::Error, None, 1)]);
    assert_eq!(result.status(Severity::Error), RunStatus::Fail);
    let report = format!("{result:?}");
    assert!(!report.contains("private_marker"));
    assert!(!report.contains("old_rows"));
    assert_eq!(
        analyze(Revision::Head, FILE, "SELECT \0"),
        Err(ParseError::NulByte)
    );
}

#[test]
fn table_removals_and_truncations_report_each_target_in_source_order() {
    let result = lint(
        "-- café\r\nDROP TABLE IF EXISTS z, public.a CASCADE;\r\n\
         TRUNCATE TABLE ONLY invoices, public.items RESTART IDENTITY;",
    );
    assert_eq!(
        diagnostics(&result),
        [
            ("S002", Severity::Error, Some("z"), 2),
            ("S002", Severity::Error, Some("public.a"), 2),
            ("S004", Severity::Error, Some("invoices"), 3),
            ("S004", Severity::Error, Some("public.items"), 3),
        ]
    );
    assert_eq!(result.status(Severity::Error), RunStatus::Fail);
}

#[test]
fn dropping_a_column_blocks_even_when_other_actions_are_safe_or_warnings() {
    let result = lint(
        "ALTER TABLE public.invoices
         ALTER COLUMN total TYPE bigint, ADD COLUMN label text,
         DROP COLUMN IF EXISTS note, DROP obsolete;",
    );
    assert_eq!(
        diagnostics(&result),
        [
            ("S003", Severity::Error, Some("public.invoices.note"), 1),
            ("S003", Severity::Error, Some("public.invoices.obsolete"), 1),
            ("S006", Severity::Warning, Some("public.invoices.total"), 1),
        ]
    );
    assert_eq!(result.status(Severity::Error), RunStatus::Fail);
}

#[test]
fn billing_changes_warn_on_the_original_column_names() {
    let result = lint(include_str!(
        "../../../examples/billing/changes/0002_invoice_fields.up.sql"
    ));
    assert_eq!(
        diagnostics(&result),
        [
            (
                "S005",
                Severity::Warning,
                Some("public.invoices.customer_name"),
                1
            ),
            (
                "S006",
                Severity::Warning,
                Some("public.invoices.total_cents"),
                2
            ),
        ]
    );
    assert_eq!(result.status(Severity::Error), RunStatus::Pass);
    assert_eq!(result.status(Severity::Warning), RunStatus::Fail);
}

#[test]
fn table_rename_keeps_the_revision_and_quoted_name_components() {
    let result = analyze(
        Revision::Base,
        FILE,
        "/* a */\rALTER TABLE \"a.b\".\"Old\"\"Name\" RENAME TO new_name;",
    )
    .unwrap();
    let [rename] = result.findings.as_slice() else {
        panic!("expected a single rename")
    };
    assert_eq!(rename.code, "S005");
    assert_eq!(rename.severity, Severity::Warning);
    assert_eq!(rename.primary.revision, Revision::Base);
    assert_eq!(rename.primary.line, 2);
    assert_eq!(rename.object.as_deref(), Some(r#""a.b"."Old""Name""#));
}

#[test]
fn identifiers_cannot_inject_an_extra_diagnostic_line() {
    let result = lint("ALTER TABLE invoices DROP COLUMN \"line\nbreak\";");
    assert_eq!(
        diagnostics(&result),
        [(
            "S003",
            Severity::Error,
            Some(r#"invoices."line\nbreak""#),
            1
        )]
    );
}

#[test]
fn creating_tables_and_adding_columns_do_not_trigger_rules_from_text() {
    for sql in [
        include_str!("../../../examples/billing/db/migrations/0001_invoices.up.sql"),
        "ALTER TABLE invoices ADD COLUMN note text DEFAULT 'old; TRUNCATE invoices;';",
        "/* DROP TABLE invoices; */ CREATE TABLE t (id bigint);",
        "-- ALTER TABLE t DROP COLUMN x, ALTER y TYPE bigint;\n;",
    ] {
        let result = lint(sql);
        assert!(result.findings.is_empty());
        assert_eq!(result.status(Severity::Warning), RunStatus::Pass);
    }
}

#[test]
fn unsupported_operations_mark_coverage_incomplete_without_false_positives() {
    for sql in [
        "DROP VIEW totals;",
        "ALTER TABLE invoices DROP CONSTRAINT amount_positive;",
        "DELETE FROM invoices;",
        "ALTER INDEX invoices_pkey RENAME TO new_key;",
        "ALTER TABLE invoices ALTER COLUMN amount SET DEFAULT 0;",
        "CREATE FUNCTION clear_rows() RETURNS void LANGUAGE sql AS $$ TRUNCATE invoices; $$;",
    ] {
        let result = lint(sql);
        assert_eq!(result.coverage, Coverage::Incomplete);
        assert!(result.findings.is_empty());
    }
}

#[test]
fn incomplete_coverage_preserves_findings_on_both_sides_of_an_unknown_action() {
    let result = lint("ALTER TABLE t DROP COLUMN a, DROP CONSTRAINT c, ALTER b TYPE text;");
    assert_eq!(result.status(Severity::Error), RunStatus::Incomplete);
    assert_eq!(
        diagnostics(&result),
        [
            ("S003", Severity::Error, Some("t.a"), 1),
            ("S006", Severity::Warning, Some("t.b"), 1),
        ]
    );
}

#[test]
fn coverage_gaps_point_to_distinct_statement_lines_without_exposing_sql() {
    let sql = "SELECT 1; SELECT 2;\nDROP TABLE t;\n-- comment\nSELECT 'private_marker';";
    let report = analyze_file(Revision::Head, FILE, sql).unwrap();
    assert_eq!(report.unsupported_lines, [1, 4]);
    assert_eq!(report.result, lint(sql));
    assert_eq!(report.result.status(Severity::Error), RunStatus::Incomplete);
    assert!(!format!("{report:?}").contains("private_marker"));
}
