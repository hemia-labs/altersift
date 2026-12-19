# Release procedure

## Rehearse the package locally

F0 uses the [parser probe](compatibility.md) while the CLI is in development.
Install the [build prerequisites](../README.md#development) and run

```sh
./scripts/check-pg-query.sh --package
```

The script builds the probe in release mode with a temporary lockfile, then
packages it for the Rust host. The exercise uses `v0.0.0-local.1` in filenames
only. It creates no Git tag and uploads nothing.

The script prints the SHA-256 checksum, verifies the archive, rejects a copy
with extra bytes and checks the exact file list before extraction. It compares
the extracted files with the originals and runs `altersift-pg-query-check`
from the extracted directory. The expected SQL syntax error is part of the
test. A successful rehearsal exits with code 0. Temporary files are removed
on exit. Archive timestamps can change between runs, so record the checksum
of the exact file tested. The sample YAML illustrates the planned configuration.

## Name a candidate

Use [semantic versions](https://semver.org/spec/v2.0.0.html). Use a patch
increment for compatible fixes and a minor increment for new features. During
0.x, put breaking changes in a new minor version and document the migration.
After 1.0, increment the major version for incompatible changes.

| Purpose | Pattern | Example |
| --- | --- | --- |
| Candidate branch | `release/vMAJOR.MINOR.PATCH-rc.N` | `release/v0.1.0-rc.1` |
| Candidate tag | `vMAJOR.MINOR.PATCH-rc.N` | `v0.1.0-rc.1` |
| Final tag | `vMAJOR.MINOR.PATCH` | `v0.1.0` |

Start `N` at 1. Follow the [Git workflow](git-workflow.md) for the branch and
review into `main`. Match the package version to the tag without the leading
`v`. Use an [annotated tag](https://git-scm.com/docs/git-tag) on the exact
reviewed commit. Never move a published tag or replace a published archive.
Use a new candidate number when a published candidate needs changes.

## Review a CLI release

1. Record the full commit SHA, intended version, supported targets and
   [compatibility matrix](compatibility.md). Check CI, the minimum Rust build,
   the billing demo and integration results for that revision. Review the
   locked dependencies, features, native sources and third-party notices.
2. Build each target on a clean native runner from the reviewed commit with
   [Cargo's locked build](https://doc.rust-lang.org/cargo/commands/cargo-build.html)
   using `cargo build --release --locked -p altersift-cli --bin altersift`.
   Package the two binaries separately. Keep the build logs and tool versions.
3. Verify the final archives and manifest as described below. On each clean
   target, install without a compiler, check `--version` and `--help`, and run
   `init` and `lint` without Docker. With Git and Docker, exercise `diff` and
   the three `check` outcomes (0, 1, 2) using disposable synthetic inputs.
4. The maintainer records the reviewer, evidence, open risks and a decision
   to publish, revise or defer. Defer on a missing target, failed check,
   mismatched digest or incomplete evidence. Publish an approved candidate
   as a prerelease on GitHub Releases. Review pilot feedback before approving
   a final version. Rebuild and repeat the checks for its exact version and SHA.

## Release files

Each candidate ships two archives. For `v0.1.0-rc.1`, use these names.

- `altersift-v0.1.0-rc.1-linux-x86_64.tar.gz`
- `altersift-v0.1.0-rc.1-macos-arm64.tar.gz`

Each archive has one directory named after the archive without `.tar.gz`.
Include only the executable `altersift`, `LICENSE`, `THIRD_PARTY_NOTICES.md`,
`README.md` with installation and usage instructions, and `altersift.example.yml`.
Check the executable bit and compare both license files byte for byte with
the reviewed sources.

Attach one `SHA256SUMS` for the two final archives and release notes naming
the tag, commit SHA, supported systems, tested Git, Docker and PostgreSQL
versions, changes to rules or output, coverage gaps, upgrade steps and
rollback instructions. Generate checksums after all packaging steps, from
the directory containing the two files.

```sh
sha256sum altersift-v0.1.0-rc.1-linux-x86_64.tar.gz altersift-v0.1.0-rc.1-macos-arm64.tar.gz > SHA256SUMS
```

## Verify before installing

Confirm the origin of `SHA256SUMS` and its association with the reviewed
commit through a trusted channel. For an immutable GitHub release, follow
[GitHub's release and asset verification instructions](https://docs.github.com/en/code-security/how-tos/secure-your-supply-chain/secure-your-dependencies/verify-release-integrity).
Otherwise confirm the manifest digest with the maintainer independently.
Someone able to replace both a file and its checksum could make them agree.

| System | Both archives downloaded | Only one archive downloaded |
| --- | --- | --- |
| Linux | `sha256sum -c SHA256SUMS` | `sha256sum "$archive"` |
| macOS | `shasum -a 256 -c SHA256SUMS` | `shasum -a 256 "$archive"` |

For a single download, set `archive` to the exact filename and compare the
full checksum and filename with the matching line of the trusted manifest.
Stop if the entry is absent, duplicated or different, or if verification fails.
Check the archive listing before extracting into an empty directory. Reject
unexpected files, links or paths outside the package directory.

Pin the verified version in CI. To roll back, restore the previous verified
binary and compatible configuration, then rerun the demo and check the output
schema and exit codes. If there is no previous release, withdraw the candidate
and use manual review. Rolling back the tool leaves database migrations unchanged.
