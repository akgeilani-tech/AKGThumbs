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
sudo apt install ./akgthumbs_0.2.3_amd64.deb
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

Descarga `akgthumbs-0.2.3-1.fc45.x86_64.rpm` desde
[Releases](https://github.com/akgeilani-tech/AKGThumbs/releases) e instálalo con
DNF:

```sh
sudo dnf install ./akgthumbs-0.2.3-1.fc45.x86_64.rpm
```

El RPM instala los mismos archivos que el `.deb` (binario, ventana Qt de
configuración, thumbnailer, lanzador, tipo MIME, icono y documentación), pero no
añade la fuente APT. Está construido para Fedora 45 x86_64 con KDE Plasma.

Comprueba la descarga antes de instalar:

```sh
sha256sum -c akgthumbs-0.2.3-1.fc45.x86_64.rpm.sha256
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

# Aplicar iconos .folder.* de una carpeta (y opcionalmente sus subcarpetas)
AKGThumbs --folder-icons /ruta/con/carpetas
AKGThumbs --folder-icons /ruta/con/carpetas --recursive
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
el estado en la terminal sin abrir ventana. Incluye el grupo **Opciones
especiales** con «Habilitar la generación de miniaturas en archivos muy grandes» y
«Mostrar diálogo de confirmación» (este segundo solo se puede marcar mientras
el primero esté marcado; ambos activos por defecto). Con la generación
deshabilitada no se ofrece ni se genera el flujo especial de miniaturas lentas
o con errores; con la generación habilitada y la confirmación deshabilitada se
generan automáticamente en segundo plano sin diálogo. Las claves se guardan en
el mismo archivo como `large_enabled` y `large_confirm`. La lista completa de
dependencias y licencias está en `THIRD-PARTY.md`, también accesible desde
«Acerca de». Las miniaturas ya cacheadas por KIO pueden seguir viéndose hasta
que caduquen; el cambio afecta a las nuevas.

En **Opciones especiales** también está **Habilitar cambio de icono de carpeta
en el menú contextual** (`folder_context_menu_enabled`, activada por defecto) y,
como opciones dependientes, **Mostrar diálogo de confirmación**
(`folder_context_menu_confirm`, activada por defecto) y **Aplicar a subcarpetas**
(`folder_context_menu_subfolders`, desactivada por defecto). La primera instala o
retira la acción «Aplicar icono .folder» del menú contextual de Dolphin; la
segunda pregunta antes de modificar `.directory`; la tercera extiende la acción
a todos los subdirectorios de la carpeta seleccionada. El botón **?** junto a la
casilla principal explica su uso.

### Iconos de carpeta

Para dar a una carpeta un icono propio, coloca dentro de ella un archivo oculto
llamado `.folder.svg`, `.folder.png` o `.folder.ico`. Si hay varios, se usa
`.folder.svg`, después `.folder.png` y finalmente `.folder.ico`.

Con la opción del menú contextual activada, en Dolphin haz clic derecho sobre la
carpeta y elige **«Aplicar icono .folder»**. AKGThumbs escribe o actualiza el
archivo oculto `.directory` de esa carpeta (y de sus subcarpetas si **Aplicar a
subcarpetas** está marcada) con `[Desktop Entry] Icon=./.folder.<ext>`,
conservando `[Dolphin]` y el resto de claves. Si no existe ningún `.folder.*` no
se toca `.directory` ni se borra un icono existente. La escritura es atómica, se
protege con un bloqueo por directorio y no se ejecuta ningún proceso en segundo
plano ni escaneo.

También funciona por terminal con `AKGThumbs --folder-icons <carpeta>` o
`--recursive` para subcarpetas. Si desmarcas la casilla del menú, la acción se
retira de Dolphin.

Pulsa **F5** en Dolphin (o reinícialo) para ver el cambio; si editas el contenido
de un icono con el mismo nombre puede hacer falta reiniciar Dolphin por su caché
de pixmaps. Si Dolphin tiene activada la vista previa de carpetas, KIO puede
dibujar una miniatura con el contenido sobre el icono; desactívala si quieres ver
solo el icono personalizado.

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
- RAR sólido: la ruta normal lo rechaza, pero aparece en el aviso de fallos y,
  al aceptar, se genera en segundo plano con `force`.

`--cache` replica el MD5 del URI codificado por Qt y escribe en los cuatro
niveles (`normal`, `large`, `x-large`, `xx-large`), así que funciona con
cualquier escalado o tamaño de icono.

### Aviso para miniaturas lentas

Si una miniatura no termina en **4,5 segundos** (margen antes del corte de
5 s de KIO), esa petición no escribe nada y registra el archivo como fallido,
pero **no abre el aviso todavía**: AKGThumbs espera a que terminen todos los
intentos normales del directorio (sin thumbnailers activos y un periodo de
calma de 1,2 s). También registra los **errores rápidos** de generación (por
ejemplo, un bloque sólido 7z que supera el presupuesto de 4 GiB), salvo:
archivos con contraseña, archivos sin imágenes utilizables y archivos
divididos en partes o multivolumen. Al final queda la lista de archivos que no
se cargaron y se abre **un único aviso por directorio** con
`kdialog --checklist` (o `zenity --question` si falta; el paquete RPM y las
instalaciones KDE ya incluyen `kdialog`). El aviso:

- Lista únicamente esos archivos fallidos (nombre y tamaño), todos marcados por
  defecto. No incluye los que ya cargaron normalmente.
- Avisa de que fallaron por el límite de 5 segundos, presupuesto de memoria u
  otro error, y de que generarlas puede tardar y consumir memoria.
- Intenta traer el diálogo al frente con un script efímero de KWin (si KWin no
  expone D-Bus o el script falla, el aviso sigue funcionando).

Al pulsar **Aceptar**, genera en segundo plano las miniaturas marcadas (en un
proceso desacoplado, sin límite de tiempo y sin el presupuesto de bloque sólido
7z), escribe el PNG en los cuatro niveles de la caché de KIO y muestra un aviso
pasivo al terminar; pulsa F5 si no aparecen solas. Si se desmarcan archivos o
se **cancela/cierra** el diálogo, esos archivos quedan sin miniatura. Al pulsar
**F5** se vuelve a intentar cargar todo y, si vuelven a fallar, se pregunta de
nuevo.

Antes de renderizar, la ruta normal comprueba si ya existe una miniatura
vigente en la caché de KIO (`Thumb::URI`, `Thumb::MTime` y `Thumb::Size`
actuales). Si existe en cualquiera de los cuatro niveles, copia ese PNG a la
salida sin extraer ni decodificar el archivo; `--cache` y la generación en
segundo plano también reutilizan el PNG existente para completar los niveles
que falten.

Si el archivo se está **copiando, moviendo o comprimiendo** (sus metadatos
siguen cambiando), AKGThumbs lo omite en silencio: no genera miniatura, no lo
apunta como fallido y no abre diálogo. Al terminar la operación, un F5 lo
reintenta.

Mientras hay un coordinador esperando, un aviso abierto o una generación en
curso no se abren avisos duplicados para el directorio. El bloqueo se guarda en
`$XDG_RUNTIME_DIR/akgthumbs/` (o un temporal por usuario) y se libera al
terminar o si el proceso muere. Si la miniatura ya está en la caché de KIO, no
se pregunta.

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

- **RAR sólido**: la ruta normal lo rechaza (descomprimir hasta la imagen
  puede ser lento); aparece en el aviso de errores y, si aceptas generarlo en
  segundo plano, se extrae con `force`. `--warm --force` también lo permite.
- **RAR multivolumen**: no probado.
- **Archivos cifrados**: no se genera miniatura (no hay diálogo de contraseña).
- **7z sólido**: funciona, pero puede ser lento si la imagen elegida está al
  final del bloque. Si supera los 5 s de KIO, AKGThumbs pregunta si quieres
  generarla en segundo plano; también puedes usar `--cache` (7z sólidos de
  100 MB o más) o `--warm` seguido de F5.
- **EPUB**: se trata como ZIP y se elige la primera imagen; no se parsea el
  `container.xml`/OPF todavía.
- **Iconos de carpeta**: no hay proceso residente ni aplicación automática; se
  aplican desde el menú contextual de Dolphin o con `--folder-icons`. No se borra
  automáticamente el `Icon=` de `.directory` al quitar `.folder.*`. En sistemas
  sin el plugin de imagen ICO/SVG de Qt el formato correspondiente puede no
  renderizarse en Dolphin. El menú de servicios se gestiona en
  `~/.local/share/kio/servicemenus/akgthumbs-folder-icon.desktop`.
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
│   ├── dolphin.rs       `[PreviewSettings] Plugins` de dolphinrc
│   ├── error.rs
│   ├── context_menu.rs  menú contextual de Dolphin y confirmación
│   ├── folder.rs        iconos de carpeta .folder.svg/.png/.ico y .directory
│   ├── select.rs        filtros, cover y orden natural
│   ├── settings.rs      tipos habilitados, config y ventana de ajustes
│   ├── slow.rs          presupuesto de 4,5 s, espera del lote y aviso único con las miniaturas fallidas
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
├── tests/folder_icons.rs               iconos de carpeta y menú contextual
├── tests/zip_integration.rs
└── tests/slow_prompt.rs                aviso, bloqueo y generación en segundo plano
```

## Licencia

MIT OR Apache-2.0. `unrar` incorpora el código de RARLAB con su propia
licencia; solo se usa para extraer, nunca para crear archivos RAR.
