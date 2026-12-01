/// Tamaño máximo de una entrada individual que estamos dispuestos a extraer.
/// DarkThumbs usa 32 MB; mantener el mismo límite evita que una imagen
/// desproporcionada bloquee la generación de miniaturas.
pub const MAX_ENTRY_BYTES: u64 = 32 * 1024 * 1024;

/// Tamaño mínimo para precalcular la caché de un 7z sólido. Por debajo de
/// este umbral la generación normal cabe en el tiempo de KIO y no merece la
/// pena ocupar la caché con cuatro copias.
pub const PRECACHE_MIN_BYTES: u64 = 100 * 1024 * 1024;

/// Tamaño por defecto si el llamador no indica uno válido.
pub const DEFAULT_SIZE: u32 = 256;

/// Límites defensivos para el tamaño solicitado por KIO.
pub const MIN_SIZE: u32 = 16;
pub const MAX_SIZE: u32 = 4096;

/// Extensiones que el crate `image` puede decodificar con las features activas.
pub const IMAGE_EXTENSIONS: &[&str] = &[
    "jpg", "jpeg", "png", "webp", "gif", "bmp", "tif", "tiff", "ico",
];
