//! Generadores para manga y cómic: tramas, líneas de concentración, líneas
//! de velocidad y viñetas. Todos devuelven un [`Resultado`] para una capa
//! vacía, así se pueden previsualizar y confirmar como un filtro.

use std::f32::consts::{PI, TAU};

use rayon::prelude::*;

use crate::filters::Resultado;
use crate::tile::Px;
use crate::{Color, IRect, Mask, Tile};

/// Pinta cada píxel de `limites` con `f(x, y)` (centro del píxel), recortado
/// por la selección. `f` devuelve un píxel premultiplicado.
fn generar(limites: IRect, sel: Option<&Mask>, f: impl Fn(f32, f32) -> Px + Sync) -> Resultado {
    let coords: Vec<_> = limites.tiles().collect();
    coords
        .into_par_iter()
        .filter_map(|c| {
            if let Some(m) = sel
                && m.tile(c).is_none()
            {
                return None;
            }
            let area = IRect::of_tile(c).intersect(&limites);
            let (ox, oy) = c.origin();
            let mut t = Tile::transparent();
            let mut algo = false;
            for y in area.y0..area.y1 {
                for x in area.x0..area.x1 {
                    let mut p = f(x as f32 + 0.5, y as f32 + 0.5);
                    if p[3] == 0 {
                        continue;
                    }
                    if let Some(m) = sel {
                        let k = m.get(x, y) as u32;
                        if k == 0 {
                            continue;
                        }
                        if k < 255 {
                            for v in p.iter_mut() {
                                *v = ((*v as u32 * k + 127) / 255) as u8;
                            }
                        }
                    }
                    t.set(x - ox, y - oy, p);
                    algo = true;
                }
            }
            algo.then_some((c, Some(t)))
        })
        .collect()
}

fn con_cobertura(color: Px, k: f32) -> Px {
    if k <= 0.0 {
        return [0; 4];
    }
    let k = k.min(1.0);
    color.map(|v| (v as f32 * k + 0.5) as u8)
}

/// Generador pequeño y determinista.
struct Azar(u64);

impl Azar {
    fn new(s: u32) -> Self {
        Self((s as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }
    fn f(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 40) as f32 / (1u64 << 24) as f32
    }
}

fn hash(x: i32, y: i32, s: u32) -> f32 {
    let mut v = (x as u32).wrapping_mul(0x8DA6_B343)
        ^ (y as u32).wrapping_mul(0xD816_3841)
        ^ s.wrapping_mul(0xCB1A_B31F);
    v ^= v >> 13;
    v = v.wrapping_mul(0x5bd1_e995);
    v ^= v >> 15;
    (v & 0xFFFF) as f32 / 65535.0
}

// ───────────────────────────── Tramas ─────────────────────────────

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TipoTrama {
    Puntos,
    Lineas,
    Cruzada,
    Arena,
    Circulos,
}

impl TipoTrama {
    pub const TODOS: [TipoTrama; 5] = [
        TipoTrama::Puntos,
        TipoTrama::Lineas,
        TipoTrama::Cruzada,
        TipoTrama::Arena,
        TipoTrama::Circulos,
    ];

    pub fn nombre(self) -> &'static str {
        match self {
            TipoTrama::Puntos => "Puntos",
            TipoTrama::Lineas => "Líneas",
            TipoTrama::Cruzada => "Cruzada",
            TipoTrama::Arena => "Arena",
            TipoTrama::Circulos => "Círculos",
        }
    }
}

/// Trama de imprenta.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Trama {
    pub tipo: TipoTrama,
    /// Líneas por pulgada (lpi): con los ppp del documento da el periodo.
    pub lpi: f32,
    /// Grados.
    pub angulo: f32,
    /// 0..=1
    pub densidad: f32,
    pub color: Color,
}

impl Trama {
    /// Cobertura (0..=1) en un punto, con `periodo` en píxeles.
    pub fn cobertura(&self, x: f32, y: f32, periodo: f32) -> f32 {
        let d = self.densidad.clamp(0.0, 1.0);
        if d <= 0.0 {
            return 0.0;
        }
        if d >= 1.0 {
            return 1.0;
        }
        let (s, c) = self.angulo.to_radians().sin_cos();
        let u = x * c + y * s;
        let v = -x * s + y * c;
        let tri = |t: f32| 2.0 * (t.rem_euclid(1.0) - 0.5).abs();
        // `valor` es 1 en el centro de la tinta; `ancho` suaviza el borde
        // en unidades de `valor` (≈ un píxel).
        let (valor, ancho) = match self.tipo {
            TipoTrama::Puntos => {
                let k = TAU / periodo;
                let v = ((u * k).cos() + (v * k).cos()) * 0.25 + 0.5;
                (v, (PI / periodo).max(0.02))
            }
            TipoTrama::Lineas => (tri(v / periodo), 2.0 / periodo),
            TipoTrama::Cruzada => (tri(u / periodo).max(tri(v / periodo)), 2.0 / periodo),
            TipoTrama::Arena => {
                let g = (periodo / 6.0).max(1.0);
                let h = hash((x / g).floor() as i32, (y / g).floor() as i32, 7);
                return if h > 1.0 - d { 1.0 } else { 0.0 };
            }
            TipoTrama::Circulos => {
                let cu = (u.rem_euclid(periodo * 2.0)) - periodo;
                let cv = (v.rem_euclid(periodo * 2.0)) - periodo;
                (
                    tri((cu * cu + cv * cv).sqrt() / (periodo * 0.5)),
                    4.0 / periodo,
                )
            }
        };
        ((valor - (1.0 - d)) / ancho + 0.5).clamp(0.0, 1.0)
    }
}

/// Rellena la selección (o `limites`) con una trama. `dpi` convierte lpi.
pub fn trama(t: &Trama, dpi: f32, limites: IRect, sel: Option<&Mask>) -> Resultado {
    let periodo = (dpi / t.lpi.max(1.0)).max(2.0);
    let color = t.color.to_premul();
    generar(limites, sel, |x, y| {
        con_cobertura(color, t.cobertura(x, y, periodo))
    })
}

/// Tramas habituales: (nombre, tipo, lpi, densidad, ángulo).
pub const TRAMAS: &[(&str, TipoTrama, f32, f32, f32)] = &[
    ("Puntos 10 %", TipoTrama::Puntos, 60.0, 0.10, 45.0),
    ("Puntos 20 %", TipoTrama::Puntos, 60.0, 0.20, 45.0),
    ("Puntos 30 %", TipoTrama::Puntos, 60.0, 0.30, 45.0),
    ("Puntos 40 %", TipoTrama::Puntos, 60.0, 0.40, 45.0),
    ("Puntos 50 %", TipoTrama::Puntos, 60.0, 0.50, 45.0),
    ("Puntos 60 %", TipoTrama::Puntos, 60.0, 0.60, 45.0),
    ("Puntos 70 %", TipoTrama::Puntos, 60.0, 0.70, 45.0),
    (
        "Puntos finos 20 % (85 lpi)",
        TipoTrama::Puntos,
        85.0,
        0.20,
        45.0,
    ),
    (
        "Puntos gruesos 30 % (32 lpi)",
        TipoTrama::Puntos,
        32.5,
        0.30,
        45.0,
    ),
    (
        "Puntos pop 40 % (20 lpi)",
        TipoTrama::Puntos,
        20.0,
        0.40,
        45.0,
    ),
    (
        "Líneas horizontales 30 %",
        TipoTrama::Lineas,
        50.0,
        0.30,
        0.0,
    ),
    (
        "Líneas horizontales 50 %",
        TipoTrama::Lineas,
        50.0,
        0.50,
        0.0,
    ),
    (
        "Líneas verticales 30 %",
        TipoTrama::Lineas,
        50.0,
        0.30,
        90.0,
    ),
    (
        "Líneas diagonales 30 %",
        TipoTrama::Lineas,
        50.0,
        0.30,
        45.0,
    ),
    ("Cruzada 25 %", TipoTrama::Cruzada, 50.0, 0.25, 45.0),
    ("Cruzada 45 %", TipoTrama::Cruzada, 40.0, 0.45, 45.0),
    ("Arena 15 %", TipoTrama::Arena, 60.0, 0.15, 0.0),
    ("Arena 35 %", TipoTrama::Arena, 60.0, 0.35, 0.0),
    ("Círculos 30 %", TipoTrama::Circulos, 15.0, 0.30, 0.0),
];

// ─────────────────────── Líneas de concentración ───────────────────────

/// Líneas que convergen hacia un centro (enfoque, sorpresa, impacto).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Concentracion {
    pub centro: (f32, f32),
    /// Semiejes de la elipse que queda libre en el centro.
    pub radio: (f32, f32),
    pub cantidad: u32,
    /// Grosor máximo de cada línea en el borde exterior.
    pub grosor: f32,
    /// Variación del largo (0..=1): cuánto se separan del centro.
    pub irregular: f32,
    pub semilla: u32,
    pub color: Color,
}

struct Rayo {
    angulo: f32,
    inicio: f32,
    ancho: f32,
}

pub fn concentracion(c: &Concentracion, limites: IRect, sel: Option<&Mask>) -> Resultado {
    let mut az = Azar::new(c.semilla);
    let n = c.cantidad.clamp(3, 2000) as usize;
    let (rx, ry) = (c.radio.0.max(1.0), c.radio.1.max(1.0));
    let r_elipse = |a: f32| 1.0 / ((a.cos() / rx).powi(2) + (a.sin() / ry).powi(2)).sqrt();
    let mut rayos: Vec<Rayo> = (0..n)
        .map(|i| {
            let a = (i as f32 + (az.f() - 0.5) * 0.9) / n as f32 * TAU;
            let a = a.rem_euclid(TAU);
            let extra = 1.0 + c.irregular.clamp(0.0, 1.0) * az.f().powf(1.6) * 1.8;
            Rayo {
                angulo: a,
                inicio: r_elipse(a) * extra,
                ancho: c.grosor.max(0.5) * (0.35 + 0.65 * az.f()),
            }
        })
        .collect();
    rayos.sort_by(|a, b| a.angulo.total_cmp(&b.angulo));
    // Distancia al rincón más lejano: hasta ahí se ensanchan las líneas.
    let (cx, cy) = c.centro;
    let lejos = [
        (limites.x0 as f32, limites.y0 as f32),
        (limites.x1 as f32, limites.y0 as f32),
        (limites.x0 as f32, limites.y1 as f32),
        (limites.x1 as f32, limites.y1 as f32),
    ]
    .iter()
    .map(|(x, y)| ((x - cx).powi(2) + (y - cy).powi(2)).sqrt())
    .fold(1.0f32, f32::max);
    let color = c.color.to_premul();
    let angulos: Vec<f32> = rayos.iter().map(|r| r.angulo).collect();
    generar(limites, sel, |x, y| {
        let (dx, dy) = (x - cx, y - cy);
        let r = (dx * dx + dy * dy).sqrt();
        if r < 1.0 {
            return [0; 4];
        }
        let a = dy.atan2(dx).rem_euclid(TAU);
        let i = angulos.partition_point(|&b| b < a);
        let mut k = 0.0f32;
        for o in -3i32..=3 {
            let j = (i as i32 + o).rem_euclid(n as i32) as usize;
            let ry = &rayos[j];
            let mut da = a - ry.angulo;
            if da > PI {
                da -= TAU;
            } else if da < -PI {
                da += TAU;
            }
            let (s, co) = da.sin_cos();
            let along = co * r;
            if along <= ry.inicio {
                continue;
            }
            let t = ((along - ry.inicio) / ((lejos - ry.inicio) * 0.7).max(1.0)).min(1.0);
            let medio = ry.ancho * 0.5 * t;
            let dist = (s * r).abs();
            k = k.max((medio - dist + 0.5).clamp(0.0, 1.0));
            if k >= 1.0 {
                break;
            }
        }
        con_cobertura(color, k)
    })
}

// ─────────────────────── Líneas de velocidad ───────────────────────

/// Líneas paralelas de movimiento.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Velocidad {
    /// Grados (0 = horizontal).
    pub angulo: f32,
    pub cantidad: u32,
    pub grosor: f32,
    /// Largo medio en fracción de la diagonal (0..=1).
    pub largo: f32,
    /// Afilado: `true` afila los dos extremos, `false` solo el final.
    pub dos_puntas: bool,
    pub semilla: u32,
    pub color: Color,
}

struct Raya {
    v: f32,
    u0: f32,
    u1: f32,
    ancho: f32,
}

pub fn velocidad(c: &Velocidad, limites: IRect, sel: Option<&Mask>) -> Resultado {
    let mut az = Azar::new(c.semilla);
    let (w, h) = (limites.width() as f32, limites.height() as f32);
    let diag = (w * w + h * h).sqrt();
    let (cx, cy) = (limites.x0 as f32 + w * 0.5, limites.y0 as f32 + h * 0.5);
    let n = c.cantidad.clamp(1, 5000) as usize;
    let mut rayas: Vec<Raya> = (0..n)
        .map(|_| {
            let largo = diag * c.largo.clamp(0.02, 1.5) * (0.45 + 0.55 * az.f());
            let centro = (az.f() - 0.5) * (diag + largo * 0.5);
            Raya {
                v: (az.f() - 0.5) * diag,
                u0: centro - largo * 0.5,
                u1: centro + largo * 0.5,
                ancho: c.grosor.max(0.5) * (0.3 + 0.7 * az.f()),
            }
        })
        .collect();
    rayas.sort_by(|a, b| a.v.total_cmp(&b.v));
    let vs: Vec<f32> = rayas.iter().map(|r| r.v).collect();
    let max_ancho = rayas.iter().map(|r| r.ancho).fold(1.0, f32::max);
    let (s, co) = c.angulo.to_radians().sin_cos();
    let color = c.color.to_premul();
    let dos = c.dos_puntas;
    generar(limites, sel, |x, y| {
        let (dx, dy) = (x - cx, y - cy);
        let u = dx * co + dy * s;
        let v = -dx * s + dy * co;
        let desde = vs.partition_point(|&b| b < v - max_ancho);
        let mut k = 0.0f32;
        for r in &rayas[desde..] {
            if r.v > v + max_ancho {
                break;
            }
            if u <= r.u0 || u >= r.u1 {
                continue;
            }
            let t = (u - r.u0) / (r.u1 - r.u0);
            let perfil = if dos {
                (1.0 - (2.0 * t - 1.0).powi(2)).max(0.0).sqrt()
            } else {
                (1.0 - t).powf(0.7)
            };
            let medio = r.ancho * 0.5 * perfil;
            k = k.max((medio - (v - r.v).abs() + 0.5).clamp(0.0, 1.0));
        }
        con_cobertura(color, k)
    })
}

// ───────────────────────────── Viñetas ─────────────────────────────

/// Una fila de viñetas: alto relativo y anchos relativos de sus columnas.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Fila {
    pub alto: f32,
    pub columnas: Vec<f32>,
    /// Inclinación de las separaciones entre columnas: cuánto se corren
    /// de arriba abajo, en fracción del ancho (0: verticales).
    pub sesgo: f32,
    /// Columnas partidas en pisos: (columna, altos relativos de los pisos).
    pub pisos: Vec<(usize, Vec<f32>)>,
}

impl Fila {
    pub fn new(alto: f32, columnas: &[f32]) -> Self {
        Self {
            alto,
            columnas: columnas.to_vec(),
            ..Default::default()
        }
    }

    /// Separaciones entre columnas inclinadas.
    pub fn sesgo(mut self, s: f32) -> Self {
        self.sesgo = s;
        self
    }

    /// Parte la columna `c` en pisos con estos altos relativos.
    pub fn pisos(mut self, c: usize, altos: &[f32]) -> Self {
        self.pisos.push((c, altos.to_vec()));
        self
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Vinetas {
    /// Marco interior de la página: dentro van las viñetas.
    pub marco: IRect,
    pub filas: Vec<Fila>,
    /// Separación entre filas y entre columnas.
    pub hueco_filas: f32,
    pub hueco_columnas: f32,
    pub grosor: f32,
    /// Inclinación de las separaciones entre filas (px de un lado a otro).
    pub inclinacion: f32,
    /// Pinta de blanco lo que queda fuera de las viñetas (calles y margen).
    pub rellenar_fuera: bool,
    pub color: Color,
    /// Viñetas insertadas encima de las demás: x0, y0, x1, y1 en
    /// fracciones del marco.
    pub insertos: Vec<[f32; 4]>,
}

impl Vinetas {
    /// Cuadriláteros de las viñetas (esquinas en orden horario).
    pub fn poligonos(&self) -> Vec<[(f32, f32); 4]> {
        let m = self.marco;
        let (x0, x1) = (m.x0 as f32, m.x1 as f32);
        let total: f32 = self.filas.iter().map(|f| f.alto.max(0.01)).sum();
        let nf = self.filas.len();
        let util = m.height() as f32 - self.hueco_filas * nf.saturating_sub(1) as f32;
        // Separaciones entre filas: rectas y = base + pendiente·(x − x0).
        let mut cortes: Vec<(f32, f32)> = Vec::with_capacity(nf + 1);
        cortes.push((m.y0 as f32, 0.0));
        let mut y = m.y0 as f32;
        for (i, f) in self.filas.iter().enumerate() {
            y += util * f.alto.max(0.01) / total;
            if i + 1 < nf {
                let signo = if i % 2 == 0 { 1.0 } else { -1.0 };
                let pend = signo * self.inclinacion / (x1 - x0).max(1.0);
                // El centro de la separación queda a media calle.
                let base = y + self.hueco_filas * 0.5 - pend * (x1 - x0) * 0.5;
                cortes.push((base, pend));
                y += self.hueco_filas;
            }
        }
        cortes.push((m.y1 as f32, 0.0));
        let linea = |k: usize, x: f32, desplaza: f32| {
            let (b, p) = cortes[k];
            b + p * (x - x0) + desplaza
        };
        let mut v = Vec::new();
        let ancho = x1 - x0;
        for (i, f) in self.filas.iter().enumerate() {
            let tot: f32 = f.columnas.iter().map(|c| c.max(0.01)).sum();
            let nc = f.columnas.len().max(1);
            let util = ancho - self.hueco_columnas * (nc - 1) as f32;
            let arriba = if i == 0 { 0.0 } else { self.hueco_filas * 0.5 };
            let abajo = if i + 1 == nf {
                0.0
            } else {
                -self.hueco_filas * 0.5
            };
            // Altura media de la fila: las separaciones inclinadas giran
            // alrededor de ella.
            let medio =
                (linea(i, x0 + ancho / 2.0, arriba) + linea(i + 1, x0 + ancho / 2.0, abajo)) / 2.0;
            let alto_fila = (linea(i + 1, x0 + ancho / 2.0, abajo)
                - linea(i, x0 + ancho / 2.0, arriba))
            .max(1.0);
            let q = f.sesgo * ancho / alto_fila;
            // Esquina donde la separación x = c + q·(y − medio) corta la
            // línea de la fila k (y = b + p·(x − x0) + d).
            let esquina = |c: f32, k: usize, d: f32| -> (f32, f32) {
                if c <= x0 + 0.01 || c >= x1 - 0.01 {
                    let x = c.clamp(x0, x1);
                    return (x, linea(k, x, d));
                }
                let (b, p) = cortes[k];
                let den = 1.0 - q * p;
                let x = if den.abs() < 1e-4 {
                    c
                } else {
                    (c + q * (b + d - p * x0 - medio)) / den
                };
                let x = x.clamp(x0, x1);
                (x, linea(k, x, d))
            };
            let mut xa = x0;
            for (j, c) in f.columnas.iter().enumerate() {
                let xb = xa + util * c.max(0.01) / tot;
                let izq = if j == 0 { x0 } else { xa };
                let der = if j + 1 == nc { x1 } else { xb };
                let celda = [
                    esquina(izq, i, arriba),
                    esquina(der, i, arriba),
                    esquina(der, i + 1, abajo),
                    esquina(izq, i + 1, abajo),
                ];
                match f.pisos.iter().find(|(k, _)| *k == j) {
                    Some((_, altos)) if altos.len() > 1 => {
                        v.extend(pisos(celda, altos, self.hueco_filas));
                    }
                    _ => v.push(celda),
                }
                xa = xb + self.hueco_columnas;
            }
        }
        v
    }

    /// Cuadriláteros de las viñetas insertadas.
    pub fn poligonos_insertos(&self) -> Vec<[(f32, f32); 4]> {
        let m = self.marco;
        let (w, h) = (m.width() as f32, m.height() as f32);
        self.insertos
            .iter()
            .map(|r| {
                let x = |f: f32| m.x0 as f32 + f.clamp(0.0, 1.0) * w;
                let y = |f: f32| m.y0 as f32 + f.clamp(0.0, 1.0) * h;
                [
                    (x(r[0]), y(r[1])),
                    (x(r[2]), y(r[1])),
                    (x(r[2]), y(r[3])),
                    (x(r[0]), y(r[3])),
                ]
            })
            .collect()
    }
}

/// Parte un cuadrilátero (en orden horario desde arriba a la izquierda) en
/// pisos con los altos relativos dados y una calle `hueco` entre ellos.
fn pisos(q: [(f32, f32); 4], altos: &[f32], hueco: f32) -> Vec<[(f32, f32); 4]> {
    let [ti, td, bd, bi] = q;
    let tot: f32 = altos.iter().map(|a| a.max(0.01)).sum();
    let n = altos.len();
    // Punto del lado izquierdo (o derecho) a `t` del alto útil, más `d` px.
    let punto = |a: (f32, f32), b: (f32, f32), t: f32, d: f32| {
        let largo = (b.1 - a.1).max(1.0);
        let util = (largo - hueco * (n - 1) as f32).max(1.0);
        let s = ((t * util + d) / largo).clamp(0.0, 1.0);
        (a.0 + (b.0 - a.0) * s, a.1 + (b.1 - a.1) * s)
    };
    let mut v = Vec::with_capacity(n);
    let mut acum = 0.0;
    for (k, a) in altos.iter().enumerate() {
        let t0 = acum / tot;
        acum += a.max(0.01);
        let t1 = acum / tot;
        let (d0, d1) = (k as f32 * hueco, k as f32 * hueco);
        v.push([
            punto(ti, bi, t0, d0),
            punto(td, bd, t0, d0),
            punto(td, bd, t1, d1),
            punto(ti, bi, t1, d1),
        ]);
    }
    v
}

/// Distancia con signo al borde de un cuadrilátero convexo en sentido
/// horario (positiva dentro).
fn dentro(q: &[(f32, f32); 4], x: f32, y: f32) -> f32 {
    let mut d = f32::INFINITY;
    for i in 0..4 {
        let (ax, ay) = q[i];
        let (bx, by) = q[(i + 1) % 4];
        let (ex, ey) = (bx - ax, by - ay);
        let l = (ex * ex + ey * ey).sqrt().max(1e-4);
        // Con y hacia abajo, el interior queda a la derecha del borde.
        let s = (ex * (y - ay) - ey * (x - ax)) / l;
        d = d.min(s);
    }
    d
}

pub fn vinetas(c: &Vinetas, limites: IRect, sel: Option<&Mask>) -> Resultado {
    let pols = c.poligonos();
    let cajas: Vec<(f32, f32, f32, f32)> = pols
        .iter()
        .map(|q| {
            let xs = q.iter().map(|p| p.0);
            let ys = q.iter().map(|p| p.1);
            (
                xs.clone().fold(f32::INFINITY, f32::min) - 1.0,
                ys.clone().fold(f32::INFINITY, f32::min) - 1.0,
                xs.fold(f32::NEG_INFINITY, f32::max) + 1.0,
                ys.fold(f32::NEG_INFINITY, f32::max) + 1.0,
            )
        })
        .collect();
    let insertos = c.poligonos_insertos();
    let tinta = c.color.to_premul();
    let blanco = Color::WHITE.to_premul();
    let g = c.grosor.max(0.5);
    // Calle alrededor de una viñeta insertada.
    let hi = c.hueco_columnas.max(g);
    generar(limites, sel, |x, y| {
        let mut mejor = f32::NEG_INFINITY;
        for (q, b) in pols.iter().zip(&cajas) {
            if x < b.0 || y < b.1 || x > b.2 || y > b.3 {
                continue;
            }
            mejor = mejor.max(dentro(q, x, y));
        }
        // mejor > 0: dentro de una viñeta, a `mejor` px del borde.
        let borde = (g - mejor + 0.5).clamp(0.0, 1.0) * (mejor + 0.5).clamp(0.0, 1.0);
        let fuera = (0.5 - mejor).clamp(0.0, 1.0);
        let mut p = [0.0f32; 4];
        if borde > 0.0 {
            // Tinta sobre el blanco de la calle.
            let base = if c.rellenar_fuera { fuera } else { 0.0 };
            for i in 0..4 {
                p[i] = tinta[i] as f32 * borde + blanco[i] as f32 * base * (1.0 - borde);
            }
        } else if c.rellenar_fuera && fuera > 0.0 {
            for i in 0..4 {
                p[i] = blanco[i] as f32 * fuera;
            }
        }
        // Las insertadas tapan lo de debajo (dentro y en su calle).
        let ins = insertos
            .iter()
            .map(|q| dentro(q, x, y))
            .fold(f32::NEG_INFINITY, f32::max);
        if ins > -hi - 1.0 {
            let dentro_i = (ins + 0.5).clamp(0.0, 1.0);
            let borde_i = (g - ins + 0.5).clamp(0.0, 1.0) * dentro_i;
            let anillo = (1.0 - dentro_i) * (hi + ins + 0.5).clamp(0.0, 1.0);
            let queda = (1.0 - dentro_i - anillo).max(0.0);
            let blanco_i = if c.rellenar_fuera { anillo } else { 0.0 };
            for i in 0..4 {
                p[i] = tinta[i] as f32 * borde_i
                    + blanco[i] as f32 * blanco_i * (1.0 - borde_i)
                    + p[i] * queda;
            }
        }
        p.map(|v| v.round().clamp(0.0, 255.0) as u8)
    })
}

/// Una plantilla de página: cómo se reparten las viñetas.
#[derive(Clone, Debug, PartialEq)]
pub struct Plantilla {
    pub nombre: &'static str,
    pub grupo: &'static str,
    pub filas: Vec<Fila>,
    /// Inclinación sugerida de las separaciones entre filas, en fracción
    /// del ancho.
    pub inclinacion: f32,
    pub insertos: Vec<[f32; 4]>,
}

/// Grupos de plantillas, en el orden del panel.
pub const GRUPOS_PLANTILLAS: &[&str] = &[
    "Básicas",
    "Cómic americano",
    "Manga",
    "Acción",
    "Con viñeta insertada",
    "Tiras, yonkoma y webtoon",
];

/// Plantillas de página habituales en el cómic, el manga y el webtoon.
pub fn distribuciones() -> Vec<Plantilla> {
    let f = Fila::new;
    let p = |grupo, nombre, filas: Vec<Fila>, inclinacion| Plantilla {
        nombre,
        grupo,
        filas,
        inclinacion,
        insertos: Vec::new(),
    };
    let ins = |nombre, filas: Vec<Fila>, insertos: &[[f32; 4]]| Plantilla {
        nombre,
        grupo: "Con viñeta insertada",
        filas,
        inclinacion: 0.0,
        insertos: insertos.to_vec(),
    };
    let b = "Básicas";
    let am = "Cómic americano";
    let mg = "Manga";
    let ac = "Acción";
    let ti = "Tiras, yonkoma y webtoon";
    vec![
        // ── Básicas
        p(b, "Página completa (splash)", vec![f(1.0, &[1.0])], 0.0),
        p(b, "Dos franjas", vec![f(1.0, &[1.0]); 2], 0.0),
        p(b, "Tres franjas", vec![f(1.0, &[1.0]); 3], 0.0),
        p(b, "Cuatro franjas", vec![f(1.0, &[1.0]); 4], 0.0),
        p(b, "Cuadrícula 2 × 2", vec![f(1.0, &[1.0, 1.0]); 2], 0.0),
        p(b, "Seis viñetas (2 × 3)", vec![f(1.0, &[1.0, 1.0]); 3], 0.0),
        p(
            b,
            "Nueve viñetas (3 × 3)",
            vec![f(1.0, &[1.0, 1.0, 1.0]); 3],
            0.0,
        ),
        p(
            b,
            "Doce viñetas (3 × 4)",
            vec![f(1.0, &[1.0, 1.0, 1.0]); 4],
            0.0,
        ),
        p(b, "Tres columnas", vec![f(1.0, &[1.0, 1.0, 1.0])], 0.0),
        p(b, "Cinematográfico", vec![f(1.0, &[1.0]); 5], 0.0),
        // ── Cómic americano
        p(
            am,
            "Cabecera y cuatro",
            vec![f(1.2, &[1.0]), f(1.0, &[0.5, 0.5]), f(1.0, &[0.5, 0.5])],
            0.0,
        ),
        p(
            am,
            "Escena grande abajo",
            vec![f(0.6, &[1.0, 1.0, 1.0]), f(2.0, &[1.0])],
            0.0,
        ),
        p(
            am,
            "Splash con banda",
            vec![f(2.2, &[1.0]), f(0.8, &[1.0, 1.0, 1.0])],
            0.0,
        ),
        p(
            am,
            "Columna lateral",
            vec![f(1.0, &[0.6, 0.4]).pisos(1, &[1.0, 1.0, 1.0])],
            0.0,
        ),
        p(
            am,
            "Dos columnas desiguales",
            vec![
                f(1.0, &[0.5, 0.5])
                    .pisos(0, &[1.0, 1.0])
                    .pisos(1, &[1.0, 1.0, 1.0]),
            ],
            0.0,
        ),
        p(
            am,
            "Retrato y conversación",
            vec![
                f(1.6, &[0.42, 0.58]).pisos(1, &[1.0, 1.0]),
                f(1.0, &[1.0, 1.0]),
            ],
            0.0,
        ),
        p(
            am,
            "Ancho y estrecho",
            vec![
                f(1.0, &[0.68, 0.32]),
                f(1.0, &[0.32, 0.68]),
                f(1.0, &[0.68, 0.32]),
            ],
            0.0,
        ),
        p(
            am,
            "Escalera",
            vec![
                f(1.0, &[1.0]),
                f(1.0, &[0.35, 0.65]),
                f(1.0, &[0.65, 0.35]),
                f(1.0, &[1.0]),
            ],
            0.0,
        ),
        p(
            am,
            "Conversación",
            vec![f(1.0, &[0.5, 0.5]), f(1.0, &[0.5, 0.5]), f(1.1, &[1.0])],
            0.0,
        ),
        p(am, "Ocho viñetas", vec![f(1.0, &[1.0, 1.0]); 4], 0.0),
        // ── Manga
        p(
            mg,
            "Manga clásico",
            vec![
                f(1.0, &[0.58, 0.42]),
                f(1.25, &[1.0]),
                f(0.9, &[0.36, 0.64]),
            ],
            0.0,
        ),
        p(
            mg,
            "Presentación",
            vec![f(0.7, &[1.0]), f(1.0, &[0.4, 0.6]), f(1.0, &[0.62, 0.38])],
            0.0,
        ),
        p(
            mg,
            "Diálogo (2 × 4)",
            vec![
                f(1.0, &[0.6, 0.4]),
                f(1.0, &[0.35, 0.65]),
                f(1.0, &[0.5, 0.5]),
                f(1.0, &[0.65, 0.35]),
            ],
            0.0,
        ),
        p(
            mg,
            "Revelación",
            vec![f(0.55, &[0.5, 0.5]), f(0.6, &[1.0]), f(2.0, &[1.0])],
            0.0,
        ),
        p(
            mg,
            "Columna de reacciones",
            vec![
                f(1.0, &[0.38, 0.62])
                    .pisos(0, &[1.0, 1.0, 1.0])
                    .pisos(1, &[2.0, 1.0]),
            ],
            0.0,
        ),
        p(
            mg,
            "Tensión",
            vec![
                f(0.6, &[0.3, 0.3, 0.4]).sesgo(0.06),
                f(1.4, &[1.0]),
                f(0.7, &[0.45, 0.55]).sesgo(-0.08),
            ],
            0.06,
        ),
        p(
            mg,
            "Pelea",
            vec![
                f(1.0, &[0.5, 0.5]).sesgo(0.12),
                f(1.3, &[1.0]),
                f(1.0, &[0.35, 0.65]).sesgo(-0.1),
            ],
            0.1,
        ),
        p(
            mg,
            "Impacto",
            vec![
                f(0.5, &[1.0, 1.0]).sesgo(0.08),
                f(1.8, &[1.0]),
                f(0.6, &[1.0, 1.0]).sesgo(-0.08),
            ],
            0.14,
        ),
        p(
            mg,
            "Silencio",
            vec![f(1.0, &[1.0]), f(0.35, &[1.0]), f(1.0, &[1.0])],
            0.0,
        ),
        // ── Acción
        p(
            ac,
            "Escena de acción",
            vec![f(1.5, &[1.0]), f(0.8, &[1.0, 1.0, 1.0])],
            0.08,
        ),
        p(
            ac,
            "Acción en diagonal",
            vec![f(1.0, &[0.55, 0.45]), f(1.0, &[1.0]), f(1.0, &[0.4, 0.6])],
            0.12,
        ),
        p(
            ac,
            "Relámpago",
            vec![
                f(1.0, &[0.5, 0.5]).sesgo(0.2),
                f(1.0, &[0.4, 0.6]).sesgo(-0.2),
                f(1.0, &[0.5, 0.5]).sesgo(0.2),
            ],
            0.12,
        ),
        p(
            ac,
            "Fragmentos",
            vec![
                f(1.0, &[0.33, 0.33, 0.34]).sesgo(0.15),
                f(1.2, &[1.0]),
                f(1.0, &[0.5, 0.5]).sesgo(-0.15),
            ],
            0.08,
        ),
        p(ac, "Persecución", vec![f(1.0, &[1.0]); 5], 0.1),
        p(
            ac,
            "Golpe final",
            vec![f(0.7, &[0.5, 0.5]).sesgo(0.14), f(2.2, &[1.0])],
            0.16,
        ),
        // ── Con viñeta insertada
        ins(
            "Splash con detalle",
            vec![f(1.0, &[1.0])],
            &[[0.56, 0.05, 0.95, 0.33]],
        ),
        ins(
            "Splash con dos detalles",
            vec![f(1.0, &[1.0])],
            &[[0.05, 0.05, 0.42, 0.3], [0.58, 0.7, 0.95, 0.95]],
        ),
        ins(
            "Franjas con primer plano",
            vec![f(1.0, &[1.0]); 3],
            &[[0.6, 0.25, 0.95, 0.58]],
        ),
        ins(
            "Escena y reacción",
            vec![f(2.0, &[1.0]), f(1.0, &[1.0, 1.0])],
            &[[0.04, 0.48, 0.38, 0.72]],
        ),
        ins(
            "Cuadrícula con centro",
            vec![f(1.0, &[1.0, 1.0]); 2],
            &[[0.3, 0.34, 0.7, 0.66]],
        ),
        // ── Tiras, yonkoma y webtoon
        p(ti, "Yonkoma (4 viñetas)", vec![f(1.0, &[1.0]); 4], 0.0),
        p(ti, "Yonkoma doble", vec![f(1.0, &[1.0, 1.0]); 4], 0.0),
        p(ti, "Tira de 2 viñetas", vec![f(1.0, &[1.0, 1.0])], 0.0),
        p(ti, "Tira de 3 viñetas", vec![f(1.0, &[1.0, 1.0, 1.0])], 0.0),
        p(
            ti,
            "Tira de 4 viñetas",
            vec![f(1.0, &[1.0, 1.0, 1.0, 1.0])],
            0.0,
        ),
        p(ti, "Tira con remate", vec![f(1.0, &[1.0, 1.0, 1.6])], 0.0),
        p(
            ti,
            "Tira de dos pisos",
            vec![f(1.0, &[1.0, 1.0, 1.0]); 2],
            0.0,
        ),
        p(
            ti,
            "Webtoon: ritmo",
            vec![
                f(1.0, &[1.0]),
                f(0.45, &[1.0]),
                f(1.3, &[1.0]),
                f(0.6, &[1.0, 1.0]),
            ],
            0.0,
        ),
        p(
            ti,
            "Webtoon: momento",
            vec![f(0.5, &[1.0]), f(2.0, &[1.0]), f(0.5, &[1.0])],
            0.0,
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cobertura(r: &Resultado, area: IRect) -> f32 {
        let mut tinta = 0u64;
        for y in area.y0..area.y1 {
            for x in area.x0..area.x1 {
                let c = crate::TileCoord::of_pixel(x, y);
                if let Some(Some(t)) = r.get(&c) {
                    let (ox, oy) = c.origin();
                    tinta += t.get(x - ox, y - oy)[3] as u64;
                }
            }
        }
        tinta as f32 / 255.0 / (area.width() * area.height()) as f32
    }

    #[test]
    fn la_densidad_de_la_trama_se_respeta() {
        let area = IRect::new(0, 0, 256, 256);
        for tipo in [TipoTrama::Puntos, TipoTrama::Lineas, TipoTrama::Arena] {
            for d in [0.2, 0.5, 0.8] {
                let t = Trama {
                    tipo,
                    lpi: 60.0,
                    angulo: 45.0,
                    densidad: d,
                    color: Color::BLACK,
                };
                let r = trama(&t, 600.0, area, None);
                let c = cobertura(&r, area);
                assert!((c - d).abs() < 0.12, "{tipo:?} {d}: {c}");
            }
        }
    }

    #[test]
    fn la_concentracion_deja_libre_el_centro() {
        let area = IRect::new(0, 0, 400, 300);
        let c = Concentracion {
            centro: (200.0, 150.0),
            radio: (60.0, 40.0),
            cantidad: 120,
            grosor: 8.0,
            irregular: 0.5,
            semilla: 3,
            color: Color::BLACK,
        };
        let r = concentracion(&c, area, None);
        assert_eq!(cobertura(&r, IRect::new(180, 140, 220, 160)), 0.0);
        let borde = cobertura(&r, IRect::new(0, 0, 400, 20));
        assert!(borde > 0.15, "{borde}");
    }

    #[test]
    fn las_lineas_de_velocidad_pintan() {
        let area = IRect::new(0, 0, 300, 200);
        let c = Velocidad {
            angulo: 0.0,
            cantidad: 200,
            grosor: 4.0,
            largo: 0.5,
            dos_puntas: true,
            semilla: 1,
            color: Color::BLACK,
        };
        let k = cobertura(&velocidad(&c, area, None), area);
        assert!(k > 0.05 && k < 0.9, "{k}");
    }

    #[test]
    fn las_vinetas_tienen_borde_y_calle() {
        let marco = IRect::new(20, 20, 380, 580);
        let v = Vinetas {
            marco,
            filas: vec![Fila::new(1.0, &[1.0, 1.0]), Fila::new(1.0, &[1.0])],
            hueco_filas: 20.0,
            hueco_columnas: 10.0,
            grosor: 4.0,
            inclinacion: 0.0,
            rellenar_fuera: true,
            color: Color::BLACK,
            insertos: Vec::new(),
        };
        assert_eq!(v.poligonos().len(), 3);
        let r = vinetas(&v, IRect::new(0, 0, 400, 600), None);
        let px = |x: i32, y: i32| {
            let c = crate::TileCoord::of_pixel(x, y);
            let (ox, oy) = c.origin();
            r.get(&c)
                .and_then(|t| t.as_ref())
                .map_or([0; 4], |t| t.get(x - ox, y - oy))
        };
        // Margen blanco, borde negro, interior vacío.
        assert_eq!(px(5, 5), [255, 255, 255, 255]);
        assert_eq!(px(22, 100), [0, 0, 0, 255]);
        assert_eq!(px(100, 100)[3], 0);
        // La calle entre filas es blanca.
        let medio = 20 + (560 - 20) / 2;
        assert_eq!(px(200, medio), [255, 255, 255, 255]);
    }

    fn area(q: &[(f32, f32); 4]) -> f32 {
        let mut a = 0.0;
        for i in 0..4 {
            let (p, r) = (q[i], q[(i + 1) % 4]);
            a += p.0 * r.1 - r.0 * p.1;
        }
        a / 2.0
    }

    #[test]
    fn todas_las_plantillas_dan_vinetas_validas() {
        let marco = IRect::new(100, 100, 1900, 2700);
        let lista = distribuciones();
        assert!(lista.len() >= 45, "{}", lista.len());
        for pl in &lista {
            assert!(GRUPOS_PLANTILLAS.contains(&pl.grupo), "{}", pl.nombre);
            let v = Vinetas {
                marco,
                filas: pl.filas.clone(),
                hueco_filas: 40.0,
                hueco_columnas: 20.0,
                grosor: 6.0,
                inclinacion: pl.inclinacion * marco.width() as f32,
                rellenar_fuera: true,
                color: Color::BLACK,
                insertos: pl.insertos.clone(),
            };
            let pols = v.poligonos();
            let esperadas: usize = pl
                .filas
                .iter()
                .map(|f| {
                    (0..f.columnas.len())
                        .map(|c| {
                            f.pisos
                                .iter()
                                .find(|(k, _)| *k == c)
                                .map_or(1, |(_, a)| a.len().max(1))
                        })
                        .sum::<usize>()
                })
                .sum();
            assert_eq!(pols.len(), esperadas, "{}", pl.nombre);
            for q in &pols {
                // Orden horario (área positiva con y hacia abajo) y de buen tamaño.
                assert!(area(q) > 5000.0, "{}: {q:?}", pl.nombre);
                for &(x, y) in q {
                    assert!(
                        (99.9..=1900.1).contains(&x) && (99.9..=2700.1).contains(&y),
                        "{}: {q:?}",
                        pl.nombre
                    );
                }
            }
            // Los centros no caen dentro de otra viñeta (no se solapan).
            for (i, a) in pols.iter().enumerate() {
                let c = (
                    a.iter().map(|p| p.0).sum::<f32>() / 4.0,
                    a.iter().map(|p| p.1).sum::<f32>() / 4.0,
                );
                assert!(dentro(a, c.0, c.1) > 0.0, "{}", pl.nombre);
                for (j, b) in pols.iter().enumerate() {
                    if i != j {
                        assert!(
                            dentro(b, c.0, c.1) < 0.0,
                            "{} se solapan {i} y {j}",
                            pl.nombre
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn la_vineta_insertada_tapa_lo_de_debajo() {
        let marco = IRect::new(0, 0, 400, 400);
        let v = Vinetas {
            marco,
            filas: vec![Fila::new(1.0, &[1.0, 1.0])],
            hueco_filas: 10.0,
            hueco_columnas: 10.0,
            grosor: 3.0,
            inclinacion: 0.0,
            rellenar_fuera: true,
            color: Color::BLACK,
            insertos: vec![[0.25, 0.25, 0.75, 0.75]],
        };
        let r = vinetas(&v, IRect::new(0, 0, 400, 400), None);
        let px = |x: i32, y: i32| {
            let c = crate::TileCoord::of_pixel(x, y);
            let (ox, oy) = c.origin();
            r.get(&c)
                .and_then(|t| t.as_ref())
                .map_or([0; 4], |t| t.get(x - ox, y - oy))
        };
        // La calle central entre columnas queda tapada dentro del inserto...
        assert_eq!(px(200, 200)[3], 0);
        // ...pero se ve fuera de él.
        assert_eq!(px(200, 50), [255, 255, 255, 255]);
        // Borde del inserto y su calle blanca alrededor.
        assert_eq!(px(101, 200), [0, 0, 0, 255]);
        assert_eq!(px(95, 200), [255, 255, 255, 255]);
    }
}
