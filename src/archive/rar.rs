use std::path::Path;

use unrar::Archive;

use crate::config::MAX_ENTRY_BYTES;
use crate::select::{choose_index, EntryMeta};
use crate::{Error, Result};

fn map_error(error: unrar::error::UnrarError) -> Error {
    Error::Archive(format!("rar: {error}"))
}

pub fn list(path: &Path) -> Result<Vec<EntryMeta>> {
    let listing = Archive::new(path).open_for_listing().map_err(map_error)?;

    if listing.has_encrypted_headers() {
        return Err(Error::Unsupported(
            "RAR con cabeceras cifradas".to_string(),
        ));
    }

    let mut entries = Vec::new();
    for entry in listing {
        let entry = entry.map_err(map_error)?;
        entries.push(EntryMeta {
            name: entry.filename.to_string_lossy().into_owned(),
            size: entry.unpacked_size,
            is_dir: entry.is_directory(),
            encrypted: entry.is_encrypted(),
        });
    }

    Ok(entries)
}

pub fn extract_cover(path: &Path) -> Result<Vec<u8>> {
    let entries = list(path)?;
    let index = choose_index(&entries)
        .ok_or_else(|| Error::NoImage(path.display().to_string()))?;
    let target = entries[index].name.clone();

    let mut archive = Archive::new(path).open_for_processing().map_err(map_error)?;

    // Igual que DarkThumbs: un RAR sólido obliga a descomprimir todo lo
    // anterior para llegar a una entrada, así que es mejor no generar miniatura.
    if archive.is_solid() {
        return Err(Error::Unsupported(
            "RAR sólido (descompresión lenta)".to_string(),
        ));
    }

    loop {
        let Some(header) = archive.read_header().map_err(map_error)? else {
            break;
        };

        if header.entry().filename.to_string_lossy() == target.as_str() {
            if header.entry().unpacked_size > MAX_ENTRY_BYTES {
                return Err(Error::Unsupported(
                    "la entrada descomprimida supera el límite de 32 MB".to_string(),
                ));
            }
            let (data, _rest) = header.read().map_err(map_error)?;
            if data.len() as u64 > MAX_ENTRY_BYTES {
                return Err(Error::Unsupported(
                    "la entrada descomprimida supera el límite de 32 MB".to_string(),
                ));
            }
            return Ok(data);
        }

        archive = header.skip().map_err(map_error)?;
    }

    Err(Error::NoImage(path.display().to_string()))
}
