//! Todos los textos visibles de la interfaz, en un único sitio.

pub const NOMBRE_APP: &str = "Inkora";

// Panel de depuración (F12)
pub const DEP_TITULO: &str = "Depuración";
pub const DEP_RENDIMIENTO: &str = "Rendimiento";
pub const DEP_FOTOGRAMA: &str = "Fotograma";
pub const DEP_LATENCIA: &str = "Latencia entrada → presentación";
pub const DEP_LATENCIA_MEDIA: &str = "media";
pub const DEP_LATENCIA_MAX: &str = "máx. (1 s)";
pub const DEP_ARRANQUE: &str = "Arranque hasta el primer fotograma";
pub const DEP_MEMORIA: &str = "Memoria (trabajo / privada)";
pub const DEP_GPU: &str = "GPU";
pub const DEP_LAPIZ: &str = "Lápiz";
pub const DEP_DISPOSITIVO: &str = "Dispositivo";
pub const DEP_PRESION: &str = "Presión";
pub const DEP_INCLINACION: &str = "Inclinación X / Y";
pub const DEP_ROTACION: &str = "Rotación";
pub const DEP_FRECUENCIA: &str = "Muestras por segundo";
pub const DEP_BOTONES: &str = "Goma / botón lateral";
pub const DEP_MUESTRAS: &str = "Muestras recibidas";
pub const DEP_SIN_LAPIZ: &str = "Aún no se ha detectado ningún lápiz";
pub const DEP_LAPIZ_TIPO: &str = "Lápiz (Windows Ink)";
pub const DEP_RATON: &str = "Ratón";
pub const DEP_TACTIL: &str = "Táctil";
pub const SI: &str = "sí";
pub const NO: &str = "no";

pub const ERROR_GPU: &str = "No se pudo iniciar el renderizado. Inkora necesita DirectX 12 \
(o su renderizador por software WARP, incluido en Windows 10 y 11).";
