//! Búfer del trazo en curso: alfa de 16 bits por píxel en tiles dispersos.
//!
//! Las estampaciones se acumulan con «alpha darken»: cada una acerca el alfa
//! a su opacidad según el flujo, pero nunca la supera. Así, repasar dentro del
//! mismo trazo no oscurece más allá de la opacidad elegida (como en Krita y
//! Clip Studio) y el flujo controla cuánto se acumula.

use std::sync::Arc;

use rayon::prelude::*;
use rustc_hash::{FxHashMap, FxHashSet};

use inkora_core::compose::TileOverlay;
use inkora_core::{IRect, TILE, TILE_PIXELS, Tile, TileChange, TileCoord, TileGrid};

use crate::engine::Dab;
use crate::settings::BrushSettings;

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
    pub fn apply_dabs(&mut self, dabs: &[Dab], s: &BrushSettings, clip: IRect) {
        if dabs.is_empty() {
            return;
        }
        let mut por_tile: FxHashMap<TileCoord, Vec<u32>> = FxHashMap::default();
        for (i, d) in dabs.iter().enumerate() {
            let r = IRect::around(d.x, d.y, d.radius.max(0.5)).intersect(&clip);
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
        // No recorrer todos los tiles acumulados en trazos largos para
        // procesar solo los pocos que acaban de cambiar.
        if por_tile.len() <= 4 {
            for (c, lista) in por_tile {
                let alfa = self.tiles.get_mut(&c).unwrap();
                for i in lista {
                    stamp(alfa, c, &dabs[i as usize], s, &clip);
                }
            }
            return;
        }
        let mut trabajo: Vec<(TileCoord, &mut Alfa, &Vec<u32>)> = self
            .tiles
            .iter_mut()
            .filter_map(|(c, t)| por_tile.get(c).map(|l| (*c, t, l)))
            .collect();
        trabajo.par_iter_mut().for_each(|(c, alfa, lista)| {
            for &i in lista.iter() {
                stamp(alfa, *c, &dabs[i as usize], s, &clip);
            }
        });
    }
}

/// Una estampación sobre un tile del búfer.
fn stamp(alfa: &mut Alfa, c: TileCoord, d: &Dab, s: &BrushSettings, clip: &IRect) {
    let aa = s.antialias();
    let dureza = s.hardness.clamp(0.0, 1.0);
    let grano = s.grain.clamp(0.0, 1.0);
    // Un lápiz de un píxel siempre toca el píxel apuntado, incluso en
    // coordenadas enteras, en las que los cuatro centros quedarían fuera.
    if !aa && d.radius <= 0.5 {
        let (x, y) = (d.x.floor() as i32, d.y.floor() as i32);
        if clip.contains(x, y) && IRect::of_tile(c).contains(x, y) {
            let (ox, oy) = c.origin();
            let a = &mut alfa[((y - oy) * TILE + x - ox) as usize];
            acumular(a, d.opacity * 65535.0 * textura(x, y, grano), d.flow);
        }
        return;
    }
    let (ox, oy) = c.origin();
    // Radios muy pequeños: se mantiene un mínimo visible y se compensa la opacidad por área.
    let (r, escala) = if aa && d.radius < 0.7 {
        (0.7, (d.radius / 0.7).powi(2))
    } else {
        (d.radius.max(0.5), 1.0)
    };
    let objetivo = d.opacity.clamp(0.0, 1.0) * escala * 65535.0;
    let flujo = d.flow.clamp(0.0, 1.0);
    let caja = IRect::around(d.x, d.y, r)
        .intersect(&IRect::of_tile(c))
        .intersect(clip);
    if caja.is_empty() {
        return;
    }
    let r2_ext = (r + 1.0) * (r + 1.0);
    let interior = r * dureza;
    let banda = (r - interior).max(1e-3);
    for py in caja.y0..caja.y1 {
        let dy = py as f32 + 0.5 - d.y;
        let fila = ((py - oy) * TILE) as usize;
        for px in caja.x0..caja.x1 {
            let dx = px as f32 + 0.5 - d.x;
            let d2 = dx * dx + dy * dy;
            if d2 > r2_ext {
                continue;
            }
            let m = if aa {
                let dist = d2.sqrt();
                let borde = (r - dist + 0.5).clamp(0.0, 1.0);
                let caida = if dureza == 1.0 || dist <= interior {
                    1.0
                } else {
                    let u = (1.0 - (dist - interior) / banda).clamp(0.0, 1.0);
                    u * u * (3.0 - 2.0 * u)
                };
                borde.min(caida)
            } else if d2 <= r * r {
                1.0
            } else {
                0.0
            };
            if m <= 0.0 {
                continue;
            }
            let k = fila + (px - ox) as usize;
            // La máscara limita la opacidad local. Solo el flujo se acumula.
            acumular(&mut alfa[k], objetivo * m * textura(px, py, grano), flujo);
        }
    }
}

#[inline]
fn acumular(a: &mut u16, objetivo: f32, flujo: f32) {
    let actual = *a as f32;
    if actual < objetivo {
        *a = (actual + (objetivo - actual) * flujo.clamp(0.0, 1.0) + 0.5) as u16;
    }
}

#[inline]
fn textura(x: i32, y: i32, grano: f32) -> f32 {
    if grano == 0.0 {
        return 1.0;
    }
    // Coordenadas globales para evitar costuras entre tiles.
    let mut h = (x as u32).wrapping_mul(0x9e37_79b9) ^ (y as u32).wrapping_mul(0x85eb_ca6b);
    h = (h ^ (h >> 16)).wrapping_mul(0x7feb_352d);
    h ^= h >> 15;
    1.0 - grano * (h & 0xffff) as f32 / 65535.0
}

/// Aplica el búfer de un tile sobre un tile de capa.
pub fn apply_to_tile(alfa: &[u16; TILE_PIXELS], tile: &mut Tile, color: [u8; 3], borrar: bool) {
    let (r, g, b) = (color[0] as u32, color[1] as u32, color[2] as u32);
    for (d, &a) in tile.px.iter_mut().zip(alfa.iter()) {
        if a == 0 {
            continue;
        }
        let a = a as u32;
        let inv = 65535 - a;
        if borrar {
            for ch in d.iter_mut() {
                *ch = ((*ch as u32 * inv + 32767) / 65535) as u8;
            }
        } else {
            d[0] = ((r * a + d[0] as u32 * inv + 32767) / 65535) as u8;
            d[1] = ((g * a + d[1] as u32 * inv + 32767) / 65535) as u8;
            d[2] = ((b * a + d[2] as u32 * inv + 32767) / 65535) as u8;
            d[3] = ((255 * a + d[3] as u32 * inv + 32767) / 65535) as u8;
        }
    }
}

/// El trazo en curso visto como una modificación temporal de la capa.
pub struct StrokeOverlay<'a> {
    pub layer: usize,
    pub buffer: &'a StrokeBuffer,
    pub color: [u8; 3],
    pub erase: bool,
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
            apply_to_tile(a, tile, self.color, self.erase);
        }
    }
}

/// Fusiona el trazo con la capa y devuelve los cambios para el historial.
pub fn commit_stroke(
    buffer: &StrokeBuffer,
    grid: &mut TileGrid,
    color: [u8; 3],
    erase: bool,
) -> Vec<TileChange> {
    let mut coords: Vec<TileCoord> = buffer.coords().collect();
    coords.sort();
    // Se calculan en paralelo sobre copias y luego se insertan.
    let nuevos: Vec<CambioTile> = coords
        .par_iter()
        .filter_map(|&c| {
            let alfa = buffer.get(c)?;
            let antes = grid.get(c).cloned();
            if erase && antes.is_none() {
                return None;
            }
            let mut t = antes.as_deref().cloned().unwrap_or_else(Tile::transparent);
            apply_to_tile(alfa, &mut t, color, erase);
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
    use crate::engine::Dab;

    fn dab(x: f32, y: f32, r: f32, op: f32, flow: f32) -> Dab {
        Dab {
            x,
            y,
            radius: r,
            opacity: op,
            flow,
        }
    }

    #[test]
    fn la_opacidad_no_se_acumula_dentro_del_trazo() {
        let mut s = BrushSettings::pincel();
        s.hardness = 1.0;
        let mut b = StrokeBuffer::new();
        let clip = IRect::new(0, 0, 256, 256);
        let dabs: Vec<Dab> = (0..20).map(|_| dab(32.0, 32.0, 10.0, 0.5, 1.0)).collect();
        b.apply_dabs(&dabs, &s, clip);
        let a = b.get(TileCoord::new(0, 0)).unwrap()[32 * 64 + 32];
        assert!((a as i32 - 32767).abs() < 300, "{a}");
    }

    #[test]
    fn el_flujo_acumula_hasta_la_opacidad() {
        let mut s = BrushSettings::pincel();
        s.hardness = 1.0;
        let mut b = StrokeBuffer::new();
        let clip = IRect::new(0, 0, 256, 256);
        b.apply_dabs(&[dab(32.0, 32.0, 10.0, 1.0, 0.3)], &s, clip);
        let uno = b.get(TileCoord::new(0, 0)).unwrap()[32 * 64 + 32];
        b.apply_dabs(&[dab(32.0, 32.0, 10.0, 1.0, 0.3); 30], &s, clip);
        let muchos = b.get(TileCoord::new(0, 0)).unwrap()[32 * 64 + 32];
        assert!((19000..21000).contains(&uno), "{uno}");
        assert!(muchos > 65000, "{muchos}");
    }

    #[test]
    fn lapiz_de_un_pixel_sin_huecos_ni_historial_redundante() {
        let mut b = StrokeBuffer::new();
        let mut g = TileGrid::new();
        let puntos: Vec<_> = (0..128)
            .map(|x| dab(x as f32, 0.0, 0.5, 1.0, 1.0))
            .collect();
        b.apply_dabs(&puntos, &BrushSettings::lapiz(), IRect::new(0, 0, 128, 2));
        assert_eq!(commit_stroke(&b, &mut g, [0; 3], false).len(), 2);
        for x in 0..128 {
            assert_eq!(g.pixel(x, 0)[3], 255);
            assert_eq!(g.pixel(x, 1)[3], 0);
        }
        assert!(commit_stroke(&b, &mut g, [0; 3], false).is_empty());
    }

    #[test]
    fn el_borde_suave_y_el_grano_no_se_rellenan_al_repasar() {
        let mut s = BrushSettings::aerografo();
        s.grain = 0.8;
        let mut b = StrokeBuffer::new();
        let clip = IRect::new(0, 0, 128, 128);
        let d = dab(32.5, 32.5, 20.0, 1.0, 1.0);
        b.apply_dabs(&[d], &s, clip);
        let antes = b.tiles.clone();
        let a = antes[&TileCoord::new(0, 0)][32 * 64 + 42];
        assert!((1..=32768).contains(&a));
        b.apply_dabs(&[d; 20], &s, clip);
        assert_eq!(antes, b.tiles);
    }

    #[test]
    fn fusion_y_borrado() {
        let s = BrushSettings::pincel();
        let mut b = StrokeBuffer::new();
        let clip = IRect::new(0, 0, 256, 256);
        b.apply_dabs(&[dab(64.0, 64.0, 20.0, 1.0, 1.0)], &s, clip);
        assert_eq!(b.take_dirty().len(), 4);
        let mut g = TileGrid::new();
        let cambios = commit_stroke(&b, &mut g, [255, 0, 0], false);
        assert_eq!(cambios.len(), 4);
        assert_eq!(g.pixel(64, 64), [255, 0, 0, 255]);

        let mut e = StrokeBuffer::new();
        e.apply_dabs(&[dab(64.0, 64.0, 40.0, 1.0, 1.0)], &s, clip);
        let cambios = commit_stroke(&e, &mut g, [0, 0, 0], true);
        assert!(cambios.iter().all(|c| c.after.is_none()));
        assert!(g.is_empty());
    }

    #[test]
    fn recorte_al_documento() {
        let s = BrushSettings::pincel();
        let mut b = StrokeBuffer::new();
        b.apply_dabs(
            &[dab(0.0, 0.0, 30.0, 1.0, 1.0)],
            &s,
            IRect::new(0, 0, 100, 100),
        );
        assert!(b.coords().all(|c| c.x >= 0 && c.y >= 0));
    }
}
