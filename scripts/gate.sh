#!/bin/sh
# Kleiber's single verification gate. Nothing is done until this script exits 0.
set -e

root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root"

export PATH="$HOME/.cargo/bin:$PATH"

echo "=== 1/6 · DDD Purity ==="
sh scripts/check-purity.sh

echo "=== 2/6 · Open-Source Anti-Leak Guard ==="
sh scripts/check-leaks.sh

echo "=== 3/6 · Rust Format & Linter (rustfmt + clippy) ==="
cargo fmt --manifest-path src-tauri/Cargo.toml --check
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings

echo "=== 4/6 · Rust Tests & Coverage Ratchet ==="
if command -v cargo-llvm-cov >/dev/null 2>&1; then
  # Only src/lib.rs is excluded (Tauri runtime bootstrap root with no business logic)
  cargo llvm-cov --manifest-path src-tauri/Cargo.toml --lib \
    --ignore-filename-regex 'src/lib\.rs$' \
    --fail-under-lines 90 --fail-under-regions 85
else
  echo "WARN: cargo-llvm-cov not installed; running cargo test --lib"
  cargo test --manifest-path src-tauri/Cargo.toml --lib
fi

echo "=== 5/6 · TypeScript Types, Tests & Coverage Ratchet ==="
pnpm run typecheck
pnpm run test:coverage

echo "=== 6/6 · Frontend Production Build (Vite) ==="
pnpm run build

echo "=== GATE GREEN ==="
