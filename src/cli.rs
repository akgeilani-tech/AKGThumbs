use std::ffi::OsString;
use std::path::PathBuf;

use crate::{Error, Result};

#[derive(Debug, PartialEq, Eq)]
pub enum Command {
    Thumbnail {
        input: PathBuf,
        output: PathBuf,
        size: u32,
    },
    List {
        input: PathBuf,
    },
    Info {
        input: PathBuf,
    },
    Warm {
        input: PathBuf,
        size: u32,
        force: bool,
    },
    Cache {
        input: PathBuf,
        size: u32,
        force: bool,
    },
    /// Uso interno: proceso desacoplado que pregunta al usuario y genera en
    /// segundo plano una miniatura lenta.
    SlowPrompt {
        input: PathBuf,
        size: u32,
        auto: bool,
    },
    Settings,
    Formats,
    EnableDolphin {
        quiet: bool,
    },
    FolderIcons {
        input: PathBuf,
        recursive: bool,
        confirm: bool,
    },
    SyncContextMenu,
    Help,
}

pub fn parse() -> Result<Command> {
    parse_from(std::env::args_os().skip(1))
}

pub fn parse_from<I>(arguments: I) -> Result<Command>
where
    I: IntoIterator<Item = OsString>,
{
    let mut arguments = arguments.into_iter();
    let Some(first) = arguments.next() else {
        return Ok(Command::Help);
    };

    if is(&first, "-h") || is(&first, "--help") {
        return Ok(Command::Help);
    }

    if is(&first, "--settings") {
        if arguments.next().is_some() {
            return Err(Error::Usage(usage()));
        }
        return Ok(Command::Settings);
    }

    if is(&first, "--formats") {
        if arguments.next().is_some() {
            return Err(Error::Usage(usage()));
        }
        return Ok(Command::Formats);
    }

    if is(&first, "--enable-dolphin") {
        let mut quiet = false;
        for argument in arguments {
            if is(&argument, "--quiet") {
                quiet = true;
            } else {
                return Err(Error::Usage(usage()));
            }
        }
        return Ok(Command::EnableDolphin { quiet });
    }

    if is(&first, "--folder-icons") {
        let mut recursive = false;
        let mut confirm = false;
        let mut input = None;
        for argument in arguments {
            if is(&argument, "--recursive") {
                recursive = true;
            } else if is(&argument, "--confirm") {
                confirm = true;
            } else if input.is_none() {
                input = Some(PathBuf::from(argument));
            } else {
                return Err(Error::Usage(usage()));
            }
        }
        let input = input.ok_or_else(|| Error::Usage(usage()))?;
        return Ok(Command::FolderIcons {
            input,
            recursive,
            confirm,
        });
    }

    if is(&first, "--sync-context-menu") {
        if arguments.next().is_some() {
            return Err(Error::Usage(usage()));
        }
        return Ok(Command::SyncContextMenu);
    }

    if is(&first, "-l") || is(&first, "--list") {
        let input = arguments
            .next()
            .ok_or_else(|| Error::Usage(usage()))?;
        if arguments.next().is_some() {
            return Err(Error::Usage(usage()));
        }
        return Ok(Command::List {
            input: PathBuf::from(input),
        });
    }

    if is(&first, "-i") || is(&first, "--info") {
        let input = arguments
            .next()
            .ok_or_else(|| Error::Usage(usage()))?;
        if arguments.next().is_some() {
            return Err(Error::Usage(usage()));
        }
        return Ok(Command::Info {
            input: PathBuf::from(input),
        });
    }

    if is(&first, "-w") || is(&first, "--warm") {
        let (input, size, force) = parse_warm_cache_arguments(arguments)?;
        return Ok(Command::Warm {
            input: PathBuf::from(input),
            size,
            force,
        });
    }

    if is(&first, "-c") || is(&first, "--cache") {
        let (input, size, force) = parse_warm_cache_arguments(arguments)?;
        return Ok(Command::Cache {
            input: PathBuf::from(input),
            size,
            force,
        });
    }

    if is(&first, "--slow-prompt") {
        let input = arguments
            .next()
            .ok_or_else(|| Error::Usage(usage()))?;
        let mut size = None;
        let mut auto = false;
        for argument in arguments {
            if is(&argument, "--auto") {
                auto = true;
            } else if size.is_none() {
                let value = argument
                    .to_str()
                    .and_then(|value| value.parse::<u32>().ok())
                    .ok_or_else(|| {
                        Error::Usage(format!("tamaño inválido: {argument:?}\n{}", usage()))
                    })?;
                size = Some(value);
            } else {
                return Err(Error::Usage(usage()));
            }
        }
        return Ok(Command::SlowPrompt {
            input: PathBuf::from(input),
            size: size.unwrap_or(crate::config::DEFAULT_SIZE),
            auto,
        });
    }

    let input = PathBuf::from(first);
    let output = arguments
        .next()
        .ok_or_else(|| Error::Usage(usage()))?;
    let size = arguments
        .next()
        .ok_or_else(|| Error::Usage(usage()))?;

    if arguments.next().is_some() {
        return Err(Error::Usage(usage()));
    }

    let size = size
        .to_str()
        .and_then(|value| value.parse::<u32>().ok())
        .ok_or_else(|| {
            Error::Usage(format!(
                "tamaño inválido: {size:?}\n{}",
                usage()
            ))
        })?;

    Ok(Command::Thumbnail {
        input,
        output: PathBuf::from(output),
        size,
    })
}

/// Argumentos comunes de `--warm` y `--cache`: `[--force] <entrada> [tamaño]`.
/// `--force` puede ir en cualquier posición después del modo.
fn parse_warm_cache_arguments<I>(arguments: I) -> Result<(OsString, u32, bool)>
where
    I: IntoIterator<Item = OsString>,
{
    let mut force = false;
    let mut positional = Vec::new();
    for argument in arguments {
        if is(&argument, "--force") {
            force = true;
        } else {
            positional.push(argument);
        }
    }

    let mut positional = positional.into_iter();
    let input = positional
        .next()
        .ok_or_else(|| Error::Usage(usage()))?;
    let size = match positional.next() {
        Some(value) => value
            .to_str()
            .and_then(|value| value.parse::<u32>().ok())
            .ok_or_else(|| {
                Error::Usage(format!("tamaño inválido: {value:?}\n{}", usage()))
            })?,
        None => crate::config::DEFAULT_SIZE,
    };
    if positional.next().is_some() {
        return Err(Error::Usage(usage()));
    }

    Ok((input, size, force))
}

fn is(argument: &OsString, expected: &str) -> bool {
    argument.to_str() == Some(expected)
}

pub fn usage() -> String {
    format!(
        "AKGThumbs {version}\n\
         \n\
         Uso:\n\
           AKGThumbs <archivo> <salida.png> <tamaño>\n\
           AKGThumbs --list <archivo>\n\
           AKGThumbs --info <archivo>\n\
           AKGThumbs --warm <archivo|directorio> [tamaño] [--force]\n\
           AKGThumbs --cache <archivo|directorio> [tamaño] [--force]\n\
           AKGThumbs --settings\n\
           AKGThumbs --formats\n\
           AKGThumbs --enable-dolphin [--quiet]\n\
           AKGThumbs --folder-icons <directorio> [--recursive]\n\
         \n\
         Formatos: 7z, cb7, rar, cbr, zip, cbz, epub.\n\
         --settings abre la ventana de tipos de archivo.\n\
         --formats muestra los tipos habilitados sin abrir ventana.\n\
         --enable-dolphin añade AKGThumbs a la lista de vistas previas\n\
         de Dolphin del usuario actual; no toca las demás casillas.\n\
         --folder-icons aplica .directory con .folder.svg, .folder.png o\n\
         .folder.ico (prioridad .svg > .png > .ico); --recursive incluye\n\
         subdirectorios.\n\
         El tamaño es el lado máximo de la miniatura en píxeles.\n\
         --warm extrae una vez sin límite de tiempo para que Dolphin\n\
         complete la siguiente petición dentro de sus 5 segundos.\n\
         --cache precalcula la miniatura de 7z sólidos >= 100 MB en la\n\
         caché de KIO para que Dolphin la muestre al instante.\n\
         --force (solo con --warm/--cache) omite el presupuesto de 4 GiB\n\
         de bloque sólido descomprimido y asume el riesgo de consumir\n\
         varios GB de memoria.",
        version = env!("CARGO_PKG_VERSION")
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(values: &[&str]) -> Vec<OsString> {
        values.iter().map(OsString::from).collect()
    }

    #[test]
    fn parses_thumbnail_mode() {
        assert_eq!(
            parse_from(args(&["a.cbz", "out.png", "256"])).unwrap(),
            Command::Thumbnail {
                input: PathBuf::from("a.cbz"),
                output: PathBuf::from("out.png"),
                size: 256,
            }
        );
    }

    #[test]
    fn parses_list_and_info() {
        assert_eq!(
            parse_from(args(&["--list", "a.7z"])).unwrap(),
            Command::List {
                input: PathBuf::from("a.7z"),
            }
        );
        assert_eq!(
            parse_from(args(&["--info", "a.rar"])).unwrap(),
            Command::Info {
                input: PathBuf::from("a.rar"),
            }
        );
    }

    #[test]
    fn parses_warm_mode() {
        assert_eq!(
            parse_from(args(&["--warm", "a.7z"])).unwrap(),
            Command::Warm {
                input: PathBuf::from("a.7z"),
                size: crate::config::DEFAULT_SIZE,
                force: false,
            }
        );
        assert_eq!(
            parse_from(args(&["--warm", "a.7z", "128"])).unwrap(),
            Command::Warm {
                input: PathBuf::from("a.7z"),
                size: 128,
                force: false,
            }
        );
        assert_eq!(
            parse_from(args(&["--warm", "--force", "a.7z"])).unwrap(),
            Command::Warm {
                input: PathBuf::from("a.7z"),
                size: crate::config::DEFAULT_SIZE,
                force: true,
            }
        );
        assert!(matches!(
            parse_from(args(&["--warm"])),
            Err(Error::Usage(_))
        ));
        assert!(matches!(
            parse_from(args(&["--warm", "a.7z", "abc"])),
            Err(Error::Usage(_))
        ));
        assert!(matches!(
            parse_from(args(&["--warm", "a.7z", "128", "extra"])),
            Err(Error::Usage(_))
        ));
    }

    #[test]
    fn parses_cache_mode() {
        assert_eq!(
            parse_from(args(&["--cache", "a.7z"])).unwrap(),
            Command::Cache {
                input: PathBuf::from("a.7z"),
                size: crate::config::DEFAULT_SIZE,
                force: false,
            }
        );
        assert_eq!(
            parse_from(args(&["--cache", "a.7z", "512"])).unwrap(),
            Command::Cache {
                input: PathBuf::from("a.7z"),
                size: 512,
                force: false,
            }
        );
        assert_eq!(
            parse_from(args(&["--cache", "a.7z", "--force", "512"])).unwrap(),
            Command::Cache {
                input: PathBuf::from("a.7z"),
                size: 512,
                force: true,
            }
        );
        assert!(matches!(
            parse_from(args(&["--cache"])),
            Err(Error::Usage(_))
        ));
        assert!(matches!(
            parse_from(args(&["--cache", "a.7z", "abc"])),
            Err(Error::Usage(_))
        ));
    }

    #[test]
    fn parses_slow_prompt_mode() {
        assert_eq!(
            parse_from(args(&["--slow-prompt", "a.7z"])).unwrap(),
            Command::SlowPrompt {
                input: PathBuf::from("a.7z"),
                size: crate::config::DEFAULT_SIZE,
                auto: false,
            }
        );
        assert_eq!(
            parse_from(args(&["--slow-prompt", "a.7z", "256"])).unwrap(),
            Command::SlowPrompt {
                input: PathBuf::from("a.7z"),
                size: 256,
                auto: false,
            }
        );
        assert_eq!(
            parse_from(args(&["--slow-prompt", "a.7z", "128", "--auto"])).unwrap(),
            Command::SlowPrompt {
                input: PathBuf::from("a.7z"),
                size: 128,
                auto: true,
            }
        );
        assert_eq!(
            parse_from(args(&["--slow-prompt", "a.7z", "--auto"])).unwrap(),
            Command::SlowPrompt {
                input: PathBuf::from("a.7z"),
                size: crate::config::DEFAULT_SIZE,
                auto: true,
            }
        );
        assert!(matches!(
            parse_from(args(&["--slow-prompt"])),
            Err(Error::Usage(_))
        ));
        assert!(matches!(
            parse_from(args(&["--slow-prompt", "a.7z", "abc"])),
            Err(Error::Usage(_))
        ));
        assert!(matches!(
            parse_from(args(&["--slow-prompt", "a.7z", "256", "extra"])),
            Err(Error::Usage(_))
        ));
    }

    #[test]
    fn rejects_missing_arguments_and_bad_size() {
        assert!(matches!(
            parse_from(args(&["a.cbz"])),
            Err(Error::Usage(_))
        ));
        assert!(matches!(
            parse_from(args(&["a.cbz", "out.png", "abc"])),
            Err(Error::Usage(_))
        ));
    }

    #[test]
    fn parses_settings_and_formats() {
        assert_eq!(
            parse_from(args(&["--settings"])).unwrap(),
            Command::Settings
        );
        assert_eq!(
            parse_from(args(&["--formats"])).unwrap(),
            Command::Formats
        );
        assert_eq!(
            parse_from(args(&["--enable-dolphin"])).unwrap(),
            Command::EnableDolphin { quiet: false }
        );
        assert_eq!(
            parse_from(args(&["--enable-dolphin", "--quiet"])).unwrap(),
            Command::EnableDolphin { quiet: true }
        );
        assert!(matches!(
            parse_from(args(&["--enable-dolphin", "extra"])),
            Err(Error::Usage(_))
        ));
        assert!(matches!(
            parse_from(args(&["--settings", "extra"])),
            Err(Error::Usage(_))
        ));
        assert!(matches!(
            parse_from(args(&["--formats", "extra"])),
            Err(Error::Usage(_))
        ));
    }

    #[test]
    fn parses_folder_icons_mode() {
        assert_eq!(
            parse_from(args(&["--folder-icons", "/tmp/carpeta"])).unwrap(),
            Command::FolderIcons {
                input: PathBuf::from("/tmp/carpeta"),
                recursive: false,
                confirm: false,
            }
        );
        assert_eq!(
            parse_from(args(&["--folder-icons", "/tmp/carpeta", "--recursive"])).unwrap(),
            Command::FolderIcons {
                input: PathBuf::from("/tmp/carpeta"),
                recursive: true,
                confirm: false,
            }
        );
        assert_eq!(
            parse_from(args(&["--folder-icons", "--confirm", "/tmp/carpeta"])).unwrap(),
            Command::FolderIcons {
                input: PathBuf::from("/tmp/carpeta"),
                recursive: false,
                confirm: true,
            }
        );
        assert!(matches!(
            parse_from(args(&["--folder-icons"])),
            Err(Error::Usage(_))
        ));
        assert!(matches!(
            parse_from(args(&["--folder-icons", "a", "b"])),
            Err(Error::Usage(_))
        ));
        assert!(usage().contains("--folder-icons"));
    }

    #[test]
    fn parses_sync_context_menu_mode() {
        assert_eq!(
            parse_from(args(&["--sync-context-menu"])).unwrap(),
            Command::SyncContextMenu
        );
        assert!(matches!(
            parse_from(args(&["--sync-context-menu", "extra"])),
            Err(Error::Usage(_))
        ));
    }

    #[test]
    fn no_arguments_shows_help() {
        assert_eq!(parse_from(Vec::<OsString>::new()).unwrap(), Command::Help);
    }
}
