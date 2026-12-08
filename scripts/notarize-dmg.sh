#!/bin/sh
# Notarizes and staples a signed DMG, then verifies Gatekeeper accepts it and the app inside.
# Usage: sh scripts/notarize-dmg.sh <path-to.dmg>
# Requires APPLE_API_KEY (key ID), APPLE_API_ISSUER, and APPLE_API_KEY_PATH (.p8 file).
set -eu

dmg=${1:?usage: sh scripts/notarize-dmg.sh <path-to.dmg>}
: "${APPLE_API_KEY:?APPLE_API_KEY is required}"
: "${APPLE_API_ISSUER:?APPLE_API_ISSUER is required}"
: "${APPLE_API_KEY_PATH:?APPLE_API_KEY_PATH is required}"
[ -f "$dmg" ] || { echo "ERROR [notarize] no such file: $dmg" >&2; exit 1; }

notary() {
  xcrun notarytool "$@" --key "$APPLE_API_KEY_PATH" --key-id "$APPLE_API_KEY" --issuer "$APPLE_API_ISSUER"
}

result=$(notary submit "$dmg" --wait --output-format json)
printf '%s\n' "$result"

# notarytool can exit 0 for a rejected submission, so the status is checked explicitly.
if ! printf '%s' "$result" | grep -qE '"status" *: *"Accepted"'; then
  id=$(printf '%s' "$result" | sed -n 's/.*"id" *: *"\([^"]*\)".*/\1/p' | head -n 1)
  [ -z "$id" ] || notary log "$id" >&2 || true
  echo "ERROR [notarize] Apple did not accept $dmg." >&2
  exit 1
fi

xcrun stapler staple "$dmg"
xcrun stapler validate "$dmg"
spctl --assess --type open --context context:primary-signature --verbose=2 "$dmg"

mount_point=$(mktemp -d)
hdiutil attach "$dmg" -nobrowse -readonly -mountpoint "$mount_point"
trap 'hdiutil detach "$mount_point" >/dev/null 2>&1 || true' EXIT
spctl --assess --type execute --verbose=2 "$mount_point/Kleiber.app"
xcrun stapler validate "$mount_point/Kleiber.app"

echo "[notarize] GREEN: $dmg is notarized, stapled, and accepted by Gatekeeper."
