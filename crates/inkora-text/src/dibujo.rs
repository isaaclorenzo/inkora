//! Dibujo del texto: cobertura de los glifos, contorno y paso a tiles.

use cosmic_text::SwashContent;
use inkora_core::{Color, Texto, TileCoord, TileGrid};

use crate::Fuentes;
use crate::maqueta::{Maqueta, maquetar};

/// Lado máximo de la imagen de un texto (por seguridad).
const LADO_MAX: i64 = 16384;

/// Imagen de un solo canal (cobertura 0..255) colocada en el documento.
#[derive(Clone, Debug, Default)]
pub struct Lienzo {
    pub x0: i32,
    pub y0: i32,
    pub w: usize,
    pub h: usize,
    pub alfa: Vec<u8>,
}

impl Lienzo {
    fn vacio(&self) -> bool {
        self.w == 0 || self.h == 0
    }

    /// El mismo lienzo con `m` píxeles de margen alrededor.
    fn con_margen(&self, m: usize) -> Lienzo {
        let (w, h) = (self.w + 2 * m, self.h + 2 * m);
        let mut alfa = vec![0u8; w * h];
        for y in 0..self.h {
            let o = (y + m) * w + m;
            alfa[o..o + self.w].copy_from_slice(&self.alfa[y * self.w..(y + 1) * self.w]);
        }
        Lienzo {
            x0: self.x0 - m as i32,
            y0: self.y0 - m as i32,
            w,
            h,
            alfa,
        }
    }
}

/// Píxeles de un glifo en el documento y su cobertura.
type Pieza = (Vec<(i32, i32)>, Vec<u8>);

/// Cobertura de todos los glifos de la maqueta.
fn cobertura(f: &mut Fuentes, m: &Maqueta) -> Lienzo {
    // Primero se reúnen las imágenes y su sitio (x, y, ancho, alto, datos, girada).
    let mut piezas: Vec<Pieza> = Vec::new();
    let (mut x0, mut y0, mut x1, mut y1) = (i64::MAX, i64::MAX, i64::MIN, i64::MIN);
    for g in &m.glifos {
        let Some(img) = f.cache.get_image(&mut f.fs, g.clave).as_ref() else {
            continue;
        };
        let (w, h) = (img.placement.width as i32, img.placement.height as i32);
        if w == 0 || h == 0 {
            continue;
        }
        let alfa: Vec<u8> = match img.content {
            SwashContent::Mask => img.data.clone(),
            SwashContent::Color => img.data.as_chunks::<4>().0.iter().map(|p| p[3]).collect(),
            SwashContent::SubpixelMask => img
                .data
                .as_chunks::<4>()
                .0
                .iter()
                .map(|p| ((p[0] as u32 + p[1] as u32 + p[2] as u32) / 3) as u8)
                .collect(),
        };
        let left = img.placement.left;
        let top = img.placement.top;
        // Posición de cada píxel (fila a fila) en el documento.
        let mut pos = Vec::with_capacity((w * h) as usize);
        match g.giro {
            None => {
                for j in 0..h {
                    for i in 0..w {
                        pos.push((g.x + left + i, g.y - top + j));
                    }
                }
            }
            Some(((ox, oy), (dx, dy))) => {
                for j in 0..h {
                    for i in 0..w {
                        // Centro del píxel en el marco del glifo sin girar.
                        let px = (left + i) as f32 + 0.5 - ox;
                        let py = (j - top) as f32 + 0.5 - oy;
                        // Giro de 90° en el sentido de las agujas del reloj.
                        pos.push(((dx - py).floor() as i32, (dy + px).floor() as i32));
                    }
                }
            }
        }
        for &(x, y) in &pos {
            x0 = x0.min(x as i64);
            y0 = y0.min(y as i64);
            x1 = x1.max(x as i64 + 1);
            y1 = y1.max(y as i64 + 1);
        }
        piezas.push((pos, alfa));
    }
    if piezas.is_empty() || x1 - x0 > LADO_MAX || y1 - y0 > LADO_MAX {
        return Lienzo::default();
    }
    let (w, h) = ((x1 - x0) as usize, (y1 - y0) as usize);
    let mut alfa = vec![0u8; w * h];
    for (pos, a) in &piezas {
        for (&(x, y), &v) in pos.iter().zip(a) {
            if v == 0 {
                continue;
            }
            let o = (y as i64 - y0) as usize * w + (x as i64 - x0) as usize;
            // Unión de coberturas (los glifos pueden tocarse).
            let d = alfa[o] as u32;
            alfa[o] = (d + v as u32 - d * v as u32 / 255) as u8;
        }
    }
    Lienzo {
        x0: x0 as i32,
        y0: y0 as i32,
        w,
        h,
        alfa,
    }
}

/// Distancia euclídea exacta (al cuadrado) de cada píxel al píxel «dentro»
/// más cercano (Felzenszwalb y Huttenlocher).
fn distancias(dentro: &[bool], w: usize, h: usize) -> Vec<f32> {
    const INF: f32 = 1e20;
    let mut d: Vec<f32> = dentro.iter().map(|&b| if b { 0.0 } else { INF }).collect();
    let n = w.max(h);
    let mut f = vec![0f32; n];
    let mut z = vec![0f32; n + 1];
    let mut v = vec![0usize; n];
    let mut salida = vec![0f32; n];
    let mut pasada = |f: &[f32], salida: &mut [f32], len: usize| {
        let corte = |q: usize, p: usize| -> f64 {
            let (qf, pf) = (q as f64, p as f64);
            ((f[q] as f64 + qf * qf) - (f[p] as f64 + pf * pf)) / (2.0 * qf - 2.0 * pf)
        };
        let mut k = 0usize;
        v[0] = 0;
        z[0] = -INF;
        z[1] = INF;
        for q in 1..len {
            let mut s = corte(q, v[k]);
            while s <= z[k] as f64 {
                k -= 1;
                s = corte(q, v[k]);
            }
            k += 1;
            v[k] = q;
            z[k] = s as f32;
            z[k + 1] = INF;
        }
        k = 0;
        for (q, s) in salida.iter_mut().enumerate().take(len) {
            while (z[k + 1]) < q as f32 {
                k += 1;
            }
            let p = v[k];
            let dq = q as f32 - p as f32;
            *s = dq * dq + f[p];
        }
    };
    // Columnas.
    for x in 0..w {
        for y in 0..h {
            f[y] = d[y * w + x];
        }
        pasada(&f, &mut salida, h);
        for y in 0..h {
            d[y * w + x] = salida[y];
        }
    }
    // Filas.
    for y in 0..h {
        f[..w].copy_from_slice(&d[y * w..(y + 1) * w]);
        pasada(&f, &mut salida, w);
        d[y * w..(y + 1) * w].copy_from_slice(&salida[..w]);
    }
    d
}

/// Engruesa la cobertura `r` píxeles (con el borde suavizado).
fn engrosar(l: &Lienzo, r: f32) -> Lienzo {
    if l.vacio() || r <= 0.0 {
        return l.clone();
    }
    let m = r.ceil() as usize + 2;
    let mut e = l.con_margen(m);
    let dentro: Vec<bool> = e.alfa.iter().map(|&a| a >= 128).collect();
    let d = distancias(&dentro, e.w, e.h);
    for (a, d2) in e.alfa.iter_mut().zip(d) {
        let borde = ((r + 0.5 - d2.sqrt()).clamp(0.0, 1.0) * 255.0) as u8;
        *a = (*a).max(borde);
    }
    e
}

/// Pinta `color` con la cobertura `l` (desplazada `d` píxeles) encima de
/// lo que ya hay en `grid`.
fn sobre(grid: &mut TileGrid, l: &Lienzo, color: Color) {
    if color.a <= 0.0 {
        return;
    }
    let c = [
        color.r * color.a,
        color.g * color.a,
        color.b * color.a,
        color.a,
    ];
    for y in 0..l.h {
        for x in 0..l.w {
            let a = l.alfa[y * l.w + x];
            if a == 0 {
                continue;
            }
            let a = a as f32 / 255.0;
            let (px, py) = (l.x0 + x as i32, l.y0 + y as i32);
            let tc = TileCoord::of_pixel(px, py);
            let (tx, ty) = tc.origin();
            let tile = grid.tile_mut(tc);
            let d = tile.get(px - tx, py - ty);
            let fuente = c.map(|v| v * a);
            let mut p = [0u8; 4];
            for k in 0..4 {
                let v = fuente[k] + d[k] as f32 / 255.0 * (1.0 - fuente[3]);
                p[k] = (v * 255.0 + 0.5).clamp(0.0, 255.0) as u8;
            }
            tile.set(px - tx, py - ty, p);
        }
    }
}

/// La cobertura `l` estirada en diagonal `n` píxeles (relieve en 3D).
fn extruir(l: &Lienzo, n: usize) -> Lienzo {
    let (w, h) = (l.w + n, l.h + n);
    let mut alfa = vec![0u8; w * h];
    for k in 1..=n {
        for y in 0..l.h {
            let o = (y + k) * w + k;
            for (d, &s) in alfa[o..o + l.w]
                .iter_mut()
                .zip(&l.alfa[y * l.w..(y + 1) * l.w])
            {
                *d = (*d).max(s);
            }
        }
    }
    Lienzo {
        x0: l.x0,
        y0: l.y0,
        w,
        h,
        alfa,
    }
}

/// Dibuja el texto como tiles RGBA premultiplicados. Devuelve también la
/// maqueta (para el cursor y la caja). Por orden: globo, relieve,
/// contorno y letras.
pub fn dibujar(f: &mut Fuentes, t: &Texto) -> (TileGrid, Maqueta) {
    let mut m = maquetar(f, t);
    let mut grid = TileGrid::new();
    if let Some(g) = &t.globo
        && let Some(geo) = crate::globo::geometria(t, m.caja)
    {
        if let Some((relleno, borde)) = crate::globo::coberturas(&geo, g.grosor, LADO_MAX) {
            sobre(&mut grid, &borde, g.borde);
            sobre(&mut grid, &relleno, g.relleno);
        }
        m.globo = Some(geo);
    }
    let mut relleno = cobertura(f, &m);
    if m.negrita_falsa {
        relleno = engrosar(&relleno, (t.tam * 0.03).max(0.6));
    }
    if relleno.vacio() {
        return (grid, m);
    }
    let contorno = t.contorno.clamp(0.0, 500.0);
    let fuera = (contorno > 0.0).then(|| engrosar(&relleno, contorno));
    let marco = fuera.as_ref().unwrap_or(&relleno);
    let relieve = t.relieve.clamp(0.0, 500.0).round() as usize;
    if relieve > 0 {
        sobre(&mut grid, &extruir(marco, relieve), t.color_relieve);
    }
    if let Some(e) = &fuera {
        sobre(&mut grid, e, t.color_contorno);
    }
    sobre(&mut grid, &relleno, t.color);
    (grid, m)
}

/// Muestra de una familia para el selector: cobertura de `texto` a `alto`
/// píxeles de cuerpo.
pub fn muestra(f: &mut Fuentes, familia: &str, texto: &str, alto: f32) -> Lienzo {
    let t = Texto {
        contenido: texto.to_string(),
        familia: familia.to_string(),
        tam: alto,
        ..Default::default()
    };
    let m = maquetar(f, &t);
    cobertura(f, &m)
}
