use std::io::Read;
use std::path::Path;

use sevenz_rust2::{ArchiveReader, Password};

use crate::config::MAX_ENTRY_BYTES;
use crate::select::{choose_index, EntryMeta};
use crate::{Error, Result};

fn map_error(error: sevenz_rust2::Error) -> Error {
    Error::Archive(format!("7z: {error}"))
}

fn read_entries(reader: &ArchiveReader<std::fs::File>) -> Vec<EntryMeta> {
    reader
        .archive()
        .files
        .iter()
        .map(|entry| EntryMeta {
            name: entry.name().to_string(),
            size: entry.size(),
            is_dir: entry.is_directory(),
            encrypted: false,
        })
        .collect()
}

pub fn list(path: &Path) -> Result<Vec<EntryMeta>> {
    let reader = ArchiveReader::open(path, Password::empty()).map_err(map_error)?;
    Ok(read_entries(&reader))
}

/// Indica si el 7z usa bloques sólidos (varios archivos comparten flujo).
pub fn is_solid(path: &Path) -> Result<bool> {
    let reader = ArchiveReader::open(path, Password::empty()).map_err(map_error)?;
    Ok(reader.archive().is_solid)
}

pub fn extract_cover(path: &Path) -> Result<Vec<u8>> {
    let mut reader = ArchiveReader::open(path, Password::empty()).map_err(map_error)?;
    let entries = read_entries(&reader);

    let index = choose_index(&entries)
        .ok_or_else(|| Error::NoImage(path.display().to_string()))?;

    if reader.archive().is_file_encrypted(index) {
        return Err(Error::Unsupported(
            "la entrada 7z está cifrada".to_string(),
        ));
    }

    let target = entries[index].name.clone();
    let mut data: Option<Vec<u8>> = None;

    reader
        .for_each_entries(|entry, stream| {
            if entry.name() != target {
                return Ok(true);
            }

            let mut buffer = Vec::with_capacity(entry.size().min(MAX_ENTRY_BYTES) as usize);
            stream.take(MAX_ENTRY_BYTES + 1).read_to_end(&mut buffer)?;
            data = Some(buffer);
            // No hace falta seguir decodificando el resto del bloque.
            Ok(false)
        })
        .map_err(map_error)?;

    let data = data.ok_or_else(|| Error::NoImage(path.display().to_string()))?;
    if data.len() as u64 > MAX_ENTRY_BYTES {
        return Err(Error::Unsupported(
            "la entrada descomprimida supera el límite de 32 MB".to_string(),
        ));
    }

    Ok(data)
}
