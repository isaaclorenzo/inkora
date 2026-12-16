//! Máscara de 8 bits por píxel en tiles dispersos: la selección.
//!
//! Un tile ausente vale 0 (no seleccionado). Los tiles se comparten con
//! `Arc`, así que guardar la selección en el historial no copia píxeles.

use std::sync::Arc;

use rustc_hash::FxHashMap;

use crate::rect::IRect;
use crate::tile::{TILE, TILE_PIXELS, TileCoord};

pub type MaskTile = [u8; TILE_PIXELS];

#[derive(Clone, Default)]
pub struct Mask {
    tiles: FxHashMap<TileCoord, Arc<MaskTile>>,
}

/// Cómo se combina una selección nueva con la que ya hay.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum MaskOp {
    #[default]
    Replace,
    Add,
    Subtract,
    Intersect,
}

impl Mask {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_empty(&self) -> bool {
        self.tiles.is_empty()
    }

    pub fn tile(&self, c: TileCoord) -> Option<&MaskTile> {
        self.tiles.get(&c).map(|t| &**t)
    }

    pub fn coords(&self) -> impl Iterator<Item = TileCoord> + '_ {
        self.tiles.keys().copied()
    }

    pub fn get(&self, x: i32, y: i32) -> u8 {
        let c = TileCoord::of_pixel(x, y);
        let (ox, oy) = c.origin();
        self.tiles
            .get(&c)
            .map_or(0, |t| t[((y - oy) * TILE + (x - ox)) as usize])
    }

    fn tile_mut(&mut self, c: TileCoord) -> &mut MaskTile {
        let t = self
            .tiles
            .entry(c)
            .or_insert_with(|| Arc::new([0; TILE_PIXELS]));
        Arc::make_mut(t)
    }

    pub fn set(&mut self, x: i32, y: i32, v: u8) {
        let c = TileCoord::of_pixel(x, y);
        let (ox, oy) = c.origin();
        if v == 0 && !self.tiles.contains_key(&c) {
            return;
        }
        self.tile_mut(c)[((y - oy) * TILE + (x - ox)) as usize] = v;
    }

    /// Quita los tiles a cero.
    pub fn prune(&mut self) {
        self.tiles.retain(|_, t| t.iter().any(|&v| v != 0));
    }

    /// Caja de los tiles con algo seleccionado (ajustada a píxeles).
    pub fn bounds(&self) -> IRect {
        let mut r = IRect::EMPTY;
        for (c, t) in &self.tiles {
            let (ox, oy) = c.origin();
            let (mut x0, mut y0, mut x1, mut y1) = (TILE, TILE, -1, -1);
            for y in 0..TILE {
                for x in 0..TILE {
                    if t[(y * TILE + x) as usize] != 0 {
                        x0 = x0.min(x);
                        x1 = x1.max(x);
                        y0 = y0.min(y);
                        y1 = y1.max(y);
                    }
                }
            }
            if x1 >= 0 {
                r = r.union(&IRect::new(ox + x0, oy + y0, ox + x1 + 1, oy + y1 + 1));
            }
        }
        r
    }

    pub fn bytes(&self) -> usize {
        self.tiles.len() * TILE_PIXELS
    }

    /// Todo el rectángulo seleccionado.
    pub fn rect(r: IRect) -> Self {
        let mut m = Mask::new();
        if r.is_empty() {
            return m;
        }
        let lleno: Arc<MaskTile> = Arc::new([255; TILE_PIXELS]);
        for c in r.tiles() {
            let t = IRect::of_tile(c);
            if r.intersect(&t) == t {
                m.tiles.insert(c, lleno.clone());
            } else {
                let i = r.intersect(&t);
                let (ox, oy) = c.origin();
                let tile = m.tile_mut(c);
                for y in i.y0..i.y1 {
                    for x in i.x0..i.x1 {
                        tile[((y - oy) * TILE + (x - ox)) as usize] = 255;
                    }
                }
            }
        }
        m
    }

    /// Polígono relleno (regla par-impar) con antialias, recortado a `clip`.
    pub fn polygon(puntos: &[(f32, f32)], clip: IRect) -> Self {
        let mut m = Mask::new();
        if puntos.len() < 3 {
            return m;
        }
        let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        for &(x, y) in puntos {
            x0 = x0.min(x);
            y0 = y0.min(y);
            x1 = x1.max(x);
            y1 = y1.max(y);
        }
        let caja = IRect::new(
            x0.floor() as i32,
            y0.floor() as i32,
            x1.ceil() as i32 + 1,
            y1.ceil() as i32 + 1,
        )
        .intersect(&clip);
        if caja.is_empty() {
            return m;
        }
        const SUB: usize = 4;
        let ancho = caja.width() as usize;
        let mut cobertura = vec![0f32; ancho];
        let mut cruces: Vec<f32> = Vec::with_capacity(16);
        for py in caja.y0..caja.y1 {
            cobertura.iter_mut().for_each(|c| *c = 0.0);
            for s in 0..SUB {
                let sy = py as f32 + (s as f32 + 0.5) / SUB as f32;
                cruces.clear();
                for i in 0..puntos.len() {
                    let (ax, ay) = puntos[i];
                    let (bx, by) = puntos[(i + 1) % puntos.len()];
                    if (ay <= sy && by > sy) || (by <= sy && ay > sy) {
                        cruces.push(ax + (sy - ay) / (by - ay) * (bx - ax));
                    }
                }
                cruces.sort_by(|a, b| a.total_cmp(b));
                for par in cruces.as_chunks::<2>().0 {
                    let a = (par[0] - caja.x0 as f32).max(0.0);
                    let b = (par[1] - caja.x0 as f32).min(ancho as f32);
                    if b <= a {
                        continue;
                    }
                    let (ia, ib) = (a.floor() as usize, (b.ceil() as usize).min(ancho));
                    for (k, c) in cobertura.iter_mut().enumerate().take(ib).skip(ia) {
                        let px0 = k as f32;
                        let solape = (b.min(px0 + 1.0) - a.max(px0)).max(0.0);
                        *c += solape / SUB as f32;
                    }
                }
            }
            for (k, &c) in cobertura.iter().enumerate() {
                let v = (c.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
                if v > 0 {
                    m.set(caja.x0 + k as i32, py, v);
                }
            }
        }
        m
    }

    /// Elipse inscrita en el rectángulo (en coma flotante), con antialias.
    pub fn ellipse(x0: f32, y0: f32, x1: f32, y1: f32, clip: IRect) -> Self {
        let (cx, cy) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
        let (rx, ry) = (((x1 - x0) / 2.0).abs(), ((y1 - y0) / 2.0).abs());
        let n = ((rx + ry) * 1.5).clamp(16.0, 4096.0) as usize;
        let puntos: Vec<(f32, f32)> = (0..n)
            .map(|i| {
                let a = i as f32 / n as f32 * std::f32::consts::TAU;
                (cx + rx * a.cos(), cy + ry * a.sin())
            })
            .collect();
        Self::polygon(&puntos, clip)
    }

    /// Combina `otra` con esta máscara.
    pub fn combine(&mut self, otra: &Mask, op: MaskOp) {
        match op {
            MaskOp::Replace => *self = otra.clone(),
            MaskOp::Add => {
                for (c, t) in &otra.tiles {
                    match self.tiles.get_mut(c) {
                        None => {
                            self.tiles.insert(*c, t.clone());
                        }
                        Some(d) => {
                            let d = Arc::make_mut(d);
                            for (a, b) in d.iter_mut().zip(t.iter()) {
                                *a = (*a).max(*b);
                            }
                        }
                    }
                }
            }
            MaskOp::Subtract => {
                for (c, t) in &otra.tiles {
                    if let Some(d) = self.tiles.get_mut(c) {
                        let d = Arc::make_mut(d);
                        for (a, b) in d.iter_mut().zip(t.iter()) {
                            *a = ((*a as u32 * (255 - *b as u32) + 127) / 255) as u8;
                        }
                    }
                }
                self.prune();
            }
            MaskOp::Intersect => {
                let claves: Vec<TileCoord> = self.tiles.keys().copied().collect();
                for c in claves {
                    match otra.tiles.get(&c) {
                        None => {
                            self.tiles.remove(&c);
                        }
                        Some(t) => {
                            let d = Arc::make_mut(self.tiles.get_mut(&c).unwrap());
                            for (a, b) in d.iter_mut().zip(t.iter()) {
                                *a = ((*a as u32 * *b as u32 + 127) / 255) as u8;
                            }
                        }
                    }
                }
                self.prune();
            }
        }
    }

    /// Invierte la selección dentro de `area`.
    pub fn invert(&self, area: IRect) -> Mask {
        let mut todo = Mask::rect(area);
        todo.combine(self, MaskOp::Subtract);
        todo
    }

    /// Desplaza la máscara un número entero de píxeles.
    pub fn translated(&self, dx: i32, dy: i32) -> Mask {
        if dx % TILE == 0 && dy % TILE == 0 {
            return Mask {
                tiles: self
                    .tiles
                    .iter()
                    .map(|(c, t)| (TileCoord::new(c.x + dx / TILE, c.y + dy / TILE), t.clone()))
                    .collect(),
            };
        }
        let mut m = Mask::new();
        for (c, t) in &self.tiles {
            let (ox, oy) = c.origin();
            for y in 0..TILE {
                for x in 0..TILE {
                    let v = t[(y * TILE + x) as usize];
                    if v != 0 {
                        m.set(ox + x + dx, oy + y + dy, v);
                    }
                }
            }
        }
        m
    }

    /// Copia densa de una región (para filtros).
    fn dense(&self, r: IRect) -> Vec<u8> {
        let w = r.width() as usize;
        let mut v = vec![0u8; w * r.height() as usize];
        for c in r.tiles() {
            let Some(t) = self.tiles.get(&c) else {
                continue;
            };
            let i = IRect::of_tile(c).intersect(&r);
            let (ox, oy) = c.origin();
            for y in i.y0..i.y1 {
                for x in i.x0..i.x1 {
                    v[(y - r.y0) as usize * w + (x - r.x0) as usize] =
                        t[((y - oy) * TILE + (x - ox)) as usize];
                }
            }
        }
        v
    }

    fn from_dense(v: &[u8], r: IRect) -> Mask {
        let mut m = Mask::new();
        let w = r.width() as usize;
        for y in r.y0..r.y1 {
            for x in r.x0..r.x1 {
                let a = v[(y - r.y0) as usize * w + (x - r.x0) as usize];
                if a != 0 {
                    m.set(x, y, a);
                }
            }
        }
        m
    }

    /// Agranda (`px` > 0) o encoge (`px` < 0) la selección.
    pub fn grow(&self, px: i32, clip: IRect) -> Mask {
        if px == 0 || self.is_empty() {
            return self.clone();
        }
        let r = px.abs();
        let caja = IRect::new(
            self.bounds().x0 - r - 1,
            self.bounds().y0 - r - 1,
            self.bounds().x1 + r + 1,
            self.bounds().y1 + r + 1,
        )
        .intersect(&clip.union(&self.bounds()));
        let (w, h) = (caja.width() as usize, caja.height() as usize);
        let mut v = self.dense(caja);
        let crecer = px > 0;
        let f = |a: u8, b: u8| if crecer { a.max(b) } else { a.min(b) };
        // Disco aproximado: filtros horizontal y vertical alternos de radio 1.
        for paso in 0..r {
            let _ = paso;
            let fuente = v.clone();
            for y in 0..h {
                for x in 0..w {
                    let mut a = fuente[y * w + x];
                    if x > 0 {
                        a = f(a, fuente[y * w + x - 1]);
                    }
                    if x + 1 < w {
                        a = f(a, fuente[y * w + x + 1]);
                    }
                    if y > 0 {
                        a = f(a, fuente[(y - 1) * w + x]);
                    }
                    if y + 1 < h {
                        a = f(a, fuente[(y + 1) * w + x]);
                    }
                    v[y * w + x] = a;
                }
            }
        }
        Self::from_dense(&v, caja.intersect(&clip)).tap_prune()
    }

    /// Suaviza el borde (desenfoque de caja en tres pasadas ≈ gaussiano).
    pub fn feather(&self, radio: f32, clip: IRect) -> Mask {
        if radio < 0.5 || self.is_empty() {
            return self.clone();
        }
        let r = radio.ceil() as i32;
        let b = self.bounds();
        let caja =
            IRect::new(b.x0 - r * 3, b.y0 - r * 3, b.x1 + r * 3, b.y1 + r * 3).intersect(&clip);
        let (w, h) = (caja.width() as usize, caja.height() as usize);
        let mut v: Vec<f32> = self.dense(caja).iter().map(|&a| a as f32).collect();
        let rad = (radio / 1.7).max(1.0) as usize;
        for _ in 0..3 {
            crate::filters::box_blur_f32(&mut v, w, h, rad);
        }
        let d: Vec<u8> = v
            .iter()
            .map(|a| (a + 0.5).clamp(0.0, 255.0) as u8)
            .collect();
        Self::from_dense(&d, caja).tap_prune()
    }

    /// La máscara transformada con `m` (muestreo bilineal), recortada a `clip`.
    pub fn transformada(&self, m: &crate::transform::Afin, clip: IRect) -> Mask {
        let Some(inv) = m.inversa() else {
            return Mask::new();
        };
        let origen = self.bounds();
        if origen.is_empty() {
            return Mask::new();
        }
        let destino = m.caja(origen).intersect(&clip);
        let muestra = |x: f64, y: f64| -> f32 {
            let (fx, fy) = (x - 0.5, y - 0.5);
            let (x0, y0) = (fx.floor(), fy.floor());
            let (tx, ty) = ((fx - x0) as f32, (fy - y0) as f32);
            let (x0, y0) = (x0 as i32, y0 as i32);
            let g = |x: i32, y: i32| self.get(x, y) as f32;
            let a = g(x0, y0) + (g(x0 + 1, y0) - g(x0, y0)) * tx;
            let b = g(x0, y0 + 1) + (g(x0 + 1, y0 + 1) - g(x0, y0 + 1)) * tx;
            a + (b - a) * ty
        };
        use rayon::prelude::*;
        let tiles: Vec<(TileCoord, MaskTile)> = destino
            .tiles()
            .collect::<Vec<_>>()
            .into_par_iter()
            .filter_map(|c| {
                let area = IRect::of_tile(c).intersect(&destino);
                let (ox, oy) = c.origin();
                let mut t = [0u8; TILE_PIXELS];
                let mut algo = false;
                for y in area.y0..area.y1 {
                    for x in area.x0..area.x1 {
                        let (sx, sy) = inv.aplicar((x as f64 + 0.5, y as f64 + 0.5));
                        let v = muestra(sx, sy);
                        if v >= 0.5 {
                            t[((y - oy) * TILE + (x - ox)) as usize] = (v + 0.5).min(255.0) as u8;
                            algo = true;
                        }
                    }
                }
                algo.then_some((c, t))
            })
            .collect();
        Mask {
            tiles: tiles.into_iter().map(|(c, t)| (c, Arc::new(t))).collect(),
        }
    }

    /// Segmentos del borde de la selección (umbral 50 %), en píxeles del
    /// documento. Los tramos rectos seguidos se unen en uno.
    pub fn contorno(&self) -> Vec<[(i32, i32); 2]> {
        let mut v = Vec::new();
        let dentro = |x: i32, y: i32| self.get(x, y) >= 128;
        let b = self.bounds();
        if b.is_empty() {
            return v;
        }
        // Bordes horizontales: entre la fila y-1 y la fila y.
        for y in b.y0..=b.y1 {
            let mut inicio: Option<i32> = None;
            for x in b.x0..=b.x1 {
                let borde = x < b.x1 && dentro(x, y) != dentro(x, y - 1);
                match (borde, inicio) {
                    (true, None) => inicio = Some(x),
                    (false, Some(x0)) => {
                        v.push([(x0, y), (x, y)]);
                        inicio = None;
                    }
                    _ => {}
                }
            }
        }
        for x in b.x0..=b.x1 {
            let mut inicio: Option<i32> = None;
            for y in b.y0..=b.y1 {
                let borde = y < b.y1 && dentro(x, y) != dentro(x - 1, y);
                match (borde, inicio) {
                    (true, None) => inicio = Some(y),
                    (false, Some(y0)) => {
                        v.push([(x, y0), (x, y)]);
                        inicio = None;
                    }
                    _ => {}
                }
            }
        }
        v
    }

    fn tap_prune(mut self) -> Self {
        self.prune();
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn contorno_de_un_rectangulo() {
        let m = Mask::rect(IRect::new(2, 3, 10, 8));
        let mut c = m.contorno();
        c.sort();
        assert_eq!(c.len(), 4, "{c:?}");
        assert!(c.contains(&[(2, 3), (10, 3)]));
        assert!(c.contains(&[(10, 3), (10, 8)]));
        let t = m.transformada(
            &crate::transform::Afin::traslacion(5.0, 0.0),
            IRect::new(0, 0, 100, 100),
        );
        assert_eq!(t.bounds(), IRect::new(7, 3, 15, 8));
    }

    #[test]
    fn rectangulo_y_combinaciones() {
        let doc = IRect::new(0, 0, 500, 500);
        let mut m = Mask::rect(IRect::new(10, 10, 200, 100));
        assert_eq!(m.get(10, 10), 255);
        assert_eq!(m.get(9, 10), 0);
        assert_eq!(m.bounds(), IRect::new(10, 10, 200, 100));
        m.combine(&Mask::rect(IRect::new(150, 50, 300, 300)), MaskOp::Add);
        assert_eq!(m.get(250, 250), 255);
        m.combine(&Mask::rect(IRect::new(0, 0, 500, 60)), MaskOp::Subtract);
        assert_eq!(m.get(20, 20), 0);
        assert_eq!(m.get(250, 250), 255);
        let inv = m.invert(doc);
        assert_eq!(inv.get(250, 250), 0);
        assert_eq!(inv.get(20, 20), 255);
    }

    #[test]
    fn poligono_con_antialias() {
        let m = Mask::polygon(
            &[(10.0, 10.0), (50.5, 10.0), (50.5, 40.0), (10.0, 40.0)],
            IRect::new(0, 0, 100, 100),
        );
        assert_eq!(m.get(20, 20), 255);
        assert_eq!(m.get(5, 5), 0);
        let borde = m.get(50, 20);
        assert!((120..=135).contains(&borde), "{borde}");
        let e = Mask::ellipse(0.0, 0.0, 100.0, 100.0, IRect::new(0, 0, 100, 100));
        assert_eq!(e.get(50, 50), 255);
        assert_eq!(e.get(2, 2), 0);
    }

    #[test]
    fn crecer_y_encoger() {
        let clip = IRect::new(0, 0, 200, 200);
        let m = Mask::rect(IRect::new(50, 50, 100, 100));
        let g = m.grow(5, clip);
        assert_eq!(g.get(46, 75), 255);
        assert_eq!(g.get(40, 75), 0);
        let s = m.grow(-5, clip);
        assert_eq!(s.get(52, 75), 0);
        assert_eq!(s.get(60, 75), 255);
        let t = m.translated(10, -3);
        assert_eq!(t.get(105, 95), 255);
        assert_eq!(t.get(55, 98), 0);
    }
}
