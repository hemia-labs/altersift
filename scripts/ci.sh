#!/bin/sh
set -eu

unset CDPATH RUSTUP_TOOLCHAIN
cd "$(dirname "$0")/.."

./scripts/check-toolchain.sh

# F0 has no product workspace. A partial F1 checkout must fail explicitly.
if [ ! -e Cargo.toml ] && [ ! -e Cargo.lock ] && [ ! -e crates ]; then
    echo "F0 · Toolchain verified. The product workspace starts in F1."
    exit 0
fi

for file in Cargo.toml Cargo.lock; do
    if [ ! -f "$file" ]; then
        echo "Incomplete workspace. Missing $file at the repository root." >&2
        exit 1
    fi
done

cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo build --locked -p altersift-cli --bin altersift
