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
/// sólido 7z. Solo lo usan `--warm` y `--cache`; la ruta normal de KIO nunca
/// fuerza la extracción de un bloque que supere `MAX_SOLID_BLOCK_BYTES`.
pub fn extract_cover_with_force(path: &Path, force: bool) -> Result<Vec<u8>> {
    match detect(path)? {
        Kind::Zip => zip::extract_cover(path),
        Kind::SevenZ => sevenz::extract_cover(path, force),
        Kind::Rar => rar::extract_cover(path),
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
}
