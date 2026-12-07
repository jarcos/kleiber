#!/bin/sh
# Fails unless the release tag (vX.Y.Z) matches the version in every manifest.
# Usage: sh scripts/check-release-version.sh <tag>
set -eu

root=$(cd "$(dirname "$0")/.." && pwd)
tag=${1:-}

if ! printf '%s' "$tag" | grep -qE '^v[0-9]+\.[0-9]+\.[0-9]+$'; then
  echo "ERROR [release] tag must look like vX.Y.Z, got '$tag'." >&2
  exit 1
fi
expected=${tag#v}
failures=0

compare() {
  if [ "$2" != "$expected" ]; then
    echo "ERROR [release] $1 declares version '$2' but the tag is '$tag'." >&2
    failures=1
  fi
}

json_version() {
  sed -n 's/^  "version": "\([^"]*\)".*/\1/p' "$1" | head -n 1
}

compare package.json "$(json_version "$root/package.json")"
compare src-tauri/tauri.conf.json "$(json_version "$root/src-tauri/tauri.conf.json")"
compare src-tauri/Cargo.toml "$(sed -n 's/^version = "\([^"]*\)".*/\1/p' "$root/src-tauri/Cargo.toml" | head -n 1)"

[ "$failures" -eq 0 ] || exit 1
echo "[release] GREEN: all manifests declare $expected."
