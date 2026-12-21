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
  <a href="#lint-local-migrations">Lint</a> ·
  <a href="#history-findings">History</a> ·
  <a href="CONTRIBUTING.md">Contribute</a>
</p>

AlterSift is a Rust CLI that checks local PostgreSQL migrations for syntax
errors and risky changes. It can also compare two Git commits to flag changes
to deployed migrations, list new versions and collect SQL queries by service.

**In development.** Git comparisons load the deployed migrations and synthetic
data into two temporary PostgreSQL databases and apply new migrations to
`candidate`. A confirmed migration failure blocks the comparison. Successful
migrations still leave the comparison incomplete until schema and query
checks are available.

## Try the billing example

Install [rustup](https://rustup.rs/), Git and the [native build tools](#development).
Run the following from the repository root. These first steps run without
Docker, a database or credentials.

```sh
cargo build --locked -p altersift-cli --bin altersift
bin="$PWD/target/debug/altersift"
"$bin" --help
(cd examples/billing && "$bin" init)
"$bin" lint examples/billing/changes/0002_invoice_fields.up.sql
```

`init` validates the [billing configuration](examples/billing/altersift.yml)
and leaves it unchanged. `lint` warns about renaming `customer_name` on line 1
(`S005`) and changing the type of `total_cents` on line 2 (`S006`). Both
commands exit with `0`.

To compare revisions, start Docker locally and create a temporary Git
repository with the deployed version tagged as `v1.0.0`. Docker may need to
download the [pinned PostgreSQL image](docs/compatibility.md#postgresql-17).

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
PostgreSQL 17.12 (server_version_num 170012), image: postgres:17.12-bookworm@sha256:b05ed042e6779f57c6a9b67eb475035c254a7ac8b6dfb1280491aa5bd83da3b8
Verified migration and read-only sessions in baseline and candidate.
Applied --base migrations and fixture to baseline and candidate.
New migrations applied to candidate: 1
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

### Lint local migrations

Pass one or more files directly to `lint`. It runs without Git, Docker,
`altersift.yml` or a database. It reads each file without executing SQL or
writing reports. A passing lint run covers static checks only. It cannot
confirm that deployed queries still work.

```sh
altersift lint db/migrations/0001_invoices.up.sql db/migrations/0002_invoice_fields.up.sql
```

| Code | Finding | Level |
| --- | --- | --- |
| `S001` | Invalid PostgreSQL 17 syntax | Error |
| `S002` | Drop a table | Error |
| `S003` | Drop a column | Error |
| `S004` | Truncate a table | Error |
| `S005` | Rename a table or column | Warning |
| `S006` | Change a column type | Warning |

Use regular UTF-8 files up to **1 MiB each**. File symlinks are rejected.
Diagnostics go to stderr in path and line order. `S001` covers the whole
file, so line 1 marks the file start. Other rules point to the statement.

Creating a table and adding a column are supported. Valid operations outside
the supported set, such as `DROP VIEW`, make the run incomplete. AlterSift
continues checking the other files and retains any findings. The time limit
for the whole run is 120 seconds.

### Compare Git revisions

Run `altersift init` from your project's root to create
[`altersift.yml`](crates/altersift-cli/src/altersift.example.yml).
Adjust the paths, services and checks, then run `init` again to validate the
file. Git and SQL files are optional for initialization.

Use one UTF-8 YAML document, unique check IDs and service names, and
project-relative paths without parent traversal or symlinks. Timeouts take
positive integers with units such as `500ms`, `10s`, `2m` or `1h`.

Choose a trusted commit or tag for `--base`, typically the deployed version.
Commit the configuration and synthetic fixture there. For `check`, include
the deployed service queries too. Both commands execute migration SQL from
`--head`. Run them only with trusted revisions in a disposable environment.
Use isolated `lint` for untrusted changes. If the base tag is named
`deployed`, run either command from the project root.

```sh
altersift diff --base deployed --head HEAD
altersift check --base deployed --head HEAD
```

| Command | Current behavior |
| --- | --- |
| `init` | Creates the configuration or validates the existing file without rewriting it. |
| `diff` | Checks migration history, loads both databases and applies new migrations only to `candidate`. Schema comparison is pending. |
| `check` | Also collects query files separately for each commit. Query validation is pending. |
| `lint` | Checks the supplied local files for syntax errors and risky operations. |

Both comparisons resolve the revisions to commit IDs and read committed files.
They leave the branch, index and working tree unchanged. If a commit is missing
from a shallow clone, fetch the required history before retrying.

After history and input checks pass, each comparison starts a fresh PostgreSQL
17 container through a local Docker Unix socket. AlterSift creates two empty
databases, `baseline` and `candidate`, and verifies separate migration and
read-only sessions in each. The migration login applies the up migrations
from `--base` in numeric order, then loads the synthetic fixture from that
same commit. It then applies the new up migrations from `--head` to
`candidate` in numeric order. With no new migrations, both databases
remain at the deployed version.

The migration login sends one statement at a time in a fresh session per
file. Deployed migrations, the fixture and new migrations follow the same
execution order within each file. Each file runs in its own transaction by
default. A failure rolls back that file and stops the run. The migration
login can use temporary tables within a file. They do not survive the
session. The reader cannot create temporary tables.
For an operation that requires autocommit,
put the following directive on the first line of a dedicated migration
with exactly one SQL statement. Configure your deployment tool to run
that file in autocommit mode too.

```sql
-- altersift:transaction=off
CREATE INDEX CONCURRENTLY invoices_total_idx ON public.invoices (total_cents);
```

The directive applies only to that migration, including when replayed from
the deployed history. The fixture always runs in its own transaction.

Supply direct UTF-8 SQL. Client commands, explicit transaction control and
`COPY` streams are unsupported. A failure to load the deployed migrations
or fixture stops the comparison with code `2`. AlterSift removes the
container after the run and reports the server version and image digest
on success. It accepts no database URL.
If Docker or the pinned image is unavailable, the command exits with `2`.

Both databases use UTC and the base commit's `postgres.search_path`.
List schema names individually, with up to 63 UTF-8 bytes per name.
`limits.statement_timeout` and `limits.lock_timeout` set the PostgreSQL
session defaults. Each must fit in 1 to 2,147,483,647 milliseconds.

During a comparison, the CLI checks `limits.run_timeout` before starting
Docker, while waiting for each `psql` session and after cleanup. On SIGINT,
SIGTERM or expiry, it stops scheduling files and removes the container,
terminating any active SQL session. An in-flight Docker request, including
image download or startup, can delay cancellation.

AlterSift waits for the container to start before copying files. It checks
for cancellation between transfers. If startup fails after Docker creates
the container, AlterSift checks its per-run label before removing it by ID.

The CLI waits up to 10 seconds for Docker to confirm removal of the
container and its anonymous volume, even if the run has timed out. A failed
or unconfirmed cleanup exits with `2` and preserves any confirmed `M001`.
In that case, check the local Docker engine for leftover resources.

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

### Migration failures

When PostgreSQL rejects a new migration, AlterSift stops at the first
failure and reports `M001` with the SQLSTATE, the committed path in
`--head`, the starting line and the one-based statement number within that
file. A deferred constraint can fail at `COMMIT`. In that case the diagnostic
identifies the file and `COMMIT` without guessing which statement caused it.
The CLI omits SQL text, row values and server messages.

Both commands mark schema comparison as skipped. `check` also marks query
validation and invariant checks as skipped. These dependent steps leave the
blocking exit code at `1`. An independent failure such as a cleanup error
takes priority and returns `2` while preserving the finding.

### Exit codes

| Code | Meaning today |
| --- | --- |
| `0` | Lint completed without errors. Successful initialization, configuration validation, help and version output also return `0`. |
| `1` | A lint error, history violation or confirmed SQL failure in a new migration blocks the review. |
| `2` | Invalid arguments, unavailable inputs, unsupported operations, a timeout or pending checks. Incomplete coverage takes priority over `1` and preserves existing findings. |

## Development

The CLI builds the [PostgreSQL parser](crates/altersift-parser) from source.
It requires a C compiler, system headers, a linker, `ar` and a shared
`libclang`. Use Xcode on macOS or `build-essential` and
`libclang-dev` on Debian. For Debian x86_64 under QEMU on arm64, also install
`protobuf-compiler` and check `protoc --version`.

Run `cargo test --locked -p altersift-parser` to check PostgreSQL 17 syntax
without starting a server. Run `cargo test --locked -p altersift-cli --test lint`
to check the [lint rules](crates/altersift-rules/src/lint.rs) through the CLI.

Run `./scripts/ci.sh` to check formatting, run
Clippy, test the workspace with Rust [1.96.1](rust-toolchain.toml) and 1.88.0
using the same [lockfile](Cargo.lock), and build the CLI. The separate
[PostgreSQL integration job](docs/compatibility.md#live-server-check)
requires Docker and runs only on trusted revisions. See the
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
