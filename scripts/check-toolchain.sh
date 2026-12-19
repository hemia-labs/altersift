#!/bin/sh
# Exercise the pinned Rust tools without creating a product workspace.
set -eu

unset CDPATH RUSTUP_TOOLCHAIN
root=$(cd "$(dirname "$0")/.." && pwd)
TMPDIR=$(cd "${TMPDIR:-/tmp}" && pwd -P)
export TMPDIR
work=$(mktemp -d "$TMPDIR/altersift-toolchain.XXXXXXXX")
trap 'rm -rf "$work"' EXIT
trap 'exit 1' HUP INT TERM

cp "$root/rust-toolchain.toml" "$work/"
cd "$work"
export CARGO_TERM_COLOR=never CARGO_TARGET_DIR="$PWD/target"
rustup toolchain install --no-self-update
rustc --version
cargo --version
cargo fmt --version
cargo clippy --version

mkdir src
cat > Cargo.toml <<'TOML'
[package]
name = "altersift-toolchain-check"
version = "0.0.0"
edition = "2024"
publish = false

[workspace]
resolver = "3"
TOML

cat > src/lib.rs <<'RS'
pub fn has_queries(queries:&[&str])->bool{queries.len()>0}

#[test]
fn checks_empty_and_nonempty_lists() {
    assert!(!has_queries(&[]));
    assert!(has_queries(&["SELECT 1"]));
}
RS
cargo generate-lockfile --offline

# A missing tool or a compilation error must not count as a detected violation.
expect_diagnostic() {
    pattern=$1
    shift
    if "$@" > diagnostic.log 2>&1; then
        echo "Expected $* to reject the example" >&2
        exit 1
    else
        status=$?
    fi
    if ! grep -Eq "$pattern" diagnostic.log; then
        cat diagnostic.log >&2
        exit 1
    fi
    printf 'Expected rejection (exit %s) · %s\n' "$status" "$*"
    grep -Em 1 "$pattern" diagnostic.log
}

expect_diagnostic 'Diff in .*src/lib\.rs' cargo fmt --all -- --check
cargo fmt --all
cargo fmt --all -- --check
expect_diagnostic 'clippy::len[_-]zero' cargo clippy --workspace --all-targets --locked -- -D warnings

sed 's/queries.len() > 0/!queries.is_empty()/' src/lib.rs > corrected.rs
mv corrected.rs src/lib.rs
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
