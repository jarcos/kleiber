#!/bin/sh
# Comprueba la pureza DDD de la capa dominio/ tanto en Rust como en TypeScript.
# El dominio no puede importar frameworks, persistencia, runtimes ni I/O directo.
set -e

raiz=$(cd "$(dirname "$0")/.." && pwd)
cd "$raiz"

fallos=0

echo "[pureza] Verificando src-tauri/src/dominio (Rust)..."
if [ -d src-tauri/src/dominio ]; then
  prohibidos_rust=$(grep -rnE '(^|[[:space:]])use[[:space:]]+(tauri|rusqlite|tokio|reqwest|notify|std::fs|std::process|std::net|std::env|crate::infraestructura|crate::interfaz|crate::aplicacion)\b' src-tauri/src/dominio --include='*.rs' || true)
  if [ -n "$prohibidos_rust" ]; then
    echo "ERROR: importacion prohibida en src-tauri/src/dominio:" >&2
    printf '%s\n' "$prohibidos_rust" >&2
    fallos=1
  fi
fi

echo "[pureza] Verificando src/dominio (TypeScript)..."
if [ -d src/dominio ]; then
  prohibidos_ts=$(grep -rnE "from[[:space:]]+['\"](react|react-dom|@tauri-apps/|@xterm/|\\.\\./infraestructura|\\.\\./presentacion|\\.\\./aplicacion)" src/dominio --include='*.ts' --include='*.tsx' || true)
  if [ -n "$prohibidos_ts" ]; then
    echo "ERROR: importacion prohibida en src/dominio:" >&2
    printf '%s\n' "$prohibidos_ts" >&2
    fallos=1
  fi
fi

if [ "$fallos" -ne 0 ]; then
  echo "[pureza] ROJO: la capa de dominio tiene dependencias externas." >&2
  exit 1
fi

echo "[pureza] VERDE: dominio aislado en Rust y TypeScript."
