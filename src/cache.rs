//! Precálculo de miniaturas en la caché de KIO.
//!
//! Se usa para 7z sólidos grandes (`--cache`), cuyo tiempo de decodificación
//! puede superar el límite fijo de 5 s de `FilePreviewJob`, y para la
//! generación en segundo plano que el usuario acepta cuando una miniatura
//! tarda demasiado. Se replica la clave (MD5 del URI codificado por Qt) y el
//! nivel (`normal`, `large`, `x-large`, `xx-large`), y se escriben los
//! metadatos que KIO valida.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, UNIX_EPOCH};

use md5::{Digest, Md5};

use crate::archive::{self, Kind};
use crate::config;
use crate::{thumb, Error, Result};

/// Niveles de la caché de KIO, de menor a mayor resolución.
const TIERS: [&str; 4] = ["normal", "large", "x-large", "xx-large"];

const SOFTWARE: &str = "KDE Thumbnail Generator AKGThumbs (7z, RAR, ZIP, EPUB)";

fn mime_for(kind: Kind) -> &'static str {
    match kind {
        Kind::Zip => "application/zip",
        Kind::SevenZ => "application/x-7z-compressed",
        Kind::Rar => "application/vnd.rar",
    }
}

#[derive(Debug)]
pub struct Outcome {
    pub elapsed: Duration,
    pub written: usize,
    pub already_cached: bool,
}

/// Acepta solo 7z sólidos de al menos `PRECACHE_MIN_BYTES`.
pub fn is_eligible(path: &Path) -> Result<bool> {
    if archive::detect(path)? != Kind::SevenZ {
        return Ok(false);
    }
    let metadata = fs::metadata(path)?;
    if metadata.len() < config::PRECACHE_MIN_BYTES {
        return Ok(false);
    }
    archive::sevenz::is_solid(path)
}

struct CacheKey {
    uri: String,
    mtime: i64,
    size: u64,
    key: String,
}

impl CacheKey {
    fn for_path(path: &Path) -> Result<Self> {
        let metadata = fs::metadata(path)?;
        let mtime = mtime_secs(&metadata)?;
        let size = metadata.len();
        let uri = qt_file_url(path);
        let key = md5_hex(uri.as_bytes());
        Ok(Self {
            uri,
            mtime,
            size,
            key,
        })
    }

    fn is_current(&self, target: &Path) -> bool {
        entry_is_current(target, &self.uri, self.mtime, self.size)
    }
}

/// Genera la miniatura y la escribe en los cuatro niveles de la caché de KIO.
/// Si ya hay una entrada vigente, reutiliza su PNG para completar los niveles
/// que falten sin volver a decodificar el archivo. `force` omite el presupuesto
/// de bloque sólido 7z.
pub fn precache(path: &Path, size: u32, force: bool) -> Result<Outcome> {
    let path = absolute(path)?;
    let info = CacheKey::for_path(&path)?;
    let root = cache_root();
    let targets: Vec<PathBuf> = TIERS
        .iter()
        .map(|tier| root.join(tier).join(format!("{}.png", info.key)))
        .collect();

    if let Some(existing) = targets.iter().rev().find(|target| info.is_current(target)) {
        let missing: Vec<&PathBuf> = targets
            .iter()
            .filter(|target| !info.is_current(target))
            .collect();
        if missing.is_empty() {
            return Ok(Outcome {
                elapsed: Duration::ZERO,
                written: 0,
                already_cached: true,
            });
        }
        let bytes = fs::read(existing)?;
        for target in &missing {
            write_atomic(target, &bytes)?;
        }
        return Ok(Outcome {
            elapsed: Duration::ZERO,
            written: missing.len(),
            already_cached: false,
        });
    }

    let start = Instant::now();
    let kind = archive::detect(&path)?;
    let data = archive::extract_cover_with_force(&path, force)?;

    let mtime_text = info.mtime.to_string();
    let size_text = info.size.to_string();
    let text: [(&str, &str); 5] = [
        ("Thumb::URI", info.uri.as_str()),
        ("Thumb::MTime", mtime_text.as_str()),
        ("Thumb::Size", size_text.as_str()),
        ("Thumb::Mimetype", mime_for(kind)),
        ("Software", SOFTWARE),
    ];
    let png = thumb::render_png(&data, size, &text)?;

    for target in &targets {
        write_atomic(target, &png)?;
    }

    Ok(Outcome {
        elapsed: start.elapsed(),
        written: targets.len(),
        already_cached: false,
    })
}

/// Si existe una miniatura vigente en la caché de KIO para `path`, la copia a
/// `output` y devuelve `Ok(true)` sin volver a renderizar. Devuelve `Ok(false)`
/// si no hay ninguna entrada vigente.
pub fn copy_current_to(path: &Path, output: &Path) -> Result<bool> {
    let path = absolute(path)?;
    let info = CacheKey::for_path(&path)?;
    let root = cache_root();
    for tier in TIERS.iter().rev() {
        let target = root.join(tier).join(format!("{}.png", info.key));
        if info.is_current(&target) {
            let bytes = fs::read(&target)?;
            if let Some(parent) = output.parent() {
                if !parent.as_os_str().is_empty() {
                    fs::create_dir_all(parent)?;
                }
            }
            fs::write(output, &bytes)?;
            return Ok(true);
        }
    }
    Ok(false)
}

/// Convierte a absoluta sin resolver enlaces simbólicos.
pub fn absolute(path: &Path) -> Result<PathBuf> {
    std::path::absolute(path).map_err(Error::from)
}

/// URI `file://` con la misma codificación que `QUrl::fromLocalFile().toEncoded()`.
pub fn qt_file_url(path: &Path) -> String {
    use std::os::unix::ffi::OsStrExt;

    let mut url = String::from("file://");
    for &byte in path.as_os_str().as_bytes() {
        if is_url_safe(byte) {
            url.push(byte as char);
        } else {
            url.push_str(&format!("%{byte:02X}"));
        }
    }
    url
}

fn is_url_safe(byte: u8) -> bool {
    matches!(
        byte,
        b'A'..=b'Z'
            | b'a'..=b'z'
            | b'0'..=b'9'
            | b'-'
            | b'.'
            | b'_'
            | b'~'
            | b'/'
            | b'!'
            | b'$'
            | b'&'
            | b'\''
            | b'('
            | b')'
            | b'*'
            | b'+'
            | b','
            | b';'
            | b'='
            | b':'
            | b'@'
    )
}

fn md5_hex(bytes: &[u8]) -> String {
    let mut hasher = Md5::new();
    hasher.update(bytes);
    format!("{:x}", hasher.finalize())
}

/// Clave de la miniatura en la caché de KIO para un archivo local absoluto.
pub fn cache_key(path: &Path) -> String {
    md5_hex(qt_file_url(path).as_bytes())
}

fn cache_root() -> PathBuf {
    if let Some(value) = std::env::var_os("XDG_CACHE_HOME") {
        let path = PathBuf::from(value);
        if path.is_absolute() {
            return path.join("thumbnails");
        }
    }
    if let Some(home) = std::env::var_os("HOME") {
        return PathBuf::from(home).join(".cache/thumbnails");
    }
    PathBuf::from("/tmp/thumbnails")
}

fn mtime_secs(metadata: &fs::Metadata) -> Result<i64> {
    let modified = metadata.modified()?;
    Ok(modified
        .duration_since(UNIX_EPOCH)
        .map(|value| value.as_secs() as i64)
        .unwrap_or(0))
}

fn entry_is_current(path: &Path, uri: &str, mtime: i64, size: u64) -> bool {
    let Ok(file) = fs::File::open(path) else {
        return false;
    };
    let Ok(reader) = png::Decoder::new(std::io::BufReader::new(file)).read_info() else {
        return false;
    };
    let info = reader.info();

    let text = |keyword: &str| {
        info.uncompressed_latin1_text
            .iter()
            .find(|chunk| chunk.keyword == keyword)
            .map(|chunk| chunk.text.as_str())
    };

    text("Thumb::URI") == Some(uri)
        && text("Thumb::MTime").and_then(|value| value.parse::<i64>().ok()) == Some(mtime)
        && text("Thumb::Size").and_then(|value| value.parse::<u64>().ok()) == Some(size)
}

fn write_atomic(path: &Path, bytes: &[u8]) -> Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let temporary = path.with_extension(format!("tmp-{}", std::process::id()));
    fs::write(&temporary, bytes)?;
    fs::rename(&temporary, path)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn encodes_file_url_like_qt() {
        let path = Path::new("/tmp/x !\"#$%&'()*+,-./:;<=>?@[\\]^_`{|}~ é—ñ");
        assert_eq!(
            qt_file_url(path),
            "file:///tmp/x%20!%22%23$%25&'()*+,-./:;%3C=%3E%3F@%5B%5C%5D%5E_%60%7B%7C%7D~%20%C3%A9%E2%80%94%C3%B1"
        );
        assert_eq!(
            md5_hex(qt_file_url(path).as_bytes()),
            "706786f81034c9353f9c6f0b1a80e511"
        );
    }

    #[test]
    fn encodes_path_with_spaces_and_unicode() {
        let path = Path::new(
            "/home/usuario/Modelos/Colección 2024/Personaje + Variante.zip",
        );
        assert_eq!(
            qt_file_url(path),
            "file:///home/usuario/Modelos/Colecci%C3%B3n%202024/Personaje%20+%20Variante.zip"
        );
        assert_eq!(
            md5_hex(qt_file_url(path).as_bytes()),
            "e5fdf240af316de9fe835fecc8d09722"
        );
    }

    #[test]
    fn renders_png_with_thumb_metadata() {
        let mut source = Vec::new();
        image::RgbaImage::from_pixel(32, 32, image::Rgba([10, 20, 30, 255]))
            .write_to(
                &mut std::io::Cursor::new(&mut source),
                image::ImageFormat::Png,
            )
            .unwrap();

        let png = thumb::render_png(
            &source,
            16,
            &[("Thumb::URI", "file:///tmp/a.zip"), ("Thumb::MTime", "123")],
        )
        .unwrap();

        let reader = png::Decoder::new(std::io::Cursor::new(png))
            .read_info()
            .unwrap();
        let info = reader.info();
        assert_eq!(info.width, 16);
        assert_eq!(info.height, 16);
        assert!(info.uncompressed_latin1_text.iter().any(|chunk| {
            chunk.keyword == "Thumb::URI" && chunk.text == "file:///tmp/a.zip"
        }));
    }

    #[test]
    fn rejects_non_sevenz_and_small_archives() {
        let directory = std::env::temp_dir().join(format!(
            "akgthumbs-eligible-test-{}",
            std::process::id()
        ));
        fs::create_dir_all(&directory).unwrap();

        let zip = directory.join("a.zip");
        fs::write(&zip, b"PK\x03\x04").unwrap();
        assert!(!is_eligible(&zip).unwrap());

        let small_7z = directory.join("small.7z");
        fs::write(&small_7z, b"7z\xBC\xAF\x27\x1C").unwrap();
        assert!(!is_eligible(&small_7z).unwrap());

        fs::remove_dir_all(&directory).unwrap();
    }

    #[test]
    fn detects_current_and_stale_entries() {
        let directory = std::env::temp_dir().join(format!(
            "akgthumbs-cache-test-{}",
            std::process::id()
        ));
        fs::create_dir_all(&directory).unwrap();
        let png_path = directory.join("entry.png");

        let metadata = [("Thumb::URI", "file:///tmp/a.7z"), ("Thumb::MTime", "42"), ("Thumb::Size", "100")];
        let png = thumb::render_png(
            &{
                let mut source = std::io::Cursor::new(Vec::new());
                image::RgbaImage::from_pixel(8, 8, image::Rgba([1, 2, 3, 255]))
                    .write_to(&mut source, image::ImageFormat::Png)
                    .unwrap();
                source.into_inner()
            },
            8,
            &metadata,
        )
        .unwrap();
        let mut file = fs::File::create(&png_path).unwrap();
        file.write_all(&png).unwrap();
        drop(file);

        assert!(entry_is_current(
            &png_path,
            "file:///tmp/a.7z",
            42,
            100
        ));
        assert!(!entry_is_current(
            &png_path,
            "file:///tmp/a.7z",
            43,
            100
        ));
        assert!(!entry_is_current(
            &png_path,
            "file:///tmp/b.7z",
            42,
            100
        ));

        fs::remove_dir_all(&directory).unwrap();
    }
}
