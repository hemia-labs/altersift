use std::path::Path;

use pg_query::protobuf::{AlterTableType, ObjectType, RangeVar};
use pg_query::{Node, NodeEnum as Ast};

use crate::{ParseError, SourceSpan, parse_statements};

/// PostgreSQL identifiers in qualification order. A quoted dot stays inside
/// its identifier. Unqualified names do not imply a particular search path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QualifiedName {
    pub parts: Vec<String>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Operation {
    pub source: SourceSpan,
    pub kind: OperationKind,
}

#[derive(Debug, PartialEq, Eq)]
pub enum OperationKind {
    CreateTable {
        table: QualifiedName,
    },
    DropTable {
        table: QualifiedName,
    },
    TruncateTable {
        table: QualifiedName,
    },
    RenameTable {
        table: QualifiedName,
        new_name: String,
    },
    AddColumn {
        table: QualifiedName,
        column: String,
    },
    DropColumn {
        table: QualifiedName,
        column: String,
    },
    RenameColumn {
        table: QualifiedName,
        column: String,
        new_name: String,
    },
    AlterColumnType {
        table: QualifiedName,
        column: String,
        /// Parser-normalized base name, without modifiers or array bounds.
        base_type: QualifiedName,
    },
    /// Valid SQL outside the set understood by this adapter.
    Unsupported,
}

/// Translate top-level statements in source order without reading the path.
/// Multiple actions or targets in a statement share its source span.
pub fn parse_operations(path: impl AsRef<Path>, sql: &str) -> Result<Vec<Operation>, ParseError> {
    let (parsed, spans) = parse_statements(sql)?;
    let mut operations = Vec::with_capacity(parsed.statement_count());
    for (raw, statement) in parsed.tree.stmts.iter().zip(spans) {
        let span = SourceSpan {
            path: path.as_ref().to_owned(),
            bytes: statement.bytes,
            line: statement.line,
        };
        let stmt = raw.stmt.as_deref().ok_or(ParseError::InvalidTree)?;
        let mut emit = |kind| {
            operations.push(Operation {
                source: span.clone(),
                kind,
            })
        };
        match node(stmt)? {
            Ast::CreateStmt(create) => emit(OperationKind::CreateTable {
                table: relation(create.relation.as_ref())?,
            }),
            Ast::DropStmt(drop) if drop.remove_type() == ObjectType::ObjectTable => {
                for object in &drop.objects {
                    let Ast::List(name) = node(object)? else {
                        return Err(ParseError::InvalidTree);
                    };
                    emit(OperationKind::DropTable {
                        table: identifiers(&name.items)?,
                    });
                }
            }
            Ast::TruncateStmt(truncate) => {
                for item in &truncate.relations {
                    let Ast::RangeVar(range) = node(item)? else {
                        return Err(ParseError::InvalidTree);
                    };
                    emit(OperationKind::TruncateTable {
                        table: relation(Some(range))?,
                    });
                }
            }
            Ast::RenameStmt(rename) => emit(match rename.rename_type() {
                ObjectType::ObjectTable => OperationKind::RenameTable {
                    table: relation(rename.relation.as_ref())?,
                    new_name: rename.newname.clone(),
                },
                ObjectType::ObjectColumn if rename.relation_type() == ObjectType::ObjectTable => {
                    OperationKind::RenameColumn {
                        table: relation(rename.relation.as_ref())?,
                        column: rename.subname.clone(),
                        new_name: rename.newname.clone(),
                    }
                }
                _ => OperationKind::Unsupported,
            }),
            Ast::AlterTableStmt(alter) if alter.objtype() == ObjectType::ObjectTable => {
                let table = relation(alter.relation.as_ref())?;
                for cmd in &alter.cmds {
                    emit(alter_column(&table, node(cmd)?)?);
                }
            }
            _ => emit(OperationKind::Unsupported),
        }
    }
    Ok(operations)
}

fn alter_column(table: &QualifiedName, command: &Ast) -> Result<OperationKind, ParseError> {
    let Ast::AlterTableCmd(cmd) = command else {
        return Err(ParseError::InvalidTree);
    };
    let definition = || {
        let def = cmd.def.as_deref().ok_or(ParseError::InvalidTree)?;
        match node(def)? {
            Ast::ColumnDef(column) => Ok(column),
            _ => Err(ParseError::InvalidTree),
        }
    };
    Ok(match cmd.subtype() {
        AlterTableType::AtAddColumn => OperationKind::AddColumn {
            table: table.clone(),
            column: definition()?.colname.clone(),
        },
        AlterTableType::AtDropColumn => OperationKind::DropColumn {
            table: table.clone(),
            column: cmd.name.clone(),
        },
        AlterTableType::AtAlterColumnType => {
            let target = definition()?
                .type_name
                .as_ref()
                .ok_or(ParseError::InvalidTree)?;
            OperationKind::AlterColumnType {
                table: table.clone(),
                column: cmd.name.clone(),
                base_type: identifiers(&target.names)?,
            }
        }
        _ => OperationKind::Unsupported,
    })
}

fn node(value: &Node) -> Result<&Ast, ParseError> {
    value.node.as_ref().ok_or(ParseError::InvalidTree)
}

fn relation(range: Option<&RangeVar>) -> Result<QualifiedName, ParseError> {
    let range = range.ok_or(ParseError::InvalidTree)?;
    let parts = [&range.catalogname, &range.schemaname, &range.relname]
        .into_iter()
        .filter(|name| !name.is_empty())
        .cloned()
        .collect();
    Ok(QualifiedName { parts })
}

fn identifiers(items: &[Node]) -> Result<QualifiedName, ParseError> {
    let parts = items
        .iter()
        .map(|item| match node(item)? {
            Ast::String(name) => Ok(name.sval.clone()),
            _ => Err(ParseError::InvalidTree),
        })
        .collect::<Result<_, _>>()?;
    Ok(QualifiedName { parts })
}
