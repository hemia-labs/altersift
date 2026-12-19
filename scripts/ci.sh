#!/bin/sh
set -eu

unset CDPATH RUSTUP_TOOLCHAIN
cd "$(dirname "$0")/.."

for file in Cargo.toml Cargo.lock; do
    if [ ! -f "$file" ]; then
        echo "Incomplete workspace. Missing $file at the repository root." >&2
        exit 1
    fi
done

./scripts/check-toolchain.sh

cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked

rustup toolchain install 1.88.0 --profile minimal --no-self-update
cargo +1.88.0 test --workspace --locked

cargo build --locked -p altersift-cli --bin altersift
