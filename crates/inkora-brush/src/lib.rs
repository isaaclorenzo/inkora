//! Motor de pincel de Inkora.
//!
//! Recorrido de cada trazo:
//! muestras del lápiz → suavizado → curva Catmull-Rom → estampaciones (dabs)
//! espaciadas según el diámetro → forma de la punta (redonda o imagen,
//! textura del papel) → búfer del trazo → composición sobre la capa.
//!
//! Hay dos caminos: el de **lavado** (un solo color, alfa de 16 bits, la
//! opacidad del trazo nunca se supera) y el **directo** (cada estampación
//! se funde sobre una copia de la capa: difuminar, mezclar, acumular).

pub mod biblioteca;
pub mod buffer;
pub mod curve;
pub mod directo;
pub mod engine;
pub mod generador;
pub mod paquete;
pub mod settings;
pub mod stamp;
pub mod tip;
pub mod trazo;

pub use biblioteca::{Biblioteca, CATEGORIAS, Pincel};
pub use buffer::{Aplicacion, StrokeBuffer, StrokeOverlay, apply_to_tile, commit_stroke};
pub use curve::PressureCurve;
pub use directo::{DirectBuffer, DirectOverlay, Directo};
pub use engine::{Azar, Dab, InputPoint, StrokeEngine};
pub use settings::{
    BrushKind, BrushSettings, ModoAngulo, ModoEstabilizador, ModoPincel, ModoTextura,
};
pub use stamp::Forma;
pub use tip::{Cuadro, Gris, Punta, Recursos, Resuelto, Textura};
pub use trazo::{Destino, Trazo, vista_previa};
