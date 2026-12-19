#!/bin/sh
# F0.7 exercises the native parser without creating a product workspace.
set -eu

case "$#:${1:-}" in
    0:|1:--msrv|1:--package) ;;
    *) echo "Usage: $0 [--msrv | --package]" >&2; exit 2 ;;
esac

unset CDPATH RUSTUP_TOOLCHAIN
root=$(cd "$(dirname "$0")/.." && pwd)
TMPDIR=$(cd "${TMPDIR:-/tmp}" && pwd -P)
export TMPDIR
work=$(mktemp -d "$TMPDIR/altersift-pg-query.XXXXXXXX")
trap 'rm -rf "$work"' EXIT
trap 'exit 1' HUP INT TERM

cp "$root/rust-toolchain.toml" "$work/"
cd "$work"
export CARGO_TERM_COLOR=never CARGO_TARGET_DIR="$PWD/target"
rustc -vV
cargo --version
mkdir src
cat > Cargo.toml <<'TOML'
[package]
name = "altersift-pg-query-check"
version = "0.0.0"
edition = "2024"
rust-version = "1.88"
publish = false

[workspace]
resolver = "3"

[dependencies]
pg_query = "=6.1.1"
TOML

cat > src/main.rs <<'RS'
use pg_query::NodeEnum::{AlterTableStmt, CreateStmt, InsertStmt, RenameStmt, SelectStmt};
use pg_query::{Error, parse, split_with_parser};

const DEMO: &str = "
CREATE TABLE public.invoices (
    id bigint PRIMARY KEY,
    customer_name text NOT NULL,
    total_cents integer NOT NULL
);
INSERT INTO public.invoices (id, customer_name, total_cents) VALUES (1, 'Demo customer', 2500);
SELECT customer_name FROM public.invoices WHERE id = $1;
SELECT total_cents FROM public.invoices WHERE id = $1;
ALTER TABLE public.invoices RENAME COLUMN customer_name TO display_name;
ALTER TABLE public.invoices ALTER COLUMN total_cents TYPE bigint;";

fn main() -> pg_query::Result<()> {
    let tree = parse(DEMO)?.protobuf;
    println!("PostgreSQL grammar: {}", tree.version);
    assert_eq!(tree.version / 10000, 17);
    let roots: Vec<_> = tree
        .stmts
        .into_iter()
        .map(|stmt| stmt.stmt.unwrap().node.unwrap())
        .collect();
    assert!(matches!(
        roots.as_slice(),
        [
            CreateStmt(_),
            InsertStmt(_),
            SelectStmt(_),
            SelectStmt(_),
            RenameStmt(_),
            AlterTableStmt(_)
        ]
    ));
    assert_eq!(split_with_parser(DEMO)?.len(), roots.len());
    println!("Demo: CREATE, INSERT, SELECT, SELECT, RENAME, ALTER TABLE");

    let quoted = "SELECT 'one;two'; SELECT 2;";
    assert_eq!(parse(quoted)?.protobuf.stmts.len(), 2);
    assert_eq!(
        split_with_parser(quoted)?,
        ["SELECT 'one;two'", " SELECT 2"]
    );
    println!("Quoted semicolon: literal preserved in the first of two statements");

    let invalid = "SELECT 1 + FROM public.invoices;";
    let Err(Error::Parse(message)) = parse(invalid) else {
        panic!("expected a syntax error from the parser");
    };
    println!("Expected syntax error: {message}");
    assert_eq!(message, r#"syntax error at or near "FROM""#);
    assert_eq!(split_with_parser(invalid), Err(Error::Split(message)));
    Ok(())
}
RS

cargo generate-lockfile
cargo fmt --all -- --check
if [ "${1:-}" = "--package" ]; then
    host=$(rustc -vV | sed -n 's/^host: //p')
    cargo build --release --locked --target "$host"
    "$root/scripts/package-probe.sh" "$host" "$CARGO_TARGET_DIR/$host/release/altersift-pg-query-check"
    exit 0
fi
cargo run --locked

# F0.8 compares both compilers against the same resolution, including build dependencies.
if [ "${1:-}" = "--msrv" ]; then
    rustc +1.88.0 -vV
    cargo +1.88.0 --version
    cargo +1.88.0 run --locked
fi
