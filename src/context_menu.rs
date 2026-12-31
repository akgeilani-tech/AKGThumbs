//! Menú contextual de Dolphin para aplicar el icono `.folder.*` de una
//! carpeta seleccionada.
//!
//! La acción se instala en los menús de servicios del usuario
//! (`$XDG_DATA_HOME/kio/servicemenus/`) y llama a
//! `AKGThumbs --folder-icons --confirm <carpeta>`. Se activa o desactiva desde
//! la casilla `folder_context_menu_enabled` de la configuración.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::folder::{self, FolderIcon};
use crate::settings::Settings;
use crate::{Error, Result};

pub const MENU_FILE: &str = "akgthumbs-folder-icon.desktop";

/// Ruta del menú de servicios del usuario:
/// `$XDG_DATA_HOME/kio/servicemenus/akgthumbs-folder-icon.desktop` o
/// `~/.local/share/kio/servicemenus/akgthumbs-folder-icon.desktop`.
pub fn menu_path() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .or_else(|| {
            std::env::var_os("HOME")
                .map(PathBuf::from)
                .filter(|path| !path.as_os_str().is_empty())
                .map(|home| home.join(".local").join("share"))
        })?;
    Some(base.join("kio").join("servicemenus").join(MENU_FILE))
}

fn quote_exec(path: &Path) -> String {
    let text = path.to_string_lossy();
    // En Exec, `%` literal se escribe `%%`; dentro de comillas dobles se
    // escapan `\`, `"`, `$` y backtick (especificación Desktop Entry).
    let escaped = text
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('$', "\\$")
        .replace('`', "\\`")
        .replace('%', "%%");
    let needs_quotes = text.chars().any(|character| {
        character.is_whitespace()
            || matches!(
                character,
                '"' | '\''
                    | '\\'
                    | '$'
                    | '`'
                    | '%'
                    | '#'
                    | ';'
                    | '&'
                    | '|'
                    | '<'
                    | '>'
                    | '('
                    | ')'
                    | '{'
                    | '}'
                    | '['
                    | ']'
                    | '*'
                    | '?'
                    | '~'
            )
    });
    if needs_quotes {
        format!("\"{escaped}\"")
    } else {
        escaped
    }
}

/// Garantiza que el destino no sea un enlace simbólico ni un tipo especial.
fn ensure_regular_or_absent(path: &Path) -> Result<()> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if !metadata.file_type().is_file() => Err(Error::Archive(format!(
            "{} no es un archivo regular",
            path.display()
        ))),
        Ok(_) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(Error::Io(error)),
    }
}

/// Contenido del `.desktop` de menú de servicios para el binario indicado.
pub fn menu_template(executable: &Path) -> String {
    format!(
        "[Desktop Entry]\n\
         Type=Service\n\
         ServiceTypes=KonqPopupMenu/Plugin\n\
         MimeType=inode/directory;\n\
         X-KDE-ServiceTypes=KonqPopupMenu/Plugin\n\
         X-KDE-Protocols=file\n\
         X-KDE-MaxNumberOfUrls=1\n\
         Actions=akgthumbsFolderIcon;\n\
         \n\
         [Desktop Action akgthumbsFolderIcon]\n\
         Name=Aplicar icono .folder\n\
         Icon=akgthumbs\n\
         Exec={} --folder-icons --confirm %f\n",
        quote_exec(executable)
    )
}

fn write_atomic(path: &Path, bytes: &[u8]) -> Result<()> {
    let parent = path.parent().ok_or_else(|| {
        Error::Archive(format!("ruta sin directorio padre: {}", path.display()))
    })?;
    fs::create_dir_all(parent)?;
    let pid = std::process::id();
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|value| value.as_nanos())
        .unwrap_or(0);
    for attempt in 0..100u32 {
        let temporary = parent.join(format!(".{MENU_FILE}.{pid}-{stamp}-{attempt}.tmp"));
        let mut file = match OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temporary)
        {
            Ok(file) => file,
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(Error::Io(error)),
        };
        if let Err(error) = file.write_all(bytes).and_then(|_| file.flush()) {
            drop(file);
            let _ = fs::remove_file(&temporary);
            return Err(Error::Io(error));
        }
        drop(file);
        // KIO solo autoriza los menús de servicios de usuario si el .desktop
        // tiene el bit de ejecución; sin él Dolphin muestra «No dispone de
        // autorización para ejecutar este archivo».
        if let Err(error) =
            fs::set_permissions(&temporary, fs::Permissions::from_mode(0o755))
        {
            let _ = fs::remove_file(&temporary);
            return Err(Error::Io(error));
        }
        if let Err(error) = fs::rename(&temporary, path) {
            let _ = fs::remove_file(&temporary);
            return Err(Error::Io(error));
        }
        return Ok(());
    }
    Err(Error::Io(std::io::Error::new(
        std::io::ErrorKind::AlreadyExists,
        "no se pudo crear el temporal del menú contextual",
    )))
}

fn refresh_services() {
    let _ = Command::new("kbuildsycoca6")
        .arg("--noincremental")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
}

/// Instala o retira el menú contextual según `enabled`.
pub fn sync(enabled: bool) -> Result<bool> {
    let path = menu_path()
        .ok_or_else(|| Error::Archive("no se pudo determinar el directorio de datos".into()))?;
    ensure_regular_or_absent(&path)?;
    if enabled {
        let executable = std::env::current_exe()?;
        let content = menu_template(&executable);
        if fs::read_to_string(&path).ok().as_deref() == Some(content.as_str()) {
            let executable_bit = fs::metadata(&path)
                .map(|metadata| metadata.permissions().mode() & 0o111 != 0)
                .unwrap_or(false);
            if executable_bit {
                return Ok(false);
            }
            fs::set_permissions(&path, fs::Permissions::from_mode(0o755))?;
            refresh_services();
            return Ok(true);
        }
        write_atomic(&path, content.as_bytes())?;
        refresh_services();
        Ok(true)
    } else {
        match fs::remove_file(&path) {
            Ok(()) => {
                refresh_services();
                Ok(true)
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
            Err(error) => Err(Error::Io(error)),
        }
    }
}

/// Aplica el estado guardado en la configuración.
pub fn sync_from_settings() -> Result<bool> {
    sync(Settings::load().folder_context_menu_enabled)
}

/// Muestra un error al usuario por diálogo (`kdialog` o `zenity`), sin fallar si
/// no hay ninguno; la ruta del menú no tiene terminal visible.
pub fn show_error(message: &str) {
    if Command::new("kdialog")
        .args(["--title", "AKGThumbs", "--icon", "akgthumbs", "--error", message])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|status| status.success())
    {
        return;
    }
    let _ = Command::new("zenity")
        .args([
            "--error",
            "--no-markup",
            "--title=AKGThumbs",
            &format!("--text={message}"),
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
}

/// Pregunta al usuario antes de aplicar el icono. Devuelve `true` solo si
/// confirma explícitamente.
pub fn confirm(directory: &Path, icon: FolderIcon) -> Result<bool> {
    let message = format!(
        "¿Aplicar el icono {} a la carpeta «{}»?\n\n\
         Se creará o actualizará {} con Icon={}.",
        icon.file_name(),
        directory.display(),
        folder::DIRECTORY_FILE,
        icon.value()
    );

    match kdialog_yes_no(&message) {
        Ok(Some(answer)) => Ok(answer),
        Ok(None) => match zenity_question(&message) {
            Ok(answer) => Ok(answer),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Err(Error::Archive(
                "no hay kdialog ni zenity para pedir confirmación".into(),
            )),
            Err(error) => Err(Error::Io(error)),
        },
        Err(error) => Err(Error::Io(error)),
    }
}

/// `Ok(None)` si `kdialog` no está instalado; `Ok(Some(bool))` con la respuesta.
fn kdialog_yes_no(message: &str) -> std::io::Result<Option<bool>> {
    let status = match Command::new("kdialog")
        .args(["--title", "AKGThumbs", "--icon", "akgthumbs", "--yesno", message])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
    {
        Ok(status) => status,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error),
    };
    match status.code() {
        Some(0) => Ok(Some(true)),
        Some(1) => Ok(Some(false)),
        Some(code) => Err(std::io::Error::other(format!(
            "kdialog falló con código {code}"
        ))),
        None => Err(std::io::Error::other("kdialog terminó por señal")),
    }
}

fn zenity_question(message: &str) -> std::io::Result<bool> {
    let status = Command::new("zenity")
        .args([
            "--question",
            "--no-markup",
            "--title=AKGThumbs",
            &format!("--text={message}"),
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()?;
    Ok(status.success())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn template_has_folder_action_and_confirm_flag() {
        let text = menu_template(Path::new("/usr/bin/AKGThumbs"));
        assert!(text.contains("MimeType=inode/directory;"));
        assert!(text.contains("X-KDE-MaxNumberOfUrls=1"));
        assert!(text.contains("Name=Aplicar icono .folder"));
        assert!(text.contains("Exec=/usr/bin/AKGThumbs --folder-icons --confirm %f"));
    }

    #[test]
    fn template_quotes_executable_with_spaces_and_special_chars() {
        let text = menu_template(Path::new("/ruta con espacios/AKGThumbs"));
        assert!(text.contains("Exec=\"/ruta con espacios/AKGThumbs\" --folder-icons --confirm %f"));

        let escaped = quote_exec(Path::new("/opt/a$b`c%20/AKGThumbs"));
        assert_eq!(escaped, "\"/opt/a\\$b\\`c%%20/AKGThumbs\"");
    }
}
