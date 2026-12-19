# Reporting a security issue

**Keep vulnerability details private.** Do not put them in a public issue,
pull request, fork, commit, discussion or CI log.

## Reporting channel

GitHub private vulnerability reporting is currently disabled for AlterSift.
There is no verified alternative inbox. Keep your findings private until a
maintainer confirms a private channel.

Check [AlterSift security advisories](https://github.com/hemia-labs/altersift/security/advisories)
while signed in. If **Report a vulnerability** becomes available, follow
[GitHub's private reporting instructions](https://docs.github.com/en/code-security/how-tos/report-and-fix-vulnerabilities/report-privately).

If the button is absent, you can ask for a contact in
[GitHub Issues](https://github.com/hemia-labs/altersift/issues) using only
this generic question.

> What is the preferred private security contact for AlterSift?

The request is public. Omit the affected component, version, impact,
reproduction steps and attachments. Wait for the maintainer to confirm
the private route before sending anything further.

## Versions in scope

AlterSift is in development and has no published releases. Reports about the
current development code, build scripts and CI configuration are welcome.
Identify the exact commit and branch you reviewed. There are no maintained
release lines yet.

## What to include privately

- The affected revision, platform, relevant tool versions and prerequisites.
- The expected behavior, observed behavior and potential impact.
- Minimal steps to reproduce in an isolated environment with synthetic data.
  Include a redacted diagnostic only if it helps reproduce the problem.

Exclude secrets, production credentials, customer data, private repository
links, real SQL and database dumps. Never test against production or systems
you do not control.

## Handling and disclosure

The maintainer assesses scope, reproduces the report in isolation and
coordinates disclosure with the reporter privately. When applicable, the
maintainer pauses affected distribution, verifies a fix with a regression
test and publishes remediation and upgrade guidance. Keep details private
until disclosure is coordinated.
