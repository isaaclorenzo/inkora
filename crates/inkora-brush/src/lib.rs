//! Motor de pincel de Inkora.
//!
//! Recorrido de cada trazo:
//! muestras del lápiz → suavizado → curva Catmull-Rom → estampaciones (dabs)
//! espaciadas según el diámetro → búfer del trazo (alfa de 16 bits) →
//! composición sobre la capa (en vivo para la pantalla y, al soltar, de verdad).

pub mod buffer;
pub mod curve;
pub mod engine;
pub mod settings;

pub use buffer::{StrokeBuffer, StrokeOverlay, commit_stroke};
pub use curve::PressureCurve;
pub use engine::{Dab, InputPoint, StrokeEngine};
pub use settings::{BrushKind, BrushSettings};
