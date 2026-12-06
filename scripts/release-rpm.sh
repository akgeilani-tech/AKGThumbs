#!/usr/bin/env sh
# Construye el paquete RPM de AKGThumbs para Fedora.
# Uso: scripts/release-rpm.sh [--upload]
#   Sin argumentos solo construye y verifica.
#   --upload publica el RPM y su SHA-256 en el release v<VERSION>.
#
# Variables opcionales:
#   AKGTHUMBS_RELEASES  directorio de salida (por defecto ../releases)
#   KEEP_BUILD=1        conserva el árbol temporal de rpmbuild
set -eu

ROOT="$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)"
WS="$(CDPATH= cd -- "$ROOT/.." && pwd)"
NAME=akgthumbs
BIN=AKGThumbs
VERSION="$(awk '/^\[package\]/{f=1;next} f&&/^version *=/{gsub(/[",]/,"",$3); print $3; exit}' "$ROOT/Cargo.toml")"
ARCH="$(uname -m)"
RELEASES="${AKGTHUMBS_RELEASES:-$WS/releases}"
BUILD="$RELEASES/.build-rpm"
TOP="$BUILD/rpmbuild"
PAYLOAD="$BUILD/payload"
GH_REPO="akgeilani-tech/AKGThumbs"

die() { printf 'error: %s\n' "$*" >&2; exit 1; }

[ -n "$VERSION" ] || die "no se pudo leer la versión de Cargo.toml"
case "$ARCH" in
    x86_64 | aarch64) ;;
    *) die "arquitectura no soportada para RPM: $ARCH" ;;
esac
for tool in cargo rpmbuild tar gzip sha256sum find; do
    command -v "$tool" >/dev/null 2>&1 || die "falta $tool"
done
[ -f "$ROOT/packaging/rpm/$NAME.spec.in" ] || die "falta packaging/rpm/$NAME.spec.in"
[ -f "$ROOT/packaging/akgthumbs.png" ] || die "falta packaging/akgthumbs.png"
[ -f "$ROOT/THIRD-PARTY.md" ] || die "falta THIRD-PARTY.md"

mkdir -p "$RELEASES"
rm -rf "$BUILD"
mkdir -p "$TOP/BUILD" "$TOP/BUILDROOT" "$TOP/RPMS" "$TOP/SOURCES" \
         "$TOP/SPECS" "$TOP/SRPMS" \
         "$PAYLOAD/usr/bin" \
         "$PAYLOAD/usr/share/applications" \
         "$PAYLOAD/usr/share/doc/$NAME" \
         "$PAYLOAD/usr/share/icons/hicolor/512x512/apps" \
         "$PAYLOAD/usr/share/mime/packages" \
         "$PAYLOAD/usr/share/thumbnailers"

( cd "$ROOT" && cargo build --release )
sh "$ROOT/scripts/build-settings-gui.sh" "$ROOT/target/release/AKGThumbs-settings"

install -Dm755 "$ROOT/target/release/$BIN" "$PAYLOAD/usr/bin/$BIN"
install -Dm755 "$ROOT/target/release/AKGThumbs-settings" \
    "$PAYLOAD/usr/bin/AKGThumbs-settings"
install -Dm644 "$ROOT/packaging/akgthumbs.desktop" \
    "$PAYLOAD/usr/share/applications/$NAME.desktop"
sed "s|@BINDIR@/AKGThumbs|/usr/bin/$BIN|g" \
    "$ROOT/packaging/akgthumbs-settings.desktop.in" \
    > "$PAYLOAD/usr/share/applications/$NAME-settings.desktop"
install -Dm644 "$ROOT/packaging/akgthumbs.png" \
    "$PAYLOAD/usr/share/icons/hicolor/512x512/apps/$NAME.png"
install -Dm644 "$ROOT/data/akgthumbs-mime.xml" \
    "$PAYLOAD/usr/share/mime/packages/$NAME.xml"
sed "s|@BINDIR@|/usr/bin|g" "$ROOT/data/AKGThumbs.thumbnailer" \
    > "$PAYLOAD/usr/share/thumbnailers/AKGThumbs.thumbnailer"
install -Dm644 "$ROOT/LICENSE-MIT" "$PAYLOAD/usr/share/doc/$NAME/LICENSE-MIT"
install -Dm644 "$ROOT/LICENSE-APACHE" "$PAYLOAD/usr/share/doc/$NAME/LICENSE-APACHE"
install -Dm644 "$ROOT/THIRD-PARTY.md" "$PAYLOAD/usr/share/doc/$NAME/THIRD-PARTY.md"
install -Dm644 "$ROOT/README.md" "$PAYLOAD/usr/share/doc/$NAME/README.md"

tar -C "$BUILD" -czf "$TOP/SOURCES/$NAME-$VERSION-payload.tar.gz" payload
sed "s|@VERSION@|$VERSION|g" \
    "$ROOT/packaging/rpm/$NAME.spec.in" > "$TOP/SPECS/$NAME.spec"

rpmbuild -bb --define "_topdir $TOP" "$TOP/SPECS/$NAME.spec" >/dev/null

RPM_BUILT="$(find "$TOP/RPMS" -type f -name '*.rpm' | head -n 1)"
[ -n "$RPM_BUILT" ] || die "rpmbuild no generó ningún RPM"
ARTIFACT="$(basename "$RPM_BUILT")"
cp "$RPM_BUILT" "$RELEASES/$ARTIFACT"
( cd "$RELEASES" && sha256sum "$ARTIFACT" > "$ARTIFACT.sha256" )

printf '\n== Artefacto ==\n'
ls -lh "$RELEASES/$ARTIFACT"
rpm -qip "$RELEASES/$ARTIFACT" |
    grep -E '^(Name|Version|Release|Architecture|License|Requires)'
printf '\n== Contenido ==\n'
rpm -qlp "$RELEASES/$ARTIFACT"
printf '\n== Dependencias ==\n'
rpm -qpR "$RELEASES/$ARTIFACT" | grep -vE '(^rpmlib\(|^/bin/sh$)' || true
printf '\nSHA-256: %s\n' "$(cut -d' ' -f1 "$RELEASES/$ARTIFACT.sha256")"

if [ "${1:-}" = "--upload" ]; then
    command -v git >/dev/null 2>&1 || die "falta git para publicar"
    command -v gh >/dev/null 2>&1 || die "falta gh para publicar"
    [ -z "$(git -C "$ROOT" status --porcelain)" ] ||
        die "hay cambios sin confirmar; commitea antes de publicar"
    TAG="v$VERSION"
    if git -C "$ROOT" rev-parse -q --verify "refs/tags/$TAG" >/dev/null; then
        gh release upload "$TAG" \
            "$RELEASES/$ARTIFACT" "$RELEASES/$ARTIFACT.sha256" \
            -R "$GH_REPO"
    else
        gh release create "$TAG" \
            "$RELEASES/$ARTIFACT" "$RELEASES/$ARTIFACT.sha256" \
            -R "$GH_REPO" --target main \
            --title "AKGThumbs $VERSION" \
            --notes "Paquete RPM para $ARCH. Requiere Fedora con KDE Plasma."
    fi
fi

[ "${KEEP_BUILD:-0}" = 1 ] || rm -rf "$BUILD"
