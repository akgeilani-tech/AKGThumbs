pub mod rar;
pub mod sevenz;
pub mod zip;

use std::fs::File;
use std::io::Read;
use std::path::Path;

use crate::select::EntryMeta;
use crate::{Error, Result};

/// Formato detectado. La firma binaria tiene prioridad sobre la extensión.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Zip,
    SevenZ,
    Rar,
}

impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Kind::Zip => "ZIP",
            Kind::SevenZ => "7z",
            Kind::Rar => "RAR",
        }
    }
}

pub fn detect(path: &Path) -> Result<Kind> {
    let mut file = File::open(path)?;
    let mut magic = [0u8; 8];
    let read = file.read(&mut magic)?;
    let magic = &magic[..read];

    if magic.starts_with(b"7z\xBC\xAF\x27\x1C") {
        return Ok(Kind::SevenZ);
    }
    if magic.starts_with(b"Rar!\x1A\x07") {
        return Ok(Kind::Rar);
    }
    if magic.starts_with(b"PK\x03\x04")
        || magic.starts_with(b"PK\x05\x06")
        || magic.starts_with(b"PK\x07\x08")
    {
        return Ok(Kind::Zip);
    }

    let extension = path
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();

    match extension.as_str() {
        "zip" | "cbz" | "epub" => Ok(Kind::Zip),
        "7z" | "cb7" => Ok(Kind::SevenZ),
        "rar" | "cbr" => Ok(Kind::Rar),
        _ => Err(Error::Unsupported(format!(
            "no se reconoce el formato de {}",
            path.display()
        ))),
    }
}

/// Indica si el nombre de archivo corresponde a un archivo dividido en partes
/// o a un volumen de un archivo multivolumen.
pub fn is_multipart_path(path: &Path) -> bool {
    let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
        return false;
    };
    let lower = name.to_ascii_lowercase();

    // 7z.001, zip.002, rar.003, cbz.001...
    if let Some((stem, extension)) = lower.rsplit_once('.') {
        if extension.len() >= 3 && extension.chars().all(|character| character.is_ascii_digit()) {
            if let Some((_, archive_extension)) = stem.rsplit_once('.') {
                if matches!(
                    archive_extension,
                    "7z" | "zip" | "rar" | "cbz" | "cb7" | "cbr"
                ) {
                    return true;
                }
            }
        }
    }

    // name.part1.rar, name.part01.7z, name.part2.zip...
    if let Some((stem, extension)) = lower.rsplit_once('.') {
        if matches!(extension, "7z" | "zip" | "rar" | "cbz" | "cb7" | "cbr") {
            if let Some(start) = stem.rfind(".part") {
                let rest = &stem[start + 5..];
                if !rest.is_empty()
                    && rest.chars().all(|character| character.is_ascii_digit())
                {
                    return true;
                }
            }
        }
    }

    // Volúmenes antiguos de RAR (archivo.r00) y de ZIP (archivo.z01).
    if let Some((_, extension)) = lower.rsplit_once('.') {
        let bytes = extension.as_bytes();
        if bytes.len() == 3
            && matches!(bytes[0], b'r' | b'z')
            && bytes[1].is_ascii_digit()
            && bytes[2].is_ascii_digit()
        {
            return true;
        }
    }

    false
}

pub fn list(path: &Path) -> Result<Vec<EntryMeta>> {
    match detect(path)? {
        Kind::Zip => zip::list(path),
        Kind::SevenZ => sevenz::list(path),
        Kind::Rar => rar::list(path),
    }
}

/// Lista metadatos, elige una única imagen y extrae solo esa entrada.
pub fn extract_cover(path: &Path) -> Result<Vec<u8>> {
    extract_cover_with_force(path, false)
}

/// Igual que [`extract_cover`], pero `force` omite el presupuesto de bloque
/// sólido 7z y permite extraer un RAR sólido. La ruta normal de KIO nunca fuerza
/// un bloque 7z que supere `MAX_SOLID_BLOCK_BYTES` ni un RAR sólido; lo usan
/// `--warm`/`--cache` y la generación aceptada en segundo plano.
pub fn extract_cover_with_force(path: &Path, force: bool) -> Result<Vec<u8>> {
    match detect(path)? {
        Kind::Zip => zip::extract_cover(path),
        Kind::SevenZ => sevenz::extract_cover(path, force),
        Kind::Rar => rar::extract_cover(path, force),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn temp_file(name: &str, bytes: &[u8]) -> std::path::PathBuf {
        let directory = std::env::temp_dir().join(format!(
            "akgthumbs-detect-{}-{name}",
            std::process::id()
        ));
        std::fs::create_dir_all(&directory).unwrap();
        let path = directory.join(name);
        let mut file = std::fs::File::create(&path).unwrap();
        file.write_all(bytes).unwrap();
        path
    }

    #[test]
    fn detects_by_magic() {
        let path = temp_file("a.bin", b"7z\xBC\xAF\x27\x1Crest");
        assert_eq!(detect(&path).unwrap(), Kind::SevenZ);

        let path = temp_file("b.bin", b"Rar!\x1A\x07\x01\x00");
        assert_eq!(detect(&path).unwrap(), Kind::Rar);

        let path = temp_file("c.bin", b"PK\x03\x04rest");
        assert_eq!(detect(&path).unwrap(), Kind::Zip);
    }

    #[test]
    fn detects_by_extension_when_magic_is_missing() {
        let path = temp_file("d.cbz", b"");
        assert_eq!(detect(&path).unwrap(), Kind::Zip);

        let path = temp_file("e.cbr", b"");
        assert_eq!(detect(&path).unwrap(), Kind::Rar);

        let path = temp_file("f.cb7", b"");
        assert_eq!(detect(&path).unwrap(), Kind::SevenZ);
    }

    #[test]
    fn rejects_unknown_extension() {
        let path = temp_file("g.txt", b"hello");
        assert!(matches!(detect(&path), Err(Error::Unsupported(_))));
    }

    #[test]
    fn recognizes_multipart_archive_names() {
        for name in [
            "pack.7z.001",
            "pack.7z.002",
            "pack.zip.001",
            "pack.part1.rar",
            "pack.part02.7z",
            "pack.r00",
            "pack.z01",
            "pack.part3.zip",
        ] {
            assert!(is_multipart_path(Path::new(name)), "debió ser multiparte: {name}");
        }
        for name in [
            "pack.7z",
            "pack.zip",
            "pack.rar",
            "foto2024.png",
            "part.7z",
            "pack.part1",
        ] {
            assert!(!is_multipart_path(Path::new(name)), "no debió ser multiparte: {name}");
        }
    }
}
