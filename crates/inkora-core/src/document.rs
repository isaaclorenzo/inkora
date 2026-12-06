//! Documento: tamaño, fondo, pila de capas (con carpetas) y selección.
//!
//! Las capas están en un vector de abajo arriba. Una carpeta es una capa más
//! y sus hijos son las capas que la nombran como `parent`; están siempre
//! justo debajo de ella, seguidos (como en Photoshop o Krita), así que la
//! lista plana se dibuja en el panel tal cual con sangría.

use std::sync::Arc;

use rustc_hash::FxHashSet;

pub use crate::blend::BlendMode;
use crate::color::Color;
use crate::grid::TileGrid;
use crate::mask::Mask;
use crate::rect::IRect;
use crate::tile::TileCoord;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, PartialOrd, Ord)]
pub struct LayerId(pub u64);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LayerKind {
    Raster,
    /// Carpeta: no tiene píxeles propios.
    Group {
        abierta: bool,
    },
}

#[derive(Clone)]
pub struct Layer {
    pub id: LayerId,
    pub name: String,
    pub visible: bool,
    /// 0..=1
    pub opacity: f32,
    pub blend: BlendMode,
    /// Proteger transparencia: solo se pinta donde ya hay píxeles.
    pub lock_alpha: bool,
    /// Capa bloqueada: no se puede pintar ni mover.
    pub locked: bool,
    /// Máscara de recorte: se ve solo donde hay píxeles en la capa base de abajo.
    pub clip: bool,
    /// Capa de referencia para el cubo de pintura y la varita.
    pub reference: bool,
    /// Etiqueta de color en el panel (0 = ninguna).
    pub label: u8,
    /// Carpeta que la contiene.
    pub parent: Option<LayerId>,
    pub kind: LayerKind,
    /// Capa de texto: sus píxeles salen de este texto (ver [`crate::texto`]).
    pub texto: Option<Arc<crate::texto::Texto>>,
    grid: TileGrid,
}

impl Layer {
    pub fn raster(id: LayerId, name: impl Into<String>) -> Self {
        Self {
            id,
            name: name.into(),
            visible: true,
            opacity: 1.0,
            blend: BlendMode::Normal,
            lock_alpha: false,
            locked: false,
            clip: false,
            reference: false,
            label: 0,
            parent: None,
            kind: LayerKind::Raster,
            texto: None,
            grid: TileGrid::new(),
        }
    }

    pub fn group(id: LayerId, name: impl Into<String>) -> Self {
        Self {
            blend: BlendMode::PassThrough,
            kind: LayerKind::Group { abierta: true },
            ..Self::raster(id, name)
        }
    }

    pub fn is_group(&self) -> bool {
        matches!(self.kind, LayerKind::Group { .. })
    }

    pub fn grid(&self) -> &TileGrid {
        &self.grid
    }

    /// Píxeles de la capa (en una carpeta está siempre vacío).
    pub fn grid_mut(&mut self) -> &mut TileGrid {
        &mut self.grid
    }

    pub fn set_grid(&mut self, g: TileGrid) {
        self.grid = g;
    }

    /// Opacidad en 0..=255.
    pub fn opacity_u8(&self) -> u8 {
        (self.opacity.clamp(0.0, 1.0) * 255.0 + 0.5) as u8
    }
}

/// Imagen de referencia guardada con el documento (no forma parte del dibujo).
#[derive(Clone)]
pub struct Reference {
    pub name: String,
    pub width: u32,
    pub height: u32,
    /// RGBA8 de alfa recto, fila a fila.
    pub rgba: Arc<Vec<u8>>,
}

/// Guías de impresión de una página: el lienzo entero es el sangrado, el
/// acabado es donde se corta el papel y el marco, la zona segura.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Guias {
    pub acabado: IRect,
    pub marco: IRect,
}

/// Mesa de trabajo (como en Photoshop): una zona con nombre del lienzo que
/// se puede exportar por separado.
#[derive(Clone, Debug, PartialEq)]
pub struct Mesa {
    pub nombre: String,
    pub rect: IRect,
}

/// Lo que el documento guarda además de los píxeles y se dibuja encima del
/// lienzo: guías de página, trazados de la Pluma y mesas de trabajo.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Extras {
    pub guias: Option<Guias>,
    pub trazados: Vec<crate::trazado::Trazado>,
    pub mesas: Vec<Mesa>,
}

#[derive(Clone)]
pub struct Document {
    pub width: u32,
    pub height: u32,
    /// Color del papel; con alfa 0 el fondo es transparente.
    pub background: Color,
    /// Resolución en píxeles por pulgada (solo informativa: impresión y reglas).
    pub dpi: f32,
    /// De abajo arriba.
    pub layers: Vec<Layer>,
    /// Índice de la capa activa.
    pub active: usize,
    /// Selección actual (`None` = todo el lienzo).
    pub selection: Option<Mask>,
    pub references: Vec<Reference>,
    /// Guías de página (cómic y manga).
    pub guias: Option<Guias>,
    /// Trazados de la herramienta Pluma.
    pub trazados: Vec<crate::trazado::Trazado>,
    pub mesas: Vec<Mesa>,
    next_id: u64,
}

impl Document {
    pub fn new(width: u32, height: u32, background: Color, first_layer: &str) -> Self {
        let mut d = Self {
            width,
            height,
            background,
            dpi: 300.0,
            layers: Vec::new(),
            active: 0,
            selection: None,
            references: Vec::new(),
            guias: None,
            trazados: Vec::new(),
            mesas: Vec::new(),
            next_id: 1,
        };
        let id = d.new_layer_id();
        d.layers.push(Layer::raster(id, first_layer));
        d
    }

    pub fn extras(&self) -> Extras {
        Extras {
            guias: self.guias,
            trazados: self.trazados.clone(),
            mesas: self.mesas.clone(),
        }
    }

    pub fn set_extras(&mut self, e: Extras) {
        self.guias = e.guias;
        self.trazados = e.trazados;
        self.mesas = e.mesas;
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

    // ----- Árbol de carpetas -------------------------------------------------

    /// Número de carpetas por encima de la capa.
    pub fn depth(&self, i: usize) -> usize {
        let mut n = 0;
        let mut p = self.layers[i].parent;
        while let Some(id) = p {
            n += 1;
            p = self.index_of(id).and_then(|j| self.layers[j].parent);
            if n > 64 {
                break;
            }
        }
        n
    }

    /// `a` es una carpeta que contiene (a cualquier profundidad) la capa `i`.
    pub fn is_ancestor(&self, a: LayerId, i: usize) -> bool {
        let mut p = self.layers[i].parent;
        let mut n = 0;
        while let Some(id) = p {
            if id == a {
                return true;
            }
            p = self.index_of(id).and_then(|j| self.layers[j].parent);
            n += 1;
            if n > 64 {
                break;
            }
        }
        false
    }

    /// Índices de la capa `i` y todo su contenido (si es carpeta): un rango
    /// seguido que termina en `i`.
    pub fn block(&self, i: usize) -> std::ops::Range<usize> {
        let id = self.layers[i].id;
        let mut start = i;
        while start > 0 && self.is_ancestor(id, start - 1) {
            start -= 1;
        }
        start..i + 1
    }

    /// Visible ella y todas sus carpetas.
    pub fn effectively_visible(&self, i: usize) -> bool {
        self.layers[i].visible && self.ancestors(i).all(|j| self.layers[j].visible)
    }

    /// Bloqueada ella o alguna carpeta que la contiene.
    pub fn effectively_locked(&self, i: usize) -> bool {
        self.layers[i].locked || self.ancestors(i).any(|j| self.layers[j].locked)
    }

    /// Índices de las carpetas que contienen la capa, de dentro afuera.
    pub fn ancestors(&self, i: usize) -> impl Iterator<Item = usize> + '_ {
        let mut p = self.layers[i].parent;
        let mut n = 0;
        std::iter::from_fn(move || {
            let id = p?;
            n += 1;
            if n > 64 {
                return None;
            }
            let j = self.index_of(id)?;
            p = self.layers[j].parent;
            Some(j)
        })
    }

    /// Algún antecesor está cerrado (la capa no se ve en el panel).
    pub fn hidden_in_panel(&self, i: usize) -> bool {
        self.ancestors(i)
            .any(|j| matches!(self.layers[j].kind, LayerKind::Group { abierta: false }))
    }

    /// Orden y carpetas de todas las capas (para deshacer reorganizaciones).
    pub fn structure(&self) -> Vec<(LayerId, Option<LayerId>)> {
        self.layers.iter().map(|l| (l.id, l.parent)).collect()
    }

    /// Reordena las capas según `orden` (todas deben existir).
    pub fn apply_structure(&mut self, orden: &[(LayerId, Option<LayerId>)]) {
        let activa = self.layers.get(self.active).map(|l| l.id);
        let mut antes: Vec<Option<Layer>> = std::mem::take(&mut self.layers)
            .into_iter()
            .map(Some)
            .collect();
        for &(id, parent) in orden {
            if let Some(pos) = antes
                .iter()
                .position(|l| l.as_ref().is_some_and(|l| l.id == id))
                && let Some(mut l) = antes[pos].take()
            {
                l.parent = parent;
                self.layers.push(l);
            }
        }
        // Lo que no estuviera en el orden se conserva arriba.
        self.layers.extend(antes.into_iter().flatten());
        self.active = activa
            .and_then(|id| self.index_of(id))
            .unwrap_or(0)
            .min(self.layers.len().saturating_sub(1));
    }

    /// Color visible en un píxel: el resultado de la composición sobre el papel.
    pub fn sample_merged(&self, x: i32, y: i32) -> Color {
        let c = TileCoord::of_pixel(x, y);
        let (ox, oy) = c.origin();
        let papel = self.background.to_premul();
        match crate::compose::compose_tile(self, c, None) {
            Some(t) => {
                let mut p = papel;
                crate::compose::over_px(&mut p, t.get(x - ox, y - oy), 255);
                Color::from_premul(p)
            }
            None => Color::from_premul(papel),
        }
    }

    /// Memoria aproximada de los píxeles de todas las capas.
    pub fn bytes(&self) -> usize {
        self.layers.iter().map(|l| l.grid().bytes()).sum::<usize>()
            + self.selection.as_ref().map_or(0, |s| s.bytes())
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

    #[test]
    fn carpetas_y_bloques() {
        let mut d = Document::new(64, 64, Color::WHITE, "Fondo");
        let g = d.new_layer_id();
        let a = d.new_layer_id();
        let b = d.new_layer_id();
        let mut la = Layer::raster(a, "A");
        la.parent = Some(g);
        let mut lb = Layer::raster(b, "B");
        lb.parent = Some(g);
        d.layers.push(la);
        d.layers.push(lb);
        d.layers.push(Layer::group(g, "Carpeta"));
        assert_eq!(d.block(3), 1..4);
        assert_eq!(d.block(0), 0..1);
        assert_eq!(d.depth(1), 1);
        assert!(d.is_ancestor(g, 2));
        d.layers[3].visible = false;
        assert!(!d.effectively_visible(1));
        let s = d.structure();
        let mut inv = s.clone();
        inv.reverse();
        d.apply_structure(&inv);
        assert_eq!(d.layers[0].id, g);
        d.apply_structure(&s);
        assert_eq!(d.structure(), s);
    }
}
