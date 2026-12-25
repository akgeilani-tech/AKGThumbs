use std::io::Read;
use std::path::Path;

use sevenz_rust2::{Archive, ArchiveReader, Password};

use crate::config::{MAX_ENTRY_BYTES, MAX_SOLID_BLOCK_BYTES};
use crate::select::{choose_index, EntryMeta};
use crate::{Error, Result};

const GIB: f64 = 1024.0 * 1024.0 * 1024.0;

/// Mayor tamaño descomprimido de un bloque del archivo. En un 7z sólido el
/// bloque se decodifica completo hasta la entrada elegida, así que este valor
/// acota la memoria que puede llegar a usar el decodificador.
fn max_block_unpack_size(archive: &Archive) -> u64 {
    archive
        .blocks
        .iter()
        .map(|block| block.get_unpack_size())
        .max()
        .unwrap_or(0)
}

/// Comprueba el presupuesto de bloque sólido. El llamador lo omite cuando
/// `--warm`/`--cache` reciben `--force`, de forma consciente.
fn check_budget(is_solid: bool, unpack_bytes: u64, path: &Path) -> Result<()> {
    if !is_solid || unpack_bytes <= MAX_SOLID_BLOCK_BYTES {
        return Ok(());
    }

    Err(Error::Unsupported(format!(
        "el bloque sólido de {} descomprime {unpack_bytes} bytes ({:.2} GiB) y \
         supera el presupuesto de {MAX_SOLID_BLOCK_BYTES} bytes ({:.2} GiB); \
         usa --warm --force o --cache --force si asumes el riesgo de memoria",
        path.display(),
        unpack_bytes as f64 / GIB,
        MAX_SOLID_BLOCK_BYTES as f64 / GIB,
    )))
}

fn map_error(error: sevenz_rust2::Error) -> Error {
    match &error {
        sevenz_rust2::Error::PasswordRequired
        | sevenz_rust2::Error::MaybeBadPassword(_) => Error::Password(format!("7z: {error}")),
        _ => Error::Archive(format!("7z: {error}")),
    }
}

fn read_entries(reader: &ArchiveReader<std::fs::File>) -> Vec<EntryMeta> {
    reader
        .archive()
        .files
        .iter()
        .enumerate()
        .map(|(index, entry)| EntryMeta {
            name: entry.name().to_string(),
            size: entry.size(),
            is_dir: entry.is_directory(),
            encrypted: reader.archive().is_file_encrypted(index),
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

pub fn extract_cover(path: &Path, force: bool) -> Result<Vec<u8>> {
    let mut reader = ArchiveReader::open(path, Password::empty()).map_err(map_error)?;
    let entries = read_entries(&reader);

    let index = choose_index(&entries)
        .ok_or_else(|| Error::NoImage(path.display().to_string()))?;

    if reader.archive().is_file_encrypted(index) {
        return Err(Error::Password("la entrada 7z está cifrada".to_string()));
    }

    if !force {
        let block_bytes = max_block_unpack_size(reader.archive());
        check_budget(reader.archive().is_solid, block_bytes, path)?;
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn budget_accepts_limit_and_rejects_one_byte_over() {
        let path = Path::new("/tmp/bloque.7z");
        assert!(check_budget(true, 0, path).is_ok());
        assert!(check_budget(true, MAX_SOLID_BLOCK_BYTES, path).is_ok());

        let error = check_budget(true, MAX_SOLID_BLOCK_BYTES + 1, path).unwrap_err();
        let message = error.to_string();
        assert!(message.contains(&(MAX_SOLID_BLOCK_BYTES + 1).to_string()));
        assert!(message.contains(&MAX_SOLID_BLOCK_BYTES.to_string()));
        assert!(message.contains("--warm --force"));
        assert!(message.contains("--cache --force"));
    }

    #[test]
    fn budget_does_not_apply_to_non_solid_archives() {
        let path = Path::new("/tmp/no-solido.7z");
        assert!(check_budget(false, u64::MAX / 2, path).is_ok());
    }

    #[test]
    fn empty_archive_has_no_unpacked_blocks() {
        assert_eq!(max_block_unpack_size(&Archive::default()), 0);
    }
}
