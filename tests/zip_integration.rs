use std::fs::{self, File};
use std::io::Write;
use std::path::PathBuf;

use darkthumbs_linux::{archive, thumb};

fn temp_dir(tag: &str) -> PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let directory = std::env::temp_dir().join(format!(
        "darkthumbs-linux-{tag}-{}-{nanos}",
        std::process::id()
    ));
    fs::create_dir_all(&directory).unwrap();
    directory
}

#[test]
fn extracts_first_image_from_zip_and_thumbnails_it() {
    let directory = temp_dir("zip");
    let archive_path = directory.join("comic.cbz");
    let source_png = directory.join("source.png");
    let output_png = directory.join("thumb.png");

    let image = image::RgbaImage::from_pixel(80, 120, image::Rgba([200, 30, 40, 255]));
    image
        .save_with_format(&source_png, image::ImageFormat::Png)
        .unwrap();
    let png_bytes = fs::read(&source_png).unwrap();

    {
        let file = File::create(&archive_path).unwrap();
        let mut writer = zip::ZipWriter::new(file);
        let options = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Stored);

        writer.start_file("pages/010.png", options).unwrap();
        writer.write_all(&png_bytes).unwrap();
        writer.start_file("pages/002.png", options).unwrap();
        writer.write_all(&png_bytes).unwrap();
        writer.finish().unwrap();
    }

    let extracted = archive::extract_cover(&archive_path).unwrap();
    assert_eq!(extracted, png_bytes);

    thumb::make_thumbnail(&extracted, 64, &output_png).unwrap();
    let (width, height) = image::image_dimensions(&output_png).unwrap();
    assert!(width > 0 && height > 0);
    assert!(width <= 64 && height <= 64);

    fs::remove_dir_all(&directory).unwrap();
}

#[test]
fn prefers_cover_named_entry() {
    let directory = temp_dir("cover");
    let archive_path = directory.join("comic.zip");
    let source_png = directory.join("source.png");

    let image = image::RgbaImage::from_pixel(16, 16, image::Rgba([10, 120, 200, 255]));
    image
        .save_with_format(&source_png, image::ImageFormat::Png)
        .unwrap();
    let png_bytes = fs::read(&source_png).unwrap();

    {
        let file = File::create(&archive_path).unwrap();
        let mut writer = zip::ZipWriter::new(file);
        let options = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Stored);

        writer.start_file("001.png", options).unwrap();
        writer.write_all(&png_bytes).unwrap();
        writer.start_file("cover.png", options).unwrap();
        writer.write_all(&png_bytes).unwrap();
        writer.finish().unwrap();
    }

    let info = archive::list(&archive_path).unwrap();
    let chosen = darkthumbs_linux::select::choose_index(&info).unwrap();
    assert_eq!(info[chosen].name, "cover.png");

    fs::remove_dir_all(&directory).unwrap();
}

fn write_test_zip(path: &std::path::Path, directory: &std::path::Path) {
    let source_png = directory.join("warm-source.png");
    let image = image::RgbaImage::from_pixel(40, 60, image::Rgba([20, 80, 160, 255]));
    image
        .save_with_format(&source_png, image::ImageFormat::Png)
        .unwrap();
    let png_bytes = fs::read(&source_png).unwrap();

    let file = File::create(path).unwrap();
    let mut writer = zip::ZipWriter::new(file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Stored);
    writer.start_file("pages/001.png", options).unwrap();
    writer.write_all(&png_bytes).unwrap();
    writer.finish().unwrap();
}

#[test]
fn cache_mode_skips_small_zip() {
    let directory = temp_dir("cache");
    let archive_path = directory.join("small.cbz");
    write_test_zip(&archive_path, &directory);

    let output = std::process::Command::new(env!("CARGO_BIN_EXE_darkthumbs-linux"))
        .arg("--cache")
        .arg(&archive_path)
        .output()
        .unwrap();
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("omitida"), "salida: {stdout}");

    fs::remove_dir_all(&directory).unwrap();
}

#[test]
fn warm_mode_succeeds_on_file_and_directory() {
    let directory = temp_dir("warm");
    let archive_path = directory.join("warm.cbz");
    write_test_zip(&archive_path, &directory);

    let status = std::process::Command::new(env!("CARGO_BIN_EXE_darkthumbs-linux"))
        .arg("--warm")
        .arg(&archive_path)
        .status()
        .unwrap();
    assert!(status.success());

    let status = std::process::Command::new(env!("CARGO_BIN_EXE_darkthumbs-linux"))
        .arg("--warm")
        .arg(&directory)
        .status()
        .unwrap();
    assert!(status.success());

    fs::remove_dir_all(&directory).unwrap();
}
