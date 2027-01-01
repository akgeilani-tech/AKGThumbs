![Banner](assets/banner.jpg)

**Español** | [English](README.en.md)

<img src="assets/icon.png" width="96" hspace="18" vspace="8" style="margin: 0 18px 8px 0;" align="left" alt="AKGThumbs">

**AKGThumbs**: Miniaturas rápidas para 7z, RAR, ZIP, EPUB y cómics en KDE Plasma 6 y Dolphin.

<br clear="left">

<p align="right">
  <a href="https://github.com/akgeilani-tech/AKGThumbs/releases"><img src="assets/btn-descargar.svg" height="44" alt="Descargar"></a>
  <a href="document.md"><img src="assets/btn-docs-es.svg" height="44" alt="Documentación"></a>
</p>

<p align="left">
  <a href="#funcionalidades">Funcionalidades</a> ·
  <a href="#capturas">Capturas</a> ·
  <a href="#requisitos">Requisitos</a> ·
  <a href="#instalación">Instalación</a> ·
  <a href="#primer-uso">Primer uso</a> ·
  <a href="#actualizar-y-desinstalar">Actualizar y desinstalar</a> ·
  <a href="#estado-del-proyecto">Estado del proyecto</a> ·
  <a href="#ayuda">Ayuda</a> ·
  <a href="#licencia">Licencia</a>
</p>

## Funcionalidades

- **Formatos compatibles:** genera miniaturas de 7z/CB7, RAR/CBR, ZIP/CBZ y EPUB sin descomprimir el archivo completo.
- **Extracción mínima:** lee solo los metadatos del archivo y extrae una única imagen (prefiere las que contienen `cover`), así el coste no depende del tamaño total.
- **Miniaturas lentas sin perder el tiempo:** si una miniatura supera 4,5 s, un único aviso por carpeta permite generarla en segundo plano; también se puede configurar para que lo haga automáticamente.
- **Caché inteligente:** reutiliza las miniaturas vigentes de KIO y `--cache` precalcula los 7z sólidos de 100 MB o más para que Dolphin los muestre al instante.
- **Archivos en movimiento:** omite en silencio los archivos que se están copiando, moviendo o comprimiendo y los reintenta con F5.
- **Control por formato:** una ventana de configuración (con respaldo `kdialog`) permite activar o desactivar cada tipo de archivo.
- **Iconos de carpeta:** aplica `.folder.svg`, `.folder.png` o `.folder.ico` desde el menú contextual de Dolphin o la terminal, con opción de incluir subcarpetas.
- **Diagnóstico:** `--list`, `--info`, `--warm` y `--formats` ayudan a revisar qué imagen se elige y a preparar archivos lentos.

## Capturas

![Ventana de configuración de AKGThumbs](assets/screenshot.png)

## Requisitos

Linux x86_64 con KDE Plasma 6 y Dolphin (KIO 6.6 o superior, en Wayland o X11). La ventana de configuración usa Qt 6; si no está disponible, se recurre a `kdialog` o `zenity`. Para compilar desde el código hacen falta Rust 1.93 o superior y un compilador de C++.

## Instalación

### Paquete .deb (Debian, Ubuntu y derivadas)

Descarga el paquete desde [Releases](https://github.com/akgeilani-tech/AKGThumbs/releases) e instálalo:

```bash
sudo apt install ./akgthumbs_0.2.3_amd64.deb
```

El paquete instala AKGThumbs para todo el sistema y añade una fuente APT firmada, de modo que `apt upgrade` y Discover reciben las versiones nuevas automáticamente.

### Paquete RPM (Fedora)

Descarga `akgthumbs-0.2.3-1.fc45.x86_64.rpm` desde [Releases](https://github.com/akgeilani-tech/AKGThumbs/releases) y comprueba su SHA-256 antes de instalar:

```bash
sha256sum -c akgthumbs-0.2.3-1.fc45.x86_64.rpm.sha256
sudo dnf install ./akgthumbs-0.2.3-1.fc45.x86_64.rpm
```

### Instalación en el usuario (sin sudo)

Desde una copia del repositorio:

```bash
./scripts/install.sh
```

Compila el binario, instala todo en `~/.local` y activa AKGThumbs en Dolphin.

## Primer uso

1. Reinicia Dolphin después de instalar para que KIO recargue el thumbnailer.
2. Comprueba que la casilla **AKGThumbs** está activada en Configurar Dolphin → Interfaz → Vistas previas; si no aparece, ejecuta `AKGThumbs --enable-dolphin` y reinicia Dolphin.
3. Abre una carpeta con archivos 7z, RAR, ZIP o EPUB y pulsa **F5**. Para ajustar qué formatos generan miniatura, abre **AKGThumbs** en Utilidades o ejecuta `AKGThumbs --settings`.
4. Para dar un icono propio a una carpeta, coloca dentro un archivo `.folder.svg`, `.folder.png` o `.folder.ico` y elige **Aplicar icono .folder** con el botón derecho; también funciona con `AKGThumbs --folder-icons <carpeta>`.

## Actualizar y desinstalar

- **Paquete .deb:** actualiza con `sudo apt upgrade` o Discover y desinstala con `sudo apt remove akgthumbs`.
- **Paquete RPM:** sustituye el paquete por la versión nueva con `sudo dnf upgrade ./akgthumbs-*.rpm` y desinstala con `sudo dnf remove akgthumbs`.
- **Instalación de usuario:** vuelve a ejecutar `./scripts/install.sh` para actualizar; desinstala con `./scripts/uninstall.sh`.

La configuración se conserva en `~/.config/akgthumbs/config`. Tras actualizar, reinicia Dolphin.

## Estado del proyecto

Activo · versión 0.2.3

## Ayuda

[Reportar un error](https://github.com/akgeilani-tech/AKGThumbs/issues)

## Licencia

MIT OR Apache-2.0. Ver [LICENSE-MIT](LICENSE-MIT) y [LICENSE-APACHE](LICENSE-APACHE); las licencias de las dependencias están en [THIRD-PARTY.md](THIRD-PARTY.md).
