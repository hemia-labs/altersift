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

## What the example covers

Both services pass an invoice ID as `$1`.

| Contract | Expected result column |
| --- | --- |
| [billing/get_customer](db/queries/billing/get_customer.sql) | `customer_name` of type `text` |
| [reporting/get_total](db/queries/reporting/get_total.sql) | `total_cents` of type `integer` |

The `invoice_count` check requires the invoice count to stay unchanged
across revisions. The fixture starts with one invoice. The
`no_negative_totals` check requires zero invoices with a negative total.

Keep the proposed rename of `customer_name` to `display_name` and the change
of `total_cents` to `bigint` in a separate candidate revision. The original
queries are the contracts that deployed consumers still need.
