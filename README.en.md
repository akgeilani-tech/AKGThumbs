![Banner](assets/banner.jpg)

[Español](README.md) | **English**

<img src="assets/icon.png" width="96" hspace="18" vspace="8" style="margin: 0 18px 8px 0;" align="left" alt="AKGThumbs">

**AKGThumbs**: Fast thumbnails for 7z, RAR, ZIP, EPUB and comics in KDE Plasma 6 and Dolphin.

<br clear="left">

<p align="right">
  <a href="https://github.com/akgeilani-tech/AKGThumbs/releases"><img src="assets/btn-download.svg" height="44" alt="Download"></a>
  <a href="document.en.md"><img src="assets/btn-docs-en.svg" height="44" alt="Documentation"></a>
</p>

<p align="left">
  <a href="#features">Features</a> ·
  <a href="#screenshots">Screenshots</a> ·
  <a href="#requirements">Requirements</a> ·
  <a href="#installation">Installation</a> ·
  <a href="#first-steps">First steps</a> ·
  <a href="#update-and-uninstall">Update and uninstall</a> ·
  <a href="#project-status">Project status</a> ·
  <a href="#help">Help</a> ·
  <a href="#license">License</a>
</p>

## Features

- **Supported formats:** generates thumbnails for 7z/CB7, RAR/CBR, ZIP/CBZ and EPUB without extracting the whole archive.
- **Minimal extraction:** reads only the archive metadata and extracts a single image (preferring names containing `cover`), so the cost does not depend on the total archive size.
- **Slow thumbnails without wasting time:** if a thumbnail takes longer than 4.5 s, a single prompt per folder lets you generate it in the background; you can also configure it to do so automatically.
- **Smart cache:** reuses current KIO thumbnails, and `--cache` precomputes solid 7z archives of 100 MB or more so Dolphin shows them instantly.
- **Files on the move:** silently skips files being copied, moved or compressed and retries them on F5.
- **Per-format control:** a settings window (with a `kdialog` fallback) lets you enable or disable each file type.
- **Folder icons:** applies `.folder.svg`, `.folder.png` or `.folder.ico` from Dolphin's context menu or the terminal, optionally including subfolders.
- **Diagnostics:** `--list`, `--info`, `--warm` and `--formats` help inspect which image is chosen and prepare slow archives.

## Screenshots

![AKGThumbs settings window](assets/screenshot.png)

## Requirements

Linux x86_64 with KDE Plasma 6 and Dolphin (KIO 6.6 or newer, on Wayland or X11). The settings window uses Qt 6; if it is unavailable, `kdialog` or `zenity` is used instead. Building from source requires Rust 1.93 or newer and a C++ compiler.

## Installation

### .deb package (Debian, Ubuntu and derivatives)

Download the package from [Releases](https://github.com/akgeilani-tech/AKGThumbs/releases) and install it:

```bash
sudo apt install ./akgthumbs_0.2.3_amd64.deb
```

The package installs AKGThumbs system-wide and adds a signed APT source, so `apt upgrade` and Discover receive new versions automatically.

### RPM package (Fedora)

Download `akgthumbs-0.2.3-1.fc45.x86_64.rpm` from [Releases](https://github.com/akgeilani-tech/AKGThumbs/releases) and verify its SHA-256 before installing:

```bash
sha256sum -c akgthumbs-0.2.3-1.fc45.x86_64.rpm.sha256
sudo dnf install ./akgthumbs-0.2.3-1.fc45.x86_64.rpm
```

### User installation (no sudo)

From a copy of the repository:

```bash
./scripts/install.sh
```

It builds the binary, installs everything under `~/.local` and enables AKGThumbs in Dolphin.

## First steps

1. Restart Dolphin after installing so KIO reloads the thumbnailer.
2. Check that the **AKGThumbs** checkbox is enabled in Configure Dolphin → Interface → Previews; if it does not appear, run `AKGThumbs --enable-dolphin` and restart Dolphin.
3. Open a folder with 7z, RAR, ZIP or EPUB files and press **F5**. To choose which formats generate thumbnails, open **AKGThumbs** in Utilities or run `AKGThumbs --settings`.
4. To give a folder its own icon, place a `.folder.svg`, `.folder.png` or `.folder.ico` file inside it and choose **Aplicar icono .folder** from the right-click menu; `AKGThumbs --folder-icons <folder>` also works.

## Update and uninstall

- **.deb package:** update with `sudo apt upgrade` or Discover and uninstall with `sudo apt remove akgthumbs`.
- **RPM package:** replace the package with the new version using `sudo dnf upgrade ./akgthumbs-*.rpm` and uninstall with `sudo dnf remove akgthumbs`.
- **User installation:** re-run `./scripts/install.sh` to update; uninstall with `./scripts/uninstall.sh`.

Settings are kept in `~/.config/akgthumbs/config`. Restart Dolphin after updating.

## Project status

Active · version 0.2.3

## Help

[Report a bug](https://github.com/akgeilani-tech/AKGThumbs/issues)

## License

MIT OR Apache-2.0. See [LICENSE-MIT](LICENSE-MIT) and [LICENSE-APACHE](LICENSE-APACHE); dependency licenses are listed in [THIRD-PARTY.md](THIRD-PARTY.md).
