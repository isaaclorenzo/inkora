//! Núcleo de Inkora, sin dependencias de interfaz ni de GPU.
//!
//! Los píxeles viven en tiles de 64×64 RGBA8 premultiplicado, compartidos con
//! `Arc` y copiados solo al escribir: un documento vacío no ocupa memoria y el
//! historial guarda únicamente los tiles que cambian.

pub mod color;
pub mod compose;
pub mod document;
pub mod grid;
pub mod history;
pub mod rect;
pub mod tile;
pub mod vista;

pub use color::Color;
pub use document::{BlendMode, Document, Layer, LayerId, LayerKind};
pub use grid::TileGrid;
pub use history::{Affected, Edit, History, LayerProps, TileChange};
pub use rect::IRect;
pub use tile::{TILE, TILE_PIXELS, Tile, TileCoord, TileRef};
pub use vista::Vista;
