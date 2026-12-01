use std::path::Path;

use crate::{Error, Result};

/// Decodifica la imagen extraída, la reduce y la guarda como PNG.
///
/// `max_size` es el lado máximo en píxeles. KIO pasa `%s` como tamaño
/// solicitado; el resultado nunca lo supera.
pub fn make_thumbnail(data: &[u8], max_size: u32, output: &Path) -> Result<()> {
    if data.is_empty() {
        return Err(Error::Archive(
            "la imagen extraída está vacía".to_string(),
        ));
    }

    let image = image::load_from_memory(data)?;
    let thumbnail = image.thumbnail(max_size, max_size);

    if let Some(parent) = output.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)?;
        }
    }

    thumbnail.save_with_format(output, image::ImageFormat::Png)?;
    Ok(())
}

/// Decodifica la imagen extraída y devuelve un PNG en memoria con los chunks
/// `tEXt` que KIO valida (`Thumb::URI`, `Thumb::MTime`, `Thumb::Size`).
pub fn render_png(data: &[u8], max_size: u32, metadata: &[(&str, &str)]) -> Result<Vec<u8>> {
    if data.is_empty() {
        return Err(Error::Archive(
            "la imagen extraída está vacía".to_string(),
        ));
    }

    let image = image::load_from_memory(data)?;
    let thumbnail = image.thumbnail(max_size, max_size).to_rgba8();
    let (width, height) = thumbnail.dimensions();

    let mut output = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut output, width, height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        for (keyword, text) in metadata {
            encoder.add_text_chunk((*keyword).to_string(), (*text).to_string())?;
        }
        let mut writer = encoder.write_header()?;
        writer.write_image_data(thumbnail.as_raw())?;
    }

    Ok(output)
}
