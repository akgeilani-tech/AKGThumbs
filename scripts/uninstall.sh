#!/usr/bin/env sh
# Desinstala AKGThumbs del usuario actual. No toca el sistema.
set -eu

PREFIX="${PREFIX:-$HOME/.local}"

rm -f "$PREFIX/bin/AKGThumbs"
rm -f "$PREFIX/bin/AKGThumbs-settings"
rm -f "$PREFIX/share/thumbnailers/AKGThumbs.thumbnailer"
rm -f "$PREFIX/share/applications/akgthumbs-settings.desktop"
rm -f "$PREFIX/share/icons/hicolor/512x512/apps/akgthumbs.png"
rm -f "$PREFIX/share/doc/akgthumbs/THIRD-PARTY.md"
rm -f "$PREFIX/share/doc/akgthumbs/LICENSE-MIT"
rm -f "$PREFIX/share/doc/akgthumbs/LICENSE-APACHE"

# Tipo MIME de usuario usado solo como etiqueta en Vistas previas.
rm -f "$PREFIX/share/mime/packages/akgthumbs.xml"
rm -f "$PREFIX/share/kio/servicemenus/akgthumbs-folder-icon.desktop"

# Restos de nombres anteriores.
rm -f "$PREFIX/bin/AKGThumbs-Linux"
rm -f "$PREFIX/share/thumbnailers/AKGThumbs-Linux.thumbnailer"
rm -f "$PREFIX/bin/darkthumbs-linux"
rm -f "$PREFIX/share/thumbnailers/darkthumbs-linux.thumbnailer"
rm -f "$PREFIX/share/mime/packages/darkthumbs.xml"

if command -v update-mime-database >/dev/null 2>&1 && [ -d "$PREFIX/share/mime" ]; then
    update-mime-database "$PREFIX/share/mime" >/dev/null 2>&1 || true
fi
if command -v kbuildsycoca6 >/dev/null 2>&1; then
    kbuildsycoca6 --noincremental >/dev/null 2>&1 || true
fi
if command -v update-desktop-database >/dev/null 2>&1 && [ -d "$PREFIX/share/applications" ]; then
    update-desktop-database "$PREFIX/share/applications" >/dev/null 2>&1 || true
fi

printf 'Desinstalado de %s\n' "$PREFIX"
printf 'La configuración de tipos de archivo se conserva en ~/.config/akgthumbs.\n'
