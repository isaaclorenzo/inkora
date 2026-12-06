//! Documento: tamaño, fondo y pila de capas.

use rustc_hash::FxHashSet;

use crate::color::Color;
use crate::compose::over_px;
use crate::grid::TileGrid;
use crate::rect::IRect;
use crate::tile::TileCoord;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, PartialOrd, Ord)]
pub struct LayerId(pub u64);

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum BlendMode {
    #[default]
    Normal,
}

#[derive(Clone)]
pub enum LayerKind {
    Raster(TileGrid),
}

#[derive(Clone)]
pub struct Layer {
    pub id: LayerId,
    pub name: String,
    pub visible: bool,
    /// 0..=1
    pub opacity: f32,
    pub blend: BlendMode,
    pub kind: LayerKind,
}

impl Layer {
    pub fn raster(id: LayerId, name: impl Into<String>) -> Self {
        Self {
            id,
            name: name.into(),
            visible: true,
            opacity: 1.0,
            blend: BlendMode::Normal,
            kind: LayerKind::Raster(TileGrid::new()),
        }
    }

    pub fn grid(&self) -> &TileGrid {
        match &self.kind {
            LayerKind::Raster(g) => g,
        }
    }

    pub fn grid_mut(&mut self) -> &mut TileGrid {
        match &mut self.kind {
            LayerKind::Raster(g) => g,
        }
    }
}

#[derive(Clone)]
pub struct Document {
    pub width: u32,
    pub height: u32,
    /// Color del papel; con alfa 0 el fondo es transparente.
    pub background: Color,
    /// De abajo arriba.
    pub layers: Vec<Layer>,
    /// Índice de la capa activa.
    pub active: usize,
    next_id: u64,
}

impl Document {
    pub fn new(width: u32, height: u32, background: Color, first_layer: &str) -> Self {
        let mut d = Self {
            width,
            height,
            background,
            layers: Vec::new(),
            active: 0,
            next_id: 1,
        };
        let id = d.new_layer_id();
        d.layers.push(Layer::raster(id, first_layer));
        d
    }

    pub fn new_layer_id(&mut self) -> LayerId {
        let id = LayerId(self.next_id);
        self.next_id += 1;
        id
    }

    /// Para documentos cargados de disco: el siguiente id libre.
    pub fn set_next_layer_id(&mut self, next: u64) {
        self.next_id = self.next_id.max(next);
    }

    pub fn next_layer_id(&self) -> u64 {
        self.next_id
    }

    pub fn bounds(&self) -> IRect {
        IRect::from_size(self.width, self.height)
    }

    pub fn index_of(&self, id: LayerId) -> Option<usize> {
        self.layers.iter().position(|l| l.id == id)
    }

    pub fn active_layer(&self) -> &Layer {
        &self.layers[self.active]
    }

    pub fn active_layer_mut(&mut self) -> &mut Layer {
        &mut self.layers[self.active]
    }

    /// Tiles con contenido en alguna capa (visible o no).
    pub fn content_tiles(&self) -> FxHashSet<TileCoord> {
        let mut s = FxHashSet::default();
        for l in &self.layers {
            s.extend(l.grid().coords());
        }
        s
    }

    /// Color visible en un píxel: todas las capas visibles sobre el papel.
    pub fn sample_merged(&self, x: i32, y: i32) -> Color {
        let mut p = self.background.to_premul();
        for l in &self.layers {
            if l.visible && l.opacity > 0.0 {
                let op = (l.opacity.clamp(0.0, 1.0) * 255.0 + 0.5) as u32;
                over_px(&mut p, l.grid().pixel(x, y), op);
            }
        }
        Color::from_premul(p)
    }

    /// Memoria aproximada de los píxeles de todas las capas.
    pub fn bytes(&self) -> usize {
        self.layers.iter().map(|l| l.grid().bytes()).sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn muestreo_combinado() {
        let mut d = Document::new(128, 128, Color::WHITE, "Capa 1");
        d.layers[0]
            .grid_mut()
            .tile_mut(TileCoord::new(0, 0))
            .set(5, 5, [0, 0, 0, 255]);
        assert_eq!(d.sample_merged(5, 5).to_u8(), [0, 0, 0, 255]);
        assert_eq!(d.sample_merged(6, 5).to_u8(), [255, 255, 255, 255]);
        d.layers[0].opacity = 0.5;
        let c = d.sample_merged(5, 5).to_u8();
        assert!((126..=129).contains(&c[0]), "{c:?}");
    }
}
