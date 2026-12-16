//! Cubo de pintura, varita mágica y degradados.

use rayon::prelude::*;

use crate::filters::Resultado;
use crate::grid::TileGrid;
use crate::mask::Mask;
use crate::rect::IRect;
use crate::tile::{Px, TILE, Tile, TileCoord};

/// Diferencia entre dos píxeles premultiplicados, 0..=1.
#[inline]
fn distancia(a: Px, b: Px) -> f32 {
    let mut m = 0i32;
    for c in 0..4 {
        m = m.max((a[c] as i32 - b[c] as i32).abs());
    }
    m as f32 / 255.0
}

/// Región con un color parecido al del punto `semilla` dentro de `clip`.
/// Con `contiguo = false` se toman todos los píxeles parecidos.
pub fn region(
    referencia: &TileGrid,
    semilla: (i32, i32),
    tolerancia: f32,
    contiguo: bool,
    clip: IRect,
) -> Mask {
    let mut m = Mask::new();
    if !clip.contains(semilla.0, semilla.1) {
        return m;
    }
    let objetivo = referencia.pixel(semilla.0, semilla.1);
    let w = clip.width() as usize;
    let h = clip.height() as usize;
    // Copia densa de la referencia para no buscar tiles píxel a píxel.
    let mut denso = vec![[0u8; 4]; w * h];
    denso.par_chunks_mut(w).enumerate().for_each(|(y, fila)| {
        let py = clip.y0 + y as i32;
        let ty = py.div_euclid(TILE);
        let mut x = 0usize;
        while x < w {
            let px = clip.x0 + x as i32;
            let c = TileCoord::new(px.div_euclid(TILE), ty);
            let (ox, oy) = c.origin();
            let fin = ((ox + TILE - clip.x0) as usize).min(w);
            if let Some(t) = referencia.get(c) {
                for (k, v) in fila.iter_mut().enumerate().take(fin).skip(x) {
                    *v = t.px[((py - oy) * TILE + (clip.x0 + k as i32 - ox)) as usize];
                }
            }
            x = fin;
        }
    });
    let parecido = |p: Px| distancia(p, objetivo) <= tolerancia + 1e-6;
    let mut dentro = vec![false; w * h];
    if contiguo {
        let mut pila = vec![(
            (semilla.0 - clip.x0) as usize,
            (semilla.1 - clip.y0) as usize,
        )];
        while let Some((x, y)) = pila.pop() {
            if dentro[y * w + x] || !parecido(denso[y * w + x]) {
                continue;
            }
            // Avanza por la fila en los dos sentidos.
            let mut x0 = x;
            while x0 > 0 && !dentro[y * w + x0 - 1] && parecido(denso[y * w + x0 - 1]) {
                x0 -= 1;
            }
            let mut x1 = x;
            while x1 + 1 < w && !dentro[y * w + x1 + 1] && parecido(denso[y * w + x1 + 1]) {
                x1 += 1;
            }
            for k in x0..=x1 {
                dentro[y * w + k] = true;
            }
            for ny in [y.wrapping_sub(1), y + 1] {
                if ny >= h {
                    continue;
                }
                let mut k = x0;
                while k <= x1 {
                    if !dentro[ny * w + k] && parecido(denso[ny * w + k]) {
                        pila.push((k, ny));
                        while k <= x1 && parecido(denso[ny * w + k]) {
                            k += 1;
                        }
                    }
                    k += 1;
                }
            }
        }
    } else {
        dentro
            .par_iter_mut()
            .zip(denso.par_iter())
            .for_each(|(d, p)| *d = parecido(*p));
    }
    for y in 0..h {
        for x in 0..w {
            if dentro[y * w + x] {
                m.set(clip.x0 + x as i32, clip.y0 + y as i32, 255);
            }
        }
    }
    m
}

/// Pinta `color` (premultiplicado) en la capa donde indica la máscara.
/// Con `proteger_alfa`, solo donde ya hay píxeles.
pub fn pintar_mascara(grid: &TileGrid, m: &Mask, color: Px, proteger_alfa: bool) -> Resultado {
    m.coords()
        .collect::<Vec<_>>()
        .into_par_iter()
        .filter_map(|c| {
            let mt = m.tile(c)?;
            let orig = grid.get(c);
            if proteger_alfa && orig.is_none() {
                return None;
            }
            let mut t = orig
                .map(|t| (**t).clone())
                .unwrap_or_else(Tile::transparent);
            for (p, &k) in t.px.iter_mut().zip(mt.iter()) {
                if k == 0 {
                    continue;
                }
                let a = p[3];
                crate::compose::over_px(p, color, k as u32);
                if proteger_alfa {
                    escalar_a_alfa(p, a);
                }
            }
            Some((c, (!t.is_empty()).then_some(t)))
        })
        .collect()
}

/// Ajusta un píxel premultiplicado para que tenga alfa `a` (mismo color).
#[inline]
pub fn escalar_a_alfa(p: &mut Px, a: u8) {
    if p[3] == a {
        return;
    }
    if p[3] == 0 || a == 0 {
        *p = [0; 4];
        return;
    }
    let f = a as u32;
    let d = p[3] as u32;
    for v in p.iter_mut().take(3) {
        *v = ((*v as u32 * f + d / 2) / d).min(f) as u8;
    }
    p[3] = a;
}

/// Borra lo que indica la máscara.
pub fn borrar_mascara(grid: &TileGrid, m: &Mask) -> Resultado {
    m.coords()
        .filter_map(|c| {
            let mt = m.tile(c)?;
            let orig = grid.get(c)?;
            let mut t = (**orig).clone();
            for (p, &k) in t.px.iter_mut().zip(mt.iter()) {
                let inv = 255 - k as u32;
                *p = p.map(|v| ((v as u32 * inv + 127) / 255) as u8);
            }
            Some((c, (!t.is_empty()).then_some(t)))
        })
        .collect()
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum TipoDegradado {
    #[default]
    Lineal,
    Radial,
    Reflejado,
    Angular,
    Diamante,
}

impl TipoDegradado {
    pub const TODOS: [TipoDegradado; 5] = [
        TipoDegradado::Lineal,
        TipoDegradado::Radial,
        TipoDegradado::Reflejado,
        TipoDegradado::Angular,
        TipoDegradado::Diamante,
    ];

    pub fn nombre(self) -> &'static str {
        match self {
            TipoDegradado::Lineal => "Lineal",
            TipoDegradado::Radial => "Radial",
            TipoDegradado::Reflejado => "Reflejado",
            TipoDegradado::Angular => "Angular",
            TipoDegradado::Diamante => "Diamante",
        }
    }
}

/// Degradado de `c0` a `c1` (premultiplicados) de `p0` a `p1`, pintado
/// sobre la capa dentro de `area` y de la selección.
#[allow(clippy::too_many_arguments)]
pub fn degradado(
    grid: &TileGrid,
    tipo: TipoDegradado,
    p0: (f32, f32),
    p1: (f32, f32),
    c0: Px,
    c1: Px,
    sel: Option<&Mask>,
    area: IRect,
    proteger_alfa: bool,
) -> Resultado {
    let (dx, dy) = (p1.0 - p0.0, p1.1 - p0.1);
    let largo2 = (dx * dx + dy * dy).max(1e-6);
    let largo = largo2.sqrt();
    let t_de = |x: f32, y: f32| -> f32 {
        let (rx, ry) = (x - p0.0, y - p0.1);
        match tipo {
            TipoDegradado::Lineal => ((rx * dx + ry * dy) / largo2).clamp(0.0, 1.0),
            TipoDegradado::Reflejado => ((rx * dx + ry * dy) / largo2).abs().clamp(0.0, 1.0),
            TipoDegradado::Radial => ((rx * rx + ry * ry).sqrt() / largo).clamp(0.0, 1.0),
            TipoDegradado::Diamante => {
                let u = (rx * dx + ry * dy) / largo2;
                let v = (-rx * dy + ry * dx) / largo2;
                (u.abs() + v.abs()).clamp(0.0, 1.0)
            }
            TipoDegradado::Angular => {
                let a = ry.atan2(rx) - dy.atan2(dx);
                (a / std::f32::consts::TAU).rem_euclid(1.0)
            }
        }
    };
    let zona = match sel {
        Some(s) => s.bounds().intersect(&area),
        None => area,
    };
    zona.tiles()
        .collect::<Vec<_>>()
        .into_par_iter()
        .filter_map(|c| {
            let mt = sel.map(|s| s.tile(c));
            if let Some(None) = mt {
                return None;
            }
            let orig = grid.get(c);
            if proteger_alfa && orig.is_none() {
                return None;
            }
            let mut t = orig
                .map(|t| (**t).clone())
                .unwrap_or_else(Tile::transparent);
            let (ox, oy) = c.origin();
            let r = IRect::of_tile(c).intersect(&zona);
            for y in r.y0..r.y1 {
                for x in r.x0..r.x1 {
                    let k = ((y - oy) * TILE + (x - ox)) as usize;
                    let m = mt.flatten().map_or(255, |m| m[k]);
                    if m == 0 {
                        continue;
                    }
                    let f = t_de(x as f32 + 0.5, y as f32 + 0.5);
                    let mut s = [0u8; 4];
                    for ch in 0..4 {
                        s[ch] = (c0[ch] as f32 + (c1[ch] as f32 - c0[ch] as f32) * f + 0.5) as u8;
                    }
                    let a = t.px[k][3];
                    crate::compose::over_px(&mut t.px[k], s, m as u32);
                    if proteger_alfa {
                        escalar_a_alfa(&mut t.px[k], a);
                    }
                }
            }
            Some((c, (!t.is_empty()).then_some(t)))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cubo_respeta_lineas() {
        let mut g = TileGrid::new();
        // Una línea vertical en x = 30 separa dos zonas.
        for y in 0..64 {
            g.tile_mut(TileCoord::new(0, 0)).set(30, y, [0, 0, 0, 255]);
        }
        let clip = IRect::new(0, 0, 64, 64);
        let m = region(&g, (5, 5), 0.1, true, clip);
        assert_eq!(m.get(29, 40), 255);
        assert_eq!(m.get(30, 40), 0);
        assert_eq!(m.get(40, 40), 0);
        let todos = region(&g, (5, 5), 0.1, false, clip);
        assert_eq!(todos.get(40, 40), 255);
        let r = pintar_mascara(&g, &m, [255, 0, 0, 255], false);
        let t = r[&TileCoord::new(0, 0)].as_ref().unwrap();
        assert_eq!(t.get(10, 10), [255, 0, 0, 255]);
        assert_eq!(t.get(30, 10), [0, 0, 0, 255]);
    }

    #[test]
    fn degradado_lineal() {
        let g = TileGrid::new();
        let r = degradado(
            &g,
            TipoDegradado::Lineal,
            (0.0, 0.0),
            (64.0, 0.0),
            [0, 0, 0, 255],
            [255, 255, 255, 255],
            None,
            IRect::new(0, 0, 64, 64),
            false,
        );
        let t = r[&TileCoord::new(0, 0)].as_ref().unwrap();
        assert!(t.get(0, 3)[0] < 5);
        assert!(t.get(63, 3)[0] > 250);
        assert!((120..136).contains(&t.get(32, 3)[0]));
    }
}
