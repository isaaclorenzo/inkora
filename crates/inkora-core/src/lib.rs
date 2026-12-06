//! Núcleo de Inkora, sin dependencias de interfaz ni de GPU.
//!
//! Los píxeles viven en tiles de 64×64 RGBA8 premultiplicado, compartidos con
//! `Arc` y copiados solo al escribir: un documento vacío no ocupa memoria y el
//! historial guarda únicamente los tiles que cambian.

pub mod blend;
pub mod color;
pub mod compose;
pub mod document;
pub mod fill;
pub mod filters;
pub mod grid;
pub mod history;
pub mod manga;
pub mod mask;
pub mod rect;
pub mod texto;
pub mod tile;
pub mod transform;
pub mod trazado;
pub mod vista;

pub use blend::BlendMode;
pub use color::Color;
pub use document::{Document, Extras, Guias, Layer, LayerId, LayerKind, Mesa, Reference};
pub use grid::TileGrid;
pub use history::{Affected, DocState, Edit, History, LayerProps, TileChange};
pub use mask::{Mask, MaskOp};
pub use rect::IRect;
pub use texto::{Alineacion, FormaGlobo, Globo, Texto};
pub use tile::{TILE, TILE_PIXELS, Tile, TileCoord, TileRef};
pub use transform::{Afin, Interpolacion};
pub use vista::Vista;
