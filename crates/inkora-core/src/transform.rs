//! Transformaciones afines de píxeles: mover, escalar, rotar, voltear,
//! cambiar el tamaño de la imagen o del lienzo.

use rayon::prelude::*;
use rustc_hash::FxHashSet;

use crate::filters::Resultado;
use crate::grid::TileGrid;
use crate::mask::Mask;
use crate::rect::IRect;
use crate::tile::{Px, TILE, Tile, TileCoord};

/// Matriz afín 2×3: destino = [a c; b d]·origen + (tx, ty).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Afin {
    pub a: f64,
    pub b: f64,
    pub c: f64,
    pub d: f64,
    pub tx: f64,
    pub ty: f64,
}

impl Default for Afin {
    fn default() -> Self {
        Self::IDENTIDAD
    }
}

impl Afin {
    pub const IDENTIDAD: Afin = Afin {
        a: 1.0,
        b: 0.0,
        c: 0.0,
        d: 1.0,
        tx: 0.0,
        ty: 0.0,
    };

    pub fn traslacion(x: f64, y: f64) -> Self {
        Afin {
            tx: x,
            ty: y,
            ..Self::IDENTIDAD
        }
    }

    pub fn escala(sx: f64, sy: f64) -> Self {
        Afin {
            a: sx,
            d: sy,
            ..Self::IDENTIDAD
        }
    }

    pub fn rotacion(rad: f64) -> Self {
        let (s, c) = rad.sin_cos();
        Afin {
            a: c,
            b: s,
            c: -s,
            d: c,
            tx: 0.0,
            ty: 0.0,
        }
    }

    /// `self` después de `otra` (primero `otra`, luego `self`).
    pub fn tras(&self, o: &Afin) -> Afin {
        Afin {
            a: self.a * o.a + self.c * o.b,
            b: self.b * o.a + self.d * o.b,
            c: self.a * o.c + self.c * o.d,
            d: self.b * o.c + self.d * o.d,
            tx: self.a * o.tx + self.c * o.ty + self.tx,
            ty: self.b * o.tx + self.d * o.ty + self.ty,
        }
    }

    pub fn aplicar(&self, p: (f64, f64)) -> (f64, f64) {
        (
            self.a * p.0 + self.c * p.1 + self.tx,
            self.b * p.0 + self.d * p.1 + self.ty,
        )
    }

    pub fn inversa(&self) -> Option<Afin> {
        let det = self.a * self.d - self.b * self.c;
        if det.abs() < 1e-12 {
            return None;
        }
        let (a, b, c, d) = (self.d / det, -self.b / det, -self.c / det, self.a / det);
        Some(Afin {
            a,
            b,
            c,
            d,
            tx: -(a * self.tx + c * self.ty),
            ty: -(b * self.tx + d * self.ty),
        })
    }

    pub fn es_identidad(&self) -> bool {
        (self.a - 1.0).abs() < 1e-9
            && self.b.abs() < 1e-9
            && self.c.abs() < 1e-9
            && (self.d - 1.0).abs() < 1e-9
            && self.tx.abs() < 1e-9
            && self.ty.abs() < 1e-9
    }

    /// Caja del rectángulo transformado.
    pub fn caja(&self, r: IRect) -> IRect {
        let esquinas = [
            (r.x0 as f64, r.y0 as f64),
            (r.x1 as f64, r.y0 as f64),
            (r.x0 as f64, r.y1 as f64),
            (r.x1 as f64, r.y1 as f64),
        ]
        .map(|p| self.aplicar(p));
        let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
        for (x, y) in esquinas {
            x0 = x0.min(x);
            y0 = y0.min(y);
            x1 = x1.max(x);
            y1 = y1.max(y);
        }
        IRect::new(
            x0.floor() as i32 - 1,
            y0.floor() as i32 - 1,
            x1.ceil() as i32 + 1,
            y1.ceil() as i32 + 1,
        )
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Interpolacion {
    /// Para la vista previa y el pixel art.
    Cercano,
    #[default]
    Bilineal,
}

/// Lectura de píxeles con caché del último tile.
struct Lector<'a> {
    grid: &'a TileGrid,
    sel: Option<&'a Mask>,
}

impl Lector<'_> {
    #[inline]
    fn px(&self, x: i32, y: i32) -> Px {
        let p = self.grid.pixel(x, y);
        match self.sel {
            None => p,
            Some(m) => {
                let k = m.get(x, y) as u32;
                if k == 255 {
                    p
                } else {
                    p.map(|c| ((c as u32 * k + 127) / 255) as u8)
                }
            }
        }
    }

    fn muestra(&self, x: f64, y: f64, interp: Interpolacion) -> Px {
        match interp {
            Interpolacion::Cercano => self.px(x.floor() as i32, y.floor() as i32),
            Interpolacion::Bilineal => {
                let (fx, fy) = (x - 0.5, y - 0.5);
                let (x0, y0) = (fx.floor(), fy.floor());
                let (tx, ty) = ((fx - x0) as f32, (fy - y0) as f32);
                let (x0, y0) = (x0 as i32, y0 as i32);
                let p00 = self.px(x0, y0);
                let p10 = self.px(x0 + 1, y0);
                let p01 = self.px(x0, y0 + 1);
                let p11 = self.px(x0 + 1, y0 + 1);
                let mut r = [0u8; 4];
                for c in 0..4 {
                    let a = p00[c] as f32 + (p10[c] as f32 - p00[c] as f32) * tx;
                    let b = p01[c] as f32 + (p11[c] as f32 - p01[c] as f32) * tx;
                    r[c] = (a + (b - a) * ty + 0.5) as u8;
                }
                r
            }
        }
    }
}

/// Transforma el contenido de una capa (o lo seleccionado) con `m` y
/// devuelve los tiles resultantes: lo movido sale de su sitio y se pinta en
/// el nuevo. `clip` limita el resultado (el lienzo).
pub fn transformar(
    grid: &TileGrid,
    sel: Option<&Mask>,
    m: &Afin,
    interp: Interpolacion,
    clip: IRect,
) -> Resultado {
    let Some(inv) = m.inversa() else {
        return Resultado::default();
    };
    let origen = match sel {
        Some(s) => s.bounds().intersect(&grid.bounds()),
        None => grid.bounds(),
    };
    if origen.is_empty() {
        return Resultado::default();
    }
    let destino = m.caja(origen).intersect(&clip);
    let lector = Lector { grid, sel };
    let mut coords: FxHashSet<TileCoord> = origen.tiles().collect();
    coords.extend(destino.tiles());
    let coords: Vec<TileCoord> = coords.into_iter().collect();
    coords
        .into_par_iter()
        .map(|c| {
            // Lo que queda de la capa (sin lo que se mueve).
            let mut t = grid
                .get(c)
                .map(|t| (**t).clone())
                .unwrap_or_else(Tile::transparent);
            let (ox, oy) = c.origin();
            if let Some(s) = sel {
                if let Some(mt) = s.tile(c) {
                    for (p, &k) in t.px.iter_mut().zip(mt.iter()) {
                        let inv = 255 - k as u32;
                        *p = p.map(|v| ((v as u32 * inv + 127) / 255) as u8);
                    }
                }
            } else {
                t.px.fill([0; 4]);
            }
            let area = IRect::of_tile(c).intersect(&destino);
            for y in area.y0..area.y1 {
                for x in area.x0..area.x1 {
                    let (sx, sy) = inv.aplicar((x as f64 + 0.5, y as f64 + 0.5));
                    if sx < origen.x0 as f64 - 1.0
                        || sy < origen.y0 as f64 - 1.0
                        || sx > origen.x1 as f64 + 1.0
                        || sy > origen.y1 as f64 + 1.0
                    {
                        continue;
                    }
                    let s = lector.muestra(sx, sy, interp);
                    if s[3] == 0 {
                        continue;
                    }
                    let k = ((y - oy) * TILE + (x - ox)) as usize;
                    crate::compose::over_px(&mut t.px[k], s, 255);
                }
            }
            (c, (!t.is_empty()).then_some(t))
        })
        .collect()
}

/// Aplica una transformación a una capa entera y devuelve la capa nueva
/// (para cambiar el tamaño de la imagen o del lienzo, voltear o girar).
pub fn transformar_capa(grid: &TileGrid, m: &Afin, interp: Interpolacion, clip: IRect) -> TileGrid {
    let mut g = TileGrid::new();
    for (c, t) in transformar(grid, None, m, interp, clip) {
        if let Some(t) = t {
            g.set(c, Some(std::sync::Arc::new(t)));
        }
    }
    g
}

/// Reduce una capa a la mitad o más con promedio de cajas (mejor que el
/// bilineal para encoger mucho). `factor` < 1.
pub fn reducir(grid: &TileGrid, factor: f64, clip: IRect) -> TileGrid {
    if factor >= 0.5 {
        return transformar_capa(
            grid,
            &Afin::escala(factor, factor),
            Interpolacion::Bilineal,
            clip,
        );
    }
    // Primero promedio 2×2 tantas veces como haga falta, luego el resto bilineal.
    let mut g = grid.clone();
    let mut f = factor;
    while f < 0.5 {
        g = mitad(&g);
        f *= 2.0;
    }
    transformar_capa(&g, &Afin::escala(f, f), Interpolacion::Bilineal, clip)
}

fn mitad(grid: &TileGrid) -> TileGrid {
    let b = grid.bounds();
    let destino = IRect::new(
        b.x0.div_euclid(2),
        b.y0.div_euclid(2),
        (b.x1 + 1) / 2,
        (b.y1 + 1) / 2,
    );
    let tiles: Vec<(TileCoord, Tile)> = destino
        .tiles()
        .collect::<Vec<_>>()
        .into_par_iter()
        .filter_map(|c| {
            let mut t = Tile::transparent();
            let (ox, oy) = c.origin();
            let mut algo = false;
            for y in 0..TILE {
                for x in 0..TILE {
                    let (sx, sy) = ((ox + x) * 2, (oy + y) * 2);
                    let ps = [
                        grid.pixel(sx, sy),
                        grid.pixel(sx + 1, sy),
                        grid.pixel(sx, sy + 1),
                        grid.pixel(sx + 1, sy + 1),
                    ];
                    let mut p = [0u8; 4];
                    for ch in 0..4 {
                        p[ch] = ((ps.iter().map(|q| q[ch] as u32).sum::<u32>() + 2) / 4) as u8;
                    }
                    algo |= p[3] != 0;
                    t.px[(y * TILE + x) as usize] = p;
                }
            }
            algo.then_some((c, t))
        })
        .collect();
    let mut g = TileGrid::new();
    for (c, t) in tiles {
        g.set(c, Some(std::sync::Arc::new(t)));
    }
    g
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inversa_y_composicion() {
        let m = Afin::traslacion(10.0, 5.0)
            .tras(&Afin::rotacion(0.7))
            .tras(&Afin::escala(2.0, 0.5));
        let i = m.inversa().unwrap();
        let p = (3.0, -7.0);
        let q = i.aplicar(m.aplicar(p));
        assert!((q.0 - p.0).abs() < 1e-9 && (q.1 - p.1).abs() < 1e-9);
    }

    #[test]
    fn mover_un_pixel_entero_es_exacto() {
        let mut g = TileGrid::new();
        g.tile_mut(TileCoord::new(0, 0))
            .set(5, 5, [10, 20, 30, 255]);
        let r = transformar(
            &g,
            None,
            &Afin::traslacion(70.0, 1.0),
            Interpolacion::Bilineal,
            IRect::new(0, 0, 200, 200),
        );
        let t = r[&TileCoord::new(1, 0)].as_ref().unwrap();
        assert_eq!(t.get(11, 6), [10, 20, 30, 255]);
        assert!(r[&TileCoord::new(0, 0)].is_none());
    }

    #[test]
    fn voltear_con_seleccion_deja_el_resto() {
        let mut g = TileGrid::new();
        g.tile_mut(TileCoord::new(0, 0)).set(1, 1, [255, 0, 0, 255]);
        g.tile_mut(TileCoord::new(0, 0))
            .set(40, 1, [0, 255, 0, 255]);
        let sel = Mask::rect(IRect::new(0, 0, 32, 64));
        // Volteo horizontal alrededor de x = 16.
        let m = Afin::traslacion(32.0, 0.0).tras(&Afin::escala(-1.0, 1.0));
        let r = transformar(
            &g,
            Some(&sel),
            &m,
            Interpolacion::Cercano,
            IRect::new(0, 0, 64, 64),
        );
        let t = r[&TileCoord::new(0, 0)].as_ref().unwrap();
        assert_eq!(t.get(30, 1), [255, 0, 0, 255]);
        assert_eq!(t.get(1, 1), [0, 0, 0, 0]);
        assert_eq!(t.get(40, 1), [0, 255, 0, 255]);
    }

    #[test]
    fn reducir_promedia() {
        let mut g = TileGrid::new();
        for y in 0..64 {
            for x in 0..64 {
                let v = if (x + y) % 2 == 0 { 255 } else { 0 };
                g.tile_mut(TileCoord::new(0, 0)).set(x, y, [v, v, v, 255]);
            }
        }
        let r = reducir(&g, 0.25, IRect::new(0, 0, 16, 16));
        let p = r.pixel(5, 5);
        assert!((120..=135).contains(&p[0]), "{p:?}");
    }
}
