<img src="assets/icon.png" width="64" hspace="16" vspace="6" style="margin: 0 16px 6px 0;" align="left" alt="AKGThumbs">

# AKGThumbs: documentation

Version 0.2.3

<br clear="left">

[Español](document.md) | **English** · [← Back to home](README.en.md)

<p align="left">
  <a href="#requirements">Requirements</a> ·
  <a href="#advanced-installation">Installation</a> ·
  <a href="#user-guide">Usage</a> ·
  <a href="#configuration">Configuration</a> ·
  <a href="#troubleshooting">Troubleshooting</a> ·
  <a href="#development">Development</a>
</p>

## Requirements

- **System:** Linux x86_64 with KDE Plasma 6, Dolphin and KIO 6.6 or newer (Wayland or X11).
- **Formats:** 7z/CB7, RAR/CBR, ZIP/CBZ and EPUB. Thumbnails are generated through a standard `.thumbnailer`; no native KIO plugin is installed.
- **`.deb` package:** Debian/Ubuntu and derivatives, amd64 architecture. Declared dependencies: `libc6 (>= 2.34)`, `libstdc++6`, `libgcc-s1`, `shared-mime-info`, `libqt6widgets6` and `kdialog | zenity`.
- **RPM package:** Fedora 45 x86_64 with KDE Plasma. Requires `shared-mime-info` and `kdialog`.
- **Building:** Rust stable 1.93 or newer (tested with `rustc 1.100.1`), a C++ compiler (the `unrar` crate compiles UnRAR statically), `pkg-config` and the `Qt6Widgets` headers (`qt6-base-dev` package on Debian/Ubuntu) for the settings window. Without Qt, `--settings` uses `kdialog`.

## Advanced installation

### Verify downloads

Releases publish a `.sha256` file alongside each package:

```bash
sha256sum -c akgthumbs_0.2.3_amd64.deb.sha256
sha256sum -c akgthumbs-0.2.3-1.fc45.x86_64.rpm.sha256
```

The APT repository metadata (`InRelease`/`Release.gpg`) is signed with the public key included in `packaging/akgthumbs-archive-keyring.asc`. The RPM is not signed; its integrity is checked with the SHA-256 file.

### Contents of the .deb package

| File | Purpose |
|---|---|
| `/usr/bin/AKGThumbs` | thumbnailer and CLI binary |
| `/usr/bin/AKGThumbs-settings` | Qt settings window |
| `/usr/share/thumbnailers/AKGThumbs.thumbnailer` | KIO/Dolphin integration |
| `/usr/share/applications/akgthumbs-settings.desktop` | «AKGThumbs» launcher in Utilities |
| `/usr/share/mime/packages/akgthumbs.xml` | user MIME label for Dolphin's checkbox |
| `/usr/share/doc/akgthumbs/THIRD-PARTY.md` | full credits and licenses |
| `/usr/share/doc/akgthumbs/README.md` | basic guide |
| `/usr/share/icons/hicolor/512x512/apps/akgthumbs.png` | icon |
| `/usr/share/keyrings/akgthumbs-archive-keyring.gpg` | APT source public key |
| `/etc/apt/sources.list.d/akgthumbs.sources` | signed APT source (DEB822 format) |

The APT source points to `https://github.com/akgeilani-tech/AKGThumbs/releases/latest/download/`; `apt upgrade` and Discover detect new versions without downloading the `.deb` by hand. The RPM installs the same files except the key and APT source.

On install, the post-install script adds AKGThumbs to `[PreviewSettings] Plugins` in `dolphinrc` for the user who ran `sudo` (without touching other checkboxes) and installs the folder-icon context menu. If the checkbox is not enabled, run `AKGThumbs --enable-dolphin` as your user and restart Dolphin.

### User installation

```bash
./scripts/install.sh
./scripts/uninstall.sh
```

`install.sh` builds the binary and the Qt window, and installs into `~/.local` (or `PREFIX` if set): binary, `AKGThumbs-settings`, `.thumbnailer` generated with the real absolute path, MIME XML, launcher, icon and documentation. It does not use `sudo`. Then it runs `--enable-dolphin` and `--sync-context-menu`. Since the `.thumbnailer` uses an absolute path, KIO finds the binary even if `~/.local/bin` is not in the graphical session's `PATH`. If another thumbnailer claims the same MIME types, the installer warns that KIO will use only the first one.

### Update and uninstall

- **`.deb`:** `sudo apt upgrade` (or Discover) to update; `sudo apt remove akgthumbs` to uninstall. The user context menu is removed on uninstall.
- **RPM:** `sudo dnf upgrade ./akgthumbs-0.2.3-1.fc45.x86_64.rpm`; `sudo dnf remove akgthumbs`.
- **User installation:** re-run `./scripts/install.sh`; `./scripts/uninstall.sh` to uninstall.

The `~/.config/akgthumbs/config` settings are kept on uninstall. Neither `.folder.*` files nor the `Icon=` value of existing `.directory` files are reverted. After updating, restart Dolphin so KIO reloads the thumbnailer.

## User guide

### Main features

**Thumbnail generation.** KIO invokes the binary through the standard protocol:

```bash
AKGThumbs <file> <output.png> <size>
```

Size is the maximum edge in pixels and is clamped to 16–4096; `--warm` and `--cache` default to 256. `AKGThumbs` never extracts the whole archive: it lists metadata, picks one image entry and extracts only that one.

Image selection rules:

1. Directories, encrypted entries, zero-byte files and files larger than 32 MB are ignored.
2. `__MACOSX/` and macOS `._*` files are ignored.
3. Only known extensions are accepted: `jpg`, `jpeg`, `png`, `webp`, `gif`, `bmp`, `tif`, `tiff`, `ico`.
4. Names containing `cover` are preferred.
5. Ties are resolved with natural ordering (`2.png` before `10.png`).

Defensive limits: images over 64 Mpx or 128 MiB are rejected; a solid 7z block over 4 GiB requires `--force` (it may consume several GB of memory).

**KIO cache.** Before rendering, the normal path checks whether a current thumbnail exists in the KIO cache (`Thumb::URI`, `Thumb::MTime` and `Thumb::Size` up to date). If it exists at any of the four tiers (`normal`, `large`, `x-large`, `xx-large`), that PNG is copied to the output without extracting or decoding the archive. `--cache` and background generation reuse the existing PNG to fill in missing tiers.

**Slow thumbnails.** KIO limits each thumbnail to a fixed 5 seconds. AKGThumbs uses a 4.5 s budget: if it does not finish, it writes nothing and records the file as failed, but does not open the prompt until the directory's normal attempts finish and a 1.2 s quiet period passes. Then it opens a single prompt per directory using `kdialog --checklist` (or `zenity --question` if missing) that:

- Lists only the files that did not load (name and size), all checked by default.
- Includes quick generation errors (for example, a solid 7z block exceeding the budget), except password-protected files, files with no usable images and multipart archives.
- Tries to bring the dialog to the front with an ephemeral KWin script (if KWin does not expose D-Bus or the script fails, the prompt still works).

Pressing **Accept** generates the checked thumbnails in the background in a detached process, without a time limit and without the 7z solid-block budget, writes the PNG to the four cache tiers and shows a passive notice when done. Unchecked or cancelled files get no thumbnail. With `large_enabled=false` this flow is neither offered nor run; with `large_enabled=true` and `large_confirm=false` it runs automatically without a dialog. A lock in `$XDG_RUNTIME_DIR/akgthumbs/` (or a per-user temporary directory) prevents duplicate prompts or generations while a coordinator is waiting or a prompt is open.

**Files on the move.** If the file's metadata keeps changing (it is being copied, moved or compressed), AKGThumbs silently skips it: no thumbnail is generated, it is not recorded as failed and no dialog is opened. F5 retries it when the operation finishes.

**Folder icons.** Place a hidden `.folder.svg`, `.folder.png` or `.folder.ico` file inside the folder (priority SVG > PNG > ICO; only regular non-empty files count). AKGThumbs writes or updates `Icon=./.folder.<ext>` in `[Desktop Entry]` of `.directory`, preserving all other sections and keys, with atomic writes and a per-directory lock. If there is no icon, `.directory` is not touched; if `.directory` is a symlink or not valid UTF-8, it is skipped. Application is triggered from Dolphin's context menu (**Aplicar icono .folder**) or with `--folder-icons`; there is no daemon or scan.

In Dolphin, with the option enabled, right-click a folder and choose **Aplicar icono .folder**. With `folder_context_menu_confirm=true` confirmation is requested before modifying `.directory`; with `folder_context_menu_subfolders=true` the action also walks subfolders (without following symlinks). If the main checkbox is disabled, the action is removed from Dolphin. The menu is stored at `~/.local/share/kio/servicemenus/akgthumbs-folder-icon.desktop` (or `$XDG_DATA_HOME`).

### Secondary features

- **`--list <archive>`:** prints format, type, size and name of every entry.
- **`--info <archive>`:** prints format, entry count and which image would be chosen.
- **`--warm <file|directory> [size] [--force]`:** extracts once without a time limit to warm the system cache; the next Dolphin request usually fits in 5 s. Warns if the attempt takes 5 s or more.
- **`--cache <file|directory> [size] [--force]`:** precomputes into the KIO cache only solid 7z archives of 100 MB or more; others are skipped. Writes all four tiers and, if the entry is already current, finishes in milliseconds. `--force` bypasses the 4 GiB solid-block budget.
- **`--settings`:** opens the Qt settings window or, if not installed, the `kdialog` dialog.
- **`--formats`:** prints the status of formats and special options, plus the configuration path, to the terminal.
- **`--enable-dolphin [--quiet]`:** adds `AKGThumbs` to `[PreviewSettings] Plugins` in `dolphinrc` without touching other checkboxes; if `dolphinrc` or the key does not exist, Dolphin already enables every thumbnailer and nothing is changed; if the list is empty it is respected.
- **`--folder-icons <directory> [--recursive]`:** applies `.folder.*` icons; `--recursive` includes subfolders.
- **`--sync-context-menu`:** installs or removes the user context menu according to `folder_context_menu_enabled`.
- **`--slow-prompt`:** internal use by the detached slow-thumbnail process.

### Commands and shortcuts

| Action | Command or shortcut |
|---|---|
| Generate thumbnail (KIO protocol) | `AKGThumbs <file> <output.png> <size>` |
| List archive entries | `AKGThumbs --list <archive>` |
| Show format and chosen cover | `AKGThumbs --info <archive>` |
| Warm a file or folder | `AKGThumbs --warm <path>` |
| Precompute into the cache | `AKGThumbs --cache <path>` |
| Configure formats | `AKGThumbs --settings` · **AKGThumbs** launcher |
| Show configuration in the terminal | `AKGThumbs --formats` |
| Enable in Dolphin | `AKGThumbs --enable-dolphin` |
| Apply folder icons | `AKGThumbs --folder-icons <folder>` · right-click → **Aplicar icono .folder** |
| Reload thumbnails in Dolphin | **F5** |
| Show help | `AKGThumbs --help` |

## Configuration

File: `~/.config/akgthumbs/config` (or `$XDG_CONFIG_HOME/akgthumbs/config`). Edit it from `AKGThumbs --settings`; the `kdialog` fallback only shows formats and preserves the other keys.

| Option | Default | Purpose |
|---|---|---|
| `cbr`, `cbz`, `cb7`, `epub`, `rar`, `zip`, `7z` | `true` | Enables or disables thumbnails for each type; an unchecked type makes the binary exit silently |
| `large_enabled` | `true` | Enables the very large or slow thumbnail flow |
| `large_confirm` | `true` | Asks for confirmation before generating in the background; with `false` it runs automatically |
| `folder_context_menu_enabled` | `true` | Installs or removes the «Aplicar icono .folder» context-menu action |
| `folder_context_menu_confirm` | `true` | Asks for confirmation before modifying `.directory` from the menu |
| `folder_context_menu_subfolders` | `false` | Applies the icon to subfolders of the selected folder too |

Changes apply to new thumbnails; thumbnails already cached by KIO may remain visible until they expire. Press F5 in Dolphin after saving. `large_confirm` only applies with `large_enabled=true`, and the menu options depend on `folder_context_menu_enabled=true`.

The Qt window has a fixed size and shows the seven format checkboxes, the **Opciones especiales** group and a **?** help button next to the context-menu checkbox. The **Acerca de** button shows the version, the GitHub link, credits and access to `THIRD-PARTY.md`; external links open in the system browser.

## Data and privacy

- All processing is local: no network, telemetry or data upload. AKGThumbs downloads nothing while generating thumbnails.
- **Settings:** `~/.config/akgthumbs/config`.
- **Thumbnails:** KIO cache (`~/.cache/thumbnails/{normal,large,x-large,xx-large}` or `$XDG_CACHE_HOME/thumbnails`), with `Thumb::URI`, `Thumb::MTime` and `Thumb::Size`.
- **Temporary state and locks:** `$XDG_RUNTIME_DIR/akgthumbs/` or a per-user temporary directory.
- **Context menu:** `~/.local/share/kio/servicemenus/akgthumbs-folder-icon.desktop`.
- **Dolphin:** `--enable-dolphin` (and the post-install script) only adds `AKGThumbs` to `[PreviewSettings] Plugins` in `dolphinrc`.
- **Folder icons:** only the `Icon=` key of `.directory` is modified inside folders where an icon is applied.
- **Uninstall:** settings are preserved, and `.directory` files are not reverted nor `.folder.*` files deleted.

## Known limitations

- **Solid RAR:** the normal path rejects it; it appears in the failure prompt and, if you accept background generation, it is extracted with `force`. `--warm --force` also allows it.
- **Multipart RAR:** non-solid archives work; others are untested.
- **Encrypted archives:** no thumbnail is generated (there is no password dialog). A ZIP with mixed encryption aborts listing.
- **Solid 7z:** works, but may exceed KIO's 5 s if the chosen image is at the end of the block. Use the prompt, `--cache` (solid 7z ≥ 100 MB) or `--warm` followed by F5. Blocks over 4 GiB require `--force` and consume several GB of memory (measured amplification is ~1.8×, up to ~7.2 GB RSS in the worst permitted case).
- **EPUB:** treated as ZIP and the first image is chosen; `container.xml`/OPF is not parsed. EXIF orientation is not applied.
- **Limits:** 32 MB per entry, 64 Mpx and 128 MiB per image, thumbnail size 16–4096 px.
- **Folder icons:** there is no resident process or automatic application; they are applied from Dolphin's context menu or with `--folder-icons`. The `Icon=` value in `.directory` is not deleted when `.folder.*` is removed. On systems without Qt's ICO/SVG image plugins (`libqico`, `qt6-svg-plugins`) the corresponding format may not render. If Dolphin's folder previews are enabled, KIO may draw a content thumbnail over the icon.
- **External thumbnailer:** there is no native KIO plugin; the standard `.thumbnailer` is used, available in KIO ≥ 6.6. If another thumbnailer claims the same MIME types, KIO uses only the first one.
- **Qt window:** fixed size (cannot be maximized or resized). The `kdialog` fallback does not show the context-menu options and preserves their values.
- **Rust:** `rustfmt` and `clippy` are not installed in the development environment; `unrar` requires a C++ compiler.

## Troubleshooting

| Problem | Cause | Solution |
|---|---|---|
| Thumbnails do not appear in Dolphin | The AKGThumbs checkbox is disabled, `dolphinrc` lacks the plugin or another thumbnailer conflicts | Restart Dolphin; enable **AKGThumbs** in Configure Dolphin → Interface → Previews or run `AKGThumbs --enable-dolphin`; disable conflicting thumbnailers by renaming them to `.disabled` |
| The «AKGThumbs» checkbox is not checked | `dolphinrc` has an old `[PreviewSettings] Plugins` list | Run `AKGThumbs --enable-dolphin` and restart Dolphin; if the list is empty, check it manually in Configure Dolphin |
| A thumbnail takes long and disappears | KIO cuts off at 5 s | Accept the prompt to generate it in the background; for solid 7z ≥ 100 MB use `--cache`; or use `--warm` and press F5 |
| 7z solid-block error | The block exceeds the 4 GiB budget | Use `--force` with `--cache` or `--warm`, accepting the memory use |
| Solid RAR has no thumbnail | The normal path rejects it | Accept the prompt or use `--warm --force` |
| Encrypted archive has no thumbnail | There is no password dialog | Not supported; the archive is skipped |
| No thumbnail while a file is being copied or compressed | AKGThumbs skips files on the move | Wait for the operation to finish and press F5 |
| Folder icon does not change | Missing F5 or restart, no `.folder.*`, missing Qt plugin or folder previews covering the icon | Place `.folder.svg/.png/.ico`; apply via the menu or `--folder-icons`; press F5 or restart Dolphin; disable folder previews; install `qt6-svg-plugins`/`libqico` |
| «Aplicar icono .folder» is missing from the menu | The option is disabled or Dolphin did not reload menus | Enable `folder_context_menu_enabled` in `--settings`, save and restart Dolphin |
| `--settings` does not open the Qt window | `AKGThumbs-settings` or `libqt6widgets6` is missing | Install Qt 6 or use the `kdialog`/`zenity` fallback; the RPM package and KDE already include `kdialog` |
| Cannot write `.directory` | `.directory` is a symlink, not UTF-8, or another process is updating it | Replace the symlink with a regular file and retry; wait for the other process to finish |
| Building the Qt window fails | `Qt6Widgets` headers or `pkg-config` are missing | Install `qt6-base-dev` (Debian/Ubuntu) or `qt6-qtbase-devel` (Fedora) |

## Development

### Technologies

- **Language:** Rust 2024, `akgthumbs` crate (library and `AKGThumbs` binary), `rust-version = "1.93"`.
- **Main dependencies:** `image` 0.25 (JPEG, PNG, WebP, GIF, TIFF, BMP, ICO), `sevenz-rust2` 0.27 (7z/CB7 in pure Rust), `unrar` 0.5.8 (official RARLAB UnRAR, statically linked), `zip` 9.9 (ZIP/CBZ/EPUB with random access), `md-5` 0.10 and `png` 0.18.
- **Interface:** C++17 with Qt 6 Widgets (`gui/akgthumbs-settings.cpp`), compiled separately by `scripts/build-settings-gui.sh`; `kdialog`/`zenity` fallback in the Rust binary.
- **KDE integration:** external `.thumbnailer`, user MIME type, `.desktop` launcher and user context-menu service.
- **Packaging:** `dpkg-deb` + `apt-ftparchive` + GPG signing for `.deb`/APT; `rpmbuild` with `packaging/rpm/akgthumbs.spec.in` for Fedora.
- **Tests:** 99 tests (`cargo test`): 69 unit tests, 11 `folder_icons`, 15 `slow_prompt` and 4 `zip_integration`.

### Project structure

```text
.
├── src/
│   ├── main.rs                 CLI and --list/--info/--warm/--cache modes
│   ├── lib.rs
│   ├── cli.rs                  argument parsing and help
│   ├── cache.rs                KIO cache precomputation and reuse
│   ├── config.rs               limits and extensions
│   ├── context_menu.rs         Dolphin context menu and confirmation
│   ├── dolphin.rs              [PreviewSettings] Plugins in dolphinrc
│   ├── error.rs
│   ├── folder.rs               .folder.* icons and .directory
│   ├── select.rs               filters, cover preference and natural ordering
│   ├── settings.rs             types, special options and settings dialog
│   ├── slow.rs                 4.5 s budget, per-directory prompt and background work
│   ├── thumb.rs                decoding, scaling and PNG
│   └── archive/
│       ├── mod.rs              signature/extension detection
│       ├── zip.rs
│       ├── sevenz.rs
│       └── rar.rs
├── gui/akgthumbs-settings.cpp  Qt window with checkboxes, options and «Acerca de»
├── data/
│   ├── AKGThumbs.thumbnailer   template with @BINDIR@
│   └── akgthumbs-mime.xml      user MIME label
├── packaging/
│   ├── akgthumbs.png
│   ├── akgthumbs-archive-keyring.asc
│   ├── akgthumbs-settings.desktop.in
│   ├── debian/                 .deb control and scripts
│   └── rpm/akgthumbs.spec.in   RPM package template
├── scripts/
│   ├── build-settings-gui.sh   builds the Qt window
│   ├── generate-third-party.py regenerates THIRD-PARTY.md
│   ├── install.sh              user installation
│   ├── uninstall.sh
│   ├── release-deb.sh          builds .deb and APT metadata
│   └── release-rpm.sh          builds the RPM
├── assets/                     banner, icon, screenshot and buttons
├── tests/
│   ├── folder_icons.rs
│   ├── slow_prompt.rs
│   └── zip_integration.rs
├── Cargo.toml / Cargo.lock
├── README.md / README.en.md
├── document.md / document.en.md
├── LICENSE-MIT / LICENSE-APACHE
└── THIRD-PARTY.md              full dependency licenses
```

### Build from source

```bash
# Rust binary
cargo build --release

# Qt settings window (optional; requires Qt6Widgets and pkg-config)
sh scripts/build-settings-gui.sh

# Tests
cargo test

# User install into ~/.local
./scripts/install.sh
```

The binary is written to `target/release/AKGThumbs` and the window to `target/release/AKGThumbs-settings`. `cargo build --release` uses thin LTO and strips symbols. The release scripts also need `dpkg-deb`, `apt-ftparchive`, `gpg` and the project's private key; the RPM is built with `rpmbuild` (tested on Fedora 45).

## Contributing

Bugs and proposals are recorded in [GitHub Issues](https://github.com/akgeilani-tech/AKGThumbs/issues). When reporting a problem, include the AKGThumbs version, the KDE Plasma/Dolphin/KIO version, the archive format and reproduction steps, without private data. Contributions must keep the tests green (`cargo test`) and follow the project style; new generic decompressors, daemons or native KIO plugins are not part of the approved design.

## Changelog

- **0.2.3** (2026-12-31): skipping files on the move; `.folder.svg/.png/.ico` folder icons through Dolphin's context menu, with confirmation and subfolders option, plus the `--folder-icons` command; audit fixes (uninstall cleanup, visible errors, symlinks, `Exec` escaping, removal of deprecated code).
- **0.2.2** (2026-12-24): single prompt per directory and background generation of slow thumbnails; quick errors in the dialog; KIO cache reuse; solid RAR and large 7z blocks forced after acceptance; special options in the Qt window (`large_enabled`, `large_confirm`).
- **0.2.1** (2026-12-05): `--enable-dolphin` and automatic activation in `dolphinrc`; RPM package for Fedora 45 x86_64.
- **0.2.0** (2026-12-02): file-type settings with a Qt window and `kdialog` fallback; «Acerca de» button; `THIRD-PARTY.md`; Utilities launcher and icon.
- **0.1.1** (2026-12-02): APT source in DEB822 format (`Suites: /`).
- **0.1.0** (2026-12-02): first release with `.deb`, signed APT source and 7z, RAR, ZIP and EPUB thumbnails through the standard thumbnailer.

## License

MIT OR Apache-2.0. See [LICENSE-MIT](LICENSE-MIT) and [LICENSE-APACHE](LICENSE-APACHE). `unrar` incorporates RARLAB code under its own license; it is used only for extraction and never to create RAR archives. Dependency credits and licenses are listed in [THIRD-PARTY.md](THIRD-PARTY.md).
