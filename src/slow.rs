//! Miniaturas que superan el límite de 5 s de KIO.
//!
//! La generación normal corre en un hilo con un presupuesto algo menor que el
//! corte de KIO (5 s). Si se agota, el proceso termina sin escribir la miniatura
//! y lanza un aviso desacoplado. El aviso espera a que terminen todos los
//! intentos normales del directorio y reúne en un solo diálogo solo los
//! archivos que no se cargaron a tiempo. Si el usuario acepta, genera las
//! seleccionadas en segundo plano escribiéndolas en la caché de KIO.

use std::collections::HashSet;
use std::ffi::{OsStr, OsString};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::os::unix::fs::MetadataExt;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crate::{Error, Result, archive, cache, config, thumb};

/// Presupuesto de la ruta normal. KIO corta a los 5 s; 4,5 s deja margen para
/// lanzar el aviso y salir limpiamente sin que KIO mate el proceso.
pub const THUMB_BUDGET: Duration = Duration::from_millis(4_500);

/// Tiempo sin actividad de thumbnailers en el directorio para considerar que
/// KIO terminó de intentar cargar todas las miniaturas del lote.
const SETTLE_QUIET: Duration = Duration::from_millis(1_200);

/// Un archivo modificado hace menos de esto puede seguir copiándose o
/// comprimiéndose; solo entonces se hace la sonda de estabilidad.
const RECENT_CHANGE_WINDOW: Duration = Duration::from_secs(3);

/// Ventana entre dos `stat` para detectar que el archivo sigue creciendo o
/// cambiando (copia, movimiento entre sistemas o compresión en curso).
const STABILITY_PROBE: Duration = Duration::from_millis(150);

/// Instantánea de metadatos para detectar cambios durante la generación.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileStamp {
    len: u64,
    mtime: (i64, i64),
    ctime: (i64, i64),
}

impl FileStamp {
    pub fn capture(path: &Path) -> Option<Self> {
        let metadata = fs::metadata(path).ok()?;
        let modified = metadata
            .modified()
            .ok()?
            .duration_since(UNIX_EPOCH)
            .ok()?;
        Some(Self {
            len: metadata.len(),
            mtime: (modified.as_secs() as i64, i64::from(modified.subsec_nanos())),
            ctime: (metadata.ctime(), metadata.ctime_nsec()),
        })
    }

    fn is_recent(&self) -> bool {
        let Ok(now) = SystemTime::now().duration_since(UNIX_EPOCH) else {
            return false;
        };
        let age = (now.as_secs() as i64).saturating_sub(self.ctime.0);
        age >= 0 && age <= RECENT_CHANGE_WINDOW.as_secs() as i64
    }

    /// `true` si el archivo cambió (o desapareció) desde esta instantánea.
    pub fn changed_since(&self, path: &Path) -> bool {
        match Self::capture(path) {
            Some(current) => current != *self,
            None => true,
        }
    }
}

/// Detecta si un archivo regular se está copiando, moviendo o comprimiendo.
/// Los archivos con ctime antiguo se consideran estables sin sonda; para los
/// recientes se comparan dos `stat` separados por `STABILITY_PROBE`.
pub fn file_is_busy(path: &Path) -> bool {
    let Ok(metadata) = fs::metadata(path) else {
        return false;
    };
    if !metadata.is_file() {
        return false;
    }
    let Some(first) = FileStamp::capture(path) else {
        return false;
    };
    if first.len == 0 && first.is_recent() {
        return true;
    }
    if !first.is_recent() {
        return false;
    }
    thread::sleep(STABILITY_PROBE);
    match FileStamp::capture(path) {
        Some(second) => second != first,
        None => true,
    }
}

/// `true` si el archivo cambió desde `stamp` o sigue en movimiento ahora.
pub fn is_unstable_since(stamp: Option<&FileStamp>, path: &Path) -> bool {
    match stamp {
        Some(stamp) if !stamp.changed_since(path) => file_is_busy(path),
        _ => true,
    }
}

/// Resultado de intentar generar la miniatura dentro del presupuesto.
#[derive(Debug)]
pub enum Attempt {
    /// El hilo terminó a tiempo; el resultado es el de la miniatura.
    Ready(Result<()>),
    /// No terminó a tiempo. No se escribió la salida y hay que preguntar.
    Slow,
}

/// Genera la miniatura en un hilo y espera como máximo `budget`.
///
/// La salida se escribe primero en un archivo temporal junto al destino y se
/// renombra solo si el hilo termina a tiempo. Si vence el presupuesto se lanza
/// el aviso desde el llamador y el proceso termina, lo que también termina el
/// hilo que siga extrayendo o decodificando.
pub fn render_with_budget(
    input: &Path,
    output: &Path,
    size: u32,
    budget: Duration,
) -> Attempt {
    let size = size.clamp(config::MIN_SIZE, config::MAX_SIZE);
    let temporary = temporary_output(output);
    let worker_temporary = temporary.clone();
    let worker_input = input.to_path_buf();

    let outcome = wait_with_budget(budget, move || -> Result<()> {
        let data = archive::extract_cover(&worker_input)?;
        thumb::make_thumbnail(&data, size, &worker_temporary)
    });

    match outcome {
        Some(Ok(())) => match fs::rename(&temporary, output) {
            Ok(()) => Attempt::Ready(Ok(())),
            Err(error) => {
                let _ = fs::remove_file(&temporary);
                Attempt::Ready(Err(Error::Io(error)))
            }
        },
        Some(Err(error)) => {
            let _ = fs::remove_file(&temporary);
            Attempt::Ready(Err(error))
        }
        None => {
            let _ = fs::remove_file(&temporary);
            Attempt::Slow
        }
    }
}

/// Ejecuta `work` en un hilo y devuelve `None` si no termina dentro de
/// `budget` o si el hilo termina de forma anómala.
fn wait_with_budget<T, F>(budget: Duration, work: F) -> Option<T>
where
    T: Send + 'static,
    F: FnOnce() -> T + Send + 'static,
{
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || {
        let _ = sender.send(work());
    });
    receiver.recv_timeout(budget).ok()
}

/// Nombre oculto junto al destino para no dejar una miniatura parcial si KIO
/// corta el proceso.
fn temporary_output(output: &Path) -> PathBuf {
    let name = output
        .file_name()
        .unwrap_or_else(|| OsStr::new("thumb.png"));
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|value| value.as_nanos())
        .unwrap_or(0);
    let mut temporary_name = OsString::from(".");
    temporary_name.push(name);
    temporary_name.push(format!(".akgthumbs-{}-{stamp}.tmp", std::process::id()));
    output.with_file_name(temporary_name)
}

/// Registra que un thumbnailer normal está trabajando en el directorio de
/// `input`. Mientras haya marcadores vivos, el aviso espera; al soltar el
/// guard se actualiza la última actividad.
pub struct ActivityGuard {
    marker: PathBuf,
    last: PathBuf,
}

impl ActivityGuard {
    pub fn start(input: &Path) -> Option<Self> {
        let path = cache::absolute(input).ok()?;
        let directory = cache::absolute(&directory_of(&path)).ok()?;
        let key = cache::cache_key(&directory);
        let root = activity_root();
        fs::create_dir_all(&root).ok()?;
        let last = root.join(format!("{key}.last"));
        touch(&last).ok()?;
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .ok()?
            .as_nanos();
        let marker = root.join(format!(
            "{key}-{}-{stamp}.active",
            std::process::id()
        ));
        fs::write(&marker, std::process::id().to_string()).ok()?;
        Some(Self { marker, last })
    }
}

impl Drop for ActivityGuard {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.marker);
        let _ = touch(&self.last);
    }
}

fn touch(path: &Path) -> std::io::Result<()> {
    let file = OpenOptions::new().create(true).write(true).open(path)?;
    file.set_modified(SystemTime::now())?;
    Ok(())
}

fn activity_root() -> PathBuf {
    state_root().join("activity")
}

/// Indica si un fallo rápido debe entrar en el aviso de miniaturas fallidas.
/// Se excluyen los archivos con contraseña, los que no tienen imágenes y los
/// que están divididos en partes o son multivolumen.
pub fn should_offer_error(error: &Error, path: &Path) -> bool {
    if archive::is_multipart_path(path) {
        return false;
    }
    if let Error::Io(io_error) = error {
        if io_error.kind() == std::io::ErrorKind::NotFound {
            return false;
        }
    }
    !matches!(error, Error::NoImage(_) | Error::Password(_) | Error::Split(_))
}

/// Lanza el proceso desacoplado que espera, pregunta al usuario (si `confirm`)
/// y, si acepta, genera en segundo plano las miniaturas fallidas del directorio.
pub fn request_prompt(input: &Path, size: u32, confirm: bool) -> Result<()> {
    let input = cache::absolute(input)?;
    let executable = std::env::current_exe()?;
    let mut command = Command::new(executable);
    command
        .arg("--slow-prompt")
        .arg(&input)
        .arg(size.to_string());
    if !confirm {
        command.arg("--auto");
    }
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    // Grupo de procesos propio: el aviso sobrevive a que KIO mate o espere
    // al thumbnailer original.
    command.process_group(0);
    command.spawn()?;
    Ok(())
}

#[derive(Debug, Clone)]
struct Candidate {
    path: PathBuf,
    size: u64,
}

enum Answer {
    Selected(Vec<usize>),
    Declined,
}

/// Flujo del proceso desacoplado. Registra el archivo fallido en el lote del
/// directorio, espera a que terminen todos los thumbnailers normales y muestra
/// un solo diálogo con los archivos que no se cargaron (`confirm`) o los genera
/// directamente en segundo plano (sin confirmación).
pub fn prompt_and_generate(input: &Path, size: u32, confirm: bool) -> Result<()> {
    let path = cache::absolute(input)?;
    let directory = cache::absolute(&directory_of(&path))?;
    let dir_key = cache::cache_key(&directory);
    let path_text = path.to_string_lossy().into_owned();

    append_pending(&dir_key, &path_text)?;
    let Some(lock) = PromptLock::acquire(&dir_key)? else {
        // Ya hay un coordinador esperando o mostrando el aviso; el archivo
        // queda registrado en el lote y no se abre otro diálogo.
        return Ok(());
    };

    let result = (|| -> Result<()> {
        wait_until_quiet(&dir_key, SETTLE_QUIET);
        let pending = take_pending(&dir_key);
        let mut candidates = candidates_from_pending(&path, &pending);
        candidates.retain(|candidate| !file_is_busy(&candidate.path));
        if candidates.is_empty() {
            return Ok(());
        }

        let answer = if confirm {
            match ask_user(&directory, &candidates) {
                Ok(answer) => answer,
                Err(_) => Answer::Declined,
            }
        } else {
            Answer::Selected((0..candidates.len()).collect())
        };

        if let Answer::Selected(indices) = answer {
            let selected: Vec<&Candidate> = indices
                .iter()
                .filter_map(|&index| candidates.get(index))
                .collect();
            if selected.is_empty() {
                return Ok(());
            }

            let size = size
                .clamp(config::MIN_SIZE, config::MAX_SIZE)
                .max(config::DEFAULT_SIZE);
            let started = Instant::now();
            let mut generated = 0usize;
            let mut failed = 0usize;
            let mut skipped = 0usize;
            for candidate in &selected {
                if file_is_busy(&candidate.path) {
                    skipped += 1;
                    continue;
                }
                match cache::precache(&candidate.path, size, true) {
                    Ok(_) => generated += 1,
                    Err(_) => failed += 1,
                }
            }
            if generated == 0 && failed == 0 {
                return Ok(());
            }

            let elapsed = started.elapsed().as_secs_f64();
            let noun = if generated == 1 {
                "miniatura generada"
            } else {
                "miniaturas generadas"
            };
            let mut message =
                format!("AKGThumbs: {generated} {noun} en segundo plano en {elapsed:.1} s");
            if failed > 0 {
                message.push_str(&format!(" ({failed} con error)"));
            }
            if skipped > 0 {
                message.push_str(&format!(" ({skipped} omitidas por estar en curso)"));
            }
            message.push_str(". Pulsa F5 si no aparecen.");
            notify(&message);
        }
        Ok(())
    })();

    drop(lock);
    result
}

fn directory_of(path: &Path) -> PathBuf {
    path.parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("."))
}

fn pending_path(key: &str) -> PathBuf {
    state_root().join(format!("{key}.pending"))
}

fn append_pending(key: &str, path_text: &str) -> Result<()> {
    let root = state_root();
    fs::create_dir_all(&root)?;
    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(pending_path(key))?;
    writeln!(file, "{path_text}")?;
    Ok(())
}

fn take_pending(key: &str) -> Vec<String> {
    let path = pending_path(key);
    let text = fs::read_to_string(&path).unwrap_or_default();
    let _ = fs::remove_file(&path);
    text.lines()
        .filter(|line| !line.is_empty())
        .map(str::to_string)
        .collect()
}

/// Espera a que no queden thumbnailers normales vivos en el directorio y a que
/// pase `quiet` desde la última actividad. Si nunca se registró actividad
/// (p. ej. una invocación manual de `--slow-prompt`), devuelve enseguida.
fn wait_until_quiet(key: &str, quiet: Duration) {
    let root = activity_root();
    loop {
        let active = live_activity(&root, key);
        let last = root.join(format!("{key}.last"));
        let elapsed = fs::metadata(&last)
            .and_then(|metadata| metadata.modified())
            .ok()
            .and_then(|modified| modified.elapsed().ok());

        if active == 0 {
            match elapsed {
                None => break,
                Some(elapsed) if elapsed >= quiet => break,
                Some(_) => {}
            }
        }

        let sleep = match elapsed {
            Some(elapsed) if active == 0 => quiet
                .saturating_sub(elapsed)
                .min(Duration::from_millis(100)),
            _ => Duration::from_millis(100),
        };
        thread::sleep(sleep.max(Duration::from_millis(20)));
    }
}

fn live_activity(root: &Path, key: &str) -> usize {
    let prefix = format!("{key}-");
    let mut active = 0usize;
    let Ok(entries) = fs::read_dir(root) else {
        return 0;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(name) = name.to_str() else {
            continue;
        };
        if !name.starts_with(&prefix) || !name.ends_with(".active") {
            continue;
        }
        let pid_text = fs::read_to_string(entry.path()).unwrap_or_default();
        let live = pid_text
            .trim()
            .parse::<u32>()
            .map(|pid| Path::new("/proc").join(pid.to_string()).exists())
            .unwrap_or(false);
        if live {
            active += 1;
        } else {
            let _ = fs::remove_file(entry.path());
        }
    }
    active
}

/// Lista final del diálogo: solo los archivos que pidieron miniatura y no la
/// cargaron a tiempo, deduplicados. El disparador se incluye siempre.
fn candidates_from_pending(trigger: &Path, pending: &[String]) -> Vec<Candidate> {
    let mut seen = HashSet::new();
    let mut candidates = Vec::new();
    for item in pending {
        if !seen.insert(item.clone()) {
            continue;
        }
        let path = PathBuf::from(item);
        let metadata = fs::metadata(&path);
        let is_trigger = path == trigger;
        if metadata.as_ref().map(|m| m.is_file()).unwrap_or(false) || is_trigger {
            candidates.push(Candidate {
                path,
                size: metadata.map(|m| m.len()).unwrap_or(0),
            });
        }
    }
    if !candidates.iter().any(|candidate| candidate.path == trigger) {
        let size = fs::metadata(trigger).map(|metadata| metadata.len()).unwrap_or(0);
        candidates.push(Candidate {
            path: trigger.to_path_buf(),
            size,
        });
    }
    candidates.sort_by(|left, right| {
        let left_name = left
            .path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_lowercase();
        let right_name = right
            .path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_lowercase();
        left_name
            .cmp(&right_name)
            .then_with(|| left.path.cmp(&right.path))
    });
    candidates
}

fn question_message(directory: &Path, candidates: &[Candidate]) -> String {
    let folder = display_name(directory);
    let count = candidates.len();
    let noun = if count == 1 { "archivo" } else { "archivos" };
    format!(
        "Miniaturas que no se cargaron en «{folder}»: {count} {noun}.\n\
         Fallaron al generarse (límite de 5 segundos, presupuesto de memoria u otro error);\n\
         el resto del directorio ya se cargó.\n\n\
         ¿Quieres generarlas en segundo plano?\n\
         Puede tardar bastante y consumir mucha memoria.\n\n\
         Desmarca las que no quieras. Si cancelas, quedarán sin miniatura.\n\
         Pulsa F5 para volver a preguntar."
    )
}

fn candidate_label(candidate: &Candidate) -> String {
    format!(
        "{} ({})",
        display_name(&candidate.path),
        human_size(candidate.size)
    )
}

fn human_size(bytes: u64) -> String {
    const MIB: f64 = 1024.0 * 1024.0;
    const GIB: f64 = 1024.0 * 1024.0 * 1024.0;
    if bytes as f64 >= GIB {
        format!("{:.2} GB", bytes as f64 / GIB)
    } else {
        format!("{:.0} MB", bytes as f64 / MIB)
    }
}

fn display_name(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.display().to_string())
}

/// Pregunta al usuario en un único diálogo con la lista de archivos que no se
/// cargaron a tiempo. Solo las seleccionadas se generan; cancelar deja todas
/// sin miniatura.
fn ask_user(directory: &Path, candidates: &[Candidate]) -> Result<Answer> {
    let message = question_message(directory, candidates);
    match ask_kdialog(&message, candidates) {
        Ok(answer) => Ok(answer),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            match ask_zenity(&message, candidates) {
                Ok(answer) => Ok(answer),
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => Err(Error::Archive(
                    "no hay kdialog ni zenity para preguntar al usuario".into(),
                )),
                Err(error) => Err(Error::Io(error)),
            }
        }
        Err(error) => Err(Error::Io(error)),
    }
}

fn ask_kdialog(message: &str, candidates: &[Candidate]) -> std::io::Result<Answer> {
    let mut command = Command::new("kdialog");
    command
        .arg("--title")
        .arg("AKGThumbs")
        .arg("--icon")
        .arg("akgthumbs")
        .arg("--separate-output")
        .arg("--checklist")
        .arg(message);
    for (index, candidate) in candidates.iter().enumerate() {
        command
            .arg(index.to_string())
            .arg(candidate_label(candidate))
            .arg("on");
    }
    command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());

    let child = command.spawn()?;
    spawn_focus_thread(child.id());
    let output = child.wait_with_output()?;
    if !output.status.success() {
        return Ok(Answer::Declined);
    }

    let mut selected = Vec::new();
    for line in String::from_utf8_lossy(&output.stdout).lines() {
        if let Ok(index) = line.trim().parse::<usize>() {
            if index < candidates.len() && !selected.contains(&index) {
                selected.push(index);
            }
        }
    }
    if selected.is_empty() {
        Ok(Answer::Declined)
    } else {
        Ok(Answer::Selected(selected))
    }
}

fn ask_zenity(message: &str, candidates: &[Candidate]) -> std::io::Result<Answer> {
    let mut text = String::from(message);
    for candidate in candidates {
        text.push_str("\n• ");
        text.push_str(&candidate_label(candidate));
    }
    let mut command = Command::new("zenity");
    command
        .arg("--question")
        .arg("--title=AKGThumbs")
        .arg("--icon=akgthumbs")
        .arg(format!("--text={text}"))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    let mut child = command.spawn()?;
    spawn_focus_thread(child.id());
    let status = child.wait()?;
    if status.success() {
        Ok(Answer::Selected((0..candidates.len()).collect()))
    } else {
        Ok(Answer::Declined)
    }
}

/// Intenta traer el diálogo al frente mediante un script efímero de KWin. Es
/// opcional: si KWin no expone D-Bus o el script falla, el aviso sigue ahí.
fn spawn_focus_thread(pid: u32) {
    if std::env::var_os("AKGTHUMBS_NO_FOCUS").is_some() {
        return;
    }
    let _ = thread::Builder::new()
        .name("akgthumbs-focus".into())
        .spawn(move || {
            thread::sleep(Duration::from_millis(350));
            activate_window(pid);
        });
}

fn activate_window(pid: u32) {
    let root = state_root();
    if fs::create_dir_all(&root).is_err() {
        return;
    }
    let script_path = root.join(format!("focus-{pid}.js"));
    let script = format!(
        "const targetPid = {pid};\n\
         const windows = workspace.windowList();\n\
         for (let i = 0; i < windows.length; ++i) {{\n\
           const w = windows[i];\n\
           if (w.pid === targetPid || w.caption === \"AKGThumbs\") {{\n\
             w.minimized = false;\n\
             workspace.raiseWindow(w);\n\
             workspace.activeWindow = w;\n\
             break;\n\
           }}\n\
         }}\n"
    );
    if fs::write(&script_path, script).is_err() {
        return;
    }

    let name = format!("akgthumbs-focus-{pid}");
    let loaded = Command::new("qdbus6")
        .args([
            "org.kde.KWin",
            "/Scripting",
            "org.kde.kwin.Scripting.loadScript",
        ])
        .arg(&script_path)
        .arg(&name)
        .output();
    if let Ok(loaded) = loaded {
        if loaded.status.success() {
            let id = String::from_utf8_lossy(&loaded.stdout).trim().to_string();
            if !id.is_empty() && id.chars().all(|character| character.is_ascii_digit()) {
                let _ = Command::new("qdbus6")
                    .args([
                        "org.kde.KWin",
                        &format!("/Scripting/Script{id}"),
                        "org.kde.kwin.Script.run",
                    ])
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .status();
                let _ = Command::new("qdbus6")
                    .args([
                        "org.kde.KWin",
                        "/Scripting",
                        "org.kde.kwin.Scripting.unloadScript",
                        &name,
                    ])
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .status();
            }
        }
    }
    let _ = fs::remove_file(&script_path);
}

/// Aviso pasivo al terminar la generación; nunca bloquea ni hace fallar el
/// flujo.
fn notify(message: &str) {
    let _ = Command::new("kdialog")
        .arg("--title")
        .arg("AKGThumbs")
        .arg("--icon")
        .arg("akgthumbs")
        .arg("--passivepopup")
        .arg(message)
        .arg("6")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
}

/// Bloqueo por directorio mientras hay un aviso abierto o una generación en
/// curso. Si el proceso muere, el PID del archivo deja de existir y se limpia.
struct PromptLock {
    path: PathBuf,
}

impl PromptLock {
    fn acquire(key: &str) -> Result<Option<Self>> {
        Self::acquire_in(&state_root(), key)
    }

    fn acquire_in(root: &Path, key: &str) -> Result<Option<Self>> {
        fs::create_dir_all(root)?;
        let path = root.join(format!("{key}.lock"));
        for _ in 0..2 {
            match OpenOptions::new().write(true).create_new(true).open(&path) {
                Ok(mut file) => {
                    write!(file, "{}", std::process::id())?;
                    return Ok(Some(Self { path }));
                }
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
                    if lock_is_live(&path) {
                        return Ok(None);
                    }
                    let _ = fs::remove_file(&path);
                }
                Err(error) => return Err(Error::Io(error)),
            }
        }
        Ok(None)
    }
}

impl Drop for PromptLock {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}

fn lock_is_live(path: &Path) -> bool {
    let Ok(text) = fs::read_to_string(path) else {
        return false;
    };
    if let Ok(pid) = text.trim().parse::<u32>() {
        return Path::new("/proc").join(pid.to_string()).exists();
    }
    // Archivo recién creado antes de escribir el PID: tratarlo como vivo.
    fs::metadata(path)
        .and_then(|metadata| metadata.modified())
        .ok()
        .and_then(|modified| modified.elapsed().ok())
        .map(|elapsed| elapsed < Duration::from_secs(2))
        .unwrap_or(false)
}

/// Directorio de bloqueos y estado: `$XDG_RUNTIME_DIR/akgthumbs` o uno temporal
/// por usuario si no existe.
fn state_root() -> PathBuf {
    if let Some(value) = std::env::var_os("XDG_RUNTIME_DIR") {
        let path = PathBuf::from(value);
        if path.is_absolute() {
            return path.join("akgthumbs");
        }
    }
    let uid = fs::metadata("/proc/self")
        .map(|metadata| metadata.uid())
        .unwrap_or(0);
    std::env::temp_dir().join(format!("akgthumbs-{uid}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    fn temp_dir(tag: &str) -> PathBuf {
        let directory = std::env::temp_dir().join(format!(
            "akgthumbs-slow-{tag}-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&directory).unwrap();
        directory
    }

    fn write_test_zip(path: &Path) {
        let mut source = Vec::new();
        image::RgbaImage::from_pixel(80, 120, image::Rgba([200, 30, 40, 255]))
            .write_to(&mut Cursor::new(&mut source), image::ImageFormat::Png)
            .unwrap();
        let file = fs::File::create(path).unwrap();
        let mut writer = zip::ZipWriter::new(file);
        let options = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Stored);
        writer.start_file("pages/001.png", options).unwrap();
        writer.write_all(&source).unwrap();
        writer.finish().unwrap();
    }

    #[test]
    fn wait_returns_value_within_budget() {
        assert_eq!(wait_with_budget(Duration::from_secs(1), || 42), Some(42));
    }

    #[test]
    fn wait_returns_none_after_budget() {
        let started = Instant::now();
        let value = wait_with_budget(Duration::from_millis(20), || {
            thread::sleep(Duration::from_millis(150));
            1
        });
        assert_eq!(value, None);
        assert!(started.elapsed() < Duration::from_millis(120));
    }

    #[test]
    fn renders_a_normal_archive_within_budget() {
        let directory = temp_dir("render");
        let archive = directory.join("comic.cbz");
        write_test_zip(&archive);
        let output = directory.join("thumb.png");

        let attempt = render_with_budget(&archive, &output, 64, Duration::from_secs(5));
        assert!(
            matches!(attempt, Attempt::Ready(Ok(()))),
            "resultado inesperado: {attempt:?}"
        );
        assert!(output.is_file());
        let (width, height) = image::image_dimensions(&output).unwrap();
        assert!(width > 0 && height > 0 && width <= 64 && height <= 64);

        let leftovers: Vec<_> = fs::read_dir(&directory)
            .unwrap()
            .filter_map(|entry| entry.ok())
            .filter(|entry| {
                entry
                    .file_name()
                    .to_string_lossy()
                    .contains(".akgthumbs-")
            })
            .collect();
        assert!(leftovers.is_empty(), "quedaron temporales: {leftovers:?}");

        fs::remove_dir_all(&directory).unwrap();
    }

    #[test]
    fn temporary_output_stays_next_to_destination() {
        let output = Path::new("/tmp/salida/mini.png");
        let temporary = temporary_output(output);
        assert_eq!(temporary.parent(), output.parent());
        let name = temporary.file_name().unwrap().to_string_lossy();
        assert!(name.starts_with(".mini.png.akgthumbs-"));
        assert!(name.ends_with(".tmp"));
    }

    #[test]
    fn question_lists_only_timed_out_files_and_warns_about_time_and_f5() {
        let candidates = vec![
            Candidate {
                path: PathBuf::from("/tmp/Carpeta/pack grande.cbz"),
                size: 200 * 1024 * 1024,
            },
            Candidate {
                path: PathBuf::from("/tmp/Carpeta/otro.7z"),
                size: 1536 * 1024 * 1024,
            },
        ];
        let message = question_message(Path::new("/tmp/Carpeta"), &candidates);
        assert!(message.contains("Carpeta"));
        assert!(message.contains("no se cargaron"));
        assert!(message.contains("2 archivos"));
        assert!(message.contains("5 segundos"));
        assert!(message.contains("segundo plano"));
        assert!(message.contains("F5"));
        assert!(message.contains("sin miniatura"));
        assert_eq!(
            candidate_label(&candidates[0]),
            "pack grande.cbz (200 MB)"
        );
        assert_eq!(candidate_label(&candidates[1]), "otro.7z (1.50 GB)");
    }

    #[test]
    fn fast_errors_are_offered_except_password_no_image_and_multipart() {
        let path = Path::new("/tmp/pack.7z");
        assert!(should_offer_error(
            &Error::Unsupported("el bloque sólido supera el presupuesto".into()),
            path
        ));
        assert!(should_offer_error(
            &Error::Archive("archive corrupto".into()),
            path
        ));
        assert!(!should_offer_error(
            &Error::NoImage("sin imágenes".into()),
            path
        ));
        assert!(!should_offer_error(
            &Error::Password("cifrado".into()),
            path
        ));
        assert!(!should_offer_error(
            &Error::Split("multivolumen".into()),
            path
        ));
        assert!(!should_offer_error(
            &Error::Unsupported("presupuesto".into()),
            Path::new("/tmp/pack.part1.rar")
        ));
        assert!(!should_offer_error(
            &Error::Archive("dañado".into()),
            Path::new("/tmp/pack.7z.001")
        ));
    }

    #[test]
    fn pending_candidates_deduplicate_and_keep_trigger() {
        let directory = temp_dir("pending");
        let trigger = directory.join("disparador.cbz");
        write_test_zip(&trigger);
        let second = directory.join("segundo.cbz");
        write_test_zip(&second);
        let trigger_text = trigger.to_string_lossy().into_owned();
        let second_text = second.to_string_lossy().into_owned();
        let missing = directory.join("borrado.cbz").to_string_lossy().into_owned();

        let candidates = candidates_from_pending(
            &trigger,
            &[trigger_text.clone(), second_text.clone(), trigger_text, missing],
        );
        let names: Vec<String> = candidates
            .iter()
            .map(|candidate| display_name(&candidate.path))
            .collect();
        assert_eq!(names, vec!["disparador.cbz", "segundo.cbz"]);

        let only_trigger = candidates_from_pending(&trigger, &[]);
        assert_eq!(only_trigger.len(), 1);
        assert_eq!(only_trigger[0].path, trigger);

        fs::remove_dir_all(&directory).unwrap();
    }

    #[test]
    fn file_stamp_detects_changes_and_busy_probe() {
        let directory = temp_dir("stamp");
        let path = directory.join("archivo.cbz");
        fs::write(&path, b"PK\x03\x04").unwrap();
        let stamp = FileStamp::capture(&path).unwrap();
        assert!(!stamp.changed_since(&path));
        assert!(!file_is_busy(&path));

        let writer = path.clone();
        let handle = thread::spawn(move || {
            let mut file = OpenOptions::new().append(true).open(&writer).unwrap();
            for _ in 0..8 {
                let _ = file.write_all(b"x");
                let _ = file.flush();
                thread::sleep(Duration::from_millis(20));
            }
        });
        thread::sleep(Duration::from_millis(30));
        assert!(file_is_busy(&path), "el archivo en crecimiento debe detectarse");
        handle.join().unwrap();
        assert!(stamp.changed_since(&path));
        fs::remove_dir_all(&directory).unwrap();
    }

    #[test]
    fn lock_blocks_a_second_prompt_until_released() {
        let directory = temp_dir("lock");
        let first = PromptLock::acquire_in(&directory, "key").unwrap();
        assert!(first.is_some());
        assert!(PromptLock::acquire_in(&directory, "key").unwrap().is_none());

        drop(first);
        assert!(PromptLock::acquire_in(&directory, "key").unwrap().is_some());
        fs::remove_dir_all(&directory).unwrap();
    }

    #[test]
    fn lock_replaces_a_stale_pid() {
        let directory = temp_dir("stale");
        fs::write(directory.join("key.lock"), "4294967295").unwrap();
        let lock = PromptLock::acquire_in(&directory, "key").unwrap();
        assert!(lock.is_some());
        let contents = fs::read_to_string(directory.join("key.lock")).unwrap();
        assert_eq!(contents.trim(), std::process::id().to_string());
        fs::remove_dir_all(&directory).unwrap();
    }
}
