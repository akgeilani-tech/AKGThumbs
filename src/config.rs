/// Tamaño máximo de una entrada individual que estamos dispuestos a extraer.
/// DarkThumbs usa 32 MB; mantener el mismo límite evita que una imagen
/// desproporcionada bloquee la generación de miniaturas.
pub const MAX_ENTRY_BYTES: u64 = 32 * 1024 * 1024;

/// Tamaño mínimo para precalcular la caché de un 7z sólido. Por debajo de
/// este umbral la generación normal cabe en el tiempo de KIO y no merece la
/// pena ocupar la caché con cuatro copias.
pub const PRECACHE_MIN_BYTES: u64 = 100 * 1024 * 1024;

/// Presupuesto de datos descomprimidos de un bloque sólido 7z antes de
/// extraer una entrada.
///
/// En un 7z sólido hay que decodificar el bloque completo hasta la imagen
/// elegida, y `sevenz-rust2` no ofrece una API de streaming que evite
/// materializar ese bloque. La medición del informe de pruebas
/// (`tests/test-20261201-152109.md`, A1) da ~6,7 GB de RSS para un bloque de
/// 3,59 GiB, una amplificación de ~1,8×. Un presupuesto de 4 GiB permite los
/// 7z sólidos habituales del usuario con un caso peor de ~7,2 GB de RSS; por
/// encima se exige `--force`. En equipos de 8–16 GB conviene usar `--cache`
/// con precaución.
pub const MAX_SOLID_BLOCK_BYTES: u64 = 4 * 1024 * 1024 * 1024;

/// Lado máximo (ancho y alto) de una imagen de entrada. Las miniaturas nunca
/// pasan de `MAX_SIZE`, pero se rechazan cabeceras desproporcionadas antes de
/// reservar memoria para decodificarlas.
pub const MAX_IMAGE_DIMENSION: u32 = 16_384;

/// Número máximo de píxeles totales que se decodifican (64 Mpx, 8k×8k).
/// Se comprueba con la cabecera antes de iniciar la decodificación.
pub const MAX_IMAGE_PIXELS: u64 = 64 * 1024 * 1024;

/// Memoria máxima que el decodificador de imágenes puede reservar. Es el
/// límite duro que aplica `image::Limits::max_alloc` además del de píxeles.
pub const MAX_IMAGE_ALLOC_BYTES: u64 = 128 * 1024 * 1024;

/// Tamaño por defecto si el llamador no indica uno válido.
pub const DEFAULT_SIZE: u32 = 256;

/// Límites defensivos para el tamaño solicitado por KIO.
pub const MIN_SIZE: u32 = 16;
pub const MAX_SIZE: u32 = 4096;

/// Extensiones que el crate `image` puede decodificar con las features activas.
pub const IMAGE_EXTENSIONS: &[&str] = &[
    "jpg", "jpeg", "png", "webp", "gif", "bmp", "tif", "tiff", "ico",
];
