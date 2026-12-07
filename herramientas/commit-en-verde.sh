#!/bin/sh
# Commit + push a main, pero SOLO si la puerta esta verde y el indice es limpio.
# Uso: sh herramientas/commit-en-verde.sh "mensaje" [fichero...]
set -e

raiz=$(cd "$(dirname "$0")/.." && pwd)
cd "$raiz"

mensaje=$1
if [ -z "$mensaje" ]; then
  echo "uso: sh herramientas/commit-en-verde.sh \"mensaje\" [fichero...]" >&2
  exit 2
fi
shift

abortar() {
  echo
  echo "PARO: $1" >&2
  git reset -q 2>/dev/null || true
  exit 1
}

echo "-- 0/6 · Identidad de git ------------------------------"
if [ -z "$(git config --get user.email)" ] || [ -z "$(git config --get user.name)" ]; then
  echo "PARO: git no tiene configurado user.name o user.email." >&2
  exit 1
fi
echo "$(git config --get user.name) <$(git config --get user.email)>"

echo "-- 1/6 · Rama ------------------------------------------"
rama=$(git symbolic-ref --short HEAD 2>/dev/null || git rev-parse --abbrev-ref HEAD)
if [ "$rama" != "main" ]; then
  abortar "estas en '$rama'. Este proyecto trabaja sobre main."
fi
echo "main, ok"

echo "-- 2/6 · Cambios pendientes ----------------------------"
if [ -z "$(git status --porcelain)" ]; then
  echo "PARO: el arbol esta limpio, no hay nada que commitear." >&2
  exit 1
fi
git status --short

echo "-- 3/6 · Preparando el indice --------------------------"
if [ $# -gt 0 ]; then
  git add -- "$@"
else
  git add -A
fi

echo "-- 4/6 · Inspeccion del indice -------------------------"
git diff --cached --stat
entran=$(git diff --cached --name-only)
if [ -z "$entran" ]; then
  abortar "el indice esta vacio despues de git add."
fi

prohibido=$(printf '%s\n' "$entran" | grep -E '(^|/)\._|\.DS_Store$|(^|/)\.env$|\.sqlite$|\.db$|(^|/)node_modules/|(^|/)target/|\.log$|\.jsonl$' || true)
if [ -n "$prohibido" ]; then
  echo "Ficheros prohibidos en el indice:" >&2
  printf '%s\n' "$prohibido" >&2
  abortar "hay ficheros que no deben versionarse."
fi

for f in $entran; do
  [ -f "$f" ] || continue
  bytes=$(wc -c < "$f" | tr -d ' ')
  if [ "$bytes" -gt 1048576 ]; then
    abortar "fichero mayor a 1 MB en el indice: $f ($bytes bytes)."
  fi
done

echo "-- 5/6 · Puerta de verificacion ------------------------"
if [ ! -f .puerta ]; then
  abortar "no existe .puerta en la raiz."
fi
PUERTA=$(sed -n '1p' .puerta)
if [ -z "$PUERTA" ]; then
  abortar ".puerta esta vacio."
fi
if ! sh -c "$PUERTA"; then
  abortar "puerta en rojo. Rojo no se commitea."
fi

echo "-- 6/6 · Commit y push ---------------------------------"
git commit -q -m "$mensaje"
echo "commit: $(git log --oneline -1)"
if git push -u origin main; then
  echo "empujado a origin/main"
else
  echo "AVISO: commit creado en local pero el push fallo." >&2
  exit 1
fi
