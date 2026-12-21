# Contributing to AlterSift

Follow the [code of conduct](CODE_OF_CONDUCT.md). For suspected vulnerabilities,
keep details private and follow the [security policy](SECURITY.md).

Use English for code comments, documentation, issues, branch names, commits
and pull requests. A public issue number or a short problem statement is enough
to start a contribution.

## Open an issue

Search [existing issues](https://github.com/hemia-labs/altersift/issues) first.
If you find a match, add any new evidence there. Otherwise,
[choose an issue form](https://github.com/hemia-labs/altersift/issues/new/choose).

- **Bug report** — Show the command, a minimal reproduction, the expected
  result and the actual output or exit code.
- **SQL rule proposal** — Include a case the rule should flag and a similar
  case it should accept. See [how to propose a rule](#propose-a-sql-rule).
- **Feature request** — Describe the task, the current workaround and a
  concrete example of the proposed behavior.

For a usage question, open a blank issue. Use only synthetic SQL and data.
Remove credentials, customer information and private repository links.

## Start a change

1. [Fork AlterSift](https://github.com/hemia-labs/altersift/fork) and clone
   your fork. In the example below, replace `YOUR-LOGIN` with your GitHub login.
2. Pick one change and write down a case that will demonstrate it. For a bug,
   start with a failing test.
3. Pick a [Gitflow prefix](docs/git-workflow.md#branches), validate the name
   and create the branch from the latest upstream `main`.

```sh
git clone https://github.com/YOUR-LOGIN/altersift.git
cd altersift
git remote add upstream https://github.com/hemia-labs/altersift.git
git fetch upstream main
git check-ref-format --branch feature/clarify-parser-setup
git switch --no-track -c feature/clarify-parser-setup upstream/main
```

## Check your work

Run the checks that apply to the change. Record the command, environment,
result and any gaps. Use only synthetic fixtures and disposable resources.

| Change | Local check |
| --- | --- |
| Documentation | Follow the edited steps from a clean checkout and check relative links. |
| Packaging | Run `python3 -B -m unittest discover -s tests -v` and follow the [local rehearsal](docs/releases.md#rehearse-the-package-locally). |
| Rust or build tooling | Install rustup and the [native build tools](README.md#development), then run `./scripts/ci.sh`. |
| PostgreSQL execution or sandbox | On a trusted revision, run the [live server check](docs/compatibility.md#live-server-check) separately with local Docker. |
| SQL parser or its dependencies | Run `cargo test --locked -p altersift-parser` and the [two-compiler check](docs/compatibility.md#rust). |
| Static SQL rules | Run `cargo test --locked -p altersift-rules --test lint`. Cover a case that triggers the rule and a similar one that does not. |

The CI script tests the workspace with the pinned compiler and the minimum
Rust version using the same `Cargo.lock`. Include lockfile changes with the
corresponding manifest changes. Keep real databases and production credentials
out of tests.

## Propose a SQL rule

Check for an equivalent rule first. Give the PostgreSQL version, a synthetic
example that should trigger the rule, a similar example that should pass,
the expected finding, severity and a suggested fix. Describe where the rule
could be wrong or miss a case. Include both tests and a release note with
the implementation.

## Submit for review

After editing, inspect the diff, stage only relevant files and use the
[commit format](docs/git-workflow.md#commits). For the documentation example,
review and commit the README change before pushing to your fork.

```sh
git status --short --untracked-files=all
git diff -- README.md
git add README.md
git diff --cached
git diff --cached --check
git commit -m "docs(parser): clarify native prerequisites"
git diff --check upstream/main...HEAD
git push -u origin feature/clarify-parser-setup
```

Open a [pull request](https://github.com/hemia-labs/altersift/pulls) from
your fork's branch to `hemia-labs/altersift:main`. Fill in the
[PR template](.github/pull_request_template.md), copying it if necessary.

**Example PR — Clarify native parser setup.** A contributor on Debian can
compile C but bindgen cannot find libclang. Explain which package to install,
how to run the parser check and what a passing run should print. Include the
actual test result and list untested platforms.

The maintainer reviews scope, reproduces the example and checks coverage.
Push requested revisions to the same branch. The current fork workflow only
checks the diff for whitespace errors. Maintainers review untrusted changes
before running further checks in an isolated environment without secrets.
