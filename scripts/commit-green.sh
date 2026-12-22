#!/bin/sh
# Commit on main or an isolated Kleiber branch only after the verification gate passes.
# Push main; isolated branches are handed back to Kleiber locally.
# Usage: sh scripts/commit-green.sh "commit message" [file...]
set -e

root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root"

message=$1
if [ -z "$message" ]; then
  echo "usage: sh scripts/commit-green.sh \"message\" [file...]" >&2
  exit 2
fi
shift

abort() {
  echo
  echo "STOP: $1" >&2
  git reset -q 2>/dev/null || true
  exit 1
}

echo "-- 0/6 · Git identity ----------------------------------"
if [ -z "$(git config --get user.email)" ] || [ -z "$(git config --get user.name)" ]; then
  echo "STOP: git user.name or user.email is not configured." >&2
  exit 1
fi
echo "$(git config --get user.name) <$(git config --get user.email)>"

echo "-- 1/6 · Branch ----------------------------------------"
branch=$(git symbolic-ref --short HEAD 2>/dev/null || git rev-parse --abbrev-ref HEAD)
case "$branch" in
  main|kleiber/?*) echo "$branch, ok" ;;
  *) abort "you are on '$branch'; expected main or an isolated kleiber/* branch." ;;
esac

echo "-- 2/6 · Pending changes -------------------------------"
if [ -z "$(git status --porcelain)" ]; then
  echo "STOP: working tree is clean, nothing to commit." >&2
  exit 1
fi
git status --short

echo "-- 3/6 · Staging files ---------------------------------"
if [ $# -gt 0 ]; then
  git add -- "$@"
else
  git add -A
fi

echo "-- 4/6 · Index inspection ------------------------------"
git diff --cached --stat
staged=$(git diff --cached --name-only)
if [ -z "$staged" ]; then
  abort "staging area is empty after git add."
fi

forbidden=$(printf '%s\n' "$staged" | grep -E '(^|/)\._|\.DS_Store$|(^|/)\.env$|\.sqlite$|\.db$|(^|/)node_modules/|(^|/)target/|\.log$|\.jsonl$' || true)
if [ -n "$forbidden" ]; then
  echo "Forbidden files in index:" >&2
  printf '%s\n' "$forbidden" >&2
  abort "forbidden artifacts staged."
fi

for f in $staged; do
  [ -f "$f" ] || continue
  bytes=$(wc -c < "$f" | tr -d ' ')
  if [ "$bytes" -gt 1048576 ]; then
    abort "file larger than 1 MB staged: $f ($bytes bytes)."
  fi
done

echo "-- 5/6 · Verification gate -----------------------------"
if [ ! -f .gate ]; then
  abort ".gate file is missing at repo root."
fi
GATE_CMD=$(sed -n '1p' .gate)
if [ -z "$GATE_CMD" ]; then
  abort ".gate is empty."
fi
if ! sh .gate; then
  abort "gate is red; never commit on red."
fi

echo "-- 6/6 · Commit ----------------------------------------"
git commit -q -m "$message"
echo "commit: $(git log --oneline -1)"
if [ "$branch" != "main" ]; then
  echo "Committed locally on $branch for Kleiber to release."
  exit 0
fi
if git push -u origin main; then
  echo "pushed to origin/main"
else
  echo "ERROR: committed locally but git push failed." >&2
  exit 1
fi
