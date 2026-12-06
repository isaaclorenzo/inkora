//! Entrada y salida de Inkora.
//!
//! - Formato nativo `.inkora`: una base SQLite con los tiles comprimidos en
//!   LZ4 y guardado incremental (solo se reescriben los tiles que cambiaron).
//! - Exportación a PNG y JPG, e importación de imágenes como tiles.
//! - Carpeta de recuperación para sesiones que terminaron de forma abrupta.

mod comun;
mod imagen;
mod nativo;
pub mod pinceles;
mod recuperacion;

pub use imagen::{
    decodificar_rgba, exportar_jpg, exportar_png, exportar_regiones, importar_imagen, leer_rgba,
    png_rgba, rgba_a_tiles,
};
pub use nativo::{Guardado, Vistazo, abrir, vistazo};
pub use recuperacion::{
    Recuperable, borrar_recuperacion, carpeta_recuperacion, listar_recuperables,
};
