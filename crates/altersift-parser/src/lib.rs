//! Parse PostgreSQL 17 SQL without contacting a server or executing statements.

use thiserror::Error;

mod operations;
mod source;

pub use operations::{Operation, OperationKind, QualifiedName, parse_operations};
pub use source::{SourceSpan, StatementSpan};

#[cfg(test)]
mod tests;

/// Native errors can quote identifiers and literal values from the input.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum ParseError {
    #[error("invalid PostgreSQL syntax")]
    Syntax,
    #[error("SQL contains a NUL byte")]
    NulByte,
    #[error("expected PostgreSQL 17 grammar, found version {0}")]
    UnsupportedGrammar(i32),
    #[error("could not read the PostgreSQL parse tree")]
    InvalidTree,
}

/// Keep the native tree inside this crate so callers do not depend on its schema.
pub struct ParsedSql {
    tree: pg_query::protobuf::ParseResult,
}

impl ParsedSql {
    fn new(tree: pg_query::protobuf::ParseResult) -> Result<Self, ParseError> {
        if tree.version / 10_000 != 17 {
            return Err(ParseError::UnsupportedGrammar(tree.version));
        }
        Ok(Self { tree })
    }

    /// PostgreSQL's numeric version, for example 170004 for 17.4.
    pub fn grammar_version(&self) -> i32 {
        self.tree.version
    }

    pub fn statement_count(&self) -> usize {
        self.tree.stmts.len()
    }

    /// A file managed as one transaction cannot take over the transaction
    /// or require a separate data stream on the client connection.
    pub fn requires_transaction_control_or_copy_stream(&self) -> bool {
        use pg_query::NodeEnum;
        self.tree.stmts.iter().any(|raw| {
            match raw.stmt.as_deref().and_then(|stmt| stmt.node.as_ref()) {
                Some(NodeEnum::TransactionStmt(_)) | None => true,
                Some(NodeEnum::CopyStmt(copy)) => copy.filename.is_empty(),
                _ => false,
            }
        })
    }
}

/// Return line comment bodies and the byte offsets of their `--` prefixes.
/// Skip quoted text and block comments, including multi-line SQL bodies.
pub fn line_comments(sql: &str) -> Result<Vec<(usize, &str)>, ParseError> {
    let scan = pg_query::scan(sql).map_err(|_| ParseError::InvalidTree)?;
    scan.tokens
        .iter()
        .filter(|token| token.token() == pg_query::protobuf::Token::SqlComment)
        .map(|token| {
            let start = token.start as usize;
            let comment = sql
                .get(start..token.end as usize)
                .ok_or(ParseError::InvalidTree)?;
            let body = comment.strip_prefix("--").ok_or(ParseError::InvalidTree)?;
            Ok((start, body))
        })
        .collect()
}

/// Parse a complete input. A syntax error invalidates the whole batch.
pub fn parse(sql: &str) -> Result<ParsedSql, ParseError> {
    let tree = pg_query::parse(sql)
        .map_err(|error| match error {
            pg_query::Error::Parse(_) => ParseError::Syntax,
            pg_query::Error::Conversion(_) => ParseError::NulByte,
            _ => ParseError::InvalidTree,
        })?
        .protobuf;
    ParsedSql::new(tree)
}

/// Keep statement boundaries from the same parse as the batch validation.
/// One statement can produce more than one migration operation.
pub fn parse_statements(sql: &str) -> Result<(ParsedSql, Vec<StatementSpan>), ParseError> {
    let parsed = parse(sql)?;
    let scan = pg_query::scan(sql).map_err(|_| ParseError::InvalidTree)?;
    let mut source = source::Source::new(sql, &scan.tokens);
    let spans = parsed
        .tree
        .stmts
        .iter()
        .map(|raw| source.statement(raw))
        .collect::<Result<_, _>>()?;
    Ok((parsed, spans))
}
