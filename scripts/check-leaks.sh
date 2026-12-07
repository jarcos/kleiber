#!/bin/sh
# Open-source anti-leak guard: blocks personal home paths and known secrets/tokens.
set -e

root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root"

files=$(git ls-files --cached --others --exclude-standard | grep -vE '(^|/)pnpm-lock\.yaml$|(^|/)Cargo\.lock$|\.(png|icns|ico|woff2?)$|^scripts/check-leaks\.sh$' || true)

if [ -z "$files" ]; then
  echo "[leaks] GREEN: no files to scan."
  exit 0
fi

failures=0

scan_pattern() {
  label="$1"
  pattern="$2"
  hits=""
  for f in $files; do
    [ -f "$f" ] || continue
    matched=$(grep -nE "$pattern" "$f" 2>/dev/null || true)
    if [ -n "$matched" ]; then
      hits="${hits}${f}:
${matched}
"
    fi
  done
  if [ -n "$hits" ]; then
    echo "ERROR [leaks] Forbidden pattern ($label):" >&2
    printf '%s\n' "$hits" >&2
    failures=1
  fi
}

# 1. Personal absolute home paths (macOS / Linux)
scan_pattern "personal absolute home path" '(/Users/[A-Za-z0-9._-]+|/home/[A-Za-z0-9._-]+)'

# 2. Known secret / token prefixes
scan_pattern "secret or API token" '\b(sk-ant-[A-Za-z0-9_-]{12,}|sk-proj-[A-Za-z0-9_-]{12,}|ghp_[A-Za-z0-9]{20,}|gho_[A-Za-z0-9]{20,}|github_pat_[A-Za-z0-9_]{20,}|xox[abp]-[A-Za-z0-9-]{12,}|AKIA[0-9A-Z]{16})\b'

if [ "$failures" -ne 0 ]; then
  echo "[leaks] RED: personal data or secrets detected in repository files." >&2
  exit 1
fi

echo "[leaks] GREEN: zero personal paths or secrets detected."
