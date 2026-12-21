# Billing example

This directory represents the deployed revision of a small invoicing service.
The [first migration](db/migrations/0001_invoices.up.sql) defines
`public.invoices`. The [fixture](db/fixtures/base.sql) adds one synthetic
invoice for 2,500 cents.

From the AlterSift repository root, validate the [configuration](altersift.yml)
without Git, Docker or a running database.

```sh
cd examples/billing
cargo run --locked -p altersift-cli --bin altersift -- init
```

The command exits with code `0` and leaves the existing file unchanged.
It validates the configuration and paths. It does not execute the SQL.

From the same directory, check the candidate migration without applying it.

```sh
cargo run --locked -p altersift-cli --bin altersift -- lint changes/0002_invoice_fields.up.sql
```

The static checks warn about renaming `customer_name` (`S005`) and changing
`total_cents` to `bigint` (`S006`). The command exits with `0`. Verifying that
deployed queries still work requires a separate compatibility check.

## What the example covers

Both services pass an invoice ID as `$1`.

| Contract | Expected result column |
| --- | --- |
| [billing/get_customer](db/queries/billing/get_customer.sql) | `customer_name` of type `text` |
| [reporting/get_total](db/queries/reporting/get_total.sql) | `total_cents` of type `integer` |

The `invoice_count` check requires the invoice count to stay unchanged
across revisions. The fixture starts with one invoice. The
`no_negative_totals` check requires zero invoices with a negative total.

## Compare two revisions

Run these commands from the AlterSift repository root with Git installed
and Docker running locally.
[prepare.sh](prepare.sh) creates a standalone repository in a new directory.
It refuses to reuse an existing directory. The commits use a synthetic author
and a fixed date. The tags exist only in the generated repository.

```sh
cargo build --locked -p altersift-cli --bin altersift
bin="$PWD/target/debug/altersift"
demo="$(mktemp -d)/billing"
./examples/billing/prepare.sh "$demo"
cd "$demo"
git log --all --graph --decorate --oneline
"$bin" diff --base v1.0.0 --head HEAD
"$bin" check --base v1.0.0 --head HEAD
"$bin" check --base v1.0.0 --head queries-only
```

The script prints the three commit IDs. Both candidates start from
`v1.0.0`, the deployed revision with only `0001`.

| Candidate | Changes relative to `v1.0.0` | New migrations |
| --- | --- | --- |
| `HEAD` | [Rename the customer column and widen the total to bigint](changes/0002_invoice_fields.up.sql). [Read the renamed column](changes/get_customer.sql). | Only `0002` |
| `queries-only` | [Return the original column under a new alias](changes/get_customer_alias.sql). | None |

Both `check` runs collect two deployed contracts and two candidate contracts.
The reporting query stays unchanged. The deployed billing query still reads
`customer_name`, even though the candidate at `HEAD` reads `display_name`.

The CLI prints the migration counts and version numbers on stderr. Each run
starts a temporary PostgreSQL 17 server, checks its version and reports the
[image digest](../../docs/compatibility.md#postgresql-17). In both empty
databases, the CLI verifies migration and read-only logins with UTC,
the `public` search path, a 10-second statement timeout and a 2-second
lock timeout. The migration login applies `0001` and the synthetic fixture
from `v1.0.0` in both databases. Each starts with one invoice and the
`customer_name` column. With `HEAD`, the CLI applies both statements in
`0002` to `candidate` in one transaction. The reader sees `display_name`
and a `bigint` total there. In `baseline`, it still sees `customer_name`
and an `integer` total. With `queries-only`, both databases keep the
deployed schema. The CLI removes the server after each comparison.

All three comparisons return `2` while SQL checks are pending. An empty
migration list still requires checking the changed query against the existing
schema.
