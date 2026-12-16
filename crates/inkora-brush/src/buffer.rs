//! Búfer del trazo en curso: alfa de 16 bits por píxel en tiles dispersos.
//!
//! Las estampaciones se acumulan con «alpha darken»: cada una acerca el alfa
//! a su opacidad según el flujo, pero nunca la supera. Así, repasar dentro del
//! mismo trazo no oscurece más allá de la opacidad elegida (como en Krita y
//! Clip Studio) y el flujo controla cuánto se acumula.

use std::sync::Arc;

use rayon::prelude::*;
use rustc_hash::{FxHashMap, FxHashSet};

use inkora_core::blend::fundir_px;
use inkora_core::compose::TileOverlay;
use inkora_core::fill::escalar_a_alfa;
use inkora_core::{
    BlendMode, IRect, Mask, TILE, TILE_PIXELS, Tile, TileChange, TileCoord, TileGrid,
};

use crate::engine::Dab;
use crate::stamp::Forma;

type Alfa = Box<[u16; TILE_PIXELS]>;

/// Coordenada, tile antes y tile después.
type CambioTile = (TileCoord, Option<Arc<Tile>>, Option<Arc<Tile>>);

#[derive(Default)]
pub struct StrokeBuffer {
    tiles: FxHashMap<TileCoord, Alfa>,
    dirty: FxHashSet<TileCoord>,
    bounds: IRect,
}

impl StrokeBuffer {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn clear(&mut self) {
        self.tiles.clear();
        self.dirty.clear();
        self.bounds = IRect::EMPTY;
    }

    pub fn is_empty(&self) -> bool {
        self.tiles.is_empty()
    }

    pub fn contains(&self, c: TileCoord) -> bool {
        self.tiles.contains_key(&c)
    }

    pub fn get(&self, c: TileCoord) -> Option<&[u16; TILE_PIXELS]> {
        self.tiles.get(&c).map(|b| &**b)
    }

    pub fn coords(&self) -> impl Iterator<Item = TileCoord> + '_ {
        self.tiles.keys().copied()
    }

    /// Caja de lo pintado en este trazo.
    pub fn bounds(&self) -> IRect {
        self.bounds
    }

    /// Tiles modificados desde la última llamada.
    pub fn take_dirty(&mut self) -> Vec<TileCoord> {
        self.dirty.drain().collect()
    }

    /// Rasteriza las estampaciones, recortadas a `clip`. Los tiles se procesan
    /// en paralelo; dentro de cada tile, las estampaciones van en orden.
    pub fn apply_dabs(&mut self, dabs: &[Dab], forma: &Forma, clip: IRect) {
        if dabs.is_empty() {
            return;
        }
        let mut por_tile: FxHashMap<TileCoord, Vec<u32>> = FxHashMap::default();
        for (i, d) in dabs.iter().enumerate() {
            let r = forma.caja(d).intersect(&clip);
            if r.is_empty() {
                continue;
            }
            self.bounds = self.bounds.union(&r);
            for c in r.tiles() {
                por_tile.entry(c).or_default().push(i as u32);
            }
        }
        for &c in por_tile.keys() {
            self.tiles
                .entry(c)
                .or_insert_with(|| Box::new([0u16; TILE_PIXELS]));
            self.dirty.insert(c);
        }
        let mut trabajo: Vec<(TileCoord, &mut Alfa, &Vec<u32>)> = self
            .tiles
            .iter_mut()
            .filter_map(|(c, t)| por_tile.get(c).map(|l| (*c, t, l)))
            .collect();
        trabajo.par_iter_mut().for_each(|(c, alfa, lista)| {
            let area = IRect::of_tile(*c).intersect(&clip);
            let (ox, oy) = c.origin();
            for &i in lista.iter() {
                let d = &dabs[i as usize];
                let opacidad = d.opacity.clamp(0.0, 1.0) * 65535.0;
                let flujo = d.flow.clamp(0.0, 1.0);
                forma.recorrer(d, area, |px, py, m, grano| {
                    let k = ((py - oy) * TILE + (px - ox)) as usize;
                    let objetivo = opacidad * grano;
                    let actual = alfa[k] as f32;
                    if actual < objetivo {
                        alfa[k] =
                            (actual + (objetivo - actual) * m * flujo + 0.5).min(65535.0) as u16;
                    }
                });
            }
        });
    }
}

/// Cómo se aplica el búfer a la capa.
#[derive(Clone, Copy, Debug)]
pub struct Aplicacion {
    pub color: [u8; 3],
    pub borrar: bool,
    pub proteger_alfa: bool,
    pub fusion: BlendMode,
}

impl Aplicacion {
    pub fn color(color: [u8; 3]) -> Self {
        Self {
            color,
            borrar: false,
            proteger_alfa: false,
            fusion: BlendMode::Normal,
        }
    }
}

/// Aplica el búfer de un tile sobre un tile de capa (con la selección de ese tile).
pub fn apply_to_tile(
    alfa: &[u16; TILE_PIXELS],
    tile: &mut Tile,
    ap: &Aplicacion,
    sel: Option<&[u8; TILE_PIXELS]>,
) {
    let (r, g, b) = (ap.color[0] as u32, ap.color[1] as u32, ap.color[2] as u32);
    let normal = ap.fusion == BlendMode::Normal;
    for (k, (d, &a)) in tile.px.iter_mut().zip(alfa.iter()).enumerate() {
        if a == 0 {
            continue;
        }
        let mut a = a as u32;
        if let Some(s) = sel {
            a = (a * s[k] as u32 + 127) / 255;
            if a == 0 {
                continue;
            }
        }
        let alfa_previo = d[3];
        if ap.proteger_alfa && alfa_previo == 0 {
            continue;
        }
        let inv = 65535 - a;
        if ap.borrar {
            if ap.proteger_alfa {
                continue;
            }
            for ch in d.iter_mut() {
                *ch = ((*ch as u32 * inv + 32767) / 65535) as u8;
            }
            continue;
        }
        if normal {
            d[0] = ((r * a + d[0] as u32 * inv + 32767) / 65535) as u8;
            d[1] = ((g * a + d[1] as u32 * inv + 32767) / 65535) as u8;
            d[2] = ((b * a + d[2] as u32 * inv + 32767) / 65535) as u8;
            d[3] = ((255 * a + d[3] as u32 * inv + 32767) / 65535) as u8;
        } else {
            fundir_px(
                d,
                [r as u8, g as u8, b as u8, 255],
                (a + 128) / 257,
                ap.fusion,
                false,
            );
        }
        if ap.proteger_alfa {
            escalar_a_alfa(d, alfa_previo);
        }
    }
}

/// El trazo en curso visto como una modificación temporal de la capa.
pub struct StrokeOverlay<'a> {
    pub layer: usize,
    pub buffer: &'a StrokeBuffer,
    pub ap: Aplicacion,
    pub sel: Option<&'a Mask>,
}

impl TileOverlay for StrokeOverlay<'_> {
    fn layer_index(&self) -> usize {
        self.layer
    }

    fn touches(&self, c: TileCoord) -> bool {
        self.buffer.contains(c)
    }

    fn apply(&self, c: TileCoord, tile: &mut Tile) {
        if let Some(a) = self.buffer.get(c) {
            apply_to_tile(a, tile, &self.ap, self.sel.and_then(|s| s.tile(c)));
        }
    }
}

/// Fusiona el trazo con la capa y devuelve los cambios para el historial.
pub fn commit_stroke(
    buffer: &StrokeBuffer,
    grid: &mut TileGrid,
    ap: &Aplicacion,
    sel: Option<&Mask>,
) -> Vec<TileChange> {
    let mut coords: Vec<TileCoord> = buffer.coords().collect();
    coords.sort();
    // Se calculan en paralelo sobre copias y luego se insertan.
    let nuevos: Vec<CambioTile> = coords
        .par_iter()
        .filter_map(|&c| {
            let alfa = buffer.get(c)?;
            let antes = grid.get(c).cloned();
            if (ap.borrar || ap.proteger_alfa) && antes.is_none() {
                return None;
            }
            let mascara = match sel {
                Some(s) => Some(s.tile(c)?),
                None => None,
            };
            let mut t = antes.as_deref().cloned().unwrap_or_else(Tile::transparent);
            apply_to_tile(alfa, &mut t, ap, mascara);
            if antes.as_deref() == Some(&t) {
                return None;
            }
            let despues = if t.is_empty() {
                None
            } else {
                Some(Arc::new(t))
            };
            if antes.is_none() && despues.is_none() {
                return None;
            }
            Some((c, antes, despues))
        })
        .collect();
    nuevos
        .into_iter()
        .map(|(c, antes, despues)| {
            grid.set(c, despues.clone());
            TileChange {
                coord: c,
                before: antes,
                after: despues,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::BrushSettings;

    fn dab(x: f32, y: f32, r: f32, op: f32, flow: f32) -> Dab {
        Dab::redonda(x, y, r, op, flow)
    }

    fn forma(s: &BrushSettings) -> Forma<'static> {
        Forma::de(s, None, None)
    }

    #[test]
    fn la_opacidad_no_se_acumula_dentro_del_trazo() {
        let s = BrushSettings::pincel();
        let mut b = StrokeBuffer::new();
        let clip = IRect::new(0, 0, 256, 256);
        let dabs: Vec<Dab> = (0..20).map(|_| dab(32.0, 32.0, 10.0, 0.5, 1.0)).collect();
        b.apply_dabs(&dabs, &forma(&s), clip);
        let a = b.get(TileCoord::new(0, 0)).unwrap()[32 * 64 + 32];
        assert!((a as i32 - 32767).abs() < 300, "{a}");
    }

    #[test]
    fn el_flujo_acumula_hasta_la_opacidad() {
        let s = BrushSettings::pincel();
        let mut b = StrokeBuffer::new();
        let clip = IRect::new(0, 0, 256, 256);
        b.apply_dabs(&[dab(32.0, 32.0, 10.0, 1.0, 0.3)], &forma(&s), clip);
        let uno = b.get(TileCoord::new(0, 0)).unwrap()[32 * 64 + 32];
        b.apply_dabs(&vec![dab(32.0, 32.0, 10.0, 1.0, 0.3); 30], &forma(&s), clip);
        let muchos = b.get(TileCoord::new(0, 0)).unwrap()[32 * 64 + 32];
        assert!((19000..21000).contains(&uno), "{uno}");
        assert!(muchos > 65000, "{muchos}");
    }

    #[test]
    fn fusion_y_borrado() {
        let s = BrushSettings::pincel();
        let mut b = StrokeBuffer::new();
        let clip = IRect::new(0, 0, 256, 256);
        b.apply_dabs(&[dab(64.0, 64.0, 20.0, 1.0, 1.0)], &forma(&s), clip);
        assert_eq!(b.take_dirty().len(), 4);
        let mut g = TileGrid::new();
        let cambios = commit_stroke(&b, &mut g, &Aplicacion::color([255, 0, 0]), None);
        assert_eq!(cambios.len(), 4);
        assert_eq!(g.pixel(64, 64), [255, 0, 0, 255]);

        let mut e = StrokeBuffer::new();
        e.apply_dabs(&[dab(64.0, 64.0, 40.0, 1.0, 1.0)], &forma(&s), clip);
        let ap = Aplicacion {
            borrar: true,
            ..Aplicacion::color([0, 0, 0])
        };
        let cambios = commit_stroke(&e, &mut g, &ap, None);
        assert!(cambios.iter().all(|c| c.after.is_none()));
        assert!(g.is_empty());
    }

    #[test]
    fn seleccion_y_proteger_alfa() {
        let s = BrushSettings::pincel();
        let clip = IRect::new(0, 0, 256, 256);
        let mut g = TileGrid::new();
        g.tile_mut(TileCoord::new(0, 0))
            .set(10, 10, [0, 0, 255, 255]);
        let mut b = StrokeBuffer::new();
        b.apply_dabs(&[dab(10.0, 10.0, 8.0, 1.0, 1.0)], &forma(&s), clip);
        let ap = Aplicacion {
            proteger_alfa: true,
            ..Aplicacion::color([255, 0, 0])
        };
        commit_stroke(&b, &mut g, &ap, None);
        assert_eq!(g.pixel(10, 10), [255, 0, 0, 255]);
        assert_eq!(g.pixel(12, 10), [0, 0, 0, 0]);

        let mut g = TileGrid::new();
        let sel = Mask::rect(IRect::new(0, 0, 10, 64));
        commit_stroke(&b, &mut g, &Aplicacion::color([255, 0, 0]), Some(&sel));
        assert_eq!(g.pixel(8, 10), [255, 0, 0, 255]);
        assert_eq!(g.pixel(12, 10), [0, 0, 0, 0]);
    }

    #[test]
    fn recorte_al_documento() {
        let s = BrushSettings::pincel();
        let mut b = StrokeBuffer::new();
        b.apply_dabs(
            &[dab(0.0, 0.0, 30.0, 1.0, 1.0)],
            &forma(&s),
            IRect::new(0, 0, 100, 100),
        );
        assert!(b.coords().all(|c| c.x >= 0 && c.y >= 0));
    }
}
