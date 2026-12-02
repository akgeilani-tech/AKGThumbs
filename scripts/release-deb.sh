#!/usr/bin/env sh
# Construye el .deb de AKGThumbs y los metadatos firmados del repositorio APT.
# Uso: scripts/release-deb.sh [--upload]
#   Sin argumentos solo construye y verifica.
#   --upload crea el release v<VERSION> en GitHub con todos los assets.
set -eu

ROOT="$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)"
WS="$(CDPATH= cd -- "$ROOT/.." && pwd)"
NAME=akgthumbs
BIN=AKGThumbs
VERSION="$(awk '/^\[package\]/{f=1;next} f&&/^version *=/{gsub(/[",]/,"",$3); print $3; exit}' "$ROOT/Cargo.toml")"
ARCH="$(dpkg --print-architecture)"
RELEASES="$WS/releases"
BUILD="$RELEASES/.build"
STAGE="$BUILD/${NAME}_${VERSION}_${ARCH}"
REPO_DIR="$BUILD/repo"
ARTIFACT="${NAME}_${VERSION}_${ARCH}.deb"
KEYRING_ASC="$ROOT/packaging/akgthumbs-archive-keyring.asc"
GH_REPO="akgeilani-tech/AKGThumbs"

die() { printf 'error: %s\n' "$*" >&2; exit 1; }

[ -n "$VERSION" ] || die "no se pudo leer la versión de Cargo.toml"
for tool in dpkg-deb apt-ftparchive gzip gpg sha256sum cargo; do
    command -v "$tool" >/dev/null 2>&1 || die "falta $tool"
done
[ -f "$KEYRING_ASC" ] || die "falta $KEYRING_ASC"
[ -f "$ROOT/packaging/akgthumbs.png" ] || die "falta packaging/akgthumbs.png"
[ -f "$ROOT/THIRD-PARTY.md" ] || die "falta THIRD-PARTY.md"
command -v pkg-config >/dev/null 2>&1 || die "falta pkg-config (Qt6Widgets)"
pkg-config --exists Qt6Widgets || die "faltan las cabeceras de Qt6Widgets (qt6-base-dev)"

FPR="$(gpg --show-keys --with-colons "$KEYRING_ASC" | awk -F: '/^fpr/{print $10; exit}')"
[ -n "$FPR" ] || die "no se pudo leer la huella de la clave pública"
gpg --batch --list-secret-keys "$FPR" >/dev/null 2>&1 ||
    die "no existe la clave privada $FPR en este equipo"

mkdir -p "$RELEASES"
rm -rf "$STAGE" "$REPO_DIR"
mkdir -p "$STAGE/DEBIAN" \
         "$STAGE/etc/apt/sources.list.d" \
         "$STAGE/usr/bin" \
         "$STAGE/usr/share/applications" \
         "$STAGE/usr/share/doc/$NAME" \
         "$STAGE/usr/share/icons/hicolor/512x512/apps" \
         "$STAGE/usr/share/keyrings" \
         "$STAGE/usr/share/mime/packages" \
         "$STAGE/usr/share/thumbnailers"

( cd "$ROOT" && cargo build --release )
sh "$ROOT/scripts/build-settings-gui.sh" "$ROOT/target/release/AKGThumbs-settings"

install -Dm755 "$ROOT/target/release/$BIN" "$STAGE/usr/bin/$BIN"
install -Dm755 "$ROOT/target/release/AKGThumbs-settings" \
    "$STAGE/usr/bin/AKGThumbs-settings"
install -Dm644 "$ROOT/packaging/akgthumbs.desktop" \
    "$STAGE/usr/share/applications/$NAME.desktop"
sed "s|@BINDIR@/AKGThumbs|/usr/bin/$BIN|g" \
    "$ROOT/packaging/akgthumbs-settings.desktop.in" \
    > "$STAGE/usr/share/applications/$NAME-settings.desktop"
install -Dm644 "$ROOT/packaging/akgthumbs.png" \
    "$STAGE/usr/share/icons/hicolor/512x512/apps/$NAME.png"
install -Dm644 "$ROOT/data/akgthumbs-mime.xml" \
    "$STAGE/usr/share/mime/packages/$NAME.xml"
install -Dm644 "$ROOT/LICENSE-MIT" "$STAGE/usr/share/doc/$NAME/LICENSE-MIT"
install -Dm644 "$ROOT/LICENSE-APACHE" "$STAGE/usr/share/doc/$NAME/LICENSE-APACHE"
install -Dm644 "$ROOT/THIRD-PARTY.md" "$STAGE/usr/share/doc/$NAME/THIRD-PARTY.md"
install -Dm644 "$ROOT/README.md" "$STAGE/usr/share/doc/$NAME/README.md"

sed "s|@BINDIR@|/usr/bin|g" "$ROOT/data/AKGThumbs.thumbnailer" \
    > "$STAGE/usr/share/thumbnailers/AKGThumbs.thumbnailer"

install -Dm644 "$ROOT/packaging/debian/akgthumbs.sources" \
    "$STAGE/etc/apt/sources.list.d/akgthumbs.sources"
gpg --dearmor < "$KEYRING_ASC" \
    > "$STAGE/usr/share/keyrings/akgthumbs-archive-keyring.gpg"

INSTALLED_SIZE="$(du -sk --exclude=DEBIAN "$STAGE" | cut -f1)"
sed -e "s|@NAME@|$NAME|g" \
    -e "s|@VERSION@|$VERSION|g" \
    -e "s|@ARCH@|$ARCH|g" \
    -e "s|@INSTALLED_SIZE@|$INSTALLED_SIZE|g" \
    "$ROOT/packaging/debian/control.in" > "$STAGE/DEBIAN/control"

install -Dm755 "$ROOT/packaging/debian/preinst" "$STAGE/DEBIAN/preinst"
install -Dm755 "$ROOT/packaging/debian/postinst" "$STAGE/DEBIAN/postinst"
install -Dm755 "$ROOT/packaging/debian/postrm" "$STAGE/DEBIAN/postrm"
install -Dm644 "$ROOT/packaging/debian/conffiles" "$STAGE/DEBIAN/conffiles"

dpkg-deb --root-owner-group --build "$STAGE" "$RELEASES/$ARTIFACT" >/dev/null

mkdir -p "$REPO_DIR"
cp "$RELEASES/$ARTIFACT" "$REPO_DIR/"
( cd "$REPO_DIR" && apt-ftparchive packages . > Packages && gzip -9 -kf Packages )

apt-ftparchive \
    -o APT::FTPArchive::Release::Origin=AKGThumbs \
    -o APT::FTPArchive::Release::Label=AKGThumbs \
    -o APT::FTPArchive::Release::Suite=stable \
    -o APT::FTPArchive::Release::Codename=stable \
    -o APT::FTPArchive::Release::Architectures="$ARCH" \
    -o APT::FTPArchive::Release::Components=main \
    -o APT::FTPArchive::Release::Description="AKGThumbs APT repository" \
    release "$REPO_DIR" > "$BUILD/Release"
mv "$BUILD/Release" "$REPO_DIR/Release"

gpg --batch --yes --local-user "$FPR" \
    --clearsign -o "$REPO_DIR/InRelease" "$REPO_DIR/Release"
gpg --batch --yes --local-user "$FPR" \
    --armor --detach-sign -o "$REPO_DIR/Release.gpg" "$REPO_DIR/Release"

cp "$REPO_DIR/Packages" "$REPO_DIR/Packages.gz" "$REPO_DIR/Release" \
    "$REPO_DIR/InRelease" "$REPO_DIR/Release.gpg" "$RELEASES/"
( cd "$RELEASES" && sha256sum "$ARTIFACT" > "$ARTIFACT.sha256" )

printf '\n== Artefacto ==\n'
ls -lh "$RELEASES/$ARTIFACT"
dpkg-deb -f "$RELEASES/$ARTIFACT" Package Version Architecture Depends
printf '\n== Contenido ==\n'
dpkg-deb -c "$RELEASES/$ARTIFACT" | awk '{print $6}'
printf '\n== Metadatos APT ==\n'
grep -E '^(Origin|Label|Suite|Codename|Architectures):' "$RELEASES/Release"
gpg --verify "$RELEASES/InRelease" >/dev/null 2>&1 && echo "firma InRelease: OK"
printf '\nSHA-256: %s\n' "$(cut -d' ' -f1 "$RELEASES/$ARTIFACT.sha256")"

if [ "${1:-}" = "--upload" ]; then
    [ -z "$(git -C "$ROOT" status --porcelain)" ] ||
        die "hay cambios sin confirmar; commitea antes de publicar"
    TAG="v$VERSION"
    if git -C "$ROOT" rev-parse -q --verify "refs/tags/$TAG" >/dev/null; then
        die "el tag $TAG ya existe"
    fi
    gh release create "$TAG" \
        "$RELEASES/$ARTIFACT" \
        "$RELEASES/$ARTIFACT.sha256" \
        "$RELEASES/Packages" \
        "$RELEASES/Packages.gz" \
        "$RELEASES/Release" \
        "$RELEASES/InRelease" \
        "$RELEASES/Release.gpg" \
        -R "$GH_REPO" --target main \
        --title "AKGThumbs $VERSION" \
        --notes "Paquete .deb para $ARCH. Incluye la fuente APT firmada para actualizaciones."
fi

[ "${KEEP_BUILD:-0}" = 1 ] || rm -rf "$BUILD"
