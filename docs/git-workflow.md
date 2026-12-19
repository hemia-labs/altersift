# Branches, commits and pull requests

Start from an up-to-date `main` and target `main` when opening a pull request.
Write branch descriptions, commit subjects and bodies, pull request titles
and descriptions, review comments and documentation in English.
Keep each change focused on one task. Before editing, write down the example
that will demonstrate success. For a bug fix, start with a failing test.

## Branches

Start each new branch name with one Gitflow prefix from the table.
Choose the prefix by purpose. Keep `main` as the integration branch.

| Prefix | Use it for | Example |
| --- | --- | --- |
| `feature/` | New capabilities and planned improvements, including docs, tests, CI and refactoring | `feature/f5-3-incompatible-queries` |
| `bugfix/` | A defect that can wait for the next release | `bugfix/issue-42-config-path` |
| `release/` | Preparing and stabilizing a specific version, including packaging and release notes | `release/v0.1.0-rc.1` |
| `hotfix/` | An urgent fix for a version already shipped | `hotfix/issue-51-startup` |
| `support/` | Maintaining an older series with an explicit support commitment | `support/0.1.x` |

For task branches, use `<prefix>/<task>-<short-description>` in lowercase with
hyphens. Convert `F5.3` to `f5-3`. Use `issue-42` for a public issue or just the
description if there is no ID. For releases and support lines, use the version
or series instead. Keep commit types such as `feat`, `fix` and `docs` in commits.

Check the prefix against the table, then validate the name with Git before
creating the branch. Git checks the syntax only.

```sh
git check-ref-format --branch feature/f5-3-incompatible-queries
```

## Commits

Use `<type>(<scope>): <summary> (<task ID>)`. Choose a type such as `feat`,
`fix`, `docs`, `test`, `ci` or `chore`. Name the affected area in the scope.
Describe the change with a verb and keep the original ID in the subject.

```text
feat(postgres): detect queries that fail on the candidate schema (F5.3)
docs(repo): document the Git workflow (F0.3)
```

If you have no MVP task ID, use the public issue number, for example
`bugfix/issue-42-config-path` and `fix(cli): validate config paths (#42)`.
If neither exists, omit the ID and explain the problem in the pull request.

Before committing, check `git status --short --untracked-files=all` and stage
only the files that belong to the change. Review `git diff --cached` and run
`git diff --cached --check`. Keep local settings, credentials, build output and
generated demo repositories out of Git. Include `Cargo.lock` with dependency
changes.

## Pull requests

Use the [pull request template](../.github/pull_request_template.md). Give
reviewers enough detail to repeat the check with synthetic data. Include the
task ID or issue, previous behavior, expected result, command and observed
result. Call out any checks you skipped and why. For CLI changes, include
exit codes. For a rule, show a case that triggers it and one that does not.

Use the actual pull request URL or commit SHA when recording a verification.
The numbers in the MVP plan refer to planned deliveries. GitHub assigns the
pull request number when you open it.
