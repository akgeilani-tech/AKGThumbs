use std::fs::File;
use std::io::{Read, Seek};
use std::path::Path;

use crate::config::MAX_ENTRY_BYTES;
use crate::select::{choose_index, EntryMeta};
use crate::{Error, Result};

fn read_entries<R: Read + Seek>(archive: &mut zip::ZipArchive<R>) -> Result<Vec<EntryMeta>> {
    let mut entries = Vec::with_capacity(archive.len());
    for index in 0..archive.len() {
        let file = archive.by_index(index)?;
        entries.push(EntryMeta {
            name: file.name()?.into_owned(),
            size: file.size(),
            is_dir: file.is_dir(),
            encrypted: false,
        });
    }
    Ok(entries)
}

pub fn list(path: &Path) -> Result<Vec<EntryMeta>> {
    let file = File::open(path)?;
    let mut archive = zip::ZipArchive::new(file)?;
    read_entries(&mut archive)
}

pub fn extract_cover(path: &Path) -> Result<Vec<u8>> {
    let file = File::open(path)?;
    let mut archive = zip::ZipArchive::new(file)?;
    let entries = read_entries(&mut archive)?;

    let index = choose_index(&entries)
        .ok_or_else(|| Error::NoImage(path.display().to_string()))?;

    let file = archive.by_index(index)?;
    if file.size() > MAX_ENTRY_BYTES {
        let name = file.name()?.into_owned();
        return Err(Error::Unsupported(format!(
            "la entrada {name} supera el límite de 32 MB"
        )));
    }

    let mut data = Vec::with_capacity(file.size().min(MAX_ENTRY_BYTES) as usize);
    file.take(MAX_ENTRY_BYTES + 1).read_to_end(&mut data)?;

    if data.len() as u64 > MAX_ENTRY_BYTES {
        return Err(Error::Unsupported(
            "la entrada descomprimida supera el límite de 32 MB".to_string(),
        ));
    }

    Ok(data)
}
