#!/usr/bin/env sh
# Desinstala darkthumbs-linux del usuario actual. No toca el sistema.
set -eu

PREFIX="${PREFIX:-$HOME/.local}"

rm -f "$PREFIX/bin/darkthumbs-linux"
rm -f "$PREFIX/share/thumbnailers/darkthumbs-linux.thumbnailer"

# Tipo MIME de usuario usado solo como etiqueta en Vistas previas.
rm -f "$PREFIX/share/mime/packages/darkthumbs.xml"
if command -v update-mime-database >/dev/null 2>&1 && [ -d "$PREFIX/share/mime" ]; then
    update-mime-database "$PREFIX/share/mime" >/dev/null 2>&1 || true
fi

printf 'Desinstalado de %s\n' "$PREFIX"
