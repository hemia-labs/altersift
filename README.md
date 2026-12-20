<h1 align="center">
  <img src="docs/assets/altersift.svg" alt="AlterSift" width="100%">
</h1>

<p align="center">
  <strong>Migrate with confidence.</strong><br>
  Review PostgreSQL migrations before&nbsp;they&nbsp;reach&nbsp;production.
</p>

<p align="center">
  <a href="Cargo.toml"><img alt="Version 0.1.0-dev" src="https://img.shields.io/badge/Version-0.1.0--dev-FFD000?style=flat-square&amp;labelColor=101010"></a>
  <a href="docs/compatibility.md#rust"><img alt="Rust 1.88 or later" src="https://img.shields.io/badge/Rust-1.88%2B-FFD000?style=flat-square&amp;labelColor=101010&amp;logo=rust&amp;logoColor=FF5600"></a>
  <a href="docs/compatibility.md#postgresql-17"><img alt="Target PostgreSQL 17" src="https://img.shields.io/badge/Target-PostgreSQL_17-FFD000?style=flat-square&amp;labelColor=101010&amp;logo=postgresql&amp;logoColor=FF5600"></a>
  <a href="LICENSE"><img alt="Apache License 2.0" src="https://img.shields.io/badge/License-Apache_2.0-FFD000?style=flat-square&amp;labelColor=101010"></a>
</p>

<p align="center">
  <a href="#try-the-billing-example">Demo</a> ·
  <a href="#install-from-source">Install</a> ·
  <a href="#history-findings">Checks</a> ·
  <a href="CONTRIBUTING.md">Contribute</a>
</p>

AlterSift is a Rust CLI that compares two Git commits. It flags changes to
deployed migrations, lists new versions and collects SQL queries by service.

**In development.** The CLI checks configuration and migration history.
Comparisons with valid history exit with `2` (incomplete) until AlterSift
can run migrations and test deployed queries against PostgreSQL.

## Try the billing example

Install [rustup](https://rustup.rs/), Git and the [native build tools](#development).
Run the following from the repository root. The demo runs locally without
Docker, a database or credentials.

```sh
cargo build --locked -p altersift-cli --bin altersift
bin="$PWD/target/debug/altersift"
"$bin" --help
(cd examples/billing && "$bin" init)
```

`init` validates the [billing configuration](examples/billing/altersift.yml)
and leaves it unchanged. To compare revisions, create a temporary Git repository
with the deployed version tagged as `v1.0.0`.

```sh
demo="$(mktemp -d)/billing"
./examples/billing/prepare.sh "$demo"
(cd "$demo" && "$bin" check --base v1.0.0 --head HEAD)
```

The candidate renames `customer_name` to `display_name` and updates the billing
query. The deployed query still reads `customer_name`. AlterSift keeps both
versions of the query so the new one cannot hide the old one.

The command exits with `2`. Selected lines from stderr show what it collected.

```text
New up migrations: 1
New migration version: 2
Query contracts: --base 2 --head 2
error: 'altersift check' is not implemented in full. SQL checks are pending.
```

Compare the same base with the [query-only change](examples/billing/README.md#compare-two-revisions).
This time there are zero new migrations and two queries in each revision.

```sh
(cd "$demo" && "$bin" check --base v1.0.0 --head queries-only)
```

## Install from source

To use this development build outside the checkout, install
[rustup](https://rustup.rs/) and the [native build tools](#development).
Then run these commands from the repository root.

```sh
cargo install --locked --path crates/altersift-cli
altersift --version
```

Cargo normally installs the binary in `~/.cargo/bin`. If your shell cannot
find `altersift`, add the installation directory printed by Cargo to your
`PATH`.

## Use AlterSift in your project

Run `altersift init` from your project's root to create
[`altersift.yml`](crates/altersift-cli/src/altersift.example.yml).
Adjust the paths, services and checks, then run `init` again to validate the
file. Git and SQL files are optional for initialization.

Use one UTF-8 YAML document, unique check IDs and service names, and
project-relative paths without parent traversal or symlinks. Timeouts take
positive integers with units such as `500ms`, `10s`, `2m` or `1h`.

Choose a trusted commit or tag for `--base`, typically the deployed version.
Commit the configuration and synthetic fixture there. For `check`, include
the deployed service queries too. If that tag is named `deployed`, run
either command from the project root.

```sh
altersift diff --base deployed --head HEAD
altersift check --base deployed --head HEAD
```

| Command | Current behavior |
| --- | --- |
| `init` | Creates the configuration or validates the existing file without rewriting it. |
| `diff` | Checks migration history and lists new versions. Schema comparison is pending. |
| `check` | Performs the history checks and collects query files separately for each commit. SQL validation is pending. |
| `lint` | Reports the linked PostgreSQL grammar and exits with `2`. It does not read the supplied files yet. |

Both comparisons resolve the revisions to commit IDs and read committed files.
They leave the branch, index and working tree unchanged. If a commit is missing
from a shallow clone, fetch the required history before retrying.

### Input files

Both comparisons take the policy, paths, required services, synthetic fixture
and data checks from the base commit. A candidate cannot relax its own checks.
The size limit is **1 MiB per file** for the configuration, fixture, migrations
and query contracts.

- **Migrations** go under `migrations.directory`, including subdirectories.
  Name them `<version>_<description>.up.sql`. Versions sort numerically, so
  `0002_add_tax.up.sql` precedes `10_add_index.up.sql`. AlterSift ignores
  `.down.sql` files and rejects other SQL filenames. Keep symlinks and
  submodules out of the migration directory.
- **Query contracts** go under `contracts.directory` as
  `<service>/<operation>.sql`. Each required service needs at least one
  contract in the base. Editing or deleting a candidate query leaves the
  deployed contract available for comparison. Only `check` collects contracts.

### History findings

AlterSift compares each migration's numeric version, path and SHA-256 digest
of the original Git bytes. Changes to line endings count as edits.

| Code | Cause | How to fix it |
| --- | --- | --- |
| `H001` | A deployed migration changed, moved or disappeared. | Restore its original path and contents. Put corrections in a new migration. |
| `H002` | A version repeats in either commit, or a new version precedes a deployed one. | Give each new migration a unique version above the deployed maximum. |

### Exit codes

| Code | Meaning today |
| --- | --- |
| `0` | Successful initialization, configuration validation, help or version output. |
| `1` | A history violation blocks the comparison and all required inputs are available. |
| `2` | Invalid arguments, missing or invalid inputs, or pending SQL checks. Missing evidence takes priority over `1` and preserves any findings already reported. |

## Development

The CLI builds the [PostgreSQL parser](crates/altersift-parser) from source.
It requires a C compiler, system headers, a linker, `ar` and a shared
`libclang`. Use Xcode on macOS or `build-essential` and
`libclang-dev` on Debian. For Debian x86_64 under QEMU on arm64, also install
`protobuf-compiler` and check `protoc --version`.

Run `cargo test --locked -p altersift-parser` to check PostgreSQL 17 syntax
without starting a server. The [lint rules](crates/altersift-rules/src/lint.rs)
flag invalid syntax, dropped tables or columns and truncation as errors.
Renames and column type changes produce warnings. These rules are available
in the Rust library. The CLI does not apply them yet.

Run `./scripts/ci.sh` to check formatting, run
Clippy, test the workspace with Rust [1.96.1](rust-toolchain.toml) and 1.88.0
using the same [lockfile](Cargo.lock), and build the CLI. See the
[compatibility matrix](docs/compatibility.md) and
[local packaging instructions](docs/releases.md) for the optional checks.

## Contributing

Use [GitHub Issues](https://github.com/hemia-labs/altersift/issues) for
questions, bug reports, SQL rule proposals and feature requests. Include a
small synthetic example and write in English. See the
[contribution guide](CONTRIBUTING.md) and [code of conduct](CODE_OF_CONDUCT.md).

For suspected vulnerabilities, follow the [security policy](SECURITY.md)
and keep details private.

Maintained by [@Khr0x](https://github.com/Khr0x).
Licensed under [Apache-2.0](LICENSE). See [third-party notices](THIRD_PARTY_NOTICES.md).
