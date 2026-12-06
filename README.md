<p align="center">
  <img src="packaging/akgthumbs.png" alt="Icono de AKGThumbs" width="112">
</p>

# AKGThumbs

Generador rápido de miniaturas para archivos comprimidos en **KDE Plasma 6**
(Wayland o X11) y Dolphin. Soporta **7z/CB7**, **RAR/CBR**, **ZIP/CBZ** y
**EPUB**.

![Ventana de configuración de AKGThumbs](assets/akgthumbs-settings.png)

El diseño sigue la idea principal de
[DarkThumbs](https://github.com/fire-eggs/DarkThumbs): no descomprimir el
archivo completo, sino **listar solo los metadatos**, elegir **una única
imagen** (preferentemente `cover`) y extraer únicamente esa entrada. Así el
coste no depende del tamaño total del archivo.

## Formatos y motores

| Formato | Crate | Estrategia |
|---|---|---|
| ZIP / CBZ / EPUB | `zip` 9 | Directorio central + descompresión de una entrada |
| 7z / CB7 | `sevenz-rust2` 0.27 | Lectura de metadatos + decodificación del bloque necesario |
| RAR / CBR | `unrar` 0.5.8 | UnRAR oficial de RARLAB, compilado estáticamente |
| Imágenes | `image` 0.25 | JPEG, PNG, WebP, GIF, TIFF, BMP, ICO |

No se usan descompresores genéricos (`libarchive`, `7z` como proceso externo)
porque añaden dependencias, procesos y latencia.

## Compilar

Requiere Rust estable (probado con `rustc 1.100.1`) y un compilador de C++
para `unrar`. La ventana de configuración usa Qt 6 Widgets; para compilarla
hacen falta las cabeceras (`qt6-base-dev`). Si no están, el instalador de
usuario sigue funcionando con `kdialog`, sin el botón «Acerca de».

```sh
cargo build --release
```

El binario queda en `target/release/AKGThumbs`.

## Instalar con el paquete .deb

Descarga el paquete desde
[Releases](https://github.com/akgeilani-tech/AKGThumbs/releases) e instálalo:

```sh
sudo apt install ./akgthumbs_0.2.1_amd64.deb
```

El paquete instala todo el sistema:

| Archivo | Función |
|---|---|
| `/usr/bin/AKGThumbs` | binario |
| `/usr/bin/AKGThumbs-settings` | ventana Qt de configuración |
| `/usr/share/thumbnailers/AKGThumbs.thumbnailer` | integración con KIO/Dolphin |
| `/usr/share/applications/akgthumbs-settings.desktop` | lanzador «AKGThumbs» en Utilidades |
| `/usr/share/mime/packages/akgthumbs.xml` | tipo MIME de los archivos |
| `/usr/share/doc/akgthumbs/THIRD-PARTY.md` | créditos y licencias completas |
| `/usr/share/icons/hicolor/512x512/apps/akgthumbs.png` | icono |
| `/usr/share/keyrings/akgthumbs-archive-keyring.gpg` | clave pública de la fuente APT |
| `/etc/apt/sources.list.d/akgthumbs.sources` | fuente APT firmada |

La fuente apunta a los releases de GitHub:

```text
https://github.com/akgeilani-tech/AKGThumbs/releases/latest/download/
```

Con ella, `apt upgrade` y Discover muestran e instalan las versiones nuevas sin
descargar el `.deb` a mano.

Al terminar, el instalador añade AKGThumbs a las vistas previas de Dolphin del
usuario que ejecuta `apt`. Si Dolphin no muestra la casilla activada (por
ejemplo, al instalar con Discover o si `dolphinrc` ya tenía una lista antigua),
ejecuta:

```sh
AKGThumbs --enable-dolphin
```

y reinicia Dolphin.

Desinstalar:

```sh
sudo apt remove akgthumbs
```

## Instalar con el paquete RPM (Fedora)

Descarga `akgthumbs-0.2.1-1.fc45.x86_64.rpm` desde
[Releases](https://github.com/akgeilani-tech/AKGThumbs/releases) e instálalo con
DNF:

```sh
sudo dnf install ./akgthumbs-0.2.1-1.fc45.x86_64.rpm
```

El RPM instala los mismos archivos que el `.deb` (binario, ventana Qt de
configuración, thumbnailer, lanzador, tipo MIME, icono y documentación), pero no
añade la fuente APT. Está construido para Fedora 45 x86_64 con KDE Plasma.

Comprueba la descarga antes de instalar:

```sh
sha256sum -c akgthumbs-0.2.1-1.fc45.x86_64.rpm.sha256
```

Al terminar, el script de instalación añade AKGThumbs a las vistas previas de
Dolphin del usuario que ejecuta `sudo`. Si la casilla no aparece activada,
ejecuta:

```sh
AKGThumbs --enable-dolphin
```

y reinicia Dolphin.

Desinstalar:

```sh
sudo dnf remove akgthumbs
```

El RPM no está firmado; el SHA-256 publicado permite comprobar la descarga.

## Instalar en el usuario

```sh
./scripts/install.sh
```

Copia el binario a `~/.local/bin` y genera el archivo `.thumbnailer` en
`~/.local/share/thumbnailers`. No usa `sudo`. El instalador parte de
`data/AKGThumbs.thumbnailer`, sustituye el marcador `@BINDIR@` por la
ruta absoluta real de `BIN_DIR` y escribe el resultado final. Así KIO encuentra
el binario aunque `~/.local/bin` no esté en el `PATH` de la sesión gráfica.
También instala el lanzador `akgthumbs-settings.desktop` en
`~/.local/share/applications`, el icono en `~/.local/share/icons` y, si están
las cabeceras de Qt 6, la ventana `AKGThumbs-settings`; el lanzador
«AKGThumbs» aparece en **Utilidades**. El instalador añade AKGThumbs a las
vistas previas de Dolphin con `AKGThumbs --enable-dolphin`. Después, reinicia
Dolphin.

Desinstalar:

```sh
./scripts/uninstall.sh
```

## Uso

```sh
# Protocolo de thumbnailer: entrada, salida PNG, tamaño máximo
AKGThumbs archivo.cbz /tmp/miniatura.png 256

# Diagnóstico
AKGThumbs --list archivo.7z
AKGThumbs --info archivo.rar

# Calentar un archivo o una carpeta (ver más abajo)
AKGThumbs --warm archivo.7z
AKGThumbs --warm /ruta/con/modelos

# Precalcular en la caché de KIO (solo 7z sólidos >= 100 MB)
AKGThumbs --cache archivo.7z
AKGThumbs --cache /ruta/con/modelos

# Configuración de tipos de archivo (ventana y modo texto)
AKGThumbs --settings
AKGThumbs --formats

# Activar AKGThumbs en Configurar Dolphin → Interfaz → Vistas previas
AKGThumbs --enable-dolphin
```

### Tipos de archivo

`AKGThumbs --settings` abre una ventana nativa con casillas para CBR, CBZ,
CB7, EPUB, RAR, ZIP y 7z, y un botón **Acerca de** con el icono, la dirección
de GitHub, los créditos y las licencias. También está disponible como
**AKGThumbs** en el lanzador de aplicaciones, categoría **Utilidades**. La
selección se guarda en `~/.config/akgthumbs/config` (o
`$XDG_CONFIG_HOME/akgthumbs/config`) y KIO la aplica en la siguiente miniatura;
no hace falta reinstalar ni reiniciar Dolphin, solo pulsar F5. Un tipo
desmarcado hace que el binario termine en silencio para ese formato.

La ventana es un pequeño programa Qt (`AKGThumbs-settings`) instalado junto al
binario. Tiene tamaño fijo: no se puede maximizar ni redimensionar. Si no se
compiló, `--settings` recurre a `kdialog`. `--formats` muestra
el estado en la terminal sin abrir ventana. La lista completa de dependencias y
licencias está en `THIRD-PARTY.md`, también accesible desde «Acerca de». Las
miniaturas ya cacheadas por KIO pueden seguir viéndose hasta que caduquen; el
cambio afecta a las nuevas.

### Cuando Dolphin no llega a tiempo

KIO limita cada miniatura a **5 segundos fijos** y, al vencer, mata el proceso
y no guarda nada. Un 7z sólido puede superarlo en frío porque hay que
descomprimir hasta la imagen elegida.

Hay dos herramientas:

- `--warm`: hace la extracción una vez sin límite. Deja el archivo en la caché
  del sistema y la siguiente petición de Dolphin suele caber en 5 s. Después
  hay que pulsar F5. Sirve si el tiempo en caliente es menor de 5 s.
- `--cache`: además escribe el PNG en la caché de KIO con la clave y los
  metadatos correctos. Dolphin la muestra al instante, sin F5 y sin volver a
  decodificar. Solo actúa sobre **7z sólidos de 100 MB o más**; el resto se
  omite. Los bloques sólidos de más de **4 GiB** se rechazan salvo `--force`.
  Si la entrada ya está vigente, termina en milisegundos.

`--cache` replica el MD5 del URI codificado por Qt y escribe en los cuatro
niveles (`normal`, `large`, `x-large`, `xx-large`), así que funciona con
cualquier escalado o tamaño de icono.

KDE invoca el binario mediante el archivo `.thumbnailer` instalado en
`/usr/share/thumbnailers` (paquete `.deb`) o en `~/.local/share/thumbnailers`
(instalación de usuario). En el paquete apunta a la ruta del sistema:

```ini
TryExec=/usr/bin/AKGThumbs
Exec=/usr/bin/AKGThumbs %i %o %s
```

## Selección de la imagen

1. Se ignoran directorios, entradas cifradas, archivos de 0 bytes y mayores
   de 32 MB.
2. Se ignoran `__MACOSX/` y los archivos `._*` de macOS.
3. Se aceptan solo extensiones de imagen conocidas.
4. Se prefiere un nombre que contenga `cover`.
5. En empate se aplica orden natural (`2.png` antes que `10.png`).

## Limitaciones actuales

- **RAR sólido**: se rechaza, igual que DarkThumbs, porque extraer una entrada
  obliga a descomprimir las anteriores.
- **RAR multivolumen**: no probado.
- **Archivos cifrados**: no se genera miniatura (no hay diálogo de contraseña).
- **7z sólido**: funciona, pero puede ser lento si la imagen elegida está al
  final del bloque. Si supera los 5 s de KIO, usar `--cache` (7z sólidos de
  100 MB o más) o `--warm` seguido de F5 para los demás.
- **EPUB**: se trata como ZIP y se elige la primera imagen; no se parsea el
  `container.xml`/OPF todavía.
- No hay plugin KIO nativo: se usa el estándar `.thumbnailer`, disponible en
  KIO ≥ 6.6. Un plugin C++/FFI queda como optimización futura.

## Estructura

```text
src/
├── src/
│   ├── main.rs          CLI y modos --list/--info
│   ├── lib.rs
│   ├── cli.rs           parseo de argumentos
│   ├── cache.rs         precálculo en la caché de KIO (7z sólidos grandes)
│   ├── config.rs        límites y extensiones
│   ├── error.rs
│   ├── select.rs        filtros, cover y orden natural
│   ├── settings.rs      tipos habilitados, config y ventana de ajustes
│   ├── thumb.rs         decodificación, escalado y PNG
│   └── archive/
│       ├── mod.rs       detección por firma/extensión
│       ├── zip.rs
│       ├── sevenz.rs
│       └── rar.rs
├── gui/akgthumbs-settings.cpp   ventana Qt con casillas y «Acerca de»
├── data/AKGThumbs.thumbnailer   plantilla con @BINDIR@
├── packaging/                   paquetes .deb/.rpm y fuente APT (icono, clave)
├── packaging/debian/            control y scripts del paquete .deb
├── packaging/rpm/akgthumbs.spec.in  plantilla del paquete RPM
├── packaging/akgthumbs-settings.desktop.in  lanzador de Utilidades
├── scripts/install.sh                  genera el .thumbnailer con ruta absoluta
├── scripts/build-settings-gui.sh       compila la ventana Qt
├── scripts/generate-third-party.py     regenera THIRD-PARTY.md
├── scripts/release-deb.sh              construye el .deb y publica el release
├── scripts/release-rpm.sh              construye el .rpm para Fedora
├── scripts/uninstall.sh
├── THIRD-PARTY.md                      licencias completas de dependencias
└── tests/zip_integration.rs
```

## Licencia

MIT OR Apache-2.0. `unrar` incorpora el código de RARLAB con su propia
licencia; solo se usa para extraer, nunca para crear archivos RAR.
