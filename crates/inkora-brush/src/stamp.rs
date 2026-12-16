//! Cobertura de una estampación píxel a píxel: forma de la punta (redonda
//! o imagen), ángulo, redondez, antialias, grano del papel y bordes húmedos.

use inkora_core::IRect;

use crate::engine::Dab;
use crate::settings::{BrushSettings, ModoTextura};
use crate::tip::{Punta, Textura};

/// Lo que no cambia en todo el trazo.
pub struct Forma<'a> {
    pub punta: Option<&'a Punta>,
    pub textura: Option<&'a Textura>,
    pub aa: bool,
    pub tex_escala: f32,
    pub tex_fuerza: f32,
    pub tex_invertir: bool,
    pub tex_modo: ModoTextura,
    pub bordes_humedos: f32,
}

impl<'a> Forma<'a> {
    pub fn de(s: &BrushSettings, punta: Option<&'a Punta>, textura: Option<&'a Textura>) -> Self {
        Self {
            punta,
            textura: textura.filter(|_| s.textura_fuerza > 0.0),
            aa: s.antialias,
            tex_escala: s.textura_escala,
            tex_fuerza: s.textura_fuerza.clamp(0.0, 1.0),
            tex_invertir: s.textura_invertir,
            tex_modo: s.textura_modo,
            bordes_humedos: s.bordes_humedos.clamp(0.0, 1.0),
        }
    }

    /// Valor del grano en un píxel: 1 = deja pintar del todo.
    #[inline]
    pub fn grano(&self, x: i32, y: i32) -> f32 {
        match self.textura {
            None => 1.0,
            Some(t) => {
                let mut v = t.valor(x, y, self.tex_escala);
                if self.tex_invertir {
                    v = 1.0 - v;
                }
                match self.tex_modo {
                    ModoTextura::Multiplicar => 1.0 - self.tex_fuerza * (1.0 - v),
                    ModoTextura::Restar => {
                        let f = self.tex_fuerza;
                        let duro = ((v - 0.5 * f) / (1.0 - 0.5 * f).max(1e-3)).clamp(0.0, 1.0);
                        1.0 + (duro - 1.0) * f
                    }
                    // Se resuelve en `recorrer`, junto con la cobertura.
                    ModoTextura::Umbral => 1.0,
                }
            }
        }
    }

    /// Caja de píxeles que puede tocar la estampación.
    pub fn caja(&self, d: &Dab) -> IRect {
        let r = if self.aa && d.radius < 0.7 {
            0.7
        } else {
            d.radius.max(0.5)
        };
        IRect::around(d.x, d.y, r)
    }

    /// Llama a `f(x, y, cobertura, grano)` para cada píxel de `area` que
    /// cubre la estampación.
    #[inline]
    pub fn recorrer(&self, d: &Dab, area: IRect, mut f: impl FnMut(i32, i32, f32, f32)) {
        // Radios muy pequeños: se mantiene un mínimo visible y se compensa la opacidad por área.
        let (r, escala) = if self.aa && d.radius < 0.7 && self.punta.is_none() {
            (0.7, (d.radius / 0.7).powi(2))
        } else {
            (d.radius.max(0.5), 1.0)
        };
        let caja = IRect::around(d.x, d.y, r).intersect(&area);
        if caja.is_empty() {
            return;
        }
        let (s, c) = d.angle.sin_cos();
        let inv_red = 1.0 / d.roundness.clamp(0.02, 1.0);
        let dureza = d.hardness.clamp(0.0, 1.0);
        let interior = r * dureza;
        let banda = (r - interior).max(1e-3);
        let r2_ext = (r + 1.0) * (r + 1.0);
        let diam = r * 2.0;
        for py in caja.y0..caja.y1 {
            let dy = py as f32 + 0.5 - d.y;
            for px in caja.x0..caja.x1 {
                let dx = px as f32 + 0.5 - d.x;
                let dx = if d.reflejada { -dx } else { dx };
                let rx = dx * c + dy * s;
                let ry = (-dx * s + dy * c) * inv_red;
                let d2 = rx * rx + ry * ry;
                let mut m = match self.punta {
                    Some(p) => {
                        if d2 > r * r * 2.0 {
                            continue;
                        }
                        p.cobertura(d.frame as usize, rx / r, ry / r, diam)
                    }
                    None => {
                        if d2 > r2_ext {
                            continue;
                        }
                        if self.aa {
                            let dist = d2.sqrt();
                            let borde = (r - dist + 0.5).clamp(0.0, 1.0);
                            let caida = if dist <= interior {
                                1.0
                            } else {
                                let u = (1.0 - (dist - interior) / banda).clamp(0.0, 1.0);
                                u * u * (3.0 - 2.0 * u)
                            };
                            borde.min(caida) * escala
                        } else if d2 <= r * r {
                            1.0
                        } else {
                            0.0
                        }
                    }
                };
                if m <= 0.0 {
                    continue;
                }
                if self.bordes_humedos > 0.0 {
                    let t = (d2.sqrt() / r).min(1.0);
                    m *= 1.0 - self.bordes_humedos * 0.65 * (1.0 - t * t * t);
                }
                if self.tex_modo == ModoTextura::Umbral
                    && let Some(t) = self.textura
                {
                    // Trama: hay tinta donde la cobertura supera al valor
                    // de la textura; el borde se suaviza un poco.
                    let mut v = t.valor(px, py, self.tex_escala);
                    if self.tex_invertir {
                        v = 1.0 - v;
                    }
                    let u = m * self.tex_fuerza;
                    if u <= 0.0 {
                        continue;
                    }
                    let umbral = 1.0 - v;
                    let k = ((u - umbral) / 0.06 + 0.5).clamp(0.0, 1.0);
                    if k > 0.0 {
                        f(px, py, k, 1.0);
                    }
                    continue;
                }
                f(px, py, m, self.grano(px, py));
            }
        }
    }
}
