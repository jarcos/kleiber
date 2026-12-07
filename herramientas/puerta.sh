#!/bin/sh
# Puerta unica de verificacion de Kleiber.
# Nada esta hecho hasta que este guion devuelve codigo 0.
set -e

raiz=$(cd "$(dirname "$0")/.." && pwd)
cd "$raiz"

export PATH="$HOME/.cargo/bin:$PATH"

echo "=== 1/6 · Pureza DDD ==="
sh herramientas/comprobar-pureza.sh

echo "=== 2/6 · Guardia anti-fugas Open Source ==="
sh herramientas/comprobar-fugas.sh

echo "=== 3/6 · Formato y linter Rust (rustfmt + clippy) ==="
cargo fmt --manifest-path src-tauri/Cargo.toml --check
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings

echo "=== 4/6 · Pruebas y cobertura Rust (trinquete) ==="
if command -v cargo-llvm-cov >/dev/null 2>&1; then
  # Se excluye exclusivamente lib.rs (raiz de arranque Tauri sin logica de negocio)
  cargo llvm-cov --manifest-path src-tauri/Cargo.toml --lib \
    --ignore-filename-regex 'src/lib\.rs$' \
    --fail-under-lines 90 --fail-under-regions 85
else
  echo "AVISO: cargo-llvm-cov no instalado; ejecutando cargo test --lib"
  cargo test --manifest-path src-tauri/Cargo.toml --lib
fi

echo "=== 5/6 · Tipos, pruebas y cobertura TypeScript (trinquete) ==="
pnpm run verificar:tipos
pnpm run pruebas:cobertura

echo "=== 6/6 · Compilacion frontend (Vite) ==="
pnpm run compilar

echo "=== PUERTA EN VERDE ==="
