#!/bin/sh
# Generates a Tauri v2 updater manifest (latest.json) for macOS Apple Silicon.
# Usage: sh scripts/generate-latest-json.sh <version_or_tag> <sig_file> <download_url> <output_json>
set -eu

if [ "$#" -ne 4 ]; then
  echo "Usage: $0 <version_or_tag> <sig_file> <download_url> <output_json>" >&2
  exit 1
fi

RAW_VERSION="$1"
SIG_FILE="$2"
DOWNLOAD_URL="$3"
OUTPUT_JSON="$4"

VERSION="${RAW_VERSION#v}"

case "$VERSION" in
  [0-9]*.[0-9]*.[0-9]*) ;;
  *)
    echo "error: invalid version '$RAW_VERSION' (expected X.Y.Z or vX.Y.Z)" >&2
    exit 1
    ;;
esac

if [ ! -f "$SIG_FILE" ]; then
  echo "error: signature file not found: $SIG_FILE" >&2
  exit 1
fi

case "$DOWNLOAD_URL" in
  https://*) ;;
  *)
    echo "error: download URL must use https:// (got '$DOWNLOAD_URL')" >&2
    exit 1
    ;;
esac

SIGNATURE=$(tr -d '\r\n' < "$SIG_FILE")
if [ -z "$SIGNATURE" ]; then
  echo "error: signature file is empty: $SIG_FILE" >&2
  exit 1
fi

PUB_DATE=$(date -u +"%Y-%m-%dT%H:%M:%SZ")

node -e '
const fs = require("node:fs");
const [version, signature, url, pubDate, output] = process.argv.slice(1);
const manifest = {
  version,
  notes: `Kleiber v${version} — see GitHub Releases for the full changelog.`,
  pub_date: pubDate,
  platforms: {
    "darwin-aarch64": {
      signature,
      url,
    },
  },
};
fs.writeFileSync(output, JSON.stringify(manifest, null, 2) + "\n", "utf8");
' "$VERSION" "$SIGNATURE" "$DOWNLOAD_URL" "$PUB_DATE" "$OUTPUT_JSON"
