use std::io::Cursor;
use std::path::Path;

use image::{DynamicImage, ImageReader, Limits};

use crate::config::{MAX_IMAGE_ALLOC_BYTES, MAX_IMAGE_DIMENSION, MAX_IMAGE_PIXELS};
use crate::{Error, Result};

/// Límites explícitos de decodificación. `image` usa por defecto 512 MiB de
/// `max_alloc`; un thumbnailer no debe permitir esa amplificación.
fn decode_limits() -> Limits {
    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_IMAGE_DIMENSION);
    limits.max_image_height = Some(MAX_IMAGE_DIMENSION);
    limits.max_alloc = Some(MAX_IMAGE_ALLOC_BYTES);
    limits
}

/// Decodifica la imagen aplicando un presupuesto de dimensiones, píxeles y
/// memoria. La cabecera se lee antes de decodificar para poder rechazar una
/// imagen desproporcionada sin reservar cientos de MB.
fn decode_image(data: &[u8]) -> Result<DynamicImage> {
    let (width, height) = ImageReader::new(Cursor::new(data))
        .with_guessed_format()?
        .into_dimensions()?;

    if width > MAX_IMAGE_DIMENSION || height > MAX_IMAGE_DIMENSION {
        return Err(Error::Unsupported(format!(
            "la imagen mide {width}×{height}; el límite es \
             {MAX_IMAGE_DIMENSION}×{MAX_IMAGE_DIMENSION} píxeles"
        )));
    }

    let pixels = u64::from(width) * u64::from(height);
    if pixels > MAX_IMAGE_PIXELS {
        return Err(Error::Unsupported(format!(
            "la imagen mide {width}×{height} ({:.1} Mpx); el límite es {} Mpx",
            pixels as f64 / 1_000_000.0,
            MAX_IMAGE_PIXELS / (1024 * 1024)
        )));
    }

    let mut reader = ImageReader::new(Cursor::new(data)).with_guessed_format()?;
    reader.limits(decode_limits());
    reader.decode().map_err(Error::from)
}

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

    let image = decode_image(data)?;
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

    let image = decode_image(data)?;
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

#[cfg(test)]
mod tests {
    use super::*;

    fn crc32(data: &[u8]) -> u32 {
        let mut crc = 0xFFFF_FFFFu32;
        for &byte in data {
            crc ^= u32::from(byte);
            for _ in 0..8 {
                let mask = (crc & 1).wrapping_neg();
                crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
            }
        }
        !crc
    }

    fn push_chunk(output: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
        output.extend_from_slice(&(data.len() as u32).to_be_bytes());
        output.extend_from_slice(kind);
        output.extend_from_slice(data);
        let mut crc_input = Vec::with_capacity(kind.len() + data.len());
        crc_input.extend_from_slice(kind);
        crc_input.extend_from_slice(data);
        output.extend_from_slice(&crc32(&crc_input).to_be_bytes());
    }

    /// PNG con firma, IHDR, un IDAT vacío e IEND: suficiente para leer la
    /// cabecera y comprobar el rechazo sin generar los datos de imagen.
    fn png_header(width: u32, height: u32) -> Vec<u8> {
        let mut output = b"\x89PNG\r\n\x1a\n".to_vec();
        let mut ihdr = Vec::with_capacity(13);
        ihdr.extend_from_slice(&width.to_be_bytes());
        ihdr.extend_from_slice(&height.to_be_bytes());
        ihdr.extend_from_slice(&[8, 6, 0, 0, 0]); // 8 bits RGBA, sin interlace
        push_chunk(&mut output, b"IHDR", &ihdr);
        // IDAT vacío (zlib sin datos): el decodificador solo necesita ver el
        // chunk para leer la cabecera; la decodificación completa fallaría.
        push_chunk(&mut output, b"IDAT", &[0x78, 0x9c, 0x03, 0x00, 0x00, 0x00, 0x00, 0x01]);
        push_chunk(&mut output, b"IEND", &[]);
        output
    }

    fn temp_output(name: &str) -> std::path::PathBuf {
        std::env::temp_dir().join(format!(
            "akgthumbs-thumb-test-{}-{name}.png",
            std::process::id()
        ))
    }

    #[test]
    fn decodes_normal_image() {
        let mut source = Vec::new();
        image::RgbaImage::from_pixel(64, 48, image::Rgba([10, 20, 30, 255]))
            .write_to(
                &mut std::io::Cursor::new(&mut source),
                image::ImageFormat::Png,
            )
            .unwrap();

        let output = temp_output("normal");
        make_thumbnail(&source, 32, &output).unwrap();
        let (width, height) = image::image_dimensions(&output).unwrap();
        assert_eq!((width, height), (32, 24));
        std::fs::remove_file(&output).unwrap();

        let png = render_png(&source, 16, &[]).unwrap();
        let reader = png::Decoder::new(std::io::Cursor::new(png))
            .read_info()
            .unwrap();
        assert_eq!(reader.info().width, 16);
    }

    #[test]
    fn rejects_oversized_header_before_decoding() {
        let output = temp_output("oversized");
        let error = make_thumbnail(&png_header(12_000, 12_000), 128, &output).unwrap_err();
        let message = error.to_string();
        assert!(
            message.contains("144.0 Mpx") && message.contains("64 Mpx"),
            "mensaje inesperado: {message}"
        );
        assert!(!output.exists());

        let error = render_png(&png_header(12_000, 12_000), 128, &[]).unwrap_err();
        assert!(matches!(error, Error::Unsupported(_)));
    }

    #[test]
    fn rejects_dimension_over_limit() {
        let output = temp_output("wide");
        let error = make_thumbnail(&png_header(20_000, 100), 128, &output).unwrap_err();
        let message = error.to_string();
        assert!(
            message.contains("20000×100") && message.contains("16384×16384"),
            "mensaje inesperado: {message}"
        );
        assert!(!output.exists());
    }
}
