use std::fs::{self, File};
use std::io::{Cursor, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::{SystemTime, UNIX_EPOCH};

fn temp_dir(tag: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let directory = std::env::temp_dir().join(format!(
        "akgthumbs-folder-it-{tag}-{}-{nanos}",
        std::process::id()
    ));
    fs::create_dir_all(&directory).unwrap();
    directory
}

fn write_test_zip(path: &Path) {
    let mut source = Vec::new();
    image::RgbaImage::from_pixel(80, 120, image::Rgba([200, 30, 40, 255]))
        .write_to(&mut Cursor::new(&mut source), image::ImageFormat::Png)
        .unwrap();
    let file = File::create(path).unwrap();
    let mut writer = zip::ZipWriter::new(file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Stored);
    writer.start_file("pages/001.png", options).unwrap();
    writer.write_all(&source).unwrap();
    writer.finish().unwrap();
}

struct Env {
    root: PathBuf,
    home: PathBuf,
    config: PathBuf,
    cache: PathBuf,
    runtime: PathBuf,
    bin: PathBuf,
}

impl Env {
    fn new(tag: &str) -> Self {
        let root = temp_dir(tag);
        let home = root.join("home");
        let config = root.join("config");
        let cache = root.join("cache");
        let runtime = root.join("run");
        let bin = root.join("bin");
        for directory in [&home, &config, &cache, &runtime, &bin] {
            fs::create_dir_all(directory).unwrap();
        }
        Self {
            root,
            home,
            config,
            cache,
            runtime,
            bin,
        }
    }

    fn command(&self, arguments: &[&Path]) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_AKGThumbs"));
        command
            .args(arguments)
            .env("HOME", &self.home)
            .env("XDG_CONFIG_HOME", &self.config)
            .env("XDG_CACHE_HOME", &self.cache)
            .env("XDG_RUNTIME_DIR", &self.runtime)
            .env("PATH", format!("{}:/usr/bin:/bin", self.bin.display()));
        command
    }

    fn run(&self, arguments: &[&Path]) -> Output {
        let output = self.command(arguments).output().unwrap();
        assert!(
            output.status.success(),
            "falló: {:?}\nstdout: {}\nstderr: {}",
            output.status,
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        output
    }

    fn write_config(&self, text: &str) {
        let directory = self.config.join("akgthumbs");
        fs::create_dir_all(&directory).unwrap();
        fs::write(directory.join("config"), text).unwrap();
    }
}

#[test]
fn thumbnail_hook_applies_folder_icon_and_respects_setting() {
    let env = Env::new("thumb");
    let folder = env.root.join("carpeta");
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join(".folder.png"), b"png").unwrap();
    let archive = folder.join("comic.cbz");
    write_test_zip(&archive);
    let output_png = env.root.join("salida.png");

    env.run(&[&archive, &output_png, Path::new("64")]);
    assert!(output_png.is_file());
    let directory_file = folder.join(".directory");
    let text = fs::read_to_string(&directory_file).unwrap();
    assert!(text.contains("Icon=./.folder.png"), "contenido: {text}");

    // Con la opción desactivada no se toca .directory, pero la miniatura sigue.
    let disabled = env.root.join("desactivada");
    fs::create_dir_all(&disabled).unwrap();
    fs::write(disabled.join(".folder.svg"), b"svg").unwrap();
    let archive2 = disabled.join("comic2.cbz");
    write_test_zip(&archive2);
    let output_png2 = env.root.join("salida2.png");
    env.write_config("folder_icons_enabled=false\n");
    env.run(&[&archive2, &output_png2, Path::new("64")]);
    assert!(output_png2.is_file());
    assert!(!disabled.join(".directory").exists());

    fs::remove_dir_all(&env.root).unwrap();
}

#[test]
fn folder_icons_cli_priority_preserves_settings_and_recursive() {
    let env = Env::new("cli");
    let folder = env.root.join("carpeta");
    let child = folder.join("sub");
    fs::create_dir_all(&child).unwrap();
    fs::write(
        folder.join(".directory"),
        "[Dolphin]\nViewMode=1\n\n[Desktop Entry]\nName=Prueba\nIcon=folder-old\n",
    )
    .unwrap();
    fs::write(folder.join(".folder.ico"), b"ico").unwrap();
    fs::write(folder.join(".folder.png"), b"png").unwrap();
    fs::write(folder.join(".folder.svg"), b"svg").unwrap();
    fs::write(child.join(".folder.ico"), b"ico").unwrap();

    let output = env.run(&[Path::new("--folder-icons"), &folder]);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("icono aplicado"), "salida: {stdout}");
    let text = fs::read_to_string(folder.join(".directory")).unwrap();
    assert!(text.contains("Icon=./.folder.svg"), "contenido: {text}");
    assert!(text.contains("[Dolphin]\nViewMode=1"));
    assert!(text.contains("Name=Prueba"));
    assert!(!text.contains("folder-old"));

    // Segunda pasada: sin cambios (idempotente).
    let output = env.run(&[Path::new("--folder-icons"), &folder]);
    assert!(String::from_utf8_lossy(&output.stdout).contains("sin cambios"));

    // Al quitar .folder.svg pasa a .folder.png; --recursive alcanza sub/.
    fs::remove_file(folder.join(".folder.svg")).unwrap();
    let output = env.run(&[
        Path::new("--folder-icons"),
        &folder,
        Path::new("--recursive"),
    ]);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("icono aplicado"), "salida: {stdout}");
    let text = fs::read_to_string(folder.join(".directory")).unwrap();
    assert!(text.contains("Icon=./.folder.png"), "contenido: {text}");
    let child_text = fs::read_to_string(child.join(".directory")).unwrap();
    assert!(child_text.contains("Icon=./.folder.ico"), "contenido: {child_text}");

    fs::remove_dir_all(&env.root).unwrap();
}

#[test]
fn warm_and_cache_directories_apply_folder_icon_only_if_enabled() {
    let env = Env::new("warm-cache");
    let folder = env.root.join("carpeta");
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join(".folder.ico"), b"ico").unwrap();

    env.run(&[Path::new("--cache"), &folder]);
    let text = fs::read_to_string(folder.join(".directory")).unwrap();
    assert!(text.contains("Icon=./.folder.ico"), "contenido: {text}");

    let other = env.root.join("otra");
    fs::create_dir_all(&other).unwrap();
    fs::write(other.join(".folder.svg"), b"svg").unwrap();
    env.write_config("folder_icons_enabled=false\n");
    env.run(&[Path::new("--warm"), &other]);
    assert!(!other.join(".directory").exists());

    fs::remove_dir_all(&env.root).unwrap();
}

#[test]
fn kdialog_fallback_saves_folder_icons_and_shows_help() {
    let env = Env::new("kdialog");
    env.write_config("large_enabled=false\nlarge_confirm=false\n");
    let log = env.root.join("kdialog.log");
    let script = format!(
        r#"#!/bin/sh
printf '%s\n' "$*" >> "{}"
for arg in "$@"; do
  if [ "$arg" = "--passivepopup" ]; then exit 0; fi
done
printf 'zip\n'
printf 'folder_icons_enabled\n'
exit 0
"#,
        log.display()
    );
    let tool = env.bin.join("kdialog");
    fs::write(&tool, script).unwrap();
    fs::set_permissions(&tool, fs::Permissions::from_mode(0o755)).unwrap();

    env.run(&[Path::new("--settings")]);
    let config = fs::read_to_string(env.config.join("akgthumbs").join("config")).unwrap();
    assert!(config.contains("zip=true"), "config: {config}");
    assert!(config.contains("rar=false"), "config: {config}");
    assert!(
        config.contains("folder_icons_enabled=true"),
        "config: {config}"
    );
    assert!(config.contains("large_enabled=false"), "config: {config}");
    assert!(config.contains("large_confirm=false"), "config: {config}");

    let args = fs::read_to_string(&log).unwrap();
    assert!(args.contains(".folder.svg"), "args: {args}");
    assert!(args.contains("Iconos de carpeta"), "args: {args}");

    fs::remove_dir_all(&env.root).unwrap();
}
