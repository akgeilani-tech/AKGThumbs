use std::fmt;

pub type Result<T> = std::result::Result<T, Error>;

/// Error único del programa. Los errores de crates externos se conservan
/// cuando aportan contexto y se convierten a texto cuando no.
#[derive(Debug)]
pub enum Error {
    Io(std::io::Error),
    Image(image::ImageError),
    Png(png::EncodingError),
    Zip(zip::result::ZipError),
    Archive(String),
    NoImage(String),
    Password(String),
    Split(String),
    Unsupported(String),
    Usage(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Io(error) => write!(f, "E/S: {error}"),
            Error::Image(error) => write!(f, "imagen: {error}"),
            Error::Png(error) => write!(f, "png: {error}"),
            Error::Zip(error) => write!(f, "zip: {error}"),
            Error::Archive(error) => write!(f, "{error}"),
            Error::NoImage(path) => {
                write!(f, "no se encontró una imagen utilizable en {path}")
            }
            Error::Password(what) => write!(f, "archivo con contraseña: {what}"),
            Error::Split(what) => write!(f, "archivo dividido en partes: {what}"),
            Error::Unsupported(what) => write!(f, "no soportado: {what}"),
            Error::Usage(message) => write!(f, "{message}"),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Error::Io(error) => Some(error),
            Error::Image(error) => Some(error),
            Error::Png(error) => Some(error),
            Error::Zip(error) => Some(error),
            _ => None,
        }
    }
}

impl From<std::io::Error> for Error {
    fn from(error: std::io::Error) -> Self {
        Error::Io(error)
    }
}

impl From<image::ImageError> for Error {
    fn from(error: image::ImageError) -> Self {
        Error::Image(error)
    }
}

impl From<png::EncodingError> for Error {
    fn from(error: png::EncodingError) -> Self {
        Error::Png(error)
    }
}

impl From<zip::result::ZipError> for Error {
    fn from(error: zip::result::ZipError) -> Self {
        Error::Zip(error)
    }
}
