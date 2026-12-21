use super::*;
use pg_query::NodeEnum::{self, *};
use pg_query::protobuf::MergeMatchKind;
use pg_query::split_with_parser;

fn roots(sql: &str) -> Vec<NodeEnum> {
    let parsed = parse(sql).unwrap();
    assert_eq!(parsed.grammar_version(), 170004);
    assert_eq!(
        parsed.statement_count(),
        split_with_parser(sql).unwrap().len()
    );
    parsed
        .tree
        .stmts
        .into_iter()
        .map(|raw| raw.stmt.unwrap().node.unwrap())
        .collect()
}

#[test]
fn billing_demo_preserves_statement_order_and_both_candidate_queries() {
    let demo = [
        include_str!("../../../examples/billing/db/migrations/0001_invoices.up.sql"),
        include_str!("../../../examples/billing/db/fixtures/base.sql"),
        include_str!("../../../examples/billing/db/queries/billing/get_customer.sql"),
        include_str!("../../../examples/billing/db/queries/reporting/get_total.sql"),
        include_str!("../../../examples/billing/changes/0002_invoice_fields.up.sql"),
    ]
    .join("\n");
    assert!(matches!(
        roots(&demo).as_slice(),
        [
            CreateStmt(_),
            InsertStmt(_),
            SelectStmt(_),
            SelectStmt(_),
            RenameStmt(_),
            AlterTableStmt(_)
        ]
    ));
    for query in [
        include_str!("../../../examples/billing/changes/get_customer.sql"),
        include_str!("../../../examples/billing/changes/get_customer_alias.sql"),
    ] {
        assert!(matches!(roots(query).as_slice(), [SelectStmt(_)]));
    }
}

#[test]
fn postgres_17_merge_supports_missing_source_rows_and_returning() {
    let sql = "MERGE INTO invoices AS i USING incoming AS s ON i.id = s.id
               WHEN NOT MATCHED BY SOURCE THEN DELETE RETURNING merge_action();";
    let statements = roots(sql);
    let [MergeStmt(merge)] = statements.as_slice() else {
        panic!("expected one MERGE statement");
    };
    assert_eq!(merge.returning_list.len(), 1);
    assert!(matches!(
        &merge.merge_when_clauses[0].node,
        Some(MergeWhenClause(clause)) if clause.match_kind() == MergeMatchKind::MergeWhenNotMatchedBySource
    ));
}

#[test]
fn postgres_17_json_table_is_a_table_expression() {
    let statements = roots(
        "SELECT id FROM JSON_TABLE($1::jsonb, '$[*]' COLUMNS (id int PATH '$.id')) AS items;",
    );
    let [SelectStmt(select)] = statements.as_slice() else {
        panic!("expected one SELECT statement");
    };
    assert!(matches!(select.from_clause[0].node, Some(JsonTable(_))));
}

#[test]
fn migration_statements_are_distinct_from_syntax_errors() {
    let sql = "ALTER TABLE invoices DROP COLUMN total_cents;
               TRUNCATE invoices;
               DROP TABLE invoices;";
    assert!(matches!(
        roots(sql).as_slice(),
        [AlterTableStmt(_), TruncateStmt(_), DropStmt(_)]
    ));
}

#[test]
fn semicolons_inside_strings_comments_and_function_bodies_do_not_split_statements() {
    let quoted = "SELECT 'one;two'; SELECT 2;";
    assert_eq!(
        split_with_parser(quoted).unwrap(),
        ["SELECT 'one;two'", " SELECT 2"]
    );
    assert!(matches!(
        roots(quoted).as_slice(),
        [SelectStmt(_), SelectStmt(_)]
    ));

    let function = "-- A comment; before the function
CREATE FUNCTION label() RETURNS text LANGUAGE sql AS $body$
    SELECT 'café;'; /* another ; */
$body$";
    let sql = format!("{function}; SELECT label();");
    assert_eq!(
        split_with_parser(&sql).unwrap(),
        [function, " SELECT label()"]
    );
    assert!(matches!(
        roots(&sql).as_slice(),
        [CreateFunctionStmt(_), SelectStmt(_)]
    ));
}

#[test]
fn empty_input_and_comments_have_no_statements() {
    for sql in ["", "  -- comment", "/* comment */ ; ;"] {
        assert!(roots(sql).is_empty());
    }
}

#[test]
fn invalid_sql_rejects_the_entire_batch_without_echoing_input() {
    let invalid = "SELECT 1 + FROM public.invoices;";
    let Err(pg_query::Error::Parse(message)) = pg_query::parse(invalid) else {
        panic!("expected a native syntax error");
    };
    assert_eq!(message, r#"syntax error at or near "FROM""#);
    assert_eq!(
        split_with_parser(invalid),
        Err(pg_query::Error::Split(message))
    );
    for sql in [
        invalid,
        "SELECT 1; private_marker;",
        "ALTER TABLE invoices DROP COLUMN;",
    ] {
        assert_eq!(parse(sql).err(), Some(ParseError::Syntax));
    }
}

#[test]
fn nul_bytes_are_not_syntax_errors_or_silent_truncation() {
    assert_eq!(
        parse("SELECT 1;\0SELECT 2;").err(),
        Some(ParseError::NulByte)
    );
}

#[test]
fn unexpected_grammar_is_not_a_syntax_error() {
    let tree = pg_query::protobuf::ParseResult {
        version: 180000,
        ..Default::default()
    };
    assert_eq!(
        ParsedSql::new(tree).err(),
        Some(ParseError::UnsupportedGrammar(180000))
    );
}

#[test]
fn line_comments_keep_byte_offsets_and_exclude_quoted_or_nested_markers() {
    let prefix = "SELECT 'é -- ignored'; /* -- ignored */ ";
    let sql = format!("{prefix}-- first\r\nSELECT $$\n-- ignored\n$$; -- last");
    assert_eq!(
        line_comments(&sql).unwrap(),
        [
            (prefix.len(), " first"),
            (sql.rfind("-- last").unwrap(), " last")
        ]
    );
}

#[test]
fn delta_locations_count_statements_instead_of_alter_actions_or_delimiters() {
    let sql = concat!(
        "-- leading;\r\n; ALTER TABLE t ADD a integer, ADD b text;\r\n",
        "DO $$ BEGIN PERFORM ';'; END $$;\n",
        "/* ; */ SELECT 1 / 0 -- no delimiter"
    );
    let (_, spans) = parse_statements(sql).unwrap();
    assert_eq!(spans.iter().map(|s| s.line).collect::<Vec<_>>(), [2, 3, 4]);
    assert_eq!(
        &sql[spans[1].bytes.clone()],
        "DO $$ BEGIN PERFORM ';'; END $$"
    );
    assert_eq!(&sql[spans[2].bytes.clone()], "SELECT 1 / 0");
}
