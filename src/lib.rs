//! AKGThumbs: miniaturas rápidas para archivos comprimidos en KDE Plasma.
//!
//! La estrategia es la de DarkThumbs: listar solo los metadatos del archivo,
//! elegir una única imagen candidata y extraerla sin descomprimir el resto.

pub mod archive;
pub mod cache;
pub mod cli;
pub mod config;
pub mod context_menu;
pub mod dolphin;
pub mod error;
pub mod folder;
pub mod select;
pub mod settings;
pub mod slow;
pub mod thumb;

pub use error::{Error, Result};
