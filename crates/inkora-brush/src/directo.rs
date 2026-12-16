//! Trazo directo: cada estampación se funde con una copia de la capa.
//!
//! Lo usan los pinceles que necesitan ver lo que hay debajo o cambiar de
//! color dentro del trazo: difuminar, mezcla de color (óleo, gouache),
//! aerógrafo que acumula y variación de color por estampación.

use std::sync::Arc;

use rustc_hash::{FxHashMap, FxHashSet};

use inkora_core::blend::fundir_px;
use inkora_core::compose::TileOverlay;
use inkora_core::fill::escalar_a_alfa;
use inkora_core::{BlendMode, Color, IRect, Mask, TILE, Tile, TileChange, TileCoord, TileGrid};

use crate::engine::Dab;
use crate::settings::{BrushSettings, ModoPincel};
use crate::stamp::Forma;

#[derive(Default)]
pub struct DirectBuffer {
    /// Copias de trabajo de los tiles tocados.
    trabajo: FxHashMap<TileCoord, Tile>,
    /// Lo que había antes del trazo.
    originales: FxHashMap<TileCoord, Option<Arc<Tile>>>,
    dirty: FxHashSet<TileCoord>,
    /// Color que arrastra el pincel al difuminar (premultiplicado, 0..=1).
    reservorio: Option<[f32; 4]>,
}

/// Parámetros fijos del trazo directo.
pub struct Directo<'a> {
    pub ajustes: &'a BrushSettings,
    /// Color del pincel (sin premultiplicar).
    pub color: Color,
    pub proteger_alfa: bool,
    pub sel: Option<&'a Mask>,
    pub clip: IRect,
}

impl DirectBuffer {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn clear(&mut self) {
        self.trabajo.clear();
        self.originales.clear();
        self.dirty.clear();
        self.reservorio = None;
    }

    pub fn is_empty(&self) -> bool {
        self.trabajo.is_empty()
    }

    pub fn coords(&self) -> impl Iterator<Item = TileCoord> + '_ {
        self.trabajo.keys().copied()
    }

    pub fn take_dirty(&mut self) -> Vec<TileCoord> {
        self.dirty.drain().collect()
    }

    fn preparar(&mut self, grid: &TileGrid, r: IRect) {
        for c in r.tiles() {
            if let std::collections::hash_map::Entry::Vacant(e) = self.trabajo.entry(c) {
                let o = grid.get(c).cloned();
                e.insert(o.as_deref().cloned().unwrap_or_else(Tile::transparent));
                self.originales.insert(c, o);
            }
            self.dirty.insert(c);
        }
    }

    #[inline]
    fn px(&self, x: i32, y: i32) -> [u8; 4] {
        let c = TileCoord::of_pixel(x, y);
        let (ox, oy) = c.origin();
        self.trabajo
            .get(&c)
            .map_or([0; 4], |t| t.get(x - ox, y - oy))
    }

    /// Color medio bajo la estampación, ponderado por la forma.
    fn muestrear(&self, d: &Dab, forma: &Forma, clip: IRect) -> [f32; 4] {
        let caja = forma.caja(d).intersect(&clip);
        let paso = ((caja.width().max(caja.height()) / 24).max(1)) as usize;
        let mut suma = [0f32; 4];
        let mut peso = 0f32;
        let mut n = 0usize;
        forma.recorrer(d, caja, |x, y, m, _| {
            n += 1;
            if paso > 1
                && (!(x as usize).is_multiple_of(paso) || !(y as usize).is_multiple_of(paso))
            {
                return;
            }
            let p = self.px(x, y);
            for c in 0..4 {
                suma[c] += p[c] as f32 / 255.0 * m;
            }
            peso += m;
        });
        let _ = n;
        if peso <= 0.0 {
            return [0.0; 4];
        }
        suma.map(|v| v / peso)
    }

    pub fn apply_dabs(&mut self, dabs: &[Dab], forma: &Forma, grid: &TileGrid, p: &Directo) {
        let s = p.ajustes;
        let fusion = BlendMode::de_clave(&s.fusion);
        for d in dabs {
            let caja = forma.caja(d).intersect(&p.clip);
            if caja.is_empty() {
                continue;
            }
            self.preparar(grid, caja);
            // Color de esta estampación (premultiplicado).
            let pintura: [f32; 4] = match s.modo {
                ModoPincel::Borrar => [0.0; 4],
                ModoPincel::Difuminar => {
                    let bajo = self.muestrear(d, forma, p.clip);
                    let r = *self.reservorio.get_or_insert(bajo);
                    let largo = s.largo_difuminado.clamp(0.0, 1.0);
                    let nuevo: [f32; 4] =
                        std::array::from_fn(|i| r[i] * largo + bajo[i] * (1.0 - largo));
                    self.reservorio = Some(nuevo);
                    r
                }
                ModoPincel::Pintar => {
                    let mut c = p.color;
                    if d.hsv != [0.0; 3] {
                        let (h, sa, v) = c.to_hsv();
                        c = Color::from_hsv(
                            h + d.hsv[0],
                            (sa + d.hsv[1]).clamp(0.0, 1.0),
                            (v + d.hsv[2]).clamp(0.0, 1.0),
                            1.0,
                        );
                    }
                    let base = [c.r, c.g, c.b, 1.0];
                    if s.mezcla > 0.0 {
                        let bajo = self.muestrear(d, forma, p.clip);
                        let previo = self.reservorio.unwrap_or(base);
                        // El pincel se «ensucia» con lo que toca y se recarga poco a poco.
                        let m = s.mezcla.clamp(0.0, 1.0);
                        let carga: [f32; 4] =
                            std::array::from_fn(|i| previo[i] * (1.0 - m) + bajo[i] * m);
                        let recarga = 1.0 - m * 0.85;
                        let nuevo: [f32; 4] =
                            std::array::from_fn(|i| carga[i] * (1.0 - recarga) + base[i] * recarga);
                        self.reservorio = Some(nuevo);
                        nuevo
                    } else {
                        base
                    }
                }
            };
            let alfa_dab = (d.opacity * d.flow).clamp(0.0, 1.0);
            let mezcla_lineal = s.modo == ModoPincel::Difuminar || s.mezcla > 0.0;
            let pint8 = pintura.map(|v| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8);
            for c in caja.tiles() {
                let area = IRect::of_tile(c).intersect(&caja);
                let (ox, oy) = c.origin();
                let mascara = p.sel.map(|m| m.tile(c));
                if let Some(None) = mascara {
                    continue;
                }
                let mascara = mascara.flatten();
                let original = self.originales.get(&c).cloned().flatten();
                let Some(t) = self.trabajo.get_mut(&c) else {
                    continue;
                };
                forma.recorrer(d, area, |x, y, m, grano| {
                    let k = ((y - oy) * TILE + (x - ox)) as usize;
                    let mut a = m * grano * alfa_dab;
                    if let Some(mk) = mascara {
                        a *= mk[k] as f32 / 255.0;
                    }
                    if a <= 0.0 {
                        return;
                    }
                    let px = &mut t.px[k];
                    let previo = original.as_ref().map_or(0, |o| o.px[k][3]);
                    if p.proteger_alfa && previo == 0 {
                        return;
                    }
                    match s.modo {
                        ModoPincel::Borrar => {
                            if p.proteger_alfa {
                                return;
                            }
                            let f = 1.0 - a;
                            *px = px.map(|v| (v as f32 * f + 0.5) as u8);
                        }
                        _ if mezcla_lineal => {
                            for i in 0..4 {
                                let v = px[i] as f32 + (pint8[i] as f32 - px[i] as f32) * a;
                                px[i] = (v + 0.5).clamp(0.0, 255.0) as u8;
                            }
                            for i in 0..3 {
                                px[i] = px[i].min(px[3]);
                            }
                        }
                        _ => {
                            let op = (a * 255.0 + 0.5) as u32;
                            fundir_px(px, pint8, op, fusion, false);
                        }
                    }
                    if p.proteger_alfa {
                        escalar_a_alfa(px, px_alfa_previo(original.as_deref(), k));
                    }
                });
            }
        }
    }

    /// Fusiona el trazo con la capa y devuelve los cambios para el historial.
    pub fn commit(&mut self, grid: &mut TileGrid) -> Vec<TileChange> {
        let mut coords: Vec<TileCoord> = self.trabajo.keys().copied().collect();
        coords.sort();
        let mut cambios = Vec::new();
        for c in coords {
            let Some(t) = self.trabajo.remove(&c) else {
                continue;
            };
            let antes = self.originales.remove(&c).flatten();
            if antes.as_deref() == Some(&t) {
                continue;
            }
            let despues = (!t.is_empty()).then(|| Arc::new(t));
            if antes.is_none() && despues.is_none() {
                continue;
            }
            grid.set(c, despues.clone());
            cambios.push(TileChange {
                coord: c,
                before: antes,
                after: despues,
            });
        }
        self.clear();
        cambios
    }
}

fn px_alfa_previo(o: Option<&Tile>, k: usize) -> u8 {
    o.map_or(0, |t| t.px[k][3])
}

/// El trazo directo visto como modificación temporal de la capa.
pub struct DirectOverlay<'a> {
    pub layer: usize,
    pub buffer: &'a DirectBuffer,
}

impl TileOverlay for DirectOverlay<'_> {
    fn layer_index(&self) -> usize {
        self.layer
    }

    fn touches(&self, c: TileCoord) -> bool {
        self.buffer.trabajo.contains_key(&c)
    }

    fn apply(&self, c: TileCoord, tile: &mut Tile) {
        if let Some(t) = self.buffer.trabajo.get(&c) {
            tile.px.copy_from_slice(&t.px[..]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn difuminar_arrastra_el_color() {
        let mut g = TileGrid::new();
        for y in 0..64 {
            for x in 0..32 {
                g.tile_mut(TileCoord::new(0, 0)).set(x, y, [255, 0, 0, 255]);
            }
        }
        let s = BrushSettings {
            modo: ModoPincel::Difuminar,
            largo_difuminado: 0.9,
            ..BrushSettings::default()
        };
        let forma = Forma::de(&s, None, None);
        let mut b = DirectBuffer::new();
        let p = Directo {
            ajustes: &s,
            color: Color::BLACK,
            proteger_alfa: false,
            sel: None,
            clip: IRect::new(0, 0, 64, 64),
        };
        let dabs: Vec<Dab> = (0..20)
            .map(|i| Dab::redonda(20.0 + i as f32 * 1.5, 32.0, 6.0, 1.0, 1.0))
            .collect();
        b.apply_dabs(&dabs, &forma, &g, &p);
        let cambios = b.commit(&mut g);
        assert_eq!(cambios.len(), 1);
        // Hay rojo más allá del borde original.
        assert!(g.pixel(40, 32)[3] > 50, "{:?}", g.pixel(40, 32));
    }

    #[test]
    fn acumular_y_proteger_alfa() {
        let mut g = TileGrid::new();
        g.tile_mut(TileCoord::new(0, 0)).set(10, 10, [0, 0, 0, 255]);
        let s = BrushSettings {
            acumular: true,
            opacity: 0.2,
            ..BrushSettings::default()
        };
        let forma = Forma::de(&s, None, None);
        let mut b = DirectBuffer::new();
        let p = Directo {
            ajustes: &s,
            color: Color::WHITE,
            proteger_alfa: true,
            sel: None,
            clip: IRect::new(0, 0, 64, 64),
        };
        b.apply_dabs(
            &vec![Dab::redonda(10.0, 10.0, 5.0, 0.2, 1.0); 30],
            &forma,
            &g,
            &p,
        );
        b.commit(&mut g);
        let px = g.pixel(10, 10);
        assert!(px[0] > 240, "se acumula: {px:?}");
        assert_eq!(g.pixel(12, 10), [0, 0, 0, 0]);
    }
}
