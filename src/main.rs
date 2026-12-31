use akgthumbs::archive;
use akgthumbs::cache;
use akgthumbs::cli::{self, Command};
use akgthumbs::config;
use akgthumbs::context_menu;
use akgthumbs::dolphin;
use akgthumbs::folder;
use akgthumbs::select;
use akgthumbs::settings;
use akgthumbs::slow;
use akgthumbs::{thumb, Error, Result};

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// Límite fijo que KIO aplica a cada miniatura (`m_timeoutTimer->start(5s)`).
const KIO_TIMEOUT_SECS: f64 = 5.0;

fn main() {
    if let Err(error) = run() {
        match error {
            Error::Usage(message) => {
                eprintln!("{message}");
                std::process::exit(2);
            }
            other => {
                eprintln!("AKGThumbs: {other}");
                std::process::exit(1);
            }
        }
    }
}

fn run() -> Result<()> {
    match cli::parse()? {
        Command::Help => {
            println!("{}", cli::usage());
            Ok(())
        }
        Command::Settings => settings::run_dialog(),
        Command::Formats => {
            print!("{}", settings::report());
            Ok(())
        }
        Command::EnableDolphin { quiet } => enable_dolphin(quiet),
        Command::Thumbnail {
            input,
            output,
            size,
        } => {
            let settings = settings::Settings::load();
            if !settings.allows_path(&input) {
                return Ok(());
            }
            let size = size.clamp(config::MIN_SIZE, config::MAX_SIZE);
            if slow::file_is_busy(&input) {
                return Ok(());
            }
            if cache::copy_current_to(&input, &output)? {
                return Ok(());
            }
            let stamp = slow::FileStamp::capture(&input);
            let _activity = slow::ActivityGuard::start(&input);
            match slow::render_with_budget(&input, &output, size, slow::THUMB_BUDGET) {
                slow::Attempt::Ready(Ok(())) => {
                    if stamp
                        .as_ref()
                        .is_some_and(|stamp| stamp.changed_since(&input))
                    {
                        let _ = std::fs::remove_file(&output);
                    }
                    Ok(())
                }
                slow::Attempt::Ready(Err(error)) => {
                    if slow::is_unstable_since(stamp.as_ref(), &input) {
                        return Err(error);
                    }
                    if settings.large_files_enabled
                        && slow::should_offer_error(&error, &input)
                    {
                        let _ = slow::request_prompt(
                            &input,
                            size,
                            settings.large_files_confirm,
                        );
                    }
                    Err(error)
                }
                slow::Attempt::Slow => {
                    if slow::is_unstable_since(stamp.as_ref(), &input) {
                        return Ok(());
                    }
                    if settings.large_files_enabled {
                        slow::request_prompt(&input, size, settings.large_files_confirm)
                    } else {
                        Ok(())
                    }
                }
            }
        }
        Command::SlowPrompt { input, size, auto } => {
            slow::prompt_and_generate(&input, size, !auto)
        }
        Command::List { input } => {
            let kind = archive::detect(&input)?;
            let entries = archive::list(&input)?;
            println!("# {} ({})", input.display(), kind.name());
            for entry in entries {
                let kind = if entry.is_dir { "d" } else { "f" };
                println!("{kind}\t{}\t{}", entry.size, entry.name);
            }
            Ok(())
        }
        Command::Info { input } => {
            let kind = archive::detect(&input)?;
            let entries = archive::list(&input)?;
            println!("archivo: {}", input.display());
            println!("formato: {}", kind.name());
            println!("entradas: {}", entries.len());
            match select::choose_index(&entries) {
                Some(index) => {
                    let entry = &entries[index];
                    println!("elegida: {} ({} bytes)", entry.name, entry.size);
                }
                None => println!("elegida: ninguna"),
            }
            Ok(())
        }
        Command::Warm { input, size, force } => {
            let size = size.clamp(config::MIN_SIZE, config::MAX_SIZE);
            warn_force(force);
            if input.is_dir() {
                warm_directory(&input, size, force)
            } else {
                let elapsed = warm_one(&input, size, force)?;
                let seconds = elapsed.as_secs_f64();
                println!("calentado: {} en {seconds:.2} s", input.display());
                if seconds >= KIO_TIMEOUT_SECS {
                    println!(
                        "aviso: este intento incluye la lectura del disco. Si al repetir \
                         --warm sigue por encima de 5 s, Dolphin no podrá generarla ni con \
                         la caché del sistema caliente: haría falta precalcular la miniatura."
                    );
                } else {
                    println!(
                        "Abre la carpeta en Dolphin y pulsa F5; la miniatura debería \
                         generarse dentro del límite de 5 s."
                    );
                }
                Ok(())
            }
        }
        Command::Cache { input, size, force } => {
            let size = size.clamp(config::MIN_SIZE, config::MAX_SIZE);
            warn_force(force);
            if input.is_dir() {
                cache_directory(&input, size, force)
            } else {
                cache_one(&input, size, force)
            }
        }
        Command::FolderIcons {
            input,
            recursive,
            confirm,
        } => folder_icons_command(&input, recursive, confirm),
        Command::SyncContextMenu => {
            context_menu::sync_from_settings()?;
            Ok(())
        }
    }
}

/// `--folder-icons <directorio> [--recursive]`: aplicación explícita.
/// Con `--confirm` (acción del menú contextual) consulta el ajuste y pide
/// confirmación antes de modificar `.directory`.
fn folder_icons_command(input: &Path, recursive: bool, confirm: bool) -> Result<()> {
    if !input.is_dir() {
        return Err(Error::Archive(format!(
            "no es un directorio: {}",
            input.display()
        )));
    }
    let menu_settings = if confirm {
        let settings = settings::Settings::load();
        if !settings.folder_context_menu_enabled {
            return Ok(());
        }
        Some(settings)
    } else {
        None
    };
    let recursive = recursive
        || menu_settings
            .as_ref()
            .is_some_and(|settings| settings.folder_context_menu_subfolders);
    let mut first_error: Option<Error> = None;
    for directory in folder::directories(input, recursive) {
        if let Some(settings) = &menu_settings {
            if settings.folder_context_menu_confirm {
                if let Some(icon) = folder::detect_icon(&directory) {
                    match context_menu::confirm(&directory, icon) {
                        Ok(true) => {}
                        Ok(false) => continue,
                        Err(error) => {
                            let message = format!(
                                "No se pudo pedir confirmación para {}: {error}",
                                directory.display()
                            );
                            if confirm {
                                context_menu::show_error(&message);
                            }
                            println!("{}", message);
                            if first_error.is_none() {
                                first_error = Some(error);
                            }
                            continue;
                        }
                    }
                }
            }
        }
        match folder::apply(&directory) {
            Ok(folder::Outcome::Skipped(reason)) if confirm => {
                let message = format!(
                    "No se pudo aplicar el icono en {}: {reason}",
                    directory.display()
                );
                context_menu::show_error(&message);
                println!("{}", message);
                if first_error.is_none() {
                    first_error = Some(Error::Archive(message));
                }
            }
            Ok(outcome) => println!("{}: {}", directory.display(), outcome.describe()),
            Err(error) => {
                let message = format!(
                    "No se pudo aplicar el icono en {}: {error}",
                    directory.display()
                );
                if confirm {
                    context_menu::show_error(&message);
                }
                println!("{}", message);
                if first_error.is_none() {
                    first_error = Some(error);
                }
            }
        }
    }
    match first_error {
        Some(error) => Err(error),
        None => Ok(()),
    }
}

/// Añade AKGThumbs a las vistas previas de Dolphin sin tocar otras casillas.
fn enable_dolphin(quiet: bool) -> Result<()> {
    let outcome = dolphin::enable()?;
    if !quiet {
        match outcome {
            dolphin::Outcome::NoConfig | dolphin::Outcome::NoPlugins => println!(
                "Dolphin habilitará todos los thumbnailers por defecto, \
                 incluido AKGThumbs; no hay que modificar dolphinrc."
            ),
            dolphin::Outcome::EmptyPlugins => println!(
                "La lista de vistas previas de Dolphin está vacía; se respeta \
                 y no se modifica. Activa AKGThumbs en Configurar Dolphin → \
                 Interfaz → Vistas previas."
            ),
            dolphin::Outcome::AlreadyEnabled => {
                println!("AKGThumbs ya estaba habilitado en las vistas previas de Dolphin.")
            }
            dolphin::Outcome::Added(_) => println!(
                "AKGThumbs añadido a las vistas previas de Dolphin. \
                 Reinicia Dolphin para aplicarlo."
            ),
        }
    }
    Ok(())
}

/// Aviso único cuando se omite el presupuesto de bloque sólido.
fn warn_force(force: bool) {
    if force {
        println!(
            "aviso: --force omite el presupuesto de bloque sólido 7z y permite \
             RAR sólido; un bloque grande puede consumir varios GB de memoria y \
             provocar OOM."
        );
    }
}

fn cache_one(input: &Path, size: u32, force: bool) -> Result<()> {
    let path = cache::absolute(input)?;
    if !cache::is_eligible(&path)? {
        println!(
            "omitida: {} (no es un 7z sólido de al menos {} MB)",
            path.display(),
            config::PRECACHE_MIN_BYTES / (1024 * 1024)
        );
        return Ok(());
    }

    let outcome = cache::precache(&path, size, force)?;
    if outcome.already_cached {
        println!("ya en caché: {} (4 niveles)", path.display());
    } else {
        println!(
            "precalculada: {} en {:.2} s ({} niveles)",
            path.display(),
            outcome.elapsed.as_secs_f64(),
            outcome.written
        );
    }
    Ok(())
}

fn cache_directory(directory: &Path, size: u32, force: bool) -> Result<()> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(directory)?
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.path())
        .filter(|path| path.is_file() && archive::detect(path).is_ok())
        .collect();
    files.sort();

    if files.is_empty() {
        println!(
            "no hay archivos comprimidos compatibles en {}",
            directory.display()
        );
        return Ok(());
    }

    let mut calculated = 0;
    let mut already = 0;
    let mut skipped = 0;
    let mut errors = 0;

    for path in &files {
        let name = path
            .file_name()
            .and_then(|value| value.to_str())
            .unwrap_or("?");
        match cache::is_eligible(path) {
            Ok(false) => skipped += 1,
            Ok(true) => match cache::precache(path, size, force) {
                Ok(outcome) if outcome.already_cached => {
                    already += 1;
                    println!("  ya en caché  {name}");
                }
                Ok(outcome) => {
                    calculated += 1;
                    println!(
                        "  {:>6.2} s  {name}",
                        outcome.elapsed.as_secs_f64()
                    );
                }
                Err(error) => {
                    errors += 1;
                    println!("  error     {name}: {error}");
                }
            },
            Err(error) => {
                errors += 1;
                println!("  error     {name}: {error}");
            }
        }
    }

    println!(
        "\n{calculated} precalculadas, {already} ya en caché, {skipped} omitidas, \
         {errors} errores en {}.",
        directory.display()
    );
    Ok(())
}

/// Extrae y decodifica como lo haría KIO, pero sin límite de tiempo y sin
/// escribir la miniatura en la caché. Al terminar, las páginas del archivo
/// quedan en la caché del sistema y la siguiente petición de Dolphin suele
/// caber en sus 5 segundos.
fn warm_one(input: &Path, size: u32, force: bool) -> Result<Duration> {
    let start = Instant::now();
    let data = archive::extract_cover_with_force(input, force)?;

    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|value| value.as_nanos())
        .unwrap_or(0);
    let output = std::env::temp_dir().join(format!(
        "akgthumbs-warm-{}-{stamp}.png",
        std::process::id()
    ));

    let rendered = thumb::make_thumbnail(&data, size, &output);
    let _ = std::fs::remove_file(&output);
    rendered?;

    Ok(start.elapsed())
}

fn warm_directory(directory: &Path, size: u32, force: bool) -> Result<()> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(directory)?
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.path())
        .filter(|path| path.is_file() && archive::detect(path).is_ok())
        .collect();
    files.sort();

    if files.is_empty() {
        println!(
            "no hay archivos comprimidos compatibles en {}",
            directory.display()
        );
        return Ok(());
    }

    let total = files.len();
    let mut warmed = 0;
    let mut slow: Vec<&str> = Vec::new();
    for path in &files {
        let name = path
            .file_name()
            .and_then(|value| value.to_str())
            .unwrap_or("?");
        match warm_one(path, size, force) {
            Ok(elapsed) => {
                warmed += 1;
                let seconds = elapsed.as_secs_f64();
                println!("  {:>6.2} s  {name}", seconds);
                if seconds >= KIO_TIMEOUT_SECS {
                    slow.push(name);
                }
            }
            Err(error) => println!("  error     {name}: {error}"),
        }
    }

    println!(
        "\n{warmed}/{total} calentados en {}.",
        directory.display()
    );
    if slow.is_empty() {
        println!("Pulsa F5 en Dolphin; deberían generarse dentro del límite de 5 s.");
    } else {
        println!(
            "aviso: {} tardaron >= 5 s (la primera pasada incluye disco). Si al repetir\n\
             --warm siguen por encima, Dolphin no podrá generarlas ni con la caché\n\
             caliente; haría falta precalcular esas miniaturas:",
            slow.len()
        );
        for name in slow {
            println!("  {name}");
        }
    }
    Ok(())
}
