//! Iconos de carpeta a partir de `.folder.svg`, `.folder.png` o `.folder.ico`.
//!
//! KIO/Dolphin lee el icono personalizado de una carpeta en su archivo
//! `.directory`: `[Desktop Entry]` → `Icon=./.folder.svg`. Este módulo detecta
//! el icono dentro de la carpeta y actualiza solo esa clave, conservando el
//! resto de secciones (`[Dolphin]`, otras claves, comentarios) y el estilo de
//! saltos de línea. Las escrituras son atómicas y se serializan con un bloqueo
//! por directorio.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::{Error, Result};

/// Archivo donde KDE guarda las propiedades de la carpeta.
pub const DIRECTORY_FILE: &str = ".directory";

/// Formatos aceptados, en orden de prioridad: SVG > PNG > ICO.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FolderIcon {
    Svg,
    Png,
    Ico,
}

impl FolderIcon {
    pub const ORDER: [FolderIcon; 3] = [FolderIcon::Svg, FolderIcon::Png, FolderIcon::Ico];

    pub fn file_name(self) -> &'static str {
        match self {
            FolderIcon::Svg => ".folder.svg",
            FolderIcon::Png => ".folder.png",
            FolderIcon::Ico => ".folder.ico",
        }
    }

    /// Valor que se escribe en `Icon=` de `.directory`. KIO solo interpreta
    /// como ruta relativa un valor que empieza por `./`.
    pub fn value(self) -> &'static str {
        match self {
            FolderIcon::Svg => "./.folder.svg",
            FolderIcon::Png => "./.folder.png",
            FolderIcon::Ico => "./.folder.ico",
        }
    }
}

/// Resultado de intentar aplicar el icono de carpeta.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    Updated(FolderIcon),
    Unchanged(FolderIcon),
    NoIcon,
    Skipped(&'static str),
}

impl Outcome {
    pub fn describe(&self) -> String {
        match self {
            Outcome::Updated(icon) => {
                format!("icono aplicado (Icon={})", icon.value())
            }
            Outcome::Unchanged(icon) => {
                format!("sin cambios (Icon={})", icon.value())
            }
            Outcome::NoIcon => "sin .folder.svg, .folder.png ni .folder.ico".into(),
            Outcome::Skipped(reason) => format!("omitido: {reason}"),
        }
    }
}

/// Detecta el icono de la carpeta con prioridad SVG > PNG > ICO.
/// Solo cuenta archivos regulares no vacíos; los enlaces rotos, directorios o
/// archivos de 0 bytes se ignoran.
pub fn detect_icon(directory: &Path) -> Option<FolderIcon> {
    for icon in FolderIcon::ORDER {
        let path = directory.join(icon.file_name());
        if let Ok(metadata) = fs::metadata(&path) {
            if metadata.is_file() && metadata.len() > 0 {
                return Some(icon);
            }
        }
    }
    None
}

fn split_line(line: &str) -> (&str, &str) {
    if let Some(body) = line.strip_suffix("\r\n") {
        (body, "\r\n")
    } else if let Some(body) = line.strip_suffix('\n') {
        (body, "\n")
    } else {
        (line, "")
    }
}

fn split_lines(text: &str) -> Vec<(String, String)> {
    let mut lines = Vec::new();
    let mut rest = text;
    while !rest.is_empty() {
        if let Some(position) = rest.find('\n') {
            let (line, after) = rest.split_at(position + 1);
            let (body, ending) = split_line(line);
            lines.push((body.to_string(), ending.to_string()));
            rest = after;
        } else {
            lines.push((rest.to_string(), String::new()));
            break;
        }
    }
    lines
}

fn lines_to_string(lines: &[(String, String)]) -> String {
    let mut text = String::new();
    for (body, ending) in lines {
        text.push_str(body);
        text.push_str(ending);
    }
    text
}

fn group_name(body: &str) -> Option<&str> {
    let trimmed = body.trim();
    if trimmed.starts_with('[') && trimmed.ends_with(']') && trimmed.len() >= 2 {
        Some(trimmed)
    } else {
        None
    }
}

fn icon_value(body: &str) -> Option<&str> {
    let trimmed = body.trim_start();
    if trimmed.is_empty()
        || trimmed.starts_with('#')
        || trimmed.starts_with(';')
        || trimmed.starts_with('[')
    {
        return None;
    }
    let (key, value) = trimmed.split_once('=')?;
    (key.trim() == "Icon").then_some(value.trim())
}

/// Edita el texto de `.directory` para fijar `Icon=` en `[Desktop Entry]`.
/// Devuelve el texto resultante y si hubo cambios. Preserva el resto de
/// grupos, claves, comentarios, indentación y finales de línea.
pub fn merge_directory(existing: Option<&str>, icon: &str) -> (String, bool) {
    let raw = existing.unwrap_or("");
    let newline = if raw.contains("\r\n") { "\r\n" } else { "\n" };
    let mut lines = split_lines(raw);

    let header = lines
        .iter()
        .position(|(body, _)| group_name(body) == Some("[Desktop Entry]"));

    if let Some(header) = header {
        let end = lines
            .iter()
            .enumerate()
            .skip(header + 1)
            .find(|(_, (body, _))| group_name(body).is_some())
            .map(|(index, _)| index)
            .unwrap_or(lines.len());

        let icon_lines: Vec<usize> = (header + 1..end)
            .filter(|&index| icon_value(&lines[index].0).is_some())
            .collect();

        if icon_lines.is_empty() {
            let was_last = header + 1 == lines.len();
            if lines[header].1.is_empty() {
                lines[header].1 = newline.to_string();
            }
            let ending = if was_last {
                String::new()
            } else {
                lines[header].1.clone()
            };
            lines.insert(header + 1, (format!("Icon={icon}"), ending));
            return (lines_to_string(&lines), true);
        }

        let mut changed = false;
        for index in icon_lines {
            if icon_value(&lines[index].0) == Some(icon) {
                continue;
            }
            let body = &lines[index].0;
            let indent_len = body.len() - body.trim_start().len();
            let replacement = format!("{}Icon={icon}", &body[..indent_len]);
            lines[index].0 = replacement;
            changed = true;
        }
        return (lines_to_string(&lines), changed);
    }

    if lines.is_empty() {
        return (
            format!("[Desktop Entry]{newline}Icon={icon}{newline}"),
            true,
        );
    }

    if lines.last().is_some_and(|(_, ending)| ending.is_empty()) {
        if let Some(last) = lines.last_mut() {
            last.1 = newline.to_string();
        }
    }
    lines.push(("[Desktop Entry]".to_string(), newline.to_string()));
    lines.push((format!("Icon={icon}"), newline.to_string()));
    (lines_to_string(&lines), true)
}

enum Plan {
    Write {
        content: String,
        permissions: Option<fs::Permissions>,
    },
    Unchanged,
    Skipped(&'static str),
}

fn plan_update(directory: &Path, icon: FolderIcon) -> Result<Plan> {
    let path = directory.join(DIRECTORY_FILE);
    let existing = match fs::symlink_metadata(&path) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
        Err(error) => return Err(Error::Io(error)),
        Ok(metadata) => {
            // No reemplazar enlaces simbólicos ni otros tipos especiales.
            if !metadata.file_type().is_file() {
                return Ok(Plan::Skipped(".directory no es un archivo regular"));
            }
            let bytes = fs::read(&path)?;
            let Ok(text) = String::from_utf8(bytes) else {
                return Ok(Plan::Skipped(".directory no es UTF-8 válido"));
            };
            Some((text, metadata.permissions()))
        }
    };

    let (bom, raw, permissions) = match existing {
        Some((text, permissions)) => {
            let had_bom = text.starts_with('\u{feff}');
            let body = if had_bom { &text[3..] } else { &text };
            (had_bom, Some(body.to_string()), Some(permissions))
        }
        None => (false, None, None),
    };

    let (merged, changed) = merge_directory(raw.as_deref(), icon.value());
    if !changed {
        return Ok(Plan::Unchanged);
    }
    let content = if bom {
        format!("\u{feff}{merged}")
    } else {
        merged
    };
    Ok(Plan::Write {
        content,
        permissions,
    })
}

fn write_atomic(
    directory: &Path,
    target: &Path,
    bytes: &[u8],
    permissions: Option<fs::Permissions>,
) -> Result<()> {
    let pid = std::process::id();
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|value| value.as_nanos())
        .unwrap_or(0);
    for attempt in 0..100u32 {
        let temporary = directory.join(format!(
            "{DIRECTORY_FILE}.akgthumbs-{pid}-{stamp}-{attempt}.tmp"
        ));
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
        if let Some(permissions) = permissions {
            if let Err(error) = fs::set_permissions(&temporary, permissions) {
                let _ = fs::remove_file(&temporary);
                return Err(Error::Io(error));
            }
        }
        if let Err(error) = fs::rename(&temporary, target) {
            let _ = fs::remove_file(&temporary);
            return Err(Error::Io(error));
        }
        return Ok(());
    }
    Err(Error::Io(std::io::Error::new(
        std::io::ErrorKind::AlreadyExists,
        "no se pudo crear el archivo temporal de .directory",
    )))
}

/// Bloqueo por directorio para evitar carreras entre invocaciones concurrentes
/// de `--folder-icons` (menú contextual o CLI).
struct FolderLock {
    path: PathBuf,
}

impl FolderLock {
    fn acquire(directory: &Path) -> Result<Option<Self>> {
        Self::acquire_in(&state_root(), directory)
    }

    fn acquire_in(root: &Path, directory: &Path) -> Result<Option<Self>> {
        let absolute = crate::cache::absolute(directory)?;
        let key = crate::cache::cache_key(&absolute);
        fs::create_dir_all(root)?;
        let path = root.join(format!("folder-{key}.lock"));
        for _ in 0..2 {
            match OpenOptions::new().write(true).create_new(true).open(&path) {
                Ok(mut file) => {
                    if let Err(error) = write!(file, "{}", std::process::id()) {
                        drop(file);
                        let _ = fs::remove_file(&path);
                        return Err(Error::Io(error));
                    }
                    return Ok(Some(Self { path }));
                }
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
                    if lock_is_live(&path) {
                        return Ok(None);
                    }
                    let _ = fs::remove_file(&path);
                }
                Err(error) => return Err(Error::Io(error)),
            }
        }
        Ok(None)
    }
}

impl Drop for FolderLock {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}

fn lock_is_live(path: &Path) -> bool {
    let Ok(text) = fs::read_to_string(path) else {
        return false;
    };
    if let Ok(pid) = text.trim().parse::<u32>() {
        return Path::new("/proc").join(pid.to_string()).exists();
    }
    fs::metadata(path)
        .and_then(|metadata| metadata.modified())
        .ok()
        .and_then(|modified| modified.elapsed().ok())
        .map(|elapsed| elapsed < std::time::Duration::from_secs(2))
        .unwrap_or(false)
}

fn state_root() -> PathBuf {
    if let Some(value) = std::env::var_os("XDG_RUNTIME_DIR") {
        let path = PathBuf::from(value);
        if path.is_absolute() {
            return path.join("akgthumbs");
        }
    }
    let uid = fs::metadata("/proc/self")
        .map(|metadata| std::os::unix::fs::MetadataExt::uid(&metadata))
        .unwrap_or(0);
    std::env::temp_dir().join(format!("akgthumbs-{uid}"))
}

/// Aplica el icono de carpeta en `directory`. No hace nada si no existe
/// `.folder.svg`, `.folder.png` ni `.folder.ico`; tampoco borra un `Icon=`
/// existente en ese caso.
pub fn apply(directory: &Path) -> Result<Outcome> {
    let metadata = fs::metadata(directory)?;
    if !metadata.is_dir() {
        return Err(Error::Archive(format!(
            "no es un directorio: {}",
            directory.display()
        )));
    }
    let Some(icon) = detect_icon(directory) else {
        return Ok(Outcome::NoIcon);
    };

    match plan_update(directory, icon)? {
        Plan::Unchanged => return Ok(Outcome::Unchanged(icon)),
        Plan::Skipped(reason) => return Ok(Outcome::Skipped(reason)),
        Plan::Write { .. } => {}
    }

    let Some(_lock) = FolderLock::acquire(directory)? else {
        return Ok(Outcome::Skipped("otro proceso está actualizando .directory"));
    };
    match plan_update(directory, icon)? {
        Plan::Unchanged => Ok(Outcome::Unchanged(icon)),
        Plan::Skipped(reason) => Ok(Outcome::Skipped(reason)),
        Plan::Write {
            content,
            permissions,
        } => {
            let target = directory.join(DIRECTORY_FILE);
            write_atomic(directory, &target, content.as_bytes(), permissions)?;
            Ok(Outcome::Updated(icon))
        }
    }
}

/// Directorios a procesar: el indicado y, si `recursive`, sus subdirectorios
/// en orden determinista sin seguir enlaces simbólicos.
pub fn directories(input: &Path, recursive: bool) -> Vec<PathBuf> {
    let mut result = vec![input.to_path_buf()];
    if !recursive {
        return result;
    }
    let mut stack = vec![input.to_path_buf()];
    while let Some(directory) = stack.pop() {
        let Ok(entries) = fs::read_dir(&directory) else {
            continue;
        };
        let mut children: Vec<PathBuf> = entries
            .filter_map(|entry| entry.ok())
            .filter_map(|entry| {
                let file_type = entry.file_type().ok()?;
                (file_type.is_dir() && !file_type.is_symlink()).then(|| entry.path())
            })
            .collect();
        children.sort();
        for child in children.iter().rev() {
            stack.push(child.clone());
        }
        result.extend(children);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_dir(tag: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let directory = std::env::temp_dir().join(format!(
            "akgthumbs-folder-{tag}-{}-{nanos}",
            std::process::id()
        ));
        fs::create_dir_all(&directory).unwrap();
        directory
    }

    #[test]
    fn detects_priority_svg_png_ico() {
        let directory = temp_dir("priority");
        assert_eq!(detect_icon(&directory), None);

        fs::write(directory.join(".folder.ico"), b"ico").unwrap();
        assert_eq!(detect_icon(&directory), Some(FolderIcon::Ico));

        fs::write(directory.join(".folder.png"), b"png").unwrap();
        assert_eq!(detect_icon(&directory), Some(FolderIcon::Png));

        fs::write(directory.join(".folder.svg"), b"svg").unwrap();
        assert_eq!(detect_icon(&directory), Some(FolderIcon::Svg));

        fs::remove_dir_all(&directory).unwrap();
    }

    #[test]
    fn ignores_empty_files_directories_and_broken_links() {
        let directory = temp_dir("invalid");
        fs::write(directory.join(".folder.svg"), b"").unwrap();
        fs::create_dir(directory.join(".folder.png")).unwrap();
        std::os::unix::fs::symlink(
            directory.join("no-existe"),
            directory.join(".folder.ico"),
        )
        .unwrap();
        assert_eq!(detect_icon(&directory), None);
        fs::remove_dir_all(&directory).unwrap();
    }

    #[test]
    fn merge_creates_section_when_missing() {
        let (text, changed) = merge_directory(None, "./.folder.svg");
        assert!(changed);
        assert_eq!(text, "[Desktop Entry]\nIcon=./.folder.svg\n");

        let (text, changed) = merge_directory(Some("[Dolphin]\nViewMode=1\n"), "./.folder.png");
        assert!(changed);
        assert_eq!(
            text,
            "[Dolphin]\nViewMode=1\n[Desktop Entry]\nIcon=./.folder.png\n"
        );
    }

    #[test]
    fn merge_inserts_and_replaces_only_desktop_entry_icon() {
        let (text, changed) = merge_directory(
            Some("[Desktop Entry]\nName=Prueba\n\n[Dolphin]\nViewMode=1\nIcon=otro\n"),
            "./.folder.svg",
        );
        assert!(changed);
        assert!(text.contains("Name=Prueba"));
        assert!(text.contains("[Dolphin]\nViewMode=1\nIcon=otro\n"));
        assert!(text.contains("Icon=./.folder.svg"));

        let (text, changed) = merge_directory(
            Some("[Desktop Entry]\nName=Prueba\nIcon=folder-old\n[Dolphin]\nIcon=dolphin\n"),
            "./.folder.png",
        );
        assert!(changed);
        assert!(text.contains("Icon=./.folder.png"));
        assert!(text.contains("[Dolphin]\nIcon=dolphin\n"));
        assert!(!text.contains("folder-old"));
    }

    #[test]
    fn merge_is_idempotent_and_preserves_crlf() {
        let original = "[Desktop Entry]\r\nIcon=./.folder.svg\r\nName=Prueba\r\n";
        let (text, changed) = merge_directory(Some(original), "./.folder.svg");
        assert!(!changed);
        assert_eq!(text, original);

        let original = "[Desktop Entry]\r\nName=Prueba\r\n[Dolphin]\r\nViewMode=1\r\n";
        let (text, changed) = merge_directory(Some(original), "./.folder.svg");
        assert!(changed);
        assert!(text.contains("\r\n"));
        assert!(!text.replace("\r\n", "").contains('\n'));
        assert!(text.contains("Icon=./.folder.svg\r\n"));
    }

    #[test]
    fn merge_updates_duplicate_icon_lines_in_desktop_entry() {
        let (text, changed) = merge_directory(
            Some("[Desktop Entry]\nIcon=folder-a\nName=Prueba\nIcon=folder-b\n"),
            "./.folder.ico",
        );
        assert!(changed);
        assert_eq!(text.matches("Icon=./.folder.ico").count(), 2);
        assert!(!text.contains("folder-a"));
        assert!(!text.contains("folder-b"));
    }

    #[test]
    fn apply_creates_and_updates_preserving_other_keys() {
        let directory = temp_dir("apply");
        fs::write(directory.join(".folder.png"), b"png").unwrap();
        fs::write(
            directory.join(".directory"),
            "[Dolphin]\nViewMode=1\n[Desktop Entry]\nName=Mi carpeta\n",
        )
        .unwrap();

        assert_eq!(apply(&directory).unwrap(), Outcome::Updated(FolderIcon::Png));
        let text = fs::read_to_string(directory.join(".directory")).unwrap();
        assert!(text.contains("[Dolphin]\nViewMode=1"));
        assert!(text.contains("Name=Mi carpeta"));
        assert!(text.contains("Icon=./.folder.png"));

        assert_eq!(apply(&directory).unwrap(), Outcome::Unchanged(FolderIcon::Png));
        fs::remove_dir_all(&directory).unwrap();
    }

    #[test]
    fn apply_does_not_touch_directory_without_icon() {
        let directory = temp_dir("noicon");
        let path = directory.join(".directory");
        fs::write(&path, "[Desktop Entry]\nIcon=folder-old\n").unwrap();
        assert_eq!(apply(&directory).unwrap(), Outcome::NoIcon);
        assert_eq!(
            fs::read_to_string(&path).unwrap(),
            "[Desktop Entry]\nIcon=folder-old\n"
        );
        fs::remove_dir_all(&directory).unwrap();
    }

    #[test]
    fn apply_skips_symlink_and_non_utf8_directory_file() {
        let directory = temp_dir("skip");
        fs::write(directory.join(".folder.svg"), b"svg").unwrap();
        let target = directory.join("destino.txt");
        fs::write(&target, "[Desktop Entry]\nIcon=otro\n").unwrap();
        std::os::unix::fs::symlink(&target, directory.join(".directory")).unwrap();

        assert!(matches!(apply(&directory).unwrap(), Outcome::Skipped(_)));
        assert_eq!(
            fs::read_to_string(&target).unwrap(),
            "[Desktop Entry]\nIcon=otro\n"
        );
        fs::remove_file(directory.join(".directory")).unwrap();

        fs::write(directory.join(".directory"), [0xff, 0xfe, 0x00]).unwrap();
        assert!(matches!(apply(&directory).unwrap(), Outcome::Skipped(_)));
        fs::remove_dir_all(&directory).unwrap();
    }

    #[test]
    fn folder_lock_rejects_live_and_cleans_stale() {
        let directory = temp_dir("lock");
        let root = temp_dir("lockroot");
        let first = FolderLock::acquire_in(&root, &directory).unwrap().unwrap();
        assert!(FolderLock::acquire_in(&root, &directory).unwrap().is_none());
        drop(first);
        let second = FolderLock::acquire_in(&root, &directory).unwrap().unwrap();
        drop(second);

        // Un PID muerto deja el lock huérfano y se limpia.
        let absolute = crate::cache::absolute(&directory).unwrap();
        let path = root.join(format!("folder-{}.lock", crate::cache::cache_key(&absolute)));
        fs::write(&path, "4294967295").unwrap();
        let third = FolderLock::acquire_in(&root, &directory).unwrap();
        assert!(third.is_some());
        drop(third);
        fs::remove_dir_all(&directory).unwrap();
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn directories_lists_recursive_without_following_symlinks() {
        let root = temp_dir("tree");
        let child = root.join("hijo");
        let nested = child.join("nieto");
        fs::create_dir_all(&nested).unwrap();
        let linked = root.join("enlace");
        std::os::unix::fs::symlink(&child, &linked).unwrap();

        let listed = directories(&root, true);
        assert!(listed.contains(&root));
        assert!(listed.contains(&child));
        assert!(listed.contains(&nested));
        assert!(!listed.contains(&linked));
        assert_eq!(directories(&root, false), vec![root.clone()]);
        fs::remove_dir_all(&root).unwrap();
    }
}
