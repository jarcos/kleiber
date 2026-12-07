#!/bin/sh
# Verifies DDD purity of the domain/ layer in both Rust and TypeScript.
# Domain code must never import frameworks, persistence, runtimes, or direct I/O.
set -e

root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root"

failures=0

echo "[purity] Checking src-tauri/src/domain (Rust)..."
if [ -d src-tauri/src/domain ]; then
  rust_hits=$(grep -rnE '(^|[[:space:]])use[[:space:]]+(tauri|rusqlite|tokio|reqwest|notify|std::fs|std::process|std::net|std::env|crate::infrastructure|crate::interfaces|crate::application)\b' src-tauri/src/domain --include='*.rs' || true)
  if [ -n "$rust_hits" ]; then
    echo "ERROR: forbidden import in src-tauri/src/domain:" >&2
    printf '%s\n' "$rust_hits" >&2
    failures=1
  fi
fi

echo "[purity] Checking src/domain (TypeScript)..."
if [ -d src/domain ]; then
  ts_hits=$(grep -rnE "from[[:space:]]+['\"](react|react-dom|@tauri-apps/|@xterm/|\\.\\./infrastructure|\\.\\./presentation|\\.\\./application)" src/domain --include='*.ts' --include='*.tsx' || true)
  if [ -n "$ts_hits" ]; then
    echo "ERROR: forbidden import in src/domain:" >&2
    printf '%s\n' "$ts_hits" >&2
    failures=1
  fi
fi

if [ "$failures" -ne 0 ]; then
  echo "[purity] RED: domain layer contains forbidden external dependencies." >&2
  exit 1
fi

echo "[purity] GREEN: Rust and TypeScript domain layers are isolated."
