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
    data: PathBuf,
    bin: PathBuf,
}

impl Env {
    fn new(tag: &str) -> Self {
        let root = temp_dir(tag);
        let home = root.join("home");
        let config = root.join("config");
        let cache = root.join("cache");
        let runtime = root.join("run");
        let data = root.join("data");
        let bin = root.join("bin");
        for directory in [&home, &config, &cache, &runtime, &data, &bin] {
            fs::create_dir_all(directory).unwrap();
        }
        Self {
            root,
            home,
            config,
            cache,
            runtime,
            data,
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
            .env("XDG_DATA_HOME", &self.data)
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

    fn menu_path(&self) -> PathBuf {
        self.data
            .join("kio")
            .join("servicemenus")
            .join("akgthumbs-folder-icon.desktop")
    }

    fn fake_kdialog(&self, mode: &str, log: &Path) {
        let script = format!(
            r#"#!/bin/sh
printf '%s\n' "$*" >> "{log}"
for arg in "$@"; do
  if [ "$arg" = "--passivepopup" ] || [ "$arg" = "--error" ]; then exit 0; fi
done
mode="$(cat "{mode_file}")"
if [ "$mode" = "checklist" ]; then
  printf 'zip\n'
  exit 0
fi
exit "$mode"
"#,
            log = log.display(),
            mode_file = self.root.join("kdialog.mode").display()
        );
        let tool = self.bin.join("kdialog");
        fs::write(&tool, script).unwrap();
        fs::set_permissions(&tool, fs::Permissions::from_mode(0o755)).unwrap();
        fs::write(self.root.join("kdialog.mode"), mode).unwrap();
    }

    fn fake_kbuildsycoca(&self, log: &Path) {
        let script = format!(
            "#!/bin/sh\nprintf '%s\\n' \"$*\" >> \"{}\"\nexit 0\n",
            log.display()
        );
        let tool = self.bin.join("kbuildsycoca6");
        fs::write(&tool, script).unwrap();
        fs::set_permissions(&tool, fs::Permissions::from_mode(0o755)).unwrap();
    }
}

#[test]
fn thumbnail_path_no_longer_applies_folder_icon() {
    let env = Env::new("thumb");
    let folder = env.root.join("carpeta");
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join(".folder.png"), b"png").unwrap();
    let archive = folder.join("comic.cbz");
    write_test_zip(&archive);
    let output_png = env.root.join("salida.png");

    env.run(&[&archive, &output_png, Path::new("64")]);
    assert!(output_png.is_file());
    assert!(
        !folder.join(".directory").exists(),
        "la ruta del thumbnailer no debe escribir .directory"
    );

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
fn warm_and_cache_do_not_apply_folder_icon() {
    let env = Env::new("warm-cache");
    let folder = env.root.join("carpeta");
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join(".folder.ico"), b"ico").unwrap();

    env.run(&[Path::new("--cache"), &folder]);
    assert!(
        !folder.join(".directory").exists(),
        "--cache no debe escribir .directory"
    );

    let other = env.root.join("otra");
    fs::create_dir_all(&other).unwrap();
    fs::write(other.join(".folder.svg"), b"svg").unwrap();
    env.run(&[Path::new("--warm"), &other]);
    assert!(
        !other.join(".directory").exists(),
        "--warm no debe escribir .directory"
    );

    fs::remove_dir_all(&env.root).unwrap();
}

#[test]
fn sync_context_menu_installs_and_removes_user_service_menu() {
    let env = Env::new("menu");
    let log = env.root.join("kbuildsycoca.log");
    env.fake_kbuildsycoca(&log);
    let menu = env.menu_path();

    env.run(&[Path::new("--sync-context-menu")]);
    assert!(menu.is_file(), "debe crearse {}", menu.display());
    let text = fs::read_to_string(&menu).unwrap();
    assert!(text.contains("MimeType=inode/directory;"), "menú: {text}");
    assert!(text.contains("X-KDE-MaxNumberOfUrls=1"), "menú: {text}");
    assert!(text.contains("Name=Aplicar icono .folder"), "menú: {text}");
    assert!(
        text.contains("--folder-icons --confirm %f"),
        "menú: {text}"
    );
    let mode = fs::metadata(&menu).unwrap().permissions().mode();
    assert!(mode & 0o111 != 0, "el menú debe ser ejecutable: {mode:o}");
    assert!(fs::read_to_string(&log).unwrap().contains("--noincremental"));

    // Si el archivo existente perdió el bit de ejecución, se repara.
    fs::set_permissions(&menu, fs::Permissions::from_mode(0o644)).unwrap();
    env.run(&[Path::new("--sync-context-menu")]);
    let mode = fs::metadata(&menu).unwrap().permissions().mode();
    assert!(mode & 0o111 != 0, "debe restaurarse el bit +x: {mode:o}");

    env.write_config("folder_context_menu_enabled=false\n");
    env.run(&[Path::new("--sync-context-menu")]);
    assert!(!menu.exists(), "el menú debe retirarse al desactivarlo");

    env.write_config("folder_context_menu_enabled=true\n");
    env.run(&[Path::new("--sync-context-menu")]);
    assert!(menu.is_file(), "el menú debe volver al activarlo");

    fs::remove_dir_all(&env.root).unwrap();
}

#[test]
fn sync_context_menu_refuses_symlink_and_directory() {
    let env = Env::new("menu-nonregular");
    let menu = env.menu_path();
    fs::create_dir_all(menu.parent().unwrap()).unwrap();
    let target = env.root.join("objetivo.txt");
    fs::write(&target, "no tocar\n").unwrap();
    fs::set_permissions(&target, fs::Permissions::from_mode(0o644)).unwrap();
    std::os::unix::fs::symlink(&target, &menu).unwrap();

    let output = env
        .command(&[Path::new("--sync-context-menu")])
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(fs::symlink_metadata(&menu).unwrap().file_type().is_symlink());
    assert_eq!(fs::read_to_string(&target).unwrap(), "no tocar\n");
    let mode = fs::metadata(&target).unwrap().permissions().mode();
    assert_eq!(mode & 0o111, 0, "no debe cambiar permisos del destino: {mode:o}");

    fs::remove_file(&menu).unwrap();
    fs::create_dir(&menu).unwrap();
    let output = env
        .command(&[Path::new("--sync-context-menu")])
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(fs::symlink_metadata(&menu).unwrap().is_dir());

    fs::remove_dir_all(&env.root).unwrap();
}

#[test]
fn folder_icons_confirm_setting_false_does_not_invoke_dialog() {
    let env = Env::new("confirm-off");
    let folder = env.root.join("carpeta");
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join(".folder.svg"), b"svg").unwrap();
    env.write_config(
        "folder_context_menu_enabled=true\nfolder_context_menu_confirm=false\n",
    );
    let log = env.root.join("kdialog.log");
    env.fake_kdialog("0", &log);

    env.run(&[
        Path::new("--folder-icons"),
        Path::new("--confirm"),
        &folder,
    ]);
    let text = fs::read_to_string(folder.join(".directory")).unwrap();
    assert!(text.contains("Icon=./.folder.svg"), "contenido: {text}");
    assert!(!log.exists(), "no debe abrirse diálogo de confirmación");

    fs::remove_dir_all(&env.root).unwrap();
}

#[test]
fn folder_icons_menu_action_applies_to_subfolders_when_enabled() {
    let env = Env::new("subfolders");
    let folder = env.root.join("carpeta");
    let child = folder.join("sub");
    let nested = child.join("nieta");
    fs::create_dir_all(&nested).unwrap();
    fs::write(folder.join(".folder.svg"), b"svg").unwrap();
    fs::write(child.join(".folder.png"), b"png").unwrap();
    fs::write(nested.join(".folder.ico"), b"ico").unwrap();

    // Por defecto (subcarpetas desactivado) solo se aplica a la carpeta indicada.
    env.write_config(
        "folder_context_menu_enabled=true\nfolder_context_menu_confirm=false\n",
    );
    env.run(&[
        Path::new("--folder-icons"),
        Path::new("--confirm"),
        &folder,
    ]);
    assert!(folder.join(".directory").is_file());
    assert!(!child.join(".directory").exists());
    assert!(!nested.join(".directory").exists());

    // Con la opción activa se aplica a toda la descendencia.
    env.write_config(
        "folder_context_menu_enabled=true\n\
         folder_context_menu_confirm=false\n\
         folder_context_menu_subfolders=true\n",
    );
    env.run(&[
        Path::new("--folder-icons"),
        Path::new("--confirm"),
        &folder,
    ]);
    let child_text = fs::read_to_string(child.join(".directory")).unwrap();
    assert!(child_text.contains("Icon=./.folder.png"), "contenido: {child_text}");
    let nested_text = fs::read_to_string(nested.join(".directory")).unwrap();
    assert!(nested_text.contains("Icon=./.folder.ico"), "contenido: {nested_text}");

    fs::remove_dir_all(&env.root).unwrap();
}

#[test]
fn folder_icons_confirm_without_icon_does_not_ask() {
    let env = Env::new("confirm-none");
    let folder = env.root.join("carpeta");
    fs::create_dir_all(&folder).unwrap();
    env.write_config("folder_context_menu_confirm=true\n");
    let log = env.root.join("kdialog.log");
    env.fake_kdialog("0", &log);

    env.run(&[
        Path::new("--folder-icons"),
        Path::new("--confirm"),
        &folder,
    ]);
    assert!(!folder.join(".directory").exists());
    assert!(!log.exists(), "no debe preguntar si no hay .folder.*");

    fs::remove_dir_all(&env.root).unwrap();
}

#[test]
fn folder_icons_confirm_kdialog_error_is_reported() {
    let env = Env::new("confirm-error");
    let folder = env.root.join("carpeta");
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join(".folder.svg"), b"svg").unwrap();
    env.write_config("folder_context_menu_confirm=true\n");
    let log = env.root.join("kdialog.log");
    env.fake_kdialog("2", &log);

    let output = env
        .command(&[
            Path::new("--folder-icons"),
            Path::new("--confirm"),
            &folder,
        ])
        .output()
        .unwrap();
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("kdialog falló con código 2"),
        "stderr: {stderr}"
    );
    assert!(!folder.join(".directory").exists());

    fs::remove_dir_all(&env.root).unwrap();
}

#[test]
fn folder_icons_confirm_uses_kdialog_and_setting() {
    let env = Env::new("confirm");
    let folder = env.root.join("carpeta");
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join(".folder.svg"), b"svg").unwrap();
    env.write_config("folder_context_menu_confirm=true\n");
    let log = env.root.join("kdialog.log");
    env.fake_kdialog("0", &log);

    env.run(&[
        Path::new("--folder-icons"),
        Path::new("--confirm"),
        &folder,
    ]);
    let text = fs::read_to_string(folder.join(".directory")).unwrap();
    assert!(text.contains("Icon=./.folder.svg"), "contenido: {text}");
    let args = fs::read_to_string(&log).unwrap();
    assert!(args.contains("--yesno"), "args: {args}");
    assert!(args.contains(".folder.svg"), "args: {args}");

    // Respuesta negativa: no escribe .directory.
    let denied = env.root.join("denegada");
    fs::create_dir_all(&denied).unwrap();
    fs::write(denied.join(".folder.png"), b"png").unwrap();
    env.fake_kdialog("1", &log);
    env.run(&[
        Path::new("--folder-icons"),
        Path::new("--confirm"),
        &denied,
    ]);
    assert!(!denied.join(".directory").exists());

    // Menú desactivado: --confirm no hace nada aunque haya .folder.*.
    let disabled = env.root.join("desactivada");
    fs::create_dir_all(&disabled).unwrap();
    fs::write(disabled.join(".folder.ico"), b"ico").unwrap();
    env.write_config("folder_context_menu_enabled=false\nfolder_context_menu_confirm=true\n");
    env.run(&[
        Path::new("--folder-icons"),
        Path::new("--confirm"),
        &disabled,
    ]);
    assert!(!disabled.join(".directory").exists());

    fs::remove_dir_all(&env.root).unwrap();
}

#[test]
fn kdialog_fallback_preserves_folder_menu_settings() {
    let env = Env::new("kdialog");
    env.write_config(
        "large_enabled=false\n\
         large_confirm=false\n\
         folder_context_menu_enabled=false\n\
         folder_context_menu_confirm=false\n",
    );
    let log = env.root.join("kdialog.log");
    env.fake_kdialog("checklist", &log);

    env.run(&[Path::new("--settings")]);
    let config = fs::read_to_string(env.config.join("akgthumbs").join("config")).unwrap();
    assert!(config.contains("zip=true"), "config: {config}");
    assert!(config.contains("rar=false"), "config: {config}");
    assert!(config.contains("large_enabled=false"), "config: {config}");
    assert!(config.contains("large_confirm=false"), "config: {config}");
    assert!(
        config.contains("folder_context_menu_enabled=false"),
        "config: {config}"
    );
    assert!(
        config.contains("folder_context_menu_confirm=false"),
        "config: {config}"
    );

    let args = fs::read_to_string(&log).unwrap();
    assert!(!args.contains(".folder.svg"), "args: {args}");
    assert!(!args.contains("folder_context_menu"), "args: {args}");

    fs::remove_dir_all(&env.root).unwrap();
}
