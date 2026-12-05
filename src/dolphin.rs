//! Integración con la lista de vistas previas de Dolphin.
//!
//! Dolphin solo usa los thumbnailers incluidos en `[PreviewSettings] Plugins`
//! de `dolphinrc`. Si la clave no existe, Dolphin habilita todos los
//! thumbnailers disponibles; si existe (por ejemplo, copiada desde
//! `/etc/skel` o de un equipo anterior), los ausentes se ignoran sin aviso.

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::{Error, Result};

/// Id del thumbnailer instalado; coincide con el nombre del `.thumbnailer`.
pub const PLUGIN_ID: &str = "AKGThumbs";

/// Ids de versiones anteriores que se retiran al fusionar.
const LEGACY_IDS: [&str; 2] = ["AKGThumbs-Linux", "darkthumbs-linux"];

/// Resultado de `enable`, para decidir el mensaje sin repetir la lógica.
#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    /// No hay `dolphinrc`: Dolphin usará todos los thumbnailers por defecto.
    NoConfig,
    /// `dolphinrc` existe pero no tiene `[PreviewSettings] Plugins`.
    NoPlugins,
    /// La lista existe pero está vacía: el usuario desactivó las vistas previas.
    EmptyPlugins,
    /// AKGThumbs ya estaba en la lista.
    AlreadyEnabled,
    /// Se añadió AKGThumbs; contiene el valor final.
    Added(String),
}

/// Añade AKGThumbs a `[PreviewSettings] Plugins` de `dolphinrc`, si procede.
///
/// No crea `dolphinrc` ni la lista cuando no existen: en ese caso Dolphin ya
/// habilita todos los thumbnailers. Si la lista está vacía se respeta la
/// decisión del usuario.
pub fn enable() -> Result<Outcome> {
    let Some(path) = config_path() else {
        return Ok(Outcome::NoConfig);
    };
    let text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Ok(Outcome::NoConfig);
        }
        Err(error) => return Err(Error::Io(error)),
    };
    let Some(current) = find_plugins(&text) else {
        return Ok(Outcome::NoPlugins);
    };
    if current.trim().is_empty() {
        return Ok(Outcome::EmptyPlugins);
    }
    let Some(merged) = merge_plugins(&current) else {
        return Ok(Outcome::AlreadyEnabled);
    };
    write_plugins(&path, &merged)?;
    Ok(Outcome::Added(merged))
}

/// `$XDG_CONFIG_HOME/dolphinrc` o `~/.config/dolphinrc`.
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
    Some(base.join("dolphinrc"))
}

/// Devuelve el valor de `Plugins` dentro de `[PreviewSettings]`, sin comentarios.
pub fn find_plugins(text: &str) -> Option<String> {
    let mut in_section = false;
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            in_section = trimmed == "[PreviewSettings]";
            continue;
        }
        if in_section {
            if let Some(value) = trimmed.strip_prefix("Plugins=") {
                return Some(value.trim().to_string());
            }
        }
    }
    None
}

/// Fusiona AKGThumbs con una lista de ids separados por comas.
///
/// Devuelve `None` si no hay cambios que escribir. Una lista vacía devuelve
/// `None`: significa que el usuario desactivó todas las vistas previas y no se
/// sobrescribe. Los ids antiguos se retiran siempre.
pub fn merge_plugins(current: &str) -> Option<String> {
    let original: Vec<String> = current
        .split(',')
        .map(str::trim)
        .filter(|id| !id.is_empty())
        .map(str::to_string)
        .collect();
    if original.is_empty() {
        return None;
    }

    let mut cleaned: Vec<String> = original
        .iter()
        .filter(|id| !LEGACY_IDS.contains(&id.as_str()))
        .cloned()
        .collect();

    if cleaned.iter().any(|id| id == PLUGIN_ID) {
        // Solo hay cambio si se retiró algún id antiguo.
        return (cleaned.len() != original.len()).then(|| cleaned.join(","));
    }

    cleaned.push(PLUGIN_ID.to_string());
    Some(cleaned.join(","))
}

/// Sustituye la línea `Plugins=` de `[PreviewSettings]` conservando el resto.
///
/// Devuelve `None` si no encuentra la clave (no se debe inventar la sección).
pub fn replace_plugins(text: &str, value: &str) -> Option<String> {
    let mut output = String::with_capacity(text.len() + value.len());
    let mut in_section = false;
    let mut replaced = false;

    for line in text.split_inclusive('\n') {
        let body = line.trim_end_matches(['\n', '\r']);
        let trimmed = body.trim_start();
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            in_section = trimmed == "[PreviewSettings]";
        } else if in_section && !replaced && trimmed.starts_with("Plugins=") {
            let indent = &body[..body.len() - trimmed.len()];
            let ending = &line[body.len()..];
            output.push_str(indent);
            output.push_str("Plugins=");
            output.push_str(value);
            output.push_str(ending);
            replaced = true;
            continue;
        }
        output.push_str(line);
    }

    replaced.then_some(output)
}

/// Escribe con `kwriteconfig6` (respeta el bloqueo de KConfig) y, si no está,
/// edita el INI directamente con un reemplazo atómico.
fn write_plugins(path: &Path, value: &str) -> Result<()> {
    let written = Command::new("kwriteconfig6")
        .arg("--file")
        .arg(path)
        .arg("--group")
        .arg("PreviewSettings")
        .arg("--key")
        .arg("Plugins")
        .arg(value)
        .status();
    match written {
        Ok(status) if status.success() => return Ok(()),
        Ok(_) | Err(_) => {}
    }

    let text = std::fs::read_to_string(path)?;
    let updated = replace_plugins(&text, value).ok_or_else(|| {
        Error::Archive(format!(
            "no se encontró [PreviewSettings] Plugins en {}",
            path.display()
        ))
    })?;
    let temporary = path.with_extension("akgthumbs.tmp");
    std::fs::write(&temporary, updated)?;
    std::fs::rename(&temporary, path)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const SKEL: &str = "\
[General]
RememberOpenedTabs=false

[PreviewSettings]
Plugins=appimagethumbnail,comicbookthumbnail,ffmpegthumbs

[Toolbar mainToolBar]
ToolButtonStyle=IconOnly
";

    #[test]
    fn finds_plugins_only_in_preview_section() {
        let text = "[Other]\nPlugins=no\n[PreviewSettings]\nPlugins=a,b\n";
        assert_eq!(find_plugins(text).as_deref(), Some("a,b"));
        assert_eq!(find_plugins("[General]\nPlugins=a,b\n"), None);
    }

    #[test]
    fn adds_plugin_at_the_end() {
        assert_eq!(
            merge_plugins("a,b,c").as_deref(),
            Some("a,b,c,AKGThumbs")
        );
    }

    #[test]
    fn leaves_already_enabled_list_unchanged() {
        assert_eq!(merge_plugins("a,AKGThumbs,b"), None);
    }

    #[test]
    fn replaces_legacy_ids() {
        assert_eq!(
            merge_plugins("AKGThumbs-Linux,darkthumbs-linux,zip").as_deref(),
            Some("zip,AKGThumbs")
        );
    }

    #[test]
    fn removes_legacy_ids_even_with_the_new_one() {
        assert_eq!(
            merge_plugins("AKGThumbs,darkthumbs-linux").as_deref(),
            Some("AKGThumbs")
        );
        assert_eq!(merge_plugins("AKGThumbs"), None);
    }

    #[test]
    fn respects_an_empty_list() {
        assert_eq!(merge_plugins(""), None);
        assert_eq!(merge_plugins("  ,  "), None);
    }

    #[test]
    fn rewrites_only_the_plugins_line() {
        let updated = replace_plugins(SKEL, "x,AKGThumbs").unwrap();
        assert!(updated.contains("[PreviewSettings]\nPlugins=x,AKGThumbs\n"));
        assert!(updated.contains("RememberOpenedTabs=false"));
        assert!(updated.contains("ToolButtonStyle=IconOnly"));
        assert_eq!(updated.matches("Plugins=").count(), 1);
    }

    #[test]
    fn keeps_crlf_line_endings() {
        let text = "[PreviewSettings]\r\nPlugins=a,b\r\n[Other]\r\nx=1\r\n";
        let updated = replace_plugins(text, "a,b,AKGThumbs").unwrap();
        assert_eq!(
            updated,
            "[PreviewSettings]\r\nPlugins=a,b,AKGThumbs\r\n[Other]\r\nx=1\r\n"
        );
    }

    #[test]
    fn does_not_invent_a_missing_key() {
        let text = "[PreviewSettings]\nOther=1\n";
        assert_eq!(replace_plugins(text, "AKGThumbs"), None);
    }

    #[test]
    fn end_to_end_merge_with_skeleton() {
        let current = find_plugins(SKEL).unwrap();
        let merged = merge_plugins(&current).unwrap();
        let updated = replace_plugins(SKEL, &merged).unwrap();
        assert_eq!(find_plugins(&updated).as_deref(), Some(merged.as_str()));
        assert!(merged.ends_with(",AKGThumbs"));
    }
}
