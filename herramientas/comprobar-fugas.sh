#!/bin/sh
# Guardia anti-fugas para mantener el repositorio 100% apto para Open Source.
# Bloquea rutas personales de usuario, secretos y tokens accidentales.
set -e

raiz=$(cd "$(dirname "$0")/.." && pwd)
cd "$raiz"

# Lista de ficheros versionados o por versionar (excluyendo binarios/lockfiles/target/node_modules)
ficheros=$(git ls-files --cached --others --exclude-standard | grep -vE '(^|/)pnpm-lock\.yaml$|(^|/)Cargo\.lock$|\.(png|icns|ico|woff2?)$|^herramientas/comprobar-fugas\.sh$' || true)

if [ -z "$ficheros" ]; then
  echo "[fugas] VERDE: sin ficheros que inspeccionar."
  exit 0
fi

fallos=0

buscar_patron() {
  etiqueta="$1"
  patron="$2"
  hallazgos=""
  for f in $ficheros; do
    [ -f "$f" ] || continue
    coincidencia=$(grep -nE "$patron" "$f" 2>/dev/null || true)
    if [ -n "$coincidencia" ]; then
      hallazgos="${hallazgos}${f}:
${coincidencia}
"
    fi
  done
  if [ -n "$hallazgos" ]; then
    echo "ERROR [fugas] Patron prohibido ($etiqueta):" >&2
    printf '%s\n' "$hallazgos" >&2
    fallos=1
  fi
}

# 1. Rutas absolutas personales en macOS o Linux
buscar_patron "ruta personal absoluta" '(/Users/[A-Za-z0-9._-]+|/home/[A-Za-z0-9._-]+)'

# 2. Claves o tokens conocidos
buscar_patron "secreto o token" '\b(sk-ant-[A-Za-z0-9_-]{12,}|sk-proj-[A-Za-z0-9_-]{12,}|ghp_[A-Za-z0-9]{20,}|gho_[A-Za-z0-9]{20,}|github_pat_[A-Za-z0-9_]{20,}|xox[abp]-[A-Za-z0-9-]{12,}|AKIA[0-9A-Z]{16})\b'

if [ "$fallos" -ne 0 ]; then
  echo "[fugas] ROJO: se detectaron datos personales o secretos en ficheros del repositorio." >&2
  exit 1
fi

echo "[fugas] VERDE: cero rutas personales ni secretos detectados."
