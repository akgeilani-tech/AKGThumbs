use std::fs::{self, File};
use std::io::{BufReader, Cursor, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use akgthumbs::cache;

const TIERS: [&str; 4] = ["normal", "large", "x-large", "xx-large"];

fn temp_dir(tag: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let directory = std::path::absolute(std::env::temp_dir()).unwrap().join(format!(
        "akgthumbs-slow-it-{tag}-{}-{nanos}",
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

/// Modos del kdialog falso: 0 = cancelar/rechazar, 1 = aceptar todo,
/// 2 = aceptar solo el primer archivo de la lista.
fn fake_kdialog(bin_dir: &Path, log: &Path, mode: i32) {
    fs::create_dir_all(bin_dir).unwrap();
    let tool = bin_dir.join("kdialog");
    let script = format!(
        r#"#!/bin/sh
printf '%s\n' "$*" >> "{log}"
if [ "{mode}" = "0" ]; then exit 1; fi
found=0
for arg in "$@"; do
  if [ "$arg" = "--checklist" ]; then found=1; fi
done
if [ "$found" != "1" ]; then exit 0; fi
while [ "$#" -gt 0 ]; do
  if [ "$1" = "--checklist" ]; then shift; break; fi
  shift
done
shift
first=1
while [ "$#" -ge 3 ]; do
  tag="$1"; label="$2"; state="$3"; shift 3
  if [ "$state" = "on" ]; then
    if [ "{mode}" = "1" ]; then
      printf '%s\n' "$tag"
    elif [ "$first" = "1" ]; then
      printf '%s\n' "$tag"
      first=0
    fi
  fi
done
exit 0
"#,
        log = log.display(),
        mode = mode
    );
    fs::write(&tool, script).unwrap();
    fs::set_permissions(&tool, fs::Permissions::from_mode(0o755)).unwrap();
}

struct Dirs {
    root: PathBuf,
    archive: PathBuf,
    bin: PathBuf,
    home: PathBuf,
    cache: PathBuf,
    runtime: PathBuf,
    log: PathBuf,
}

impl Dirs {
    fn new(tag: &str) -> Self {
        let root = temp_dir(tag);
        let bin = root.join("bin");
        let home = root.join("home");
        let cache = root.join("cache");
        let runtime = root.join("run");
        for directory in [&home, &cache, &runtime] {
            fs::create_dir_all(directory).unwrap();
        }
        let archive = root.join("comic grande.cbz");
        write_test_zip(&archive);
        Self {
            archive,
            bin,
            home,
            cache,
            runtime,
            log: root.join("kdialog.log"),
            root,
        }
    }

    fn command(&self, tool: &str, arguments: &[&str]) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_AKGThumbs"));
        if tool != "binary" {
            command.arg(tool);
        }
        command.args(arguments);
        command
            .env("HOME", &self.home)
            .env("XDG_CACHE_HOME", &self.cache)
            .env("XDG_RUNTIME_DIR", &self.runtime)
            .env(
                "PATH",
                format!("{}:/usr/bin:/bin", self.bin.display()),
            )
            .env("XDG_CONFIG_HOME", self.root.join("config"))
            .env("AKGTHUMBS_NO_FOCUS", "1");
        command
    }

    fn run(&self, tool: &str, arguments: &[&str]) -> Output {
        let output = self.command(tool, arguments).output().unwrap();
        assert!(
            output.status.success(),
            "falló: {:?}\nstdout: {}\nstderr: {}",
            output.status,
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        output
    }

    fn cache_entry(&self, tier: &str, key: &str) -> PathBuf {
        self.cache
            .join("thumbnails")
            .join(tier)
            .join(format!("{key}.png"))
    }

    fn lock_path(&self, dir_key: &str) -> PathBuf {
        self.runtime
            .join("akgthumbs")
            .join(format!("{dir_key}.lock"))
    }

    fn pending_path(&self, dir_key: &str) -> PathBuf {
        self.runtime
            .join("akgthumbs")
            .join(format!("{dir_key}.pending"))
    }

    fn activity_dir(&self) -> PathBuf {
        self.runtime.join("akgthumbs").join("activity")
    }

    /// Simula actividad reciente de KIO en el directorio para que el
    /// coordinador tenga que esperar el periodo de calma.
    fn touch_activity(&self, dir_key: &str) {
        fs::create_dir_all(self.activity_dir()).unwrap();
        fs::write(self.activity_dir().join(format!("{dir_key}.last")), "").unwrap();
    }

    fn write_config(&self, text: &str) {
        let directory = self.root.join("config").join("akgthumbs");
        fs::create_dir_all(&directory).unwrap();
        fs::write(directory.join("config"), text).unwrap();
    }

    fn active_markers(&self) -> usize {
        fs::read_dir(self.activity_dir())
            .map(|entries| {
                entries
                    .flatten()
                    .filter(|entry| {
                        entry
                            .file_name()
                            .to_string_lossy()
                            .ends_with(".active")
                    })
                    .count()
            })
            .unwrap_or(0)
    }
}

impl Drop for Dirs {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

#[test]
fn accepting_generates_all_cache_tiers_in_background() {
    let dirs = Dirs::new("accept");
    fake_kdialog(&dirs.bin, &dirs.log, 1);
    let key = cache::cache_key(&dirs.archive);
    let dir_key = cache::cache_key(&dirs.root);

    dirs.run(
        "--slow-prompt",
        &[dirs.archive.to_str().unwrap(), "64"],
    );

    // El aviso pasivo posterior es otro kdialog asíncrono.
    let deadline = Instant::now() + Duration::from_secs(2);
    let mut log = fs::read_to_string(&dirs.log).unwrap();
    while !log.contains("--passivepopup") && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(20));
        log = fs::read_to_string(&dirs.log).unwrap();
    }
    assert!(log.contains("--checklist"), "log: {log}");
    assert!(log.contains("comic grande.cbz"), "log: {log}");
    assert!(log.contains("no se cargaron"), "log: {log}");
    assert!(log.contains("5 segundos"), "log: {log}");
    assert!(log.contains("segundo plano"), "log: {log}");
    assert!(log.contains("tardar bastante"), "log: {log}");
    assert!(log.contains("F5"), "log: {log}");
    assert!(log.contains("--passivepopup"), "log: {log}");

    for tier in TIERS {
        let entry = dirs.cache_entry(tier, &key);
        assert!(
            entry.is_file(),
            "falta la entrada {tier}: {}",
            entry.display()
        );
        let reader = png::Decoder::new(BufReader::new(File::open(&entry).unwrap()))
            .read_info()
            .unwrap();
        let info = reader.info();
        assert!(info.width > 0 && info.height > 0);
        assert!(info.width <= 256 && info.height <= 256);
        let text = |keyword: &str| {
            info.uncompressed_latin1_text
                .iter()
                .find(|chunk| chunk.keyword == keyword)
                .map(|chunk| chunk.text.as_str())
        };
        assert_eq!(
            text("Thumb::URI"),
            Some(cache::qt_file_url(&dirs.archive).as_str())
        );
        assert_eq!(text("Thumb::Mimetype"), Some("application/zip"));
        assert!(text("Thumb::MTime").is_some());
        assert!(text("Thumb::Size").is_some());
    }
    assert!(!dirs.lock_path(&dir_key).exists(), "el bloqueo no se liberó");
}

#[test]
fn declining_leaves_no_thumbnail_and_f5_asks_again() {
    let dirs = Dirs::new("decline");
    fake_kdialog(&dirs.bin, &dirs.log, 0);
    let key = cache::cache_key(&dirs.archive);
    let dir_key = cache::cache_key(&dirs.root);

    dirs.run("--slow-prompt", &[dirs.archive.to_str().unwrap(), "256"]);
    let first = fs::read_to_string(&dirs.log).unwrap();
    assert_eq!(first.matches("--checklist").count(), 1);
    assert!(!first.contains("--passivepopup"));
    for tier in TIERS {
        assert!(!dirs.cache_entry(tier, &key).exists());
    }
    assert!(!dirs.lock_path(&dir_key).exists());

    // Un F5 vuelve a invocar el thumbnailer y debe preguntar de nuevo.
    dirs.run("--slow-prompt", &[dirs.archive.to_str().unwrap(), "256"]);
    let second = fs::read_to_string(&dirs.log).unwrap();
    assert_eq!(second.matches("--checklist").count(), 2);
}

#[test]
fn dialog_waits_and_lists_only_the_files_that_timed_out() {
    let dirs = Dirs::new("batch");
    fake_kdialog(&dirs.bin, &dirs.log, 0);
    let dir_key = cache::cache_key(&dirs.root);
    let other = dirs.root.join("otro lento.cbz");
    write_test_zip(&other);
    let normal = dirs.root.join("carga_normal.cbz");
    write_test_zip(&normal);

    // Fuerza que el coordinador espere el periodo de calma mientras el "lote"
    // sigue vivo.
    dirs.touch_activity(&dir_key);
    let started = Instant::now();
    let mut first = dirs
        .command(
            "--slow-prompt",
            &[dirs.archive.to_str().unwrap(), "256"],
        )
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    std::thread::sleep(Duration::from_millis(150));
    // El segundo archivo falla mientras el primero espera: debe acumularse en
    // el mismo aviso, sin abrir otro diálogo.
    dirs.run("--slow-prompt", &[other.to_str().unwrap(), "256"]);
    let status = first.wait().unwrap();
    assert!(status.success());
    assert!(
        started.elapsed() >= Duration::from_millis(900),
        "el diálogo no esperó el periodo de calma"
    );

    let log = fs::read_to_string(&dirs.log).unwrap();
    assert_eq!(log.matches("--checklist").count(), 1);
    assert!(log.contains("2 archivos"), "log: {log}");
    assert!(log.contains("comic grande.cbz"), "log: {log}");
    assert!(log.contains("otro lento.cbz"), "log: {log}");
    assert!(!log.contains("carga_normal.cbz"), "log: {log}");
    assert!(!dirs.lock_path(&dir_key).exists());
    assert!(!dirs.pending_path(&dir_key).exists());
}

#[test]
fn selecting_only_one_generates_only_that_file() {
    let dirs = Dirs::new("partial");
    fake_kdialog(&dirs.bin, &dirs.log, 2);
    let other = dirs.root.join("zz otro.cbz");
    write_test_zip(&other);
    let first_key = cache::cache_key(&dirs.archive);

    dirs.run("--slow-prompt", &[dirs.archive.to_str().unwrap(), "256"]);
    assert!(dirs.cache_entry("normal", &first_key).is_file());
    assert!(fs::read_to_string(&dirs.log)
        .unwrap()
        .matches("--checklist")
        .count()
        == 1);
}

#[test]
fn live_lock_prevents_duplicate_prompts_and_stale_lock_is_replaced() {
    let dirs = Dirs::new("lock");
    fake_kdialog(&dirs.bin, &dirs.log, 1);
    let key = cache::cache_key(&dirs.archive);
    let dir_key = cache::cache_key(&dirs.root);

    fs::create_dir_all(dirs.runtime.join("akgthumbs")).unwrap();
    fs::write(dirs.lock_path(&dir_key), std::process::id().to_string()).unwrap();

    dirs.run("--slow-prompt", &[dirs.archive.to_str().unwrap(), "256"]);
    assert!(!dirs.log.exists(), "no debió abrirse un segundo aviso");
    assert!(!dirs.cache_entry("normal", &key).exists());
    assert!(dirs.pending_path(&dir_key).exists());

    // Un bloqueo de un PID inexistente se considera huérfano.
    fs::write(dirs.lock_path(&dir_key), "4294967295").unwrap();
    dirs.run("--slow-prompt", &[dirs.archive.to_str().unwrap(), "256"]);
    assert!(dirs.cache_entry("normal", &key).is_file());
    let log = fs::read_to_string(&dirs.log).unwrap();
    assert_eq!(log.matches("--checklist").count(), 1);
    assert!(!dirs.lock_path(&dir_key).exists());
}

#[test]
fn timeout_spawns_detached_prompt_and_leaves_no_output() {
    let dirs = Dirs::new("timeout");
    fake_kdialog(&dirs.bin, &dirs.log, 0);
    let dir_key = cache::cache_key(&dirs.root);

    // Un FIFO hace que la extracción quede bloqueada: simula un archivo que
    // no termina dentro del presupuesto sin necesitar un 7z gigante.
    fs::remove_file(&dirs.archive).unwrap();
    let status = Command::new("mkfifo")
        .arg(&dirs.archive)
        .status()
        .unwrap();
    assert!(status.success());

    let output_png = dirs.root.join("out.png");
    let started = Instant::now();
    dirs.run(
        "binary",
        &[
            dirs.archive.to_str().unwrap(),
            output_png.to_str().unwrap(),
            "256",
        ],
    );
    let elapsed = started.elapsed();
    assert!(
        elapsed >= Duration::from_millis(4_300) && elapsed < Duration::from_secs(6),
        "el thumbnailer debió agotar el presupuesto antes del corte de KIO: {elapsed:?}"
    );
    assert!(!output_png.exists());
    assert_eq!(dirs.active_markers(), 0, "quedó un marcador de actividad");

    // El aviso espera el periodo de calma y corre en un proceso desacoplado.
    let deadline = Instant::now() + Duration::from_secs(3);
    while !dirs.log.exists() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(20));
    }
    let log = fs::read_to_string(&dirs.log).expect("el aviso desacoplado no se ejecutó");
    assert!(log.contains("--checklist"), "log: {log}");
    assert!(log.contains("5 segundos"), "log: {log}");
    assert!(log.contains("comic grande.cbz"), "log: {log}");

    let deadline = Instant::now() + Duration::from_secs(3);
    while dirs.lock_path(&dir_key).exists() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(!dirs.lock_path(&dir_key).exists(), "el aviso no liberó el bloqueo");
    assert!(!dirs.cache_entry("normal", &cache::cache_key(&dirs.archive)).exists());
}

#[test]
fn normal_thumbnail_reuses_cache_without_rendering() {
    let dirs = Dirs::new("cache-normal");
    fake_kdialog(&dirs.bin, &dirs.log, 1);
    let key = cache::cache_key(&dirs.archive);
    dirs.run("--slow-prompt", &[dirs.archive.to_str().unwrap(), "256"]);
    let cached = fs::read(dirs.cache_entry("normal", &key)).unwrap();

    // Sin permisos de lectura: si intentara renderizar de nuevo, fallaría.
    fs::set_permissions(&dirs.archive, fs::Permissions::from_mode(0o000)).unwrap();
    let output = dirs.root.join("out.png");
    dirs.run(
        "binary",
        &[
            dirs.archive.to_str().unwrap(),
            output.to_str().unwrap(),
            "128",
        ],
    );
    fs::set_permissions(&dirs.archive, fs::Permissions::from_mode(0o644)).unwrap();

    assert_eq!(fs::read(&output).unwrap(), cached);
    assert_eq!(dirs.active_markers(), 0);
    assert_eq!(
        fs::read_to_string(&dirs.log)
            .unwrap()
            .matches("--checklist")
            .count(),
        1
    );
}

#[test]
fn precache_completes_missing_tiers_from_existing_cache_without_rendering() {
    let dirs = Dirs::new("cache-tiers");
    fake_kdialog(&dirs.bin, &dirs.log, 1);
    let key = cache::cache_key(&dirs.archive);
    dirs.run("--slow-prompt", &[dirs.archive.to_str().unwrap(), "256"]);
    let cached = fs::read(dirs.cache_entry("large", &key)).unwrap();
    fs::remove_file(dirs.cache_entry("normal", &key)).unwrap();
    fs::remove_file(dirs.cache_entry("x-large", &key)).unwrap();

    fs::set_permissions(&dirs.archive, fs::Permissions::from_mode(0o000)).unwrap();
    dirs.run("--slow-prompt", &[dirs.archive.to_str().unwrap(), "256"]);
    fs::set_permissions(&dirs.archive, fs::Permissions::from_mode(0o644)).unwrap();

    for tier in TIERS {
        let entry = dirs.cache_entry(tier, &key);
        assert!(entry.is_file(), "falta el nivel {tier}");
        assert_eq!(fs::read(&entry).unwrap(), cached);
    }
    assert_eq!(
        fs::read_to_string(&dirs.log)
            .unwrap()
            .matches("--checklist")
            .count(),
        2
    );
}

#[test]
fn fast_error_is_included_in_dialog() {
    let dirs = Dirs::new("fast-error");
    fake_kdialog(&dirs.bin, &dirs.log, 0);
    let dir_key = cache::cache_key(&dirs.root);
    let broken = dirs.root.join("roto.cbz");
    fs::write(&broken, b"PK\x03\x04esto no es un zip valido").unwrap();
    let out = dirs.root.join("out.png");

    let output = dirs
        .command(
            "binary",
            &[broken.to_str().unwrap(), out.to_str().unwrap(), "256"],
        )
        .output()
        .unwrap();
    assert!(!output.status.success(), "el error rápido debe propagarse");
    assert!(!out.exists());

    let deadline = Instant::now() + Duration::from_secs(4);
    while !dirs.log.exists() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(20));
    }
    let log = fs::read_to_string(&dirs.log).expect("el error rápido no llegó al diálogo");
    assert_eq!(log.matches("--checklist").count(), 1);
    assert!(log.contains("roto.cbz"), "log: {log}");
    assert!(log.contains("no se cargaron"), "log: {log}");
    assert!(log.contains("5 segundos"), "log: {log}");

    let deadline = Instant::now() + Duration::from_secs(3);
    while dirs.lock_path(&dir_key).exists() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(!dirs.lock_path(&dir_key).exists());
}

#[test]
fn password_no_image_and_multipart_errors_do_not_open_dialog() {
    let dirs = Dirs::new("excluded");
    fake_kdialog(&dirs.bin, &dirs.log, 0);
    let dir_key = cache::cache_key(&dirs.root);

    // ZIP sin ninguna imagen.
    let no_image = dirs.root.join("sin_imagen.cbz");
    {
        let file = File::create(&no_image).unwrap();
        let mut writer = zip::ZipWriter::new(file);
        let options = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Stored);
        writer.start_file("readme.txt", options).unwrap();
        writer.write_all(b"hola").unwrap();
        writer.finish().unwrap();
    }

    // ZIP con imagen cifrada con contraseña.
    let encrypted = dirs.root.join("cifrado.zip");
    {
        let file = File::create(&encrypted).unwrap();
        let mut writer = zip::ZipWriter::new(file);
        let options = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Stored)
            .with_aes_encryption(zip::AesMode::Aes256, "secreto");
        writer.start_file("cover.png", options).unwrap();
        writer.write_all(b"datos cifrados").unwrap();
        writer.finish().unwrap();
    }

    // Volumen de RAR dividido en partes.
    let split = dirs.root.join("dividido.part1.rar");
    fs::write(&split, b"Rar!\x1a\x07\x01\x00basura").unwrap();

    let out = dirs.root.join("out.png");
    for path in [&no_image, &encrypted, &split] {
        let output = dirs
            .command(
                "binary",
                &[path.to_str().unwrap(), out.to_str().unwrap(), "256"],
            )
            .output()
            .unwrap();
        assert!(!output.status.success(), "debió fallar: {}", path.display());
    }

    std::thread::sleep(Duration::from_millis(1500));
    assert!(
        !dirs.log.exists(),
        "no debió abrirse diálogo para estos errores"
    );
    assert!(!dirs.pending_path(&dir_key).exists());
    assert!(!dirs.lock_path(&dir_key).exists());
}

#[test]
fn auto_prompt_generates_without_dialog() {
    let dirs = Dirs::new("auto");
    fake_kdialog(&dirs.bin, &dirs.log, 0);
    let key = cache::cache_key(&dirs.archive);

    dirs.run(
        "--slow-prompt",
        &[dirs.archive.to_str().unwrap(), "256", "--auto"],
    );
    for tier in TIERS {
        assert!(dirs.cache_entry(tier, &key).is_file(), "falta {tier}");
    }
    let deadline = Instant::now() + Duration::from_secs(2);
    while !dirs.log.exists() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(20));
    }
    if dirs.log.exists() {
        let log = fs::read_to_string(&dirs.log).unwrap();
        assert!(!log.contains("--checklist"), "no debió pedir confirmación: {log}");
    }
}

#[test]
fn file_being_copied_is_skipped_without_dialog() {
    let dirs = Dirs::new("busy");
    fake_kdialog(&dirs.bin, &dirs.log, 0);
    let dir_key = cache::cache_key(&dirs.root);
    let path = dirs.root.join("copiando.cbz");
    fs::write(&path, b"PK\x03\x04").unwrap();
    let writer = path.clone();
    let handle = std::thread::spawn(move || {
        let mut file = fs::OpenOptions::new().append(true).open(&writer).unwrap();
        for _ in 0..14 {
            let _ = file.write_all(b"x");
            let _ = file.flush();
            std::thread::sleep(Duration::from_millis(50));
        }
    });

    std::thread::sleep(Duration::from_millis(50));
    let output = dirs
        .command(
            "binary",
            &[path.to_str().unwrap(), dirs.root.join("out.png").to_str().unwrap(), "256"],
        )
        .output()
        .unwrap();
    handle.join().unwrap();
    assert!(output.status.success(), "el archivo en curso debe omitirse en silencio");
    assert!(!dirs.root.join("out.png").exists());
    std::thread::sleep(Duration::from_millis(1500));
    assert!(!dirs.log.exists(), "no debió abrirse diálogo durante la copia");
    assert!(!dirs.pending_path(&dir_key).exists());
    assert!(!dirs.lock_path(&dir_key).exists());
}

#[test]
fn disabled_large_option_skips_prompt() {
    let dirs = Dirs::new("disabled");
    fake_kdialog(&dirs.bin, &dirs.log, 0);
    dirs.write_config("large_enabled=false\n");
    let dir_key = cache::cache_key(&dirs.root);
    let broken = dirs.root.join("roto.cbz");
    fs::write(&broken, b"PK\x03\x04esto no es un zip valido").unwrap();
    let out = dirs.root.join("out.png");

    let output = dirs
        .command(
            "binary",
            &[broken.to_str().unwrap(), out.to_str().unwrap(), "256"],
        )
        .output()
        .unwrap();
    assert!(!output.status.success());
    std::thread::sleep(Duration::from_millis(1500));
    assert!(!dirs.log.exists(), "no debió abrirse diálogo");
    assert!(!dirs.pending_path(&dir_key).exists());
    assert!(!dirs.lock_path(&dir_key).exists());
}

#[test]
fn disabled_confirmation_uses_auto_background_generation() {
    let dirs = Dirs::new("auto-confirm");
    fake_kdialog(&dirs.bin, &dirs.log, 0);
    dirs.write_config("large_confirm=false\n");
    let dir_key = cache::cache_key(&dirs.root);
    let broken = dirs.root.join("roto.cbz");
    fs::write(&broken, b"PK\x03\x04esto no es un zip valido").unwrap();
    let out = dirs.root.join("out.png");

    let output = dirs
        .command(
            "binary",
            &[broken.to_str().unwrap(), out.to_str().unwrap(), "256"],
        )
        .output()
        .unwrap();
    assert!(!output.status.success());

    let deadline = Instant::now() + Duration::from_secs(4);
    while !dirs.log.exists() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(20));
    }
    let log = fs::read_to_string(&dirs.log).expect("no se lanzó la generación automática");
    assert!(!log.contains("--checklist"), "no debió pedir confirmación: {log}");
    assert!(log.contains("--passivepopup"), "log: {log}");
    let deadline = Instant::now() + Duration::from_secs(3);
    while dirs.lock_path(&dir_key).exists() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(!dirs.lock_path(&dir_key).exists());
    assert!(!dirs.pending_path(&dir_key).exists());
}

#[test]
fn normal_thumbnail_path_still_works_without_prompt() {
    let dirs = Dirs::new("normal");
    fake_kdialog(&dirs.bin, &dirs.log, 0);
    let output = dirs.root.join("out.png");
    dirs.run(
        "binary",
        &[
            dirs.archive.to_str().unwrap(),
            output.to_str().unwrap(),
            "64",
        ],
    );
    assert!(output.is_file());
    assert!(!dirs.log.exists(), "la ruta normal no debe preguntar");
    assert_eq!(dirs.active_markers(), 0, "quedó un marcador de actividad");
}
