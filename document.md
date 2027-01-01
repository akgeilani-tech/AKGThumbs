<img src="assets/icon.jpg" width="64" hspace="16" vspace="6" style="margin: 0 16px 6px 0;" align="left" alt="AKGThumbs">

# AKGThumbs: documentación

Versión 0.2.3

<br clear="left">

**Español** | [English](document.en.md) · [← Volver al inicio](README.md)

<p align="left">
  <a href="#requisitos">Requisitos</a> ·
  <a href="#instalación-avanzada">Instalación</a> ·
  <a href="#guía-de-uso">Uso</a> ·
  <a href="#configuración">Configuración</a> ·
  <a href="#solución-de-problemas">Problemas</a> ·
  <a href="#desarrollo">Desarrollo</a>
</p>

## Requisitos

- **Sistema:** Linux x86_64 con KDE Plasma 6, Dolphin y KIO 6.6 o superior (Wayland o X11).
- **Formatos:** 7z/CB7, RAR/CBR, ZIP/CBZ y EPUB. Las miniaturas se generan mediante un `.thumbnailer` estándar; no se instala ningún plugin KIO nativo.
- **Paquete `.deb`:** Debian/Ubuntu y derivadas, arquitectura amd64. Dependencias declaradas: `libc6 (>= 2.34)`, `libstdc++6`, `libgcc-s1`, `shared-mime-info`, `libqt6widgets6` y `kdialog | zenity`.
- **Paquete RPM:** Fedora 45 x86_64 con KDE Plasma. Requiere `shared-mime-info` y `kdialog`.
- **Compilación:** Rust estable 1.93 o superior (probado con `rustc 1.100.1`), un compilador de C++ (el crate `unrar` compila UnRAR estáticamente), `pkg-config` y las cabeceras `Qt6Widgets` (paquete `qt6-base-dev` en Debian/Ubuntu) para la ventana de configuración. Sin Qt, `--settings` usa `kdialog`.

## Instalación avanzada

### Verificar las descargas

Los releases publican un archivo `.sha256` junto a cada paquete:

```bash
sha256sum -c akgthumbs_0.2.3_amd64.deb.sha256
sha256sum -c akgthumbs-0.2.3-1.fc45.x86_64.rpm.sha256
```

El paquete APT (`InRelease`/`Release.gpg`) está firmado con la clave pública incluida en `packaging/akgthumbs-archive-keyring.asc`. El RPM no está firmado; su integridad se comprueba con el SHA-256.

### Contenido del paquete .deb

| Archivo | Función |
|---|---|
| `/usr/bin/AKGThumbs` | binario del thumbnailer y de la CLI |
| `/usr/bin/AKGThumbs-settings` | ventana Qt de configuración |
| `/usr/share/thumbnailers/AKGThumbs.thumbnailer` | integración con KIO/Dolphin |
| `/usr/share/applications/akgthumbs-settings.desktop` | lanzador «AKGThumbs» en Utilidades |
| `/usr/share/mime/packages/akgthumbs.xml` | etiqueta MIME de usuario para la casilla de Dolphin |
| `/usr/share/doc/akgthumbs/THIRD-PARTY.md` | créditos y licencias completas |
| `/usr/share/doc/akgthumbs/README.md` | guía básica |
| `/usr/share/icons/hicolor/512x512/apps/akgthumbs.png` | icono |
| `/usr/share/keyrings/akgthumbs-archive-keyring.gpg` | clave pública de la fuente APT |
| `/etc/apt/sources.list.d/akgthumbs.sources` | fuente APT firmada (formato DEB822) |

La fuente APT apunta a `https://github.com/akgeilani-tech/AKGThumbs/releases/latest/download/`; `apt upgrade` y Discover detectan las versiones nuevas sin descargar el `.deb` a mano. El RPM instala los mismos archivos salvo la clave y la fuente APT.

Al instalar, el posinstalador añade AKGThumbs a `[PreviewSettings] Plugins` de `dolphinrc` para el usuario que ejecutó `sudo` (sin tocar las demás casillas) e instala el menú contextual de iconos de carpeta. Si la casilla no aparece activada, ejecuta `AKGThumbs --enable-dolphin` con tu usuario y reinicia Dolphin.

### Instalación en el usuario

```bash
./scripts/install.sh
./scripts/uninstall.sh
```

`install.sh` compila el binario y la ventana Qt, e instala en `~/.local` (o en `PREFIX` si se define): binario, `AKGThumbs-settings`, `.thumbnailer` generado con la ruta absoluta real, XML MIME, lanzador, icono y documentación. No usa `sudo`. Después ejecuta `--enable-dolphin` y `--sync-context-menu`. Como el `.thumbnailer` usa una ruta absoluta, KIO encuentra el binario aunque `~/.local/bin` no esté en el `PATH` de la sesión gráfica. Si otro thumbnailer reclama los mismos tipos MIME, el instalador avisa de que KIO usará solo el primero.

### Actualizar y desinstalar

- **`.deb`:** `sudo apt upgrade` (o Discover) para actualizar; `sudo apt remove akgthumbs` para desinstalar. Al desinstalar se retira el menú contextual de usuario.
- **RPM:** `sudo dnf upgrade ./akgthumbs-0.2.3-1.fc45.x86_64.rpm`; `sudo dnf remove akgthumbs`.
- **Usuario:** repetir `./scripts/install.sh`; `./scripts/uninstall.sh` para desinstalar.

La configuración `~/.config/akgthumbs/config` se conserva al desinstalar. Tampoco se borran los `.folder.*` ni se revierte el `Icon=` de los `.directory` existentes. Tras actualizar, reinicia Dolphin para que KIO recargue el thumbnailer.

## Guía de uso

### Funciones principales

**Generación de miniaturas.** KIO invoca el binario con el protocolo estándar:

```bash
AKGThumbs <archivo> <salida.png> <tamaño>
```

El tamaño es el lado máximo en píxeles y se limita al rango 16–4096; `--warm` y `--cache` usan 256 por defecto. `AKGThumbs` nunca descomprime el archivo completo: lista los metadatos, elige una entrada de imagen y extrae solo esa.

Reglas de selección de imagen:

1. Se ignoran directorios, entradas cifradas, archivos de 0 bytes y mayores de 32 MB.
2. Se ignoran `__MACOSX/` y los archivos `._*` de macOS.
3. Se aceptan solo extensiones conocidas: `jpg`, `jpeg`, `png`, `webp`, `gif`, `bmp`, `tif`, `tiff`, `ico`.
4. Se prefiere un nombre que contenga `cover`.
5. En empate se aplica orden natural (`2.png` antes que `10.png`).

Límites defensivos: imágenes de más de 64 Mpx o 128 MiB se rechazan; un bloque sólido 7z de más de 4 GiB exige `--force` (puede consumir varios GB de memoria).

**Caché de KIO.** Antes de renderizar, la ruta normal comprueba si existe una miniatura vigente en la caché de KIO (`Thumb::URI`, `Thumb::MTime` y `Thumb::Size` actuales). Si existe en cualquiera de los cuatro niveles (`normal`, `large`, `x-large`, `xx-large`), copia ese PNG a la salida sin extraer ni decodificar el archivo. `--cache` y la generación en segundo plano reutilizan el PNG existente para completar los niveles que falten.

**Miniaturas lentas.** KIO limita cada miniatura a 5 segundos fijos. AKGThumbs usa un presupuesto de 4,5 s: si no termina, no escribe nada y registra el archivo como fallido, pero no abre el aviso hasta que terminan los intentos normales del directorio y pasa un periodo de calma de 1,2 s. Entonces abre un único aviso por directorio con `kdialog --checklist` (o `zenity --question` si falta) que:

- Lista solo los archivos que no se cargaron (nombre y tamaño), todos marcados por defecto.
- Incluye errores rápidos de generación (por ejemplo, un bloque sólido 7z que supera el presupuesto), salvo archivos con contraseña, sin imágenes utilizables o multivolumen.
- Intenta traer el diálogo al frente con un script efímero de KWin (si KWin no expone D-Bus o falla, el aviso sigue funcionando).

Al pulsar **Aceptar**, genera en segundo plano las miniaturas marcadas en un proceso desacoplado, sin límite de tiempo y sin el presupuesto de bloque sólido 7z, escribe el PNG en los cuatro niveles de la caché y muestra un aviso pasivo al terminar. Si se desmarcan archivos o se cancela, quedan sin miniatura. Con `large_enabled=false` no se ofrece ni se genera este flujo; con `large_enabled=true` y `large_confirm=false` se genera automáticamente sin diálogo. Un bloqueo en `$XDG_RUNTIME_DIR/akgthumbs/` (o un temporal por usuario) evita avisos o generaciones duplicadas mientras hay un coordinador esperando o un aviso abierto.

**Archivos en movimiento.** Si los metadatos del archivo siguen cambiando (se está copiando, moviendo o comprimiendo), AKGThumbs lo omite en silencio: no genera miniatura, no lo apunta como fallido y no abre diálogo. Un F5 al terminar lo reintenta.

**Iconos de carpeta.** Coloca en la carpeta un archivo oculto `.folder.svg`, `.folder.png` o `.folder.ico` (prioridad SVG > PNG > ICO; solo cuentan archivos regulares no vacíos). AKGThumbs escribe o actualiza `Icon=./.folder.<ext>` en `[Desktop Entry]` de `.directory`, conservando el resto de secciones y claves, con escritura atómica y bloqueo por directorio. Si no hay icono no se toca `.directory`; si `.directory` es un enlace simbólico o no es UTF-8 válido, se omite. La aplicación se lanza desde el menú contextual de Dolphin (**Aplicar icono .folder**) o con `--folder-icons`; no hay daemon ni escaneo.

En Dolphin, con la opción activada, haz clic derecho sobre una carpeta y elige **Aplicar icono .folder**. Con `folder_context_menu_confirm=true` se pide confirmación antes de modificar `.directory`; con `folder_context_menu_subfolders=true` la acción recorre también las subcarpetas (sin seguir enlaces simbólicos). Si la casilla principal del menú está desactivada, la acción se retira de Dolphin. El menú se guarda en `~/.local/share/kio/servicemenus/akgthumbs-folder-icon.desktop` (o `$XDG_DATA_HOME`).

### Funciones secundarias

- **`--list <archivo>`:** muestra formato, tipo, tamaño y nombre de cada entrada.
- **`--info <archivo>`:** muestra formato, número de entradas y qué imagen se elegiría.
- **`--warm <archivo|directorio> [tamaño] [--force]`:** extrae una vez sin límite de tiempo para calentar la caché del sistema; la siguiente petición de Dolphin suele caber en 5 s. Avisa si el intento tarda 5 s o más.
- **`--cache <archivo|directorio> [tamaño] [--force]`:** precálcula en la caché de KIO solo los 7z sólidos de 100 MB o más; el resto se omite. Escribe los cuatro niveles y, si la entrada ya está vigente, termina en milisegundos. `--force` omite el presupuesto de bloque sólido de 4 GiB.
- **`--settings`:** abre la ventana Qt de configuración o, si no está instalada, el diálogo `kdialog`.
- **`--formats`:** imprime en la terminal el estado de formatos y opciones especiales, y la ruta de la configuración.
- **`--enable-dolphin [--quiet]`:** añade `AKGThumbs` a `[PreviewSettings] Plugins` de `dolphinrc` sin tocar las demás casillas; si no existe `dolphinrc` o la clave, Dolphin ya habilita todos los thumbnailers y no se modifica nada; si la lista está vacía se respeta.
- **`--folder-icons <directorio> [--recursive]`:** aplica los iconos `.folder.*`; `--recursive` incluye subcarpetas.
- **`--sync-context-menu`:** instala o retira el menú contextual de usuario según `folder_context_menu_enabled`.
- **`--slow-prompt`:** uso interno del proceso desacoplado de miniaturas lentas.

### Comandos y atajos

| Acción | Comando o atajo |
|---|---|
| Generar miniatura (protocolo KIO) | `AKGThumbs <archivo> <salida.png> <tamaño>` |
| Ver entradas de un archivo | `AKGThumbs --list <archivo>` |
| Ver formato y portada elegida | `AKGThumbs --info <archivo>` |
| Calentar un archivo o carpeta | `AKGThumbs --warm <ruta>` |
| Precalcular en caché | `AKGThumbs --cache <ruta>` |
| Configurar formatos | `AKGThumbs --settings` · lanzador **AKGThumbs** |
| Ver configuración en terminal | `AKGThumbs --formats` |
| Activar en Dolphin | `AKGThumbs --enable-dolphin` |
| Aplicar iconos de carpeta | `AKGThumbs --folder-icons <carpeta>` · clic derecho → **Aplicar icono .folder** |
| Recargar miniaturas en Dolphin | **F5** |
| Ver ayuda | `AKGThumbs --help` |

## Configuración

Archivo: `~/.config/akgthumbs/config` (o `$XDG_CONFIG_HOME/akgthumbs/config`). Se edita desde `AKGThumbs --settings`; el respaldo `kdialog` solo muestra los formatos y conserva las demás claves.

| Opción | Valor por defecto | Para qué sirve |
|---|---|---|
| `cbr`, `cbz`, `cb7`, `epub`, `rar`, `zip`, `7z` | `true` | Habilita o deshabilita las miniaturas de cada tipo; un tipo desmarcado hace que el binario termine en silencio |
| `large_enabled` | `true` | Habilita el flujo de miniaturas muy grandes o lentas |
| `large_confirm` | `true` | Pide confirmación antes de generar en segundo plano; con `false` se genera automáticamente |
| `folder_context_menu_enabled` | `true` | Instala o retira la acción «Aplicar icono .folder» del menú contextual |
| `folder_context_menu_confirm` | `true` | Pide confirmación antes de modificar `.directory` desde el menú |
| `folder_context_menu_subfolders` | `false` | Aplica el icono también a las subcarpetas de la carpeta seleccionada |

Los cambios afectan a las miniaturas nuevas; las ya cacheadas por KIO pueden seguir viéndose hasta que caduquen. Pulsa F5 en Dolphin tras guardar. `large_confirm` solo tiene efecto con `large_enabled=true` y las opciones del menú dependen de `folder_context_menu_enabled=true`.

La ventana Qt tiene tamaño fijo, muestra las casillas de los siete formatos, el grupo **Opciones especiales** y un botón **?** de ayuda junto a la casilla del menú contextual. El botón **Acerca de** muestra la versión, el enlace a GitHub, los créditos y el acceso a `THIRD-PARTY.md`; los enlaces externos se abren en el navegador del sistema.

## Datos y privacidad

- Todo el procesamiento es local: no hay red, telemetría ni envío de datos. AKGThumbs no descarga nada durante la generación de miniaturas.
- **Configuración:** `~/.config/akgthumbs/config`.
- **Miniaturas:** caché de KIO (`~/.cache/thumbnails/{normal,large,x-large,xx-large}` o `$XDG_CACHE_HOME/thumbnails`), con `Thumb::URI`, `Thumb::MTime` y `Thumb::Size`.
- **Estado temporal y bloqueos:** `$XDG_RUNTIME_DIR/akgthumbs/` o un temporal por usuario.
- **Menú contextual:** `~/.local/share/kio/servicemenus/akgthumbs-folder-icon.desktop`.
- **Dolphin:** `--enable-dolphin` (y el posinstalador) solo añade `AKGThumbs` a `[PreviewSettings] Plugins` de `dolphinrc`.
- **Iconos de carpeta:** solo se modifica `Icon=` de `.directory` dentro de las carpetas donde se aplica el icono.
- **Desinstalación:** se conserva la configuración y no se revierten los `.directory` ni se borran los `.folder.*`.

## Limitaciones conocidas

- **RAR sólido:** la ruta normal lo rechaza; aparece en el aviso de fallos y, si aceptas generarlo en segundo plano, se extrae con `force`. `--warm --force` también lo permite.
- **RAR multivolumen:** los no sólidos funcionan; el resto no está probado.
- **Archivos cifrados:** no se genera miniatura (no hay diálogo de contraseña). Un ZIP con cifrado mixto aborta el listado.
- **7z sólido:** funciona, pero puede superar los 5 s de KIO si la imagen elegida está al final del bloque. Usa el aviso, `--cache` (7z sólidos ≥ 100 MB) o `--warm` seguido de F5. Los bloques de más de 4 GiB exigen `--force` y consumen varios GB de memoria (la amplificación medida es de ~1,8×, hasta ~7,2 GB de RSS en el caso peor admitido).
- **EPUB:** se trata como ZIP y se elige la primera imagen; no se parsea `container.xml`/OPF. No se aplica la orientación EXIF.
- **Límites:** 32 MB por entrada, 64 Mpx y 128 MiB por imagen, tamaño de miniatura 16–4096 px.
- **Iconos de carpeta:** no hay proceso residente ni aplicación automática; se aplican desde el menú contextual de Dolphin o con `--folder-icons`. No se borra el `Icon=` de `.directory` al quitar `.folder.*`. En sistemas sin el plugin de imagen ICO/SVG de Qt (`libqico`, `qt6-svg-plugins`) el formato correspondiente puede no renderizarse. Si Dolphin tiene activada la vista previa de carpetas, KIO puede dibujar una miniatura con el contenido sobre el icono.
- **Thumbnailer externo:** no hay plugin KIO nativo; se usa el estándar `.thumbnailer`, disponible en KIO ≥ 6.6. Si otro thumbnailer reclama los mismos tipos MIME, KIO usa solo el primero.
- **Ventana Qt:** es fija (no se maximiza ni redimensiona). El respaldo `kdialog` no muestra las opciones del menú contextual y conserva sus valores.
- **Rust:** `rustfmt` y `clippy` no están instalados en el entorno de desarrollo; `unrar` requiere un compilador de C++.

## Solución de problemas

| Problema | Causa | Solución |
|---|---|---|
| Las miniaturas no aparecen en Dolphin | La casilla AKGThumbs está desactivada, `dolphinrc` no incluye el plugin o hay otro thumbnailer conflictivo | Reinicia Dolphin; activa **AKGThumbs** en Configurar Dolphin → Interfaz → Vistas previas o ejecuta `AKGThumbs --enable-dolphin`; desactiva thumbnailers conflictivos renombrándolos a `.disabled` |
| La casilla «AKGThumbs» no aparece marcada | `dolphinrc` tiene una lista `[PreviewSettings] Plugins` antigua | Ejecuta `AKGThumbs --enable-dolphin` y reinicia Dolphin; si la lista está vacía, márcala manualmente en Configurar Dolphin |
| La miniatura tarda y desaparece | KIO corta a los 5 s | Acepta el aviso para generarla en segundo plano; para 7z sólidos ≥ 100 MB usa `--cache`; o usa `--warm` y pulsa F5 |
| Error de bloque sólido 7z | El bloque supera el presupuesto de 4 GiB | Usa `--force` con `--cache` o `--warm` asumiendo el consumo de memoria |
| RAR sólido sin miniatura | La ruta normal lo rechaza | Acepta el aviso o usa `--warm --force` |
| Archivo cifrado sin miniatura | No hay diálogo de contraseña | No está soportado; el archivo se omite |
| Archivo sin miniatura mientras se copia o comprime | AKGThumbs omite archivos en movimiento | Espera a que termine y pulsa F5 |
| El icono de carpeta no cambia | Falta F5 o reinicio, no hay `.folder.*`, falta plugin Qt o la vista previa de carpetas tapa el icono | Coloca `.folder.svg/.png/.ico`; aplica con el menú o `--folder-icons`; pulsa F5 o reinicia Dolphin; desactiva la vista previa de carpetas; instala `qt6-svg-plugins`/`libqico` |
| «Aplicar icono .folder» no aparece en el menú | La opción está desactivada o Dolphin no recargó los menús | Activa `folder_context_menu_enabled` en `--settings`, guarda y reinicia Dolphin |
| `--settings` no abre la ventana Qt | Falta `AKGThumbs-settings` o `libqt6widgets6` | Instala Qt 6 o usa el respaldo `kdialog`/`zenity`; el paquete RPM y KDE ya incluyen `kdialog` |
| No se puede escribir `.directory` | `.directory` es un enlace simbólico, no es UTF-8 o hay otro proceso actualizándolo | Sustituye el enlace por un archivo regular y reintenta; espera a que termine el otro proceso |
| La compilación de la ventana Qt falla | Faltan las cabeceras `Qt6Widgets` o `pkg-config` | Instala `qt6-base-dev` (Debian/Ubuntu) o `qt6-qtbase-devel` (Fedora) |

## Desarrollo

### Tecnologías

- **Lenguaje:** Rust 2024, crate `akgthumbs` (librería y binario `AKGThumbs`), `rust-version = "1.93"`.
- **Dependencias principales:** `image` 0.25 (JPEG, PNG, WebP, GIF, TIFF, BMP, ICO), `sevenz-rust2` 0.27 (7z/CB7 en Rust puro), `unrar` 0.5.8 (UnRAR oficial de RARLAB, enlazado estáticamente), `zip` 9.9 (ZIP/CBZ/EPUB con acceso aleatorio), `md-5` 0.10 y `png` 0.18.
- **Interfaz:** C++17 con Qt 6 Widgets (`gui/akgthumbs-settings.cpp`), compilada aparte por `scripts/build-settings-gui.sh`; respaldo `kdialog`/`zenity` en el binario Rust.
- **Integración KDE:** `.thumbnailer` externo, tipo MIME de usuario, lanzador `.desktop` y servicio de menú contextual de usuario.
- **Empaquetado:** `dpkg-deb` + `apt-ftparchive` + firma GPG para `.deb`/APT; `rpmbuild` con `packaging/rpm/akgthumbs.spec.in` para Fedora.
- **Pruebas:** 99 pruebas (`cargo test`): 69 unitarias, 11 de `folder_icons`, 15 de `slow_prompt` y 4 de `zip_integration`.

### Estructura del proyecto

```text
.
├── src/
│   ├── main.rs                 CLI y modos --list/--info/--warm/--cache
│   ├── lib.rs
│   ├── cli.rs                  parseo de argumentos y ayuda
│   ├── cache.rs                precálculo y reutilización de la caché de KIO
│   ├── config.rs               límites y extensiones
│   ├── context_menu.rs         menú contextual de Dolphin y confirmación
│   ├── dolphin.rs              [PreviewSettings] Plugins de dolphinrc
│   ├── error.rs
│   ├── folder.rs               iconos .folder.* y .directory
│   ├── select.rs               filtros, cover y orden natural
│   ├── settings.rs             tipos, opciones especiales y ventana de ajustes
│   ├── slow.rs                 presupuesto de 4,5 s, aviso por directorio y segundo plano
│   ├── thumb.rs                decodificación, escalado y PNG
│   └── archive/
│       ├── mod.rs              detección por firma/extensión
│       ├── zip.rs
│       ├── sevenz.rs
│       └── rar.rs
├── gui/akgthumbs-settings.cpp  ventana Qt con casillas, opciones y «Acerca de»
├── data/
│   ├── AKGThumbs.thumbnailer   plantilla con @BINDIR@
│   └── akgthumbs-mime.xml      etiqueta MIME de usuario
├── packaging/
│   ├── akgthumbs.png
│   ├── akgthumbs-archive-keyring.asc
│   ├── akgthumbs-settings.desktop.in
│   ├── debian/                 control y scripts del paquete .deb
│   └── rpm/akgthumbs.spec.in   plantilla del paquete RPM
├── scripts/
│   ├── build-settings-gui.sh   compila la ventana Qt
│   ├── generate-third-party.py regenera THIRD-PARTY.md
│   ├── install.sh              instalación de usuario
│   ├── uninstall.sh
│   ├── release-deb.sh          construye .deb y metadatos APT
│   └── release-rpm.sh          construye el RPM
├── assets/                     banner, icono, captura y botones
├── tests/
│   ├── folder_icons.rs
│   ├── slow_prompt.rs
│   └── zip_integration.rs
├── Cargo.toml / Cargo.lock
├── README.md / README.en.md
├── document.md / document.en.md
├── LICENSE-MIT / LICENSE-APACHE
└── THIRD-PARTY.md              licencias completas de dependencias
```

### Compilar desde el código

```bash
# Binario Rust
cargo build --release

# Ventana Qt de configuración (opcional; requiere Qt6Widgets y pkg-config)
sh scripts/build-settings-gui.sh

# Pruebas
cargo test

# Instalación en ~/.local
./scripts/install.sh
```

El binario queda en `target/release/AKGThumbs` y la ventana en `target/release/AKGThumbs-settings`. `cargo build --release` usa LTO fina y elimina símbolos. Los scripts de release necesitan además `dpkg-deb`, `apt-ftparchive`, `gpg` y la clave privada del proyecto; el RPM se construye con `rpmbuild` (probado en Fedora 45).

## Contribuir

Los errores y propuestas se registran en [GitHub Issues](https://github.com/akgeilani-tech/AKGThumbs/issues). Al reportar un problema, incluye la versión de AKGThumbs, la de KDE Plasma/Dolphin/KIO, el formato del archivo y los pasos para reproducirlo, sin datos privados. Las contribuciones deben mantener las pruebas en verde (`cargo test`) y seguir el estilo del proyecto; los nuevos descompresores genéricos, daemons o plugins KIO nativos no forman parte del diseño aprobado.

## Historial de cambios

- **0.2.3** (2026-12-31): omisión de archivos en movimiento; iconos de carpeta `.folder.svg/.png/.ico` mediante menú contextual de Dolphin, con confirmación y opción de subcarpetas, y comando `--folder-icons`; correcciones de auditoría (limpieza al desinstalar, errores visibles, enlaces simbólicos, escape de `Exec`, retirada de código deprecado).
- **0.2.2** (2026-12-24): aviso único por directorio y generación en segundo plano de miniaturas lentas; errores rápidos en el diálogo; reutilización de la caché de KIO; RAR sólido y bloques 7z grandes forzados tras aceptar; opciones especiales en la ventana Qt (`large_enabled`, `large_confirm`).
- **0.2.1** (2026-12-05): `--enable-dolphin` y activación automática en `dolphinrc`; paquete RPM para Fedora 45 x86_64.
- **0.2.0** (2026-12-02): configuración de tipos de archivo con ventana Qt y respaldo `kdialog`; botón «Acerca de»; `THIRD-PARTY.md`; lanzador en Utilidades e icono.
- **0.1.1** (2026-12-02): fuente APT en formato DEB822 (`Suites: /`).
- **0.1.0** (2026-12-02): primera versión publicada con `.deb`, fuente APT firmada y miniaturas de 7z, RAR, ZIP y EPUB vía thumbnailer estándar.

## Licencia

MIT OR Apache-2.0. Ver [LICENSE-MIT](LICENSE-MIT) y [LICENSE-APACHE](LICENSE-APACHE). `unrar` incorpora código de RARLAB con su propia licencia; solo se usa para extraer y nunca para crear archivos RAR. Los créditos y licencias de las dependencias están en [THIRD-PARTY.md](THIRD-PARTY.md).
