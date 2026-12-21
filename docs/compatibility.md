# Compatibility matrix

The CLI workspace includes the native PostgreSQL parser as of F3.1.
Repeat the build and runtime checks with the actual release artifacts before
publishing a supported platform list.

## Rust

Each crate inherits `rust-version = "1.88"` from the [workspace](../Cargo.toml).
Run `./scripts/ci.sh` to test the committed [lockfile](../Cargo.lock) with
both [Rust 1.96.1](../rust-toolchain.toml) and the minimum **1.88.0**.
The pinned compiler handles formatting, Clippy and the final build.

Install the [native build prerequisites](../README.md#development) before
building any CLI target. Run `cargo test --locked -p altersift-parser` to
test the workspace parser against the billing files, PostgreSQL 17
`MERGE` and `JSON_TABLE` syntax, statement boundaries and invalid input.
The tests parse SQL without executing it. Run
`cargo test --locked -p altersift-cli --test lint` to check local files with
external tools off PATH. The CLI reports the linked grammar and distinguishes
syntax errors (exit `1`) from unsupported operations (exit `2`).

To repeat the standalone [F0 probe](../scripts/check-pg-query.sh), run

```sh
rustup toolchain install 1.88.0 --profile minimal
./scripts/check-pg-query.sh --msrv
```

The probe declares `rust-version = "1.88"` and resolves dependencies once.
Both compilers run the same SQL assertions with `--locked`. The temporary
lockfile is removed on exit, so a later run can resolve newer dependencies.
The F0.7 and F0.8 resolutions had SHA-256
`728b34f2c3ee4b525d60c628af06976c076b23d9d1c00fca50f17948ea5cac1a`.

Rust 1.87.0 rejected that lockfile on macOS before the probe declared a
minimum. The build dependency chain is `pg_query → bindgen → which → home`.
[`home` 0.5.12 requires Rust 1.88](https://docs.rs/crate/home/0.5.12/source/Cargo.toml).

## Build and runtime targets

| Target | Build baseline for the probe | Runtime check |
| --- | --- | --- |
| `x86_64-unknown-linux-gnu` | Debian 12.11, glibc 2.36, GCC 12.2, libclang 14 and protoc 3.21.12 | Debian 12 slim, x86_64, glibc 2.36 |
| `aarch64-apple-darwin` | macOS 26.7.3, Xcode 26.6, Apple Clang 21 and SDK 26.5 | macOS 26.7.3, Apple silicon, empty environment with tools off PATH |

The Linux parser probe used QEMU on arm64. macOS ran natively on the build host.
The F3.1 CLI was also built on macOS arm64 and Debian 12 x86_64 under
emulation. Both binaries reported grammar `170004` with the development
tools off PATH. The Linux runtime check used a separate Debian slim container.

The [CI runners](../.github/workflows/ci.yml) test the workspace on Ubuntu
24.04 x86_64 and macOS 15 arm64. A runner version alone does not establish
the oldest OS that can run a release.

The CLI uses Git for `diff` and `check`. Comparisons that pass the input and
history checks also require a local Docker Unix socket and the image below.
Before release, test a clean installation and verify that `init` and `lint`
can run without Rust, a C toolchain or Docker.

## PostgreSQL 17

The [official PostgreSQL image](https://hub.docker.com/_/postgres) for this
matrix is `postgres:17.12-bookworm`. Pin the multi-platform index below.
The Docker engine selects the Linux image for its CPU.

| CLI host | Docker platform | Manifest digest |
| --- | --- | --- |
| Linux x86_64 | `linux/amd64` | `sha256:c971265bf9c7e0a53d124a8d1d08ec8ced4d51476eba8ae119301a925f8b83f5` |
| macOS arm64 | `linux/arm64/v8` | `sha256:b8c48310284a3933076303c9dec9aaab124e08ffd58d974a6241487a8860f23f` |

Inspect the index and check the executable on the local Docker platform.
This bypasses the image entrypoint and exits without starting a database.

```sh
image=postgres:17.12-bookworm@sha256:b05ed042e6779f57c6a9b67eb475035c254a7ac8b6dfb1280491aa5bd83da3b8
docker buildx imagetools inspect "$image"
docker run --rm --network none --read-only --user postgres --cap-drop ALL \
  --security-opt no-new-privileges --entrypoint postgres "$image" --version
```

Both executables reported PostgreSQL 17.12. The parser in `pg_query` 6.1.1
reported grammar 17.4 (`170004`). Check the same SQL corpus against both in
F3–F4 before claiming SQL compatibility or updating either pin. Record the
live server version and digest in the CLI sandbox. Treat a grammar mismatch
as incomplete coverage.

### Live server check

The separate `cargo test --locked -p altersift-cli --test startup` suite
uses a private Unix socket to simulate Docker failures. It checks recovery
by container ID after a failed start, refusal to remove a foreign container,
and cancellation between file transfers. It does not require Docker.

The separate PostgreSQL job in [CI](../.github/workflows/ci.yml) runs on
Ubuntu for pushes to `main`, manual branch runs and same-repository pull
requests from human authors with write access to `hemia-labs/altersift`.
For pull requests, a separate job checks the author's effective repository
permission through the GitHub API before checking out any code for Docker.
The public author association can hide organization membership. If the
permission lookup fails, the access check fails and Docker stays disabled.
The PostgreSQL job checks for leftover containers and volumes even after
a test failure.
Fork pull requests do not run Docker. Dispatch a branch run only after
reviewing and trusting the revision.

To repeat the integration tests locally, use a disposable machine with
the Docker CLI and Testcontainers connected to the same local engine.

```sh
cargo test --locked -p altersift-cli --test postgres -- --ignored --test-threads=3
```

The comparison test runs `diff` and `check` against two temporary commits. For each
command, Testcontainers waits for the server to start. The CLI runs
`SHOW server_version_num` via the image's own `psql` on the container's
Unix socket. The expected value is `170012`. The reported digest identifies
the multi-platform index used to create the container. The container has
no external network, published ports or host mounts. Each command still
exits with `2` while schema and query checks are pending.

The isolation test inspects the container and exercises logins on both
`baseline` and `candidate`. The container runs as the `postgres` OS user
with one CPU, 512 MiB of memory and a limit of 128 processes. It drops
all Linux capabilities and disallows privilege escalation.

| PostgreSQL login | Scope |
| --- | --- |
| `postgres` | Runs the bundled provisioning scripts and owns both databases. |
| `altersift_migrator` | Creates schemas, permanent and temporary tables, and data. Cannot create roles or databases. |
| `altersift_reader` | Reads tables created by the migrator. Defaults to read-only transactions and lacks write and temporary table privileges. |

The test creates synthetic objects with the migration login. It verifies
that switching to a read-write transaction still leaves the reader unable
to modify them. A slow statement and a blocked read exercise the two
PostgreSQL timeouts independently.

The billing test loads the deployed migration and fixture into both databases.
The reader checks column order, names, types, nullability and a count of one
invoice in each. After the new migrations, only `candidate` has the renamed
column, the widened total and a valid index built concurrently. The comparison
test checks numeric order using committed migrations and the base fixture
even when the working tree and the candidate fixture differ.

The failure tests check that a concurrent index needs the autocommit
directive and that a failed transactional file leaves earlier files committed
and later files untouched. They also exercise migration and fixture errors
without exposing SQL in CLI output.

The migration diagnostic test forces a duplicate key in statement 2 of
the second new file. Both commands must report a single `M001` with
SQLSTATE `23505` and the original line, even with CRLF, a notice and a
function body containing semicolons. Other tests distinguish a deferred
constraint error at `COMMIT` from a statement timeout (`57014`, exit `2`).

The replay test runs the same file as a new migration, a deployed migration
and a fixture. A session setting changes how the next statement parses a
string literal. A check constraint verifies the resulting length.

The pinned image runs each statement through `psql` with
`VERBOSITY=sqlstate`. The client emits a separate failure marker for
the statement or commit. Missing or malformed diagnostics leave coverage
incomplete. Repeat these tests before updating the image.

The success and rollback tests check `pg_stat_activity` for remaining client
sessions before removing the sandbox. On Unix the cancellation test waits
for an active PostgreSQL sleep in the test process's own container. It
sends SIGINT during a new migration, sends SIGTERM during fixture replay
and lets the base revision's run timeout expire during a separate migration.
Each run must exit with `2` before the statement finishes. The test checks
that both the container ID and its anonymous volume have disappeared.
