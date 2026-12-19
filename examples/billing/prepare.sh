#!/bin/sh
# Create a standalone Git repository with two comparisons against v1.0.0.
set -eu
unset CDPATH

if [ "$#" -ne 1 ] || [ -z "$1" ]; then
    echo "Usage: $0 <new-directory>" >&2
    exit 2
fi
example=$(cd "$(dirname "$0")" && pwd)
case "$1" in
    /*) destination=$1 ;;
    *) destination=$PWD/$1 ;;
esac
mkdir "$destination"
cd "$destination"

# Keep all refs and objects here, even when run from a Git hook. Fixed
# metadata gives identical demo commits across machines for identical input.
demo_git() {
    env -i PATH="$PATH" GIT_CONFIG_NOSYSTEM=1 GIT_CONFIG_GLOBAL=/dev/null \
        GIT_AUTHOR_DATE='2000-01-01T00:00:00Z' GIT_COMMITTER_DATE='2000-01-01T00:00:00Z' \
        git -c user.name='Billing demo' -c user.email=demo@example.invalid "$@"
}

demo_git init -q --template= -b feature/invoice-fields
mkdir -p db/migrations db/fixtures db/queries/billing db/queries/reporting
billing=db/queries/billing/get_customer.sql
for file in altersift.yml db/migrations/0001_invoices.up.sql db/fixtures/base.sql \
    "$billing" db/queries/reporting/get_total.sql
do
    cp "$example/$file" "$file"
done
demo_git add -- altersift.yml db
demo_git commit -qm 'feat(billing): deploy invoices and query contracts (F2.5)'
demo_git tag v1.0.0

# Save the query-only tree as a sibling without advancing HEAD.
cp "$example/changes/get_customer_alias.sql" "$billing"
demo_git add -- "$billing"
tree=$(demo_git write-tree)
queries=$(demo_git commit-tree "$tree" -p v1.0.0 -m 'feat(billing): alias the customer name (F2.5)')
demo_git tag queries-only "$queries"

cp "$example/changes/0002_invoice_fields.up.sql" db/migrations/
cp "$example/changes/get_customer.sql" "$billing"
demo_git add -- db/migrations "$billing"
demo_git commit -qm 'feat(billing): rename the customer column and widen totals (F2.5)'

for ref in v1.0.0 HEAD queries-only; do
    printf '%s ' "$ref"
    demo_git rev-parse --verify "$ref"
done
