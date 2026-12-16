//! Ajustes de color y filtros sobre una capa.
//!
//! Todos devuelven los tiles nuevos sin tocar la capa, para poder mostrarlos
//! como vista previa (con [`Reemplazo`]) y luego registrarlos en el historial.
//! Si hay selección, el resultado se mezcla con el original según la máscara.

use std::sync::Arc;

use rayon::prelude::*;
use rustc_hash::FxHashMap;

use crate::compose::TileOverlay;
use crate::grid::TileGrid;
use crate::history::TileChange;
use crate::mask::Mask;
use crate::rect::IRect;
use crate::tile::{Px, TILE, TILE_PIXELS, Tile, TileCoord};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ajuste {
    Invertir,
    Desaturar,
    /// Tono en grados (−180..180); saturación y luminosidad en −1..1.
    TonoSaturacion {
        tono: f32,
        saturacion: f32,
        luminosidad: f32,
        colorear: bool,
    },
    /// −1..1
    BrilloContraste {
        brillo: f32,
        contraste: f32,
    },
    /// Entrada negro/blanco y salida en 0..1, gamma 0.1..10.
    Niveles {
        negro: f32,
        blanco: f32,
        gamma: f32,
        salida_negro: f32,
        salida_blanco: f32,
    },
    Posterizar {
        niveles: u8,
    },
    Umbral {
        valor: f32,
    },
    /// Tonos medios, −1..1 por eje.
    BalanceColor {
        cian_rojo: f32,
        magenta_verde: f32,
        amarillo_azul: f32,
    },
    /// Lo claro se vuelve transparente: ideal para escanear dibujos a lápiz.
    LuminosidadAOpacidad,
    /// Cambia el color de todo lo pintado conservando el alfa.
    Colorear {
        r: f32,
        g: f32,
        b: f32,
    },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Filtro {
    Ajuste(Ajuste),
    /// Radio en píxeles.
    Desenfoque {
        radio: f32,
    },
    /// Máscara de enfoque.
    Enfocar {
        cantidad: f32,
        radio: f32,
    },
    Ruido {
        cantidad: f32,
        mono: bool,
        semilla: u32,
    },
    Mosaico {
        lado: u32,
    },
}

#[inline]
fn a_recto(p: Px) -> (f32, f32, f32, f32) {
    if p[3] == 0 {
        return (0.0, 0.0, 0.0, 0.0);
    }
    let a = p[3] as f32;
    (p[0] as f32 / a, p[1] as f32 / a, p[2] as f32 / a, a / 255.0)
}

#[inline]
fn a_premul(r: f32, g: f32, b: f32, a: f32) -> Px {
    let a = a.clamp(0.0, 1.0);
    let q = |c: f32| (c.clamp(0.0, 1.0) * a * 255.0 + 0.5) as u8;
    [q(r), q(g), q(b), (a * 255.0 + 0.5) as u8]
}

fn rgb_a_hsl(r: f32, g: f32, b: f32) -> (f32, f32, f32) {
    let c = crate::color::Color::rgb(r, g, b);
    c.to_hsl()
}

impl Ajuste {
    /// Aplica el ajuste a un píxel premultiplicado.
    pub fn px(&self, p: Px) -> Px {
        use Ajuste::*;
        if p[3] == 0 {
            return p;
        }
        let (r, g, b, a) = a_recto(p);
        let (r, g, b, a) = match *self {
            Invertir => (1.0 - r, 1.0 - g, 1.0 - b, a),
            Desaturar => {
                let l = 0.299 * r + 0.587 * g + 0.114 * b;
                (l, l, l, a)
            }
            TonoSaturacion {
                tono,
                saturacion,
                luminosidad,
                colorear,
            } => {
                let (h, s, l) = rgb_a_hsl(r, g, b);
                let (h, s) = if colorear {
                    (tono.rem_euclid(360.0), (saturacion + 1.0) / 2.0)
                } else {
                    (
                        h + tono,
                        if saturacion >= 0.0 {
                            s + (1.0 - s) * saturacion * s.sqrt()
                        } else {
                            s * (1.0 + saturacion)
                        },
                    )
                };
                let l = if luminosidad >= 0.0 {
                    l + (1.0 - l) * luminosidad
                } else {
                    l * (1.0 + luminosidad)
                };
                let c = crate::color::Color::from_hsl(h, s.clamp(0.0, 1.0), l.clamp(0.0, 1.0), 1.0);
                (c.r, c.g, c.b, a)
            }
            BrilloContraste { brillo, contraste } => {
                let k = if contraste >= 0.0 {
                    1.0 / (1.0 - contraste * 0.99)
                } else {
                    1.0 + contraste
                };
                let f = |c: f32| ((c + brillo * 0.5 - 0.5) * k + 0.5).clamp(0.0, 1.0);
                (f(r), f(g), f(b), a)
            }
            Niveles {
                negro,
                blanco,
                gamma,
                salida_negro,
                salida_blanco,
            } => {
                let rango = (blanco - negro).max(1e-3);
                let ig = 1.0 / gamma.clamp(0.1, 10.0);
                let f = |c: f32| {
                    let t = ((c - negro) / rango).clamp(0.0, 1.0).powf(ig);
                    salida_negro + t * (salida_blanco - salida_negro)
                };
                (f(r), f(g), f(b), a)
            }
            Posterizar { niveles } => {
                let n = (niveles.max(2) - 1) as f32;
                let f = |c: f32| (c * n).round() / n;
                (f(r), f(g), f(b), a)
            }
            Umbral { valor } => {
                let l = 0.299 * r + 0.587 * g + 0.114 * b;
                let v = if l >= valor { 1.0 } else { 0.0 };
                (v, v, v, a)
            }
            BalanceColor {
                cian_rojo,
                magenta_verde,
                amarillo_azul,
            } => {
                // Afecta sobre todo a los tonos medios.
                let f = |c: f32, d: f32| {
                    let w = 4.0 * c * (1.0 - c);
                    (c + d * 0.4 * w.max(0.15)).clamp(0.0, 1.0)
                };
                (f(r, cian_rojo), f(g, magenta_verde), f(b, amarillo_azul), a)
            }
            LuminosidadAOpacidad => {
                let l = 0.299 * r + 0.587 * g + 0.114 * b;
                let na = a * (1.0 - l);
                if na <= 1e-4 {
                    return [0; 4];
                }
                // Color que, sobre blanco con alfa `na`, da el original.
                let f = |c: f32| (1.0 - (1.0 - c) / (1.0 - l).max(1e-4)).clamp(0.0, 1.0);
                (f(r), f(g), f(b), na)
            }
            Colorear {
                r: cr,
                g: cg,
                b: cb,
            } => (cr, cg, cb, a),
        };
        a_premul(r, g, b, a)
    }
}

/// Mezcla `nuevo` con `orig` según la máscara (`None` = todo).
fn mezclar_mascara(orig: &Tile, nuevo: &mut Tile, m: Option<&[u8; TILE_PIXELS]>) {
    let Some(m) = m else {
        return;
    };
    for ((n, o), &k) in nuevo.px.iter_mut().zip(orig.px.iter()).zip(m.iter()) {
        let k = k as u32;
        if k == 255 {
            continue;
        }
        for c in 0..4 {
            n[c] = ((n[c] as u32 * k + o[c] as u32 * (255 - k) + 127) / 255) as u8;
        }
    }
}

/// Tiles que hay que procesar: los de la capa, recortados a la selección.
fn objetivos(grid: &TileGrid, sel: Option<&Mask>) -> Vec<TileCoord> {
    let mut v: Vec<TileCoord> = grid
        .coords()
        .filter(|c| sel.is_none_or(|s| s.tile(*c).is_some()))
        .collect();
    v.sort();
    v
}

/// Resultado de un filtro: tile nuevo por coordenada (`None` = vacío).
pub type Resultado = FxHashMap<TileCoord, Option<Tile>>;

/// Aplica un filtro a una capa (o a lo seleccionado) sin modificarla.
pub fn aplicar(grid: &TileGrid, f: &Filtro, sel: Option<&Mask>, limites: IRect) -> Resultado {
    match f {
        Filtro::Ajuste(a) => objetivos(grid, sel)
            .into_par_iter()
            .filter_map(|c| {
                let orig = grid.get(c)?;
                let mut t = (**orig).clone();
                for p in t.px.iter_mut() {
                    *p = a.px(*p);
                }
                mezclar_mascara(orig, &mut t, sel.and_then(|s| s.tile(c)));
                Some((c, (!t.is_empty()).then_some(t)))
            })
            .collect(),
        Filtro::Ruido {
            cantidad,
            mono,
            semilla,
        } => objetivos(grid, sel)
            .into_par_iter()
            .filter_map(|c| {
                let orig = grid.get(c)?;
                let mut t = (**orig).clone();
                let (ox, oy) = c.origin();
                for (k, p) in t.px.iter_mut().enumerate() {
                    if p[3] == 0 {
                        continue;
                    }
                    let x = ox + (k as i32 % TILE);
                    let y = oy + (k as i32 / TILE);
                    let (r, g, b, a) = a_recto(*p);
                    let n = |canal: u32| {
                        (hash(x, y, semilla.wrapping_add(canal)) as f32 / u32::MAX as f32 - 0.5)
                            * cantidad
                    };
                    let (nr, ng, nb) = if *mono {
                        let v = n(0);
                        (v, v, v)
                    } else {
                        (n(0), n(1), n(2))
                    };
                    *p = a_premul(r + nr, g + ng, b + nb, a);
                }
                mezclar_mascara(orig, &mut t, sel.and_then(|s| s.tile(c)));
                Some((c, Some(t)))
            })
            .collect(),
        Filtro::Desenfoque { radio } => vecindad(grid, sel, limites, *radio, |_, borroso| borroso),
        Filtro::Enfocar { cantidad, radio } => vecindad(grid, sel, limites, *radio, |o, b| {
            let mut r = [0u8; 4];
            for c in 0..4 {
                let v = o[c] as f32 + (o[c] as f32 - b[c] as f32) * cantidad;
                r[c] = v.round().clamp(0.0, 255.0) as u8;
            }
            r[3] = o[3];
            for c in 0..3 {
                r[c] = r[c].min(r[3]);
            }
            r
        }),
        Filtro::Mosaico { lado } => mosaico(grid, sel, (*lado).max(2) as i32),
    }
}

/// Filtros que miran a los vecinos: se trabaja en una copia densa de la
/// zona afectada, canal a canal, con desenfoque de caja en tres pasadas.
fn vecindad(
    grid: &TileGrid,
    sel: Option<&Mask>,
    limites: IRect,
    radio: f32,
    combinar: impl Fn(Px, Px) -> Px + Sync,
) -> Resultado {
    let r = radio.max(0.5).ceil() as i32;
    let mut zona = grid.bounds();
    if let Some(s) = sel {
        zona = zona.intersect(&s.bounds());
    }
    if zona.is_empty() {
        return Resultado::default();
    }
    // El desenfoque se extiende fuera de lo pintado.
    let zona = IRect::new(
        zona.x0 - r * 2,
        zona.y0 - r * 2,
        zona.x1 + r * 2,
        zona.y1 + r * 2,
    )
    .intersect(&limites);
    if zona.is_empty() {
        return Resultado::default();
    }
    let lectura = IRect::new(
        zona.x0 - r * 3,
        zona.y0 - r * 3,
        zona.x1 + r * 3,
        zona.y1 + r * 3,
    )
    .intersect(&limites.union(&grid.bounds()));
    let (w, h) = (lectura.width() as usize, lectura.height() as usize);
    let denso = denso_de(grid, lectura);
    let caja = ((radio / 1.73).max(0.5)).round().max(1.0) as usize;
    let mut borroso = vec![[0u8; 4]; w * h];
    for canal in 0..4 {
        let mut v: Vec<f32> = denso.iter().map(|p| p[canal] as f32).collect();
        for _ in 0..3 {
            box_blur_f32(&mut v, w, h, caja);
        }
        for (b, x) in borroso.iter_mut().zip(v) {
            b[canal] = (x + 0.5).clamp(0.0, 255.0) as u8;
        }
    }
    for b in borroso.iter_mut() {
        for c in 0..3 {
            b[c] = b[c].min(b[3]);
        }
    }
    zona.tiles()
        .collect::<Vec<_>>()
        .into_par_iter()
        .filter(|c| sel.is_none_or(|s| s.tile(*c).is_some()))
        .filter_map(|c| {
            let orig = grid
                .get(c)
                .map(|t| (**t).clone())
                .unwrap_or_else(Tile::transparent);
            let mut t = orig.clone();
            let (ox, oy) = c.origin();
            let mut cambia = false;
            for y in 0..TILE {
                for x in 0..TILE {
                    let (dx, dy) = (ox + x - lectura.x0, oy + y - lectura.y0);
                    if dx < 0 || dy < 0 || dx as usize >= w || dy as usize >= h {
                        continue;
                    }
                    let k = dy as usize * w + dx as usize;
                    let p = combinar(denso[k], borroso[k]);
                    t.px[(y * TILE + x) as usize] = p;
                    cambia |= p != orig.px[(y * TILE + x) as usize];
                }
            }
            if !cambia {
                return None;
            }
            mezclar_mascara(&orig, &mut t, sel.and_then(|s| s.tile(c)));
            Some((c, (!t.is_empty()).then_some(t)))
        })
        .collect()
}

fn denso_de(grid: &TileGrid, r: IRect) -> Vec<Px> {
    let w = r.width() as usize;
    let mut v = vec![[0u8; 4]; w * r.height() as usize];
    for c in r.tiles() {
        let Some(t) = grid.get(c) else {
            continue;
        };
        let i = IRect::of_tile(c).intersect(&r);
        let (ox, oy) = c.origin();
        for y in i.y0..i.y1 {
            let fila = (y - r.y0) as usize * w;
            for x in i.x0..i.x1 {
                v[fila + (x - r.x0) as usize] = t.px[((y - oy) * TILE + (x - ox)) as usize];
            }
        }
    }
    v
}

fn mosaico(grid: &TileGrid, sel: Option<&Mask>, lado: i32) -> Resultado {
    let mut zona = grid.bounds();
    if let Some(s) = sel {
        zona = zona.intersect(&s.bounds());
    }
    if zona.is_empty() {
        return Resultado::default();
    }
    let lectura = IRect::new(
        zona.x0.div_euclid(lado) * lado,
        zona.y0.div_euclid(lado) * lado,
        (zona.x1 + lado - 1).div_euclid(lado) * lado,
        (zona.y1 + lado - 1).div_euclid(lado) * lado,
    );
    let w = lectura.width() as usize;
    let denso = denso_de(grid, lectura);
    let bw = w / lado as usize;
    let bh = lectura.height() as usize / lado as usize;
    let mut medias = vec![[0u8; 4]; bw * bh];
    for by in 0..bh {
        for bx in 0..bw {
            let mut s = [0u32; 4];
            for y in 0..lado as usize {
                for x in 0..lado as usize {
                    let p = denso[(by * lado as usize + y) * w + bx * lado as usize + x];
                    for c in 0..4 {
                        s[c] += p[c] as u32;
                    }
                }
            }
            let n = (lado * lado) as u32;
            medias[by * bw + bx] = s.map(|v| ((v + n / 2) / n) as u8);
        }
    }
    zona.tiles()
        .filter(|c| sel.is_none_or(|s| s.tile(*c).is_some()))
        .map(|c| {
            let orig = grid
                .get(c)
                .map(|t| (**t).clone())
                .unwrap_or_else(Tile::transparent);
            let mut t = orig.clone();
            let (ox, oy) = c.origin();
            for y in 0..TILE {
                for x in 0..TILE {
                    let (dx, dy) = (ox + x - lectura.x0, oy + y - lectura.y0);
                    if dx < 0 || dy < 0 || dx as usize >= w || dy >= lectura.height() {
                        continue;
                    }
                    let k = (dy / lado) as usize * bw + (dx / lado) as usize;
                    if k < medias.len() {
                        t.px[(y * TILE + x) as usize] = medias[k];
                    }
                }
            }
            mezclar_mascara(&orig, &mut t, sel.and_then(|s| s.tile(c)));
            (c, (!t.is_empty()).then_some(t))
        })
        .collect()
}

/// Desenfoque de caja (radio `r`) de una imagen de un canal, en el sitio.
pub fn box_blur_f32(v: &mut [f32], w: usize, h: usize, r: usize) {
    if w == 0 || h == 0 || r == 0 {
        return;
    }
    let d = (2 * r + 1) as f32;
    // Filas
    v.par_chunks_mut(w).for_each(|fila| {
        let copia = fila.to_vec();
        let at = |i: isize| copia[i.clamp(0, w as isize - 1) as usize];
        let mut s: f32 = (-(r as isize)..=r as isize).map(at).sum();
        for (x, v) in fila.iter_mut().enumerate() {
            *v = s / d;
            s += at(x as isize + r as isize + 1) - at(x as isize - r as isize);
        }
    });
    // Columnas, por bandas para aprovechar la caché.
    let copia = v.to_vec();
    let at = |x: usize, y: isize| copia[y.clamp(0, h as isize - 1) as usize * w + x];
    let columnas: Vec<Vec<f32>> = (0..w)
        .into_par_iter()
        .map(|x| {
            let mut col = vec![0f32; h];
            let mut s: f32 = (-(r as isize)..=r as isize).map(|y| at(x, y)).sum();
            for (y, c) in col.iter_mut().enumerate() {
                *c = s / d;
                s += at(x, y as isize + r as isize + 1) - at(x, y as isize - r as isize);
            }
            col
        })
        .collect();
    for (x, col) in columnas.into_iter().enumerate() {
        for (y, c) in col.into_iter().enumerate() {
            v[y * w + x] = c;
        }
    }
}

fn hash(x: i32, y: i32, s: u32) -> u32 {
    let mut h = (x as u32).wrapping_mul(0x9E37_79B1) ^ (y as u32).wrapping_mul(0x85EB_CA77) ^ s;
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 12;
    h = h.wrapping_mul(0x297A_2D39);
    h ^ (h >> 15)
}

/// Convierte el resultado en cambios aplicados a la capa (para el historial).
pub fn confirmar(grid: &mut TileGrid, r: Resultado) -> Vec<TileChange> {
    let mut v: Vec<(TileCoord, Option<Tile>)> = r.into_iter().collect();
    v.sort_by_key(|(c, _)| *c);
    v.into_iter()
        .filter_map(|(c, t)| {
            let before = grid.get(c).cloned();
            let after = t.filter(|t| !t.is_empty()).map(Arc::new);
            if before.is_none() && after.is_none() {
                return None;
            }
            grid.set(c, after.clone());
            Some(TileChange {
                coord: c,
                before,
                after,
            })
        })
        .collect()
}

/// Vista previa: sustituye tiles de una capa sin modificarla.
pub struct Reemplazo<'a> {
    pub capa: usize,
    pub tiles: &'a Resultado,
}

impl TileOverlay for Reemplazo<'_> {
    fn layer_index(&self) -> usize {
        self.capa
    }

    fn touches(&self, c: TileCoord) -> bool {
        self.tiles.contains_key(&c)
    }

    fn apply(&self, c: TileCoord, tile: &mut Tile) {
        if let Some(t) = self.tiles.get(&c) {
            match t {
                Some(t) => tile.px.copy_from_slice(&t.px[..]),
                None => tile.px.fill([0; 4]),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn capa() -> TileGrid {
        let mut g = TileGrid::new();
        for y in 0..64 {
            for x in 0..64 {
                g.tile_mut(TileCoord::new(0, 0))
                    .set(x, y, [200, 100, 50, 255]);
            }
        }
        g
    }

    #[test]
    fn invertir_con_seleccion() {
        let mut g = capa();
        let sel = Mask::rect(IRect::new(0, 0, 32, 64));
        let r = aplicar(
            &g,
            &Filtro::Ajuste(Ajuste::Invertir),
            Some(&sel),
            IRect::new(0, 0, 64, 64),
        );
        let cambios = confirmar(&mut g, r);
        assert_eq!(cambios.len(), 1);
        assert_eq!(g.pixel(0, 0), [55, 155, 205, 255]);
        assert_eq!(g.pixel(40, 0), [200, 100, 50, 255]);
    }

    #[test]
    fn luminosidad_a_opacidad() {
        let a = Ajuste::LuminosidadAOpacidad;
        assert_eq!(a.px([255, 255, 255, 255]), [0, 0, 0, 0]);
        assert_eq!(a.px([0, 0, 0, 255]), [0, 0, 0, 255]);
        let gris = a.px([128, 128, 128, 255]);
        assert!((120..=135).contains(&gris[3]), "{gris:?}");
        assert_eq!(gris[0], 0);
    }

    #[test]
    fn desenfoque_extiende_el_borde() {
        let mut g = TileGrid::new();
        g.tile_mut(TileCoord::new(0, 0))
            .set(32, 32, [255, 255, 255, 255]);
        let r = aplicar(
            &g,
            &Filtro::Desenfoque { radio: 4.0 },
            None,
            IRect::new(0, 0, 64, 64),
        );
        let t = r[&TileCoord::new(0, 0)].as_ref().unwrap();
        assert!(t.get(32, 32)[3] < 255);
        assert!(t.get(34, 32)[3] > 0);
    }

    #[test]
    fn ajustes_no_rompen_premultiplicado() {
        let ajustes = [
            Ajuste::Invertir,
            Ajuste::Desaturar,
            Ajuste::TonoSaturacion {
                tono: 90.0,
                saturacion: 0.5,
                luminosidad: 0.2,
                colorear: false,
            },
            Ajuste::BrilloContraste {
                brillo: 0.3,
                contraste: 0.5,
            },
            Ajuste::Posterizar { niveles: 4 },
            Ajuste::Umbral { valor: 0.5 },
        ];
        for a in ajustes {
            for p in [[10, 20, 30, 40], [255, 0, 128, 255], [0, 0, 0, 1]] {
                let q = a.px(p);
                assert!(
                    q[0] <= q[3] && q[1] <= q[3] && q[2] <= q[3],
                    "{a:?} {p:?} {q:?}"
                );
            }
        }
    }
}
