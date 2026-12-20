use std::path::Path;

use altersift_parser::{Operation, OperationKind::*, ParseError, QualifiedName, parse_operations};

const FILE: &str = "db/migrations/0002_invoice_fields.up.sql";

fn name(parts: &[&str]) -> QualifiedName {
    QualifiedName {
        parts: parts.iter().map(|s| s.to_string()).collect(),
    }
}

fn assert_source(op: &Operation, sql: &str, start: usize, line: usize, expected: &str) {
    assert_eq!(op.source.path, Path::new(FILE));
    assert_eq!(op.source.bytes, start..start + expected.len());
    assert_eq!(op.source.line, line);
    assert_eq!(&sql[op.source.bytes.clone()], expected);
}

#[test]
fn billing_migration_preserves_targets_and_original_byte_ranges() {
    let sql = include_str!("../../../examples/billing/changes/0002_invoice_fields.up.sql");
    let ops = parse_operations(FILE, sql).unwrap();
    assert_eq!(ops.len(), 2);
    let table = name(&["public", "invoices"]);
    assert_eq!(
        ops[0].kind,
        RenameColumn {
            table: table.clone(),
            column: "customer_name".into(),
            new_name: "display_name".into(),
        }
    );
    assert_eq!(
        ops[1].kind,
        AlterColumnType {
            table,
            column: "total_cents".into(),
            base_type: name(&["pg_catalog", "int8"]),
        }
    );
    let (first, second) = sql.trim_end().split_once(";\n").unwrap();
    assert_source(&ops[0], sql, 0, 1, first);
    assert_source(
        &ops[1],
        sql,
        first.len() + 2,
        2,
        second.trim_end_matches(';'),
    );
}

#[test]
fn offsets_count_utf8_bytes_and_skip_leading_comments_and_empty_statements() {
    let prefix = " ; -- 🧾; DROP TABLE ignored;\r\n/* outer /* nested; */\r\n */  ";
    let rename = r#"ALTER TABLE "Mixed.Case"."café" RENAME TO "new;name""#;
    let gap = " /* trailing ; */; ;\r\n-- next\r\n  ";
    let drop = r#"DROP /* inside */ TABLE "new;name""#;
    let sql = format!("{prefix}{rename}{gap}{drop}  -- end");
    let ops = parse_operations(FILE, &sql).unwrap();
    assert_eq!(ops.len(), 2);
    assert_source(&ops[0], &sql, prefix.len(), 3, rename);
    assert_source(
        &ops[1],
        &sql,
        prefix.len() + rename.len() + gap.len(),
        5,
        drop,
    );
    assert_eq!(
        ops[0].kind,
        RenameTable {
            table: name(&["Mixed.Case", "café"]),
            new_name: "new;name".into(),
        }
    );
    assert_eq!(
        ops[1].kind,
        DropTable {
            table: name(&["new;name"])
        }
    );
}

#[test]
fn line_numbers_follow_postgres_line_endings_without_normalizing_bytes() {
    let sql = "-- first\rDROP TABLE a;\r\n-- next\nTRUNCATE b";
    let ops = parse_operations(FILE, sql).unwrap();
    assert_source(&ops[0], sql, "-- first\r".len(), 2, "DROP TABLE a");
    assert_source(&ops[1], sql, sql.find("TRUNCATE").unwrap(), 4, "TRUNCATE b");
}

#[test]
fn strings_and_function_bodies_never_emit_nested_operations() {
    let literal = "SELECT 'it''s; DROP TABLE hidden;'";
    let quoted = "CREATE FUNCTION f() RETURNS text LANGUAGE sql AS $fn$\nSELECT 'a;b';\n$fn$";
    let atomic = "CREATE FUNCTION g() RETURNS int LANGUAGE sql BEGIN ATOMIC SELECT 1; END";
    let drop = "ALTER TABLE invoices DROP COLUMN obsolete";
    let sql = format!("{literal}; {quoted};\n{atomic};\n{drop};");
    let ops = parse_operations(FILE, &sql).unwrap();
    assert_eq!(ops.len(), 4);
    assert_source(&ops[0], &sql, 0, 1, literal);
    assert_source(&ops[1], &sql, literal.len() + 2, 1, quoted);
    assert_source(&ops[2], &sql, sql.find(atomic).unwrap(), 4, atomic);
    assert_source(&ops[3], &sql, sql.find(drop).unwrap(), 5, drop);
    assert!(ops[..3].iter().all(|op| op.kind == Unsupported));
    assert!(matches!(ops[3].kind, DropColumn { .. }));
    assert!(!format!("{ops:?}").contains("hidden"));
}

#[test]
fn multiple_table_targets_keep_qualification_and_order() {
    let sql =
        r#"DROP TABLE IF EXISTS "s.t".a, b CASCADE; TRUNCATE ONLY b, "s.t".a RESTART IDENTITY;"#;
    let ops = parse_operations(FILE, sql).unwrap();
    let a = name(&["s.t", "a"]);
    let b = name(&["b"]);
    assert_eq!(ops[0].source, ops[1].source);
    assert_eq!(ops[2].source, ops[3].source);
    assert_ne!(ops[1].source, ops[2].source);
    assert_eq!(
        ops.into_iter().map(|op| op.kind).collect::<Vec<_>>(),
        [
            DropTable { table: a.clone() },
            DropTable { table: b.clone() },
            TruncateTable { table: b },
            TruncateTable { table: a },
        ]
    );
}

#[test]
fn mixed_alter_table_actions_are_not_filtered_or_reordered() {
    let sql = "ALTER TABLE public.Invoices
               ADD COLUMN cents numeric(12, 2),
               DROP CONSTRAINT old_key,
               DROP COLUMN IF EXISTS amount,
               ALTER COLUMN price TYPE billing.money USING price::billing.money;";
    let ops = parse_operations(FILE, sql).unwrap();
    let table = name(&["public", "invoices"]);
    assert!(ops.iter().all(|op| op.source == ops[0].source));
    assert_eq!(
        ops.into_iter().map(|op| op.kind).collect::<Vec<_>>(),
        [
            AddColumn {
                table: table.clone(),
                column: "cents".into()
            },
            Unsupported,
            DropColumn {
                table: table.clone(),
                column: "amount".into()
            },
            AlterColumnType {
                table,
                column: "price".into(),
                base_type: name(&["billing", "money"]),
            },
        ]
    );
}

#[test]
fn other_postgres_object_types_are_not_tables() {
    let sql = "CREATE TABLE t(id int); DROP VIEW v; ALTER VIEW v RENAME COLUMN id TO x;
               ALTER INDEX i RENAME TO j; DROP INDEX j;";
    let ops = parse_operations(FILE, sql).unwrap();
    assert_eq!(ops.len(), 5);
    assert_eq!(
        ops[0].kind,
        CreateTable {
            table: name(&["t"])
        }
    );
    assert!(ops[1..].iter().all(|op| op.kind == Unsupported));
}

#[test]
fn repeated_statements_use_their_own_offsets_and_the_supplied_path() {
    let statement = "TRUNCATE invoices";
    let sql = format!("{statement}; {statement};\n{statement}");
    let ops = parse_operations(FILE, &sql).unwrap();
    assert_eq!(ops.len(), 3);
    for (i, line) in [1, 1, 2].into_iter().enumerate() {
        assert_source(&ops[i], &sql, i * (statement.len() + 2), line, statement);
    }
    let other = parse_operations("another.sql", &sql).unwrap();
    assert!(
        other
            .iter()
            .all(|op| op.source.path == Path::new("another.sql"))
    );
}

#[test]
fn empty_unsupported_and_invalid_inputs_remain_distinct() {
    for sql in ["", " -- no statements;\n ; /* ; */;"] {
        assert!(parse_operations(FILE, sql).unwrap().is_empty());
    }
    assert_eq!(
        parse_operations(FILE, "VACUUM;").unwrap()[0].kind,
        Unsupported
    );
    assert_eq!(
        parse_operations(FILE, "DROP TABLE t; SELECT 1 + FROM t;"),
        Err(ParseError::Syntax)
    );
    assert_eq!(
        parse_operations(FILE, "SELECT 1;\0DROP TABLE t"),
        Err(ParseError::NulByte)
    );
}
