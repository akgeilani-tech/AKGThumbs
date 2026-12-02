#!/usr/bin/env sh
# Compila el diálogo Qt de configuración de AKGThumbs.
# Uso: scripts/build-settings-gui.sh [salida]
set -eu

ROOT="$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)"
OUT="${1:-$ROOT/target/release/AKGThumbs-settings}"
CXX="${CXX:-c++}"

VERSION="$(awk '/^\[package\]/{f=1;next} f&&/^version *=/{gsub(/[",]/,"",$3); print $3; exit}' "$ROOT/Cargo.toml")"
[ -n "$VERSION" ] || {
    echo "error: no se pudo leer la versión de Cargo.toml" >&2
    exit 1
}

command -v "$CXX" >/dev/null 2>&1 || {
    echo "error: no se encontró $CXX para compilar la ventana Qt" >&2
    exit 1
}
command -v pkg-config >/dev/null 2>&1 || {
    echo "error: falta pkg-config para compilar la ventana Qt" >&2
    exit 1
}
pkg-config --exists Qt6Widgets || {
    echo "error: faltan las cabeceras de Qt6Widgets (paquete qt6-base-dev)" >&2
    exit 1
}

mkdir -p "$(dirname -- "$OUT")"
tmp="$(mktemp "${TMPDIR:-/tmp}/akgthumbs-settings.XXXXXX")"
trap 'rm -f "$tmp"' EXIT HUP INT TERM

# pkg-config devuelve varios argumentos; se expande sin comillas a propósito.
"$CXX" -O2 -std=c++17 -fPIC \
    -DAKGTHUMBS_VERSION="\"$VERSION\"" \
    "$ROOT/gui/akgthumbs-settings.cpp" \
    -o "$tmp" \
    $(pkg-config --cflags --libs Qt6Widgets)

install -m755 "$tmp" "$OUT"
printf 'Compilado: %s\n' "$OUT"
