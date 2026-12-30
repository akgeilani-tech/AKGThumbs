//! Tipos de archivo configurables y diálogo de ajustes.
//!
//! KIO llama al binario para cada miniatura; el binario consulta
//! `~/.config/akgthumbs/config` y termina en silencio si el tipo está
//! deshabilitado. La interfaz es el helper Qt `AKGThumbs-settings`; si no está
//! instalado, se recurre a `kdialog`.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::{Error, Result};

/// Tipos de archivo que AKGThumbs sabe generar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Format {
    Cbr,
    Cbz,
    Cb7,
    Epub,
    Rar,
    Zip,
    SevenZ,
}

impl Format {
    /// Orden que se muestra en la interfaz.
    pub const ALL: [Format; 7] = [
        Format::Cbr,
        Format::Cbz,
        Format::Cb7,
        Format::Epub,
        Format::Rar,
        Format::Zip,
        Format::SevenZ,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Format::Cbr => "cbr",
            Format::Cbz => "cbz",
            Format::Cb7 => "cb7",
            Format::Epub => "epub",
            Format::Rar => "rar",
            Format::Zip => "zip",
            Format::SevenZ => "7z",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Format::Cbr => "CBR Image Archives",
            Format::Cbz => "CBZ Image Archives",
            Format::Cb7 => "CB7 Image Archives",
            Format::Epub => "EPUB ebooks",
            Format::Rar => "RAR Archives",
            Format::Zip => "ZIP Archives",
            Format::SevenZ => "7z Archives",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        match id {
            "cbr" => Some(Format::Cbr),
            "cbz" => Some(Format::Cbz),
            "cb7" => Some(Format::Cb7),
            "epub" => Some(Format::Epub),
            "rar" => Some(Format::Rar),
            "zip" => Some(Format::Zip),
            "7z" => Some(Format::SevenZ),
            _ => None,
        }
    }

    pub fn from_extension(extension: &str) -> Option<Self> {
        match extension.to_ascii_lowercase().as_str() {
            "cbr" => Some(Format::Cbr),
            "cbz" => Some(Format::Cbz),
            "cb7" => Some(Format::Cb7),
            "epub" => Some(Format::Epub),
            "rar" => Some(Format::Rar),
            "zip" => Some(Format::Zip),
            "7z" => Some(Format::SevenZ),
            _ => None,
        }
    }
}

/// Conjunto de tipos habilitados. Si no hay configuración, todos lo están.
/// Las opciones de archivos muy grandes se conservan en el mismo archivo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Settings {
    enabled: BTreeSet<Format>,
    pub large_files_enabled: bool,
    pub large_files_confirm: bool,
    pub folder_icons_enabled: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            enabled: Format::ALL.into_iter().collect(),
            large_files_enabled: true,
            large_files_confirm: true,
            folder_icons_enabled: true,
        }
    }
}

impl Settings {
    pub fn is_enabled(&self, format: Format) -> bool {
        self.enabled.contains(&format)
    }

    pub fn set_enabled(&mut self, format: Format, enabled: bool) {
        if enabled {
            self.enabled.insert(format);
        } else {
            self.enabled.remove(&format);
        }
    }

    /// Un archivo sin extensión conocida se deja pasar: `archive::detect`
    /// decidirá por firma o devolverá un error claro.
    pub fn allows_path(&self, path: &Path) -> bool {
        let Some(extension) = path.extension().and_then(|value| value.to_str()) else {
            return true;
        };
        match Format::from_extension(extension) {
            Some(format) => self.is_enabled(format),
            None => true,
        }
    }

    pub fn parse(text: &str) -> Self {
        let mut settings = Self::default();
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            let key = key.trim();
            let value = value.trim().to_ascii_lowercase();
            let parsed = match value.as_str() {
                "true" | "1" | "yes" | "on" => Some(true),
                "false" | "0" | "no" | "off" => Some(false),
                _ => None,
            };
            if key == "large_enabled" {
                if let Some(value) = parsed {
                    settings.large_files_enabled = value;
                }
                continue;
            }
            if key == "large_confirm" {
                if let Some(value) = parsed {
                    settings.large_files_confirm = value;
                }
                continue;
            }
            if key == "folder_icons_enabled" {
                if let Some(value) = parsed {
                    settings.folder_icons_enabled = value;
                }
                continue;
            }
            let Some(format) = Format::from_id(key) else {
                continue;
            };
            if let Some(value) = parsed {
                settings.set_enabled(format, value);
            }
        }
        settings
    }

    pub fn to_config(&self) -> String {
        let mut text = String::from(
            "# AKGThumbs: tipos de archivo con miniatura habilitada.\n\
             # Editable desde AKGThumbs --settings.\n",
        );
        for format in Format::ALL {
            text.push_str(format.id());
            text.push('=');
            text.push_str(if self.is_enabled(format) {
                "true"
            } else {
                "false"
            });
            text.push('\n');
        }
        text.push_str(
            "\n# Habilitar miniaturas de archivos muy grandes (lentas o con errores rápidos).\n",
        );
        text.push_str("large_enabled=");
        text.push_str(if self.large_files_enabled {
            "true"
        } else {
            "false"
        });
        text.push_str("\n# Mostrar diálogo de confirmación antes de generarlas en segundo plano.\n");
        text.push_str("large_confirm=");
        text.push_str(if self.large_files_confirm {
            "true"
        } else {
            "false"
        });
        text.push('\n');
        text.push_str(
            "\n# Usar .folder.svg, .folder.png o .folder.ico como icono de la carpeta.\n",
        );
        text.push_str("folder_icons_enabled=");
        text.push_str(if self.folder_icons_enabled {
            "true"
        } else {
            "false"
        });
        text.push('\n');
        text
    }

    pub fn load() -> Self {
        let Some(path) = config_path() else {
            return Self::default();
        };
        match std::fs::read_to_string(path) {
            Ok(text) => Self::parse(&text),
            Err(_) => Self::default(),
        }
    }

    pub fn save(&self) -> Result<()> {
        let Some(path) = config_path() else {
            return Err(Error::Archive(
                "no se pudo determinar el directorio de configuración".into(),
            ));
        };
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let temporary = path.with_extension("tmp");
        std::fs::write(&temporary, self.to_config())?;
        std::fs::rename(&temporary, &path)?;
        Ok(())
    }
}

/// Ruta de la configuración: `$XDG_CONFIG_HOME/akgthumbs/config` o
/// `~/.config/akgthumbs/config`.
pub fn config_path() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .or_else(|| {
            std::env::var_os("HOME")
                .map(PathBuf::from)
                .filter(|path| !path.as_os_str().is_empty())
                .map(|home| home.join(".config"))
        })?;
    Some(base.join("akgthumbs").join("config"))
}

/// Abre la ventana de configuración. Prefiere `AKGThumbs-settings` (Qt, con
/// botón «Acerca de») y usa `kdialog` si no está instalado.
pub fn run_dialog() -> Result<()> {
    if let Some(helper) = helper_path() {
        if let Ok(status) = Command::new(&helper).status() {
            if status.success() {
                return Ok(());
            }
            // El helper no pudo arrancar (p. ej. falta libqt6widgets6):
            // se usa kdialog como respaldo.
        }
    }

    let settings = Settings::load();
    let Some(selection) = choose_formats(&settings)? else {
        return Ok(());
    };

    let mut updated = settings.clone();
    updated.enabled.clear();
    for format in Format::ALL {
        updated.set_enabled(format, selection.formats.contains(&format));
    }
    updated.folder_icons_enabled = selection.folder_icons_enabled;
    updated.save()?;
    popup("AKGThumbs: configuración guardada. Pulsa F5 en Dolphin.");
    Ok(())
}

/// El helper se instala junto al binario principal.
fn helper_path() -> Option<PathBuf> {
    let executable = std::env::current_exe().ok()?;
    let helper = executable.parent()?.join("AKGThumbs-settings");
    helper.is_file().then_some(helper)
}

struct KdialogSelection {
    formats: BTreeSet<Format>,
    folder_icons_enabled: bool,
}

/// Lanza `kdialog --checklist`. `None` significa que el usuario canceló.
/// KDialog 26.04 no admite botón extra `?`, así que la ayuda de los iconos de
/// carpeta se muestra en el texto del diálogo.
fn choose_formats(settings: &Settings) -> Result<Option<KdialogSelection>> {
    let mut command = Command::new("kdialog");
    command
        .arg("--title")
        .arg("AKGThumbs")
        .arg("--icon")
        .arg("akgthumbs")
        .arg("--separate-output")
        .arg("--checklist")
        .arg(
            "Tipos de archivo\n\n\
             Iconos de carpeta: coloca un archivo .folder.svg, .folder.png o \
             .folder.ico dentro de la carpeta (prioridad .svg > .png > .ico). \
             AKGThumbs actualiza su .directory; pulsa F5 en Dolphin para verlo.",
        );
    for format in Format::ALL {
        command
            .arg(format.id())
            .arg(format.label())
            .arg(if settings.is_enabled(format) {
                "on"
            } else {
                "off"
            });
    }
    command
        .arg("folder_icons_enabled")
        .arg("Iconos de carpeta (.folder.svg/.png/.ico)")
        .arg(if settings.folder_icons_enabled {
            "on"
        } else {
            "off"
        });

    let output = match command.output() {
        Ok(output) => output,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Err(Error::Archive(
                "kdialog no está instalado; instala el paquete kdialog".into(),
            ));
        }
        Err(error) => return Err(Error::Io(error)),
    };

    match output.status.code() {
        Some(0) => {
            let mut formats = BTreeSet::new();
            let mut folder_icons_enabled = false;
            for line in String::from_utf8_lossy(&output.stdout).lines() {
                let line = line.trim();
                if line == "folder_icons_enabled" {
                    folder_icons_enabled = true;
                } else if let Some(format) = Format::from_id(line) {
                    formats.insert(format);
                }
            }
            Ok(Some(KdialogSelection {
                formats,
                folder_icons_enabled,
            }))
        }
        Some(1) => Ok(None),
        _ => {
            let detail = String::from_utf8_lossy(&output.stderr);
            Err(Error::Archive(format!(
                "kdialog falló: {}",
                detail.trim()
            )))
        }
    }
}

/// Aviso breve; no debe impedir guardar la configuración si falla.
fn popup(message: &str) {
    let _ = Command::new("kdialog")
        .arg("--title")
        .arg("AKGThumbs")
        .arg("--passivepopup")
        .arg(message)
        .arg("3")
        .spawn();
}

/// Texto de diagnóstico para `--formats` (sin abrir ventana).
pub fn report() -> String {
    let settings = Settings::load();
    let mut text = String::from("Tipos de archivo habilitados:\n");
    for format in Format::ALL {
        text.push_str(if settings.is_enabled(format) {
            "  [x] "
        } else {
            "  [ ] "
        });
        text.push_str(format.label());
        text.push('\n');
    }
    text.push_str(&format!(
        "\nArchivos muy grandes: {}\nDiálogo de confirmación: {}\n",
        if settings.large_files_enabled {
            "habilitado"
        } else {
            "deshabilitado"
        },
        if settings.large_files_confirm {
            "sí"
        } else {
            "no"
        }
    ));
    text.push_str(&format!(
        "Iconos de carpeta (.folder.svg, .folder.png o .folder.ico): {}\n",
        if settings.folder_icons_enabled {
            "habilitado"
        } else {
            "deshabilitado"
        }
    ));
    match config_path() {
        Some(path) => {
            text.push_str(&format!("\nConfiguración: {}\n", path.display()));
        }
        None => text.push_str("\nConfiguración: (sin ruta XDG/HOME)\n"),
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_format_roundtrips_by_id() {
        for format in Format::ALL {
            assert_eq!(Format::from_id(format.id()), Some(format));
        }
    }

    #[test]
    fn extensions_are_case_insensitive() {
        assert_eq!(Format::from_extension("CBZ"), Some(Format::Cbz));
        assert_eq!(Format::from_extension("7z"), Some(Format::SevenZ));
        assert_eq!(Format::from_extension("txt"), None);
    }

    #[test]
    fn default_enables_everything() {
        let settings = Settings::default();
        for format in Format::ALL {
            assert!(settings.is_enabled(format));
        }
    }

    #[test]
    fn parses_and_ignores_unknown_keys() {
        let settings = Settings::parse(
            "cbr=false\n\
             zip=no\n\
             7z=off\n\
             epub=true\n\
             desconocido=false\n\
             rar=quizá\n",
        );
        assert!(!settings.is_enabled(Format::Cbr));
        assert!(!settings.is_enabled(Format::Zip));
        assert!(!settings.is_enabled(Format::SevenZ));
        assert!(settings.is_enabled(Format::Epub));
        assert!(settings.is_enabled(Format::Rar));
        assert!(settings.is_enabled(Format::Cbz));
    }

    #[test]
    fn config_roundtrips() {
        let mut settings = Settings::default();
        settings.set_enabled(Format::Zip, false);
        settings.set_enabled(Format::Cb7, false);
        settings.large_files_enabled = false;
        settings.large_files_confirm = false;
        settings.folder_icons_enabled = false;
        let parsed = Settings::parse(&settings.to_config());
        assert_eq!(parsed, settings);
    }

    #[test]
    fn parses_folder_icons_option_defaults_to_enabled() {
        assert!(Settings::default().folder_icons_enabled);
        assert!(Settings::parse("zip=true\n").folder_icons_enabled);
        for value in ["false", "0", "no", "off"] {
            let settings = Settings::parse(&format!("folder_icons_enabled={value}\n"));
            assert!(!settings.folder_icons_enabled, "valor: {value}");
        }
        for value in ["true", "1", "yes", "on"] {
            let settings = Settings::parse(&format!("folder_icons_enabled={value}\n"));
            assert!(settings.folder_icons_enabled, "valor: {value}");
        }
        let report = report();
        assert!(report.contains("Iconos de carpeta"));
    }

    #[test]
    fn parses_large_file_options() {
        let settings = Settings::parse(
            "large_enabled=false\n\
             large_confirm=off\n\
             zip=false\n",
        );
        assert!(!settings.large_files_enabled);
        assert!(!settings.large_files_confirm);
        assert!(!settings.is_enabled(Format::Zip));

        let defaults = Settings::parse("zip=true\n");
        assert!(defaults.large_files_enabled);
        assert!(defaults.large_files_confirm);
    }

    #[test]
    fn filters_by_extension() {
        let mut settings = Settings::default();
        settings.set_enabled(Format::Cbz, false);
        assert!(!settings.allows_path(Path::new("comic.CBZ")));
        assert!(settings.allows_path(Path::new("comic.zip")));
        assert!(settings.allows_path(Path::new("notas.txt")));
        assert!(settings.allows_path(Path::new("sin-extension")));
    }
}
