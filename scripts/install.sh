#!/usr/bin/env sh
# Instala AKGThumbs en el usuario actual, sin sudo ni paquetes del sistema.
set -eu

PREFIX="${PREFIX:-$HOME/.local}"
ROOT="$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)"

cd "$ROOT"

# El .thumbnailer necesita una ruta absoluta: KIO no siempre hereda el PATH
# de la sesión gráfica y ~/.local/bin puede no estar disponible.
case "$PREFIX" in
    /*) ;;
    *) PREFIX="$(pwd)/$PREFIX" ;;
esac
BIN_DIR="$PREFIX/bin"
THUMBNAILER_DIR="$PREFIX/share/thumbnailers"
MIME_DIR="$PREFIX/share/mime"
BIN_PATH="$BIN_DIR/AKGThumbs"
THUMBNAILER_PATH="$THUMBNAILER_DIR/AKGThumbs.thumbnailer"

if ! command -v cargo >/dev/null 2>&1; then
    if [ -f "$HOME/.cargo/env" ]; then
        # shellcheck disable=SC1091
        . "$HOME/.cargo/env"
    fi
fi

if ! command -v cargo >/dev/null 2>&1; then
    echo "error: cargo no está instalado; instala Rust o añade ~/.cargo/bin al PATH" >&2
    exit 1
fi

# Escapa los caracteres especiales de sed en el reemplazo.
sed_escape() {
    printf '%s' "$1" | sed 's/[\\&|]/\\&/g'
}

cargo build --release

install -Dm755 target/release/AKGThumbs "$BIN_PATH"

# En Exec los argumentos se separan por espacios, así que una ruta con
# espacios debe ir entre comillas dobles. TryExec es una ruta única y va sin
# comillas.
exec_bin="$BIN_PATH"
case "$exec_bin" in
    *[[:space:]]*) exec_bin="\"$exec_bin\"" ;;
esac

tmp="$(mktemp)"
trap 'rm -f "$tmp"' EXIT HUP INT TERM

sed \
    -e "/^TryExec=/ s|@BINDIR@|$(sed_escape "$BIN_DIR")|" \
    -e "/^Exec=/ s|@BINDIR@/AKGThumbs|$(sed_escape "$exec_bin")|" \
    data/AKGThumbs.thumbnailer > "$tmp"

install -Dm644 "$tmp" "$THUMBNAILER_PATH"

# KIO nombra los thumbnailers externos con el comentario de su primer MIME.
# Este tipo de usuario (sin glob ni magic) hace que en Configurar Dolphin →
# Interfaz → Vistas previas la casilla se llame "AKGThumbs" y no
# "archivador 7-zip".
install -Dm644 data/akgthumbs-mime.xml "$MIME_DIR/packages/akgthumbs.xml"

# Migración desde nombres anteriores: retirar binarios y thumbnailers viejos.
rm -f "$BIN_DIR/AKGThumbs-Linux"
rm -f "$THUMBNAILER_DIR/AKGThumbs-Linux.thumbnailer"
rm -f "$BIN_DIR/darkthumbs-linux"
rm -f "$THUMBNAILER_DIR/darkthumbs-linux.thumbnailer"
rm -f "$MIME_DIR/packages/darkthumbs.xml"

if command -v update-mime-database >/dev/null 2>&1; then
    update-mime-database "$MIME_DIR" >/dev/null 2>&1 ||
        printf 'aviso: update-mime-database falló; la casilla mostrará el MIME en vez de "AKGThumbs".\n' >&2
else
    printf 'aviso: update-mime-database no está; la casilla mostrará el MIME en vez de "AKGThumbs".\n' >&2
fi

printf 'Instalado:\n  %s\n  %s\n  %s\n' \
    "$BIN_PATH" \
    "$THUMBNAILER_PATH" \
    "$MIME_DIR/packages/akgthumbs.xml"
printf '\nEl .thumbnailer usa la ruta absoluta %s; no depende del PATH.\n' "$BIN_PATH"

# KIO elige un único thumbnailer por MIME: el primero que coincide. Si otro
# archivo reclama los mismos tipos, puede tapar a este y no generar nada.
found=0
for other in "$THUMBNAILER_DIR"/*.thumbnailer; do
    [ -e "$other" ] || continue
    if [ "$other" = "$THUMBNAILER_PATH" ]; then
        continue
    fi
    if grep -qE 'application/(zip|x-7z-compressed|x-rar|vnd\.rar)' "$other"; then
        if [ "$found" -eq 0 ]; then
            printf '\nAVISO: otros thumbnailers reclaman los mismos MIME y KIO usará solo el primero:\n'
            found=1
        fi
        printf '  %s\n' "$other"
    fi
done
if [ "$found" -eq 1 ]; then
    printf 'Si no generan miniaturas, desactívalos renombrándolos a .disabled.\n'
fi

# Dolphin ignora los thumbnailers que no estén en su lista de plugins
# habilitados ([PreviewSettings] Plugins en dolphinrc). Si la lista existe,
# quitamos los ids antiguos y aseguramos el nuevo.
if command -v kwriteconfig6 >/dev/null 2>&1 && [ -f "${XDG_CONFIG_HOME:-$HOME/.config}/dolphinrc" ]; then
    plugins="$(kreadconfig6 --file dolphinrc --group PreviewSettings --key Plugins 2>/dev/null || true)"
    if [ -n "$plugins" ]; then
        cleaned="$(printf '%s' "$plugins" | tr ',' '\n' | grep -vxE 'darkthumbs-linux|AKGThumbs-Linux' | paste -sd, -)"
        case ",$cleaned," in
            *",AKGThumbs,"*) ;;
            *) cleaned="${cleaned:+$cleaned,}AKGThumbs" ;;
        esac
        if [ "$cleaned" != "$plugins" ]; then
            kwriteconfig6 --file dolphinrc --group PreviewSettings --key Plugins "$cleaned"
            printf '\nDolphin: actualizado [PreviewSettings] Plugins con AKGThumbs.\n'
        fi
    fi
fi

printf '\nReinicia Dolphin para que KIO recargue los thumbnailers.\n'
