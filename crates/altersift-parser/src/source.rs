use std::ops::Range;
use std::path::PathBuf;

use pg_query::protobuf::{RawStmt, ScanToken, Token};

use crate::ParseError;

/// Location of the enclosing SQL statement in the original UTF-8 file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceSpan {
    pub path: PathBuf,
    /// Zero-based, end-exclusive. Excludes outer whitespace, comments and delimiter.
    pub bytes: Range<usize>,
    /// One-based line of the first SQL token.
    pub line: usize,
}

/// Byte range and one-based first token line of one top-level statement.
#[derive(Debug, PartialEq, Eq)]
pub struct StatementSpan {
    pub bytes: Range<usize>,
    pub line: usize,
}

/// PostgreSQL's RawStmt offsets include leading trivia. Use its scanner for
/// token boundaries, but only the parser decides where a statement ends.
pub(super) struct Source<'a> {
    sql: &'a str,
    tokens: &'a [ScanToken],
    previous_start: usize,
    line: usize,
}

impl<'a> Source<'a> {
    pub fn new(sql: &'a str, tokens: &'a [ScanToken]) -> Self {
        Self {
            sql,
            tokens,
            previous_start: 0,
            line: 1,
        }
    }

    pub fn statement(&mut self, raw: &RawStmt) -> Result<StatementSpan, ParseError> {
        // A zero length denotes the final statement without a terminator.
        let end = if raw.stmt_len == 0 {
            i32::try_from(self.sql.len()).map_err(|_| ParseError::InvalidTree)?
        } else {
            raw.stmt_location
                .checked_add(raw.stmt_len)
                .ok_or(ParseError::InvalidTree)?
        };
        let range = offset(raw.stmt_location)?..offset(end)?;
        self.sql.get(range.clone()).ok_or(ParseError::InvalidTree)?;

        let count = self.tokens.partition_point(|t| t.start < end);
        let (current, rest) = self.tokens.split_at(count);
        self.tokens = rest;
        let mut significant = current.iter().filter(|t| {
            t.start >= raw.stmt_location
                && !matches!(t.token(), Token::SqlComment | Token::CComment)
        });
        let first = significant.next().ok_or(ParseError::InvalidTree)?;
        let last = significant.next_back().unwrap_or(first);
        let bytes = offset(first.start)?..offset(last.end)?;
        if bytes.is_empty() || bytes.end > range.end || !self.sql.is_char_boundary(bytes.end) {
            return Err(ParseError::InvalidTree);
        }

        // Count each byte at most once, even for files with many statements.
        let prefix = self
            .sql
            .get(self.previous_start..bytes.start)
            .ok_or(ParseError::InvalidTree)?;
        let mut after_cr = false;
        for byte in prefix.bytes() {
            if byte == b'\r' || (byte == b'\n' && !after_cr) {
                self.line += 1;
            }
            after_cr = byte == b'\r';
        }
        self.previous_start = bytes.start;
        Ok(StatementSpan {
            bytes,
            line: self.line,
        })
    }
}

fn offset(value: i32) -> Result<usize, ParseError> {
    usize::try_from(value).map_err(|_| ParseError::InvalidTree)
}
