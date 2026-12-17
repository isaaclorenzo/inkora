//! Historial de deshacer/rehacer.
//!
//! Cada paso guarda solo los tiles que cambiaron (el `Arc` de antes y el de
//! después), así que deshacer un trazo pequeño en un lienzo 8K cuesta unos
//! pocos tiles, no una copia de la imagen.

use std::collections::VecDeque;

use crate::document::{BlendMode, Document, Layer, LayerId, LayerKind};
use crate::mask::Mask;
use crate::tile::{Tile, TileCoord, TileRef};

#[derive(Clone, Debug)]
pub struct TileChange {
    pub coord: TileCoord,
    pub before: Option<TileRef>,
    pub after: Option<TileRef>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct LayerProps {
    pub name: String,
    pub visible: bool,
    pub opacity: f32,
    pub blend: BlendMode,
    pub lock_alpha: bool,
    pub locked: bool,
    pub clip: bool,
    pub reference: bool,
    pub label: u8,
    pub kind: LayerKind,
    pub texto: Option<std::sync::Arc<crate::texto::Texto>>,
}

impl LayerProps {
    pub fn of(l: &Layer) -> Self {
        Self {
            name: l.name.clone(),
            visible: l.visible,
            opacity: l.opacity,
            blend: l.blend,
            lock_alpha: l.lock_alpha,
            locked: l.locked,
            clip: l.clip,
            reference: l.reference,
            label: l.label,
            kind: l.kind,
            texto: l.texto.clone(),
        }
    }

    pub fn apply(&self, l: &mut Layer) {
        l.name.clone_from(&self.name);
        l.visible = self.visible;
        l.opacity = self.opacity;
        l.blend = self.blend;
        l.lock_alpha = self.lock_alpha;
        l.locked = self.locked;
        l.clip = self.clip;
        l.reference = self.reference;
        l.label = self.label;
        l.kind = self.kind;
        l.texto.clone_from(&self.texto);
    }
}

/// Estado completo del lienzo, para cambios que lo tocan todo (tamaño de
/// imagen, girar, fusionar visibles...). Las capas comparten los tiles.
#[derive(Clone)]
pub struct DocState {
    pub width: u32,
    pub height: u32,
    pub dpi: f32,
    pub background: crate::Color,
    pub layers: Vec<Layer>,
    pub active: usize,
    pub selection: Option<Mask>,
    /// Guías, trazados y mesas: se mueven con el lienzo al girarlo o recortarlo.
    pub extras: crate::Extras,
}

impl DocState {
    pub fn of(d: &Document) -> Self {
        Self {
            width: d.width,
            height: d.height,
            dpi: d.dpi,
            background: d.background,
            layers: d.layers.clone(),
            active: d.active,
            selection: d.selection.clone(),
            extras: d.extras(),
        }
    }

    fn restore(&self, d: &mut Document) {
        d.width = self.width;
        d.height = self.height;
        d.dpi = self.dpi;
        d.background = self.background;
        d.layers = self.layers.clone();
        d.active = self.active;
        d.selection = self.selection.clone();
        d.set_extras(self.extras.clone());
    }

    fn bytes(&self) -> usize {
        self.layers.iter().map(|l| l.grid().bytes()).sum()
    }
}

#[derive(Clone)]
pub enum Edit {
    Pixels {
        layer: LayerId,
        changes: Vec<TileChange>,
    },
    AddLayer {
        index: usize,
        layer: Layer,
    },
    RemoveLayer {
        index: usize,
        layer: Layer,
    },
    MoveLayer {
        from: usize,
        to: usize,
    },
    Props {
        layer: LayerId,
        before: LayerProps,
        after: LayerProps,
    },
    /// Fusionar hacia abajo: desaparece la capa superior y cambian píxeles de la inferior.
    MergeDown {
        upper_index: usize,
        upper: Layer,
        lower: LayerId,
        changes: Vec<TileChange>,
    },
    /// Orden y carpetas de las capas.
    Structure {
        before: Vec<(LayerId, Option<LayerId>)>,
        after: Vec<(LayerId, Option<LayerId>)>,
    },
    Selection {
        before: Option<Mask>,
        after: Option<Mask>,
    },
    /// Todo el lienzo (tamaño, capas y selección).
    Canvas {
        before: Box<DocState>,
        after: Box<DocState>,
    },
    /// Guías, trazados de la Pluma o mesas de trabajo.
    Extras {
        before: Box<crate::Extras>,
        after: Box<crate::Extras>,
    },
    /// Varios cambios que se deshacen juntos.
    Group(Vec<Edit>),
}

/// Qué hay que recomponer tras deshacer o rehacer.
#[derive(Debug, PartialEq)]
pub enum Affected {
    Tiles(Vec<TileCoord>),
    All,
    /// Solo cambió la selección.
    Selection,
    /// Solo cambiaron guías, trazados o mesas: no hay píxeles que recomponer.
    Extras,
}

impl Edit {
    fn bytes(&self) -> usize {
        match self {
            Edit::Pixels { changes, .. } => changes.len() * Tile::BYTES,
            Edit::AddLayer { layer, .. } | Edit::RemoveLayer { layer, .. } => layer.grid().bytes(),
            Edit::MergeDown { upper, changes, .. } => {
                upper.grid().bytes() + changes.len() * Tile::BYTES
            }
            Edit::MoveLayer { .. } | Edit::Props { .. } | Edit::Structure { .. } => 64,
            Edit::Extras { before, after } => {
                let n = |e: &crate::Extras| {
                    e.trazados.iter().map(|t| t.nodos.len()).sum::<usize>() * 24
                        + e.mesas.len() * 64
                };
                128 + n(before) + n(after)
            }
            Edit::Selection { before, after } => {
                before.as_ref().map_or(0, |m| m.bytes()) + after.as_ref().map_or(0, |m| m.bytes())
            }
            // Los tiles se comparten con el documento: se cuenta lo de antes.
            Edit::Canvas { before, .. } => before.bytes() / 2,
            Edit::Group(v) => v.iter().map(|e| e.bytes()).sum(),
        }
    }

    /// Aplica el cambio hacia delante (`forward`) o hacia atrás.
    pub fn apply(&self, doc: &mut Document, forward: bool) -> Affected {
        let afectado = match self {
            Edit::Pixels { layer, changes } => {
                let Some(i) = doc.index_of(*layer) else {
                    return Affected::All;
                };
                let g = doc.layers[i].grid_mut();
                for ch in changes {
                    g.set(
                        ch.coord,
                        if forward {
                            ch.after.clone()
                        } else {
                            ch.before.clone()
                        },
                    );
                }
                Affected::Tiles(changes.iter().map(|c| c.coord).collect())
            }
            Edit::AddLayer { index, layer } => {
                if forward {
                    doc.layers.insert(*index, layer.clone());
                    doc.active = *index;
                } else {
                    doc.layers.remove(*index);
                }
                Affected::Tiles(layer.grid().coords().collect())
            }
            Edit::RemoveLayer { index, layer } => {
                if forward {
                    doc.layers.remove(*index);
                } else {
                    doc.layers.insert(*index, layer.clone());
                    doc.active = *index;
                }
                Affected::Tiles(layer.grid().coords().collect())
            }
            Edit::MoveLayer { from, to } => {
                let (a, b) = if forward { (*from, *to) } else { (*to, *from) };
                let l = doc.layers.remove(a);
                doc.layers.insert(b, l);
                doc.active = b;
                Affected::All
            }
            Edit::Props {
                layer,
                before,
                after,
            } => {
                if let Some(i) = doc.index_of(*layer) {
                    (if forward { after } else { before }).apply(&mut doc.layers[i]);
                }
                Affected::All
            }
            Edit::MergeDown {
                upper_index,
                upper,
                lower,
                changes,
            } => {
                if forward {
                    doc.layers.remove(*upper_index);
                }
                if let Some(i) = doc.index_of(*lower) {
                    let g = doc.layers[i].grid_mut();
                    for ch in changes {
                        g.set(
                            ch.coord,
                            if forward {
                                ch.after.clone()
                            } else {
                                ch.before.clone()
                            },
                        );
                    }
                    doc.active = i;
                }
                if !forward {
                    doc.layers.insert(*upper_index, upper.clone());
                    doc.active = *upper_index;
                }
                let mut t: Vec<TileCoord> = upper.grid().coords().collect();
                t.extend(changes.iter().map(|c| c.coord));
                Affected::Tiles(t)
            }
            Edit::Structure { before, after } => {
                doc.apply_structure(if forward { after } else { before });
                Affected::All
            }
            Edit::Selection { before, after } => {
                doc.selection = if forward { after } else { before }.clone();
                Affected::Selection
            }
            Edit::Canvas { before, after } => {
                (if forward { after } else { before }).restore(doc);
                Affected::All
            }
            Edit::Extras { before, after } => {
                doc.set_extras((if forward { after } else { before }).as_ref().clone());
                Affected::Extras
            }
            Edit::Group(v) => {
                let mut todo = false;
                let mut tiles = Vec::new();
                let mut sel = false;
                let orden: Box<dyn Iterator<Item = &Edit>> = if forward {
                    Box::new(v.iter())
                } else {
                    Box::new(v.iter().rev())
                };
                for e in orden {
                    match e.apply(doc, forward) {
                        Affected::All => todo = true,
                        Affected::Tiles(t) => tiles.extend(t),
                        Affected::Selection => sel = true,
                        Affected::Extras => {}
                    }
                }
                if todo {
                    Affected::All
                } else if tiles.is_empty() && sel {
                    Affected::Selection
                } else {
                    Affected::Tiles(tiles)
                }
            }
        };
        if doc.layers.is_empty() {
            doc.active = 0;
        } else {
            doc.active = doc.active.min(doc.layers.len() - 1);
        }
        afectado
    }
}

pub struct Entry {
    revision: u64,
    pub name: String,
    pub edit: Edit,
    bytes: usize,
}

pub struct History {
    ultima_revision: u64,
    revision_base: u64,
    undo: VecDeque<Entry>,
    redo: Vec<Entry>,
    bytes: usize,
    /// Memoria máxima del historial en bytes.
    pub budget: usize,
    /// Número máximo de pasos.
    pub max_steps: usize,
}

impl Default for History {
    fn default() -> Self {
        Self::new(512 * 1024 * 1024, 200)
    }
}

impl History {
    pub fn new(budget: usize, max_steps: usize) -> Self {
        Self {
            undo: VecDeque::new(),
            ultima_revision: 0,
            revision_base: 0,
            redo: Vec::new(),
            bytes: 0,
            budget,
            max_steps,
        }
    }

    /// Registra un cambio ya aplicado al documento.
    pub fn push(&mut self, name: impl Into<String>, edit: Edit) {
        for e in self.redo.drain(..) {
            self.bytes -= e.bytes;
        }
        let bytes = edit.bytes();
        self.bytes += bytes;
        self.ultima_revision += 1;
        self.undo.push_back(Entry {
            revision: self.ultima_revision,
            name: name.into(),
            edit,
            bytes,
        });
        while self.undo.len() > 1 && (self.bytes > self.budget || self.undo.len() > self.max_steps)
        {
            if let Some(e) = self.undo.pop_front() {
                self.revision_base = e.revision;
                self.bytes -= e.bytes;
            }
        }
    }

    pub fn undo(&mut self, doc: &mut Document) -> Option<Affected> {
        let e = self.undo.pop_back()?;
        let a = e.edit.apply(doc, false);
        self.redo.push(e);
        Some(a)
    }

    pub fn redo(&mut self, doc: &mut Document) -> Option<Affected> {
        let e = self.redo.pop()?;
        let a = e.edit.apply(doc, true);
        self.undo.push_back(e);
        Some(a)
    }

    pub fn revision(&self) -> u64 {
        self.undo.back().map_or(self.revision_base, |e| e.revision)
    }

    /// Nombre del último paso que se puede deshacer.
    pub fn last_name(&self) -> Option<&str> {
        self.undo.back().map(|e| e.name.as_str())
    }

    /// Si el último paso es un cambio de lienzo, pone el documento actual
    /// como su estado final: así un ajuste continuo (arrastrar un selector
    /// de color) queda en un solo paso. Devuelve si lo hizo.
    pub fn amend_last_canvas(&mut self, doc: &Document) -> bool {
        if !self.redo.is_empty() {
            return false;
        }
        match self.undo.back_mut() {
            Some(Entry {
                edit: Edit::Canvas { after, .. },
                revision,
                ..
            }) => {
                self.ultima_revision += 1;
                *revision = self.ultima_revision;
                **after = DocState::of(doc);
                true
            }
            _ => false,
        }
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    /// Nombres de los pasos, del más antiguo al más reciente, y cuántos se pueden rehacer.
    pub fn names(&self) -> (Vec<&str>, Vec<&str>) {
        (
            self.undo.iter().map(|e| e.name.as_str()).collect(),
            self.redo.iter().rev().map(|e| e.name.as_str()).collect(),
        )
    }

    pub fn bytes(&self) -> usize {
        self.bytes
    }

    /// Olvida los pasos que se podían rehacer.
    pub fn clear_redo(&mut self) {
        for e in self.redo.drain(..) {
            self.bytes -= e.bytes;
        }
    }

    pub fn clear(&mut self) {
        self.revision_base = self.revision();
        self.undo.clear();
        self.redo.clear();
        self.bytes = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::color::Color;
    use std::sync::Arc;

    fn pintar(doc: &mut Document, c: TileCoord, v: u8) -> Edit {
        let id = doc.active_layer().id;
        let g = doc.active_layer_mut().grid_mut();
        let before = g.get(c).cloned();
        g.tile_mut(c).set(0, 0, [v, v, v, 255]);
        let after = g.get(c).cloned();
        Edit::Pixels {
            layer: id,
            changes: vec![TileChange {
                coord: c,
                before,
                after,
            }],
        }
    }

    #[test]
    fn deshacer_y_rehacer_restauran_los_mismos_tiles() {
        let mut doc = Document::new(256, 256, Color::WHITE, "Capa 1");
        let mut h = History::default();
        let c = TileCoord::new(1, 1);
        let e = pintar(&mut doc, c, 10);
        h.push("Trazo", e);
        let t1 = doc.active_layer().grid().get(c).cloned().unwrap();
        let e = pintar(&mut doc, c, 20);
        h.push("Trazo", e);
        let t2 = doc.active_layer().grid().get(c).cloned().unwrap();
        assert!(!Arc::ptr_eq(&t1, &t2));

        assert_eq!(h.undo(&mut doc), Some(Affected::Tiles(vec![c])));
        assert!(Arc::ptr_eq(doc.active_layer().grid().get(c).unwrap(), &t1));
        h.undo(&mut doc);
        assert!(doc.active_layer().grid().get(c).is_none());
        assert!(h.undo(&mut doc).is_none());
        h.redo(&mut doc);
        h.redo(&mut doc);
        assert!(Arc::ptr_eq(doc.active_layer().grid().get(c).unwrap(), &t2));
    }

    #[test]
    fn capas_y_presupuesto() {
        let mut doc = Document::new(64, 64, Color::WHITE, "Capa 1");
        let mut h = History::new(3 * Tile::BYTES, 100);
        let id = doc.new_layer_id();
        let capa = Layer::raster(id, "Capa 2");
        doc.layers.push(capa.clone());
        h.push(
            "Nueva capa",
            Edit::AddLayer {
                index: 1,
                layer: capa,
            },
        );
        h.undo(&mut doc);
        assert_eq!(doc.layers.len(), 1);
        h.redo(&mut doc);
        assert_eq!(doc.layers.len(), 2);
        for i in 0..10 {
            let e = pintar(&mut doc, TileCoord::new(0, 0), i);
            h.push("Trazo", e);
        }
        assert!(h.bytes() <= 3 * Tile::BYTES);
        assert_eq!(h.names().0.len(), 3);
    }
}
