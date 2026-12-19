#!/bin/sh
# F0.10. Only run with the trusted, locally built F0 executable.
set -eu
unset CDPATH
export LC_ALL=C COPYFILE_DISABLE=1
root=$(cd "$(dirname "$0")/.." && pwd)
case "${1:-}" in
    x86_64-unknown-linux-gnu) platform=linux-x86_64 ;;
    aarch64-apple-darwin) platform=macos-arm64 ;;
    *) echo "Unsupported probe target: ${1:-missing}" >&2; exit 2 ;;
esac
if [ "$#" -ne 2 ] || [ ! -f "$2" ] || [ ! -x "$2" ]; then
    echo "Expected a locally built executable" >&2
    exit 2
fi

sha256() {
    case "$platform" in
        linux-*) sha256sum "$@" ;;
        macos-*) shasum -a 256 "$@" ;;
    esac
}

tmp=$(cd "${TMPDIR:-/tmp}" && pwd -P)
work=$(mktemp -d "$tmp/altersift-package.XXXXXXXX")
trap 'rm -rf "$work"' EXIT
trap 'exit 1' HUP INT TERM
name="altersift-v0.0.0-local.1-$platform"
archive="$name.tar.gz"
probe=altersift-pg-query-check
mkdir "$work/$name" "$work/unpacked" "$work/altered"
cp "$2" "$work/$name/$probe"
cd "$work"
for file in LICENSE THIRD_PARTY_NOTICES.md; do
    if [ ! -f "$root/$file" ] || [ ! -s "$root/$file" ]; then
        echo "Missing or empty $file" >&2
        exit 1
    fi
    cp "$root/$file" "$name/$file"
done
cat > "$name/README.md" <<'EOF'
# AlterSift local packaging rehearsal

Run `./altersift-pg-query-check` from this directory. It checks the billing
SQL, a quoted semicolon and an expected syntax error. Success exits with 0.
The example configuration illustrates the planned CLI and is unused by this
probe. No database is required. Keep this rehearsal private.
EOF
cat > "$name/altersift.example.yml" <<'EOF'
version: 1
postgres:
  major: 17
  search_path: [public]
migrations:
  directory: db/migrations
  transaction: per_file
EOF

# Include only the five reviewed files. Exclude build paths and host metadata.
set -- "$name/$probe" "$name/LICENSE" "$name/THIRD_PARTY_NOTICES.md" \
    "$name/README.md" "$name/altersift.example.yml"
case "$platform" in
    linux-*) tar --numeric-owner --owner=0 --group=0 -czf "$archive" "$@" ;;
    macos-*) tar --no-xattrs --uid 0 --gid 0 --uname root --gname root -czf "$archive" "$@" ;;
esac
sha256 "$archive" > SHA256SUMS
cat SHA256SUMS
sha256 -c SHA256SUMS

# Only a mismatch on this exact filename counts as a successful negative test.
cp "$archive" altered/
printf 'changed' >> "altered/$archive"
if (cd altered && sha256 -c ../SHA256SUMS) > verification.log 2>&1; then
    echo "An altered package passed verification" >&2
    exit 1
fi
if ! grep -Fxq "$archive: FAILED" verification.log; then
    cat verification.log >&2
    exit 1
fi
echo "Altered copy rejected"

printf '%s\n' "$@" > expected
tar -tzf "$archive" > contents
cmp expected contents
tar -xzf "$archive" -C unpacked
for file do
    cmp "$file" "unpacked/$file"
done
cd "unpacked/$name"
cmp "$root/LICENSE" LICENSE
cmp "$root/THIRD_PARTY_NOTICES.md" THIRD_PARTY_NOTICES.md
test -x "./$probe"
echo "Verified all five files. Running the extracted parser probe."
"./$probe"
