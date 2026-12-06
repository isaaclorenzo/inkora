//! Globos de diálogo: la forma alrededor del texto y su cola.
//!
//! El globo se calcula a partir de la caja del texto, así que crece solo
//! mientras se escribe. Se dibuja como la unión de varias figuras (el
//! cuerpo, la cola, las burbujas del pensamiento): primero el borde de cada
//! una y encima el relleno de todas, de modo que donde se tocan no queda
//! línea y el contorno es el de la unión.

use inkora_core::{FormaGlobo, Globo, Texto};

use crate::dibujo::Lienzo;

/// Geometría de un globo en coordenadas del documento.
#[derive(Clone, Debug)]
pub struct GeometriaGlobo {
    /// Contorno del cuerpo.
    pub cuerpo: Vec<(f32, f32)>,
    /// Otras figuras: la cola o las burbujas del pensamiento.
    pub extras: Vec<Vec<(f32, f32)>>,
    /// Punta de la cola (para el tirador).
    pub punta: Option<(f32, f32)>,
    /// Caja de todo el globo: x0, y0, x1, y1.
    pub caja: [f32; 4],
    pub discontinuo: bool,
}

impl GeometriaGlobo {
    /// El punto cae dentro del cuerpo del globo.
    pub fn contiene(&self, p: (f32, f32)) -> bool {
        dentro(&self.cuerpo, p)
    }
}

fn dentro(poli: &[(f32, f32)], p: (f32, f32)) -> bool {
    let mut d = false;
    let n = poli.len();
    for i in 0..n {
        let (a, b) = (poli[i], poli[(i + 1) % n]);
        if (a.1 > p.1) != (b.1 > p.1) {
            let x = a.0 + (p.1 - a.1) / (b.1 - a.1) * (b.0 - a.0);
            if p.0 < x {
                d = !d;
            }
        }
    }
    d
}

/// Número pseudoaleatorio estable en 0..1 (los picos del grito no bailan
/// mientras se escribe).
fn azar(i: u32) -> f32 {
    let mut x = i.wrapping_mul(0x9E37_79B9) ^ 0x85EB_CA6B;
    x ^= x >> 15;
    x = x.wrapping_mul(0x2C1B_3C6D);
    x ^= x >> 12;
    (x & 0xFFFF) as f32 / 65535.0
}

fn elipse(
    c: (f32, f32),
    rx: f32,
    ry: f32,
    n: usize,
    radio: impl Fn(usize) -> f32,
) -> Vec<(f32, f32)> {
    (0..n)
        .map(|i| {
            let a = i as f32 / n as f32 * std::f32::consts::TAU;
            let k = radio(i);
            (c.0 + rx * k * a.cos(), c.1 + ry * k * a.sin())
        })
        .collect()
}

fn perimetro_elipse(rx: f32, ry: f32) -> f32 {
    // Aproximación de Ramanujan.
    let h = ((rx - ry) / (rx + ry).max(1e-3)).powi(2);
    std::f32::consts::PI * (rx + ry) * (1.0 + 3.0 * h / (10.0 + (4.0 - 3.0 * h).sqrt()))
}

fn rectangulo(c: (f32, f32), hw: f32, hh: f32, radio: f32) -> Vec<(f32, f32)> {
    let r = radio.min(hw).min(hh).max(0.0);
    let mut v = Vec::new();
    let pasos = ((r * 0.5) as usize).clamp(1, 24);
    // Esquinas en el sentido de las agujas del reloj (y hacia abajo).
    let esquinas = [
        (c.0 + hw - r, c.1 + hh - r, 0.0f32),
        (c.0 - hw + r, c.1 + hh - r, 90.0),
        (c.0 - hw + r, c.1 - hh + r, 180.0),
        (c.0 + hw - r, c.1 - hh + r, 270.0),
    ];
    for (x, y, a0) in esquinas {
        for k in 0..=pasos {
            let a = (a0 + 90.0 * k as f32 / pasos as f32).to_radians();
            v.push((x + r * a.cos(), y + r * a.sin()));
        }
    }
    v
}

/// Punto del borde de la elipse en la dirección `d` desde el centro.
fn borde_elipse(c: (f32, f32), rx: f32, ry: f32, d: (f32, f32)) -> (f32, f32) {
    let k = 1.0 / ((d.0 / rx).powi(2) + (d.1 / ry).powi(2)).sqrt().max(1e-6);
    (c.0 + d.0 * k, c.1 + d.1 * k)
}

/// Calcula el globo de `t` alrededor de la caja del texto ya maquetado.
pub fn geometria(t: &Texto, caja: [f32; 4]) -> Option<GeometriaGlobo> {
    let g: &Globo = t.globo.as_ref()?;
    let tam = t.tam.max(1.0);
    let [x0, y0, x1, y1] = caja;
    let c = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
    let pad = g.holgura.max(0.0) * tam;
    let hw = ((x1 - x0) / 2.0).max(tam) + pad;
    let hh = ((y1 - y0) / 2.0).max(tam * 0.5) + pad;
    let sq2 = std::f32::consts::SQRT_2;
    let rx = hw * sq2;
    let ry = (hh * sq2).max(rx * 0.4);
    let per = perimetro_elipse(rx, ry);
    let n = ((per / 3.0) as usize).clamp(48, 1440);
    let cuerpo = match g.forma {
        FormaGlobo::Ovalado | FormaGlobo::Susurro => elipse(c, rx, ry, n, |_| 1.0),
        FormaGlobo::Redondeado => rectangulo(c, hw, hh, hw.min(hh) * 0.7),
        FormaGlobo::Cartela => rectangulo(c, hw, hh, tam * 0.08),
        FormaGlobo::Grito => {
            let picos = ((per / (tam * 0.85)) as usize).clamp(12, 90) * 2;
            elipse(c, rx * 0.92, ry * 0.92, picos, |i| {
                if i % 2 == 0 {
                    1.08 + 0.22 * azar(i as u32)
                } else {
                    0.9
                }
            })
        }
        FormaGlobo::Electrico => {
            let dientes = ((per / (tam * 0.45)) as usize).clamp(16, 200) * 2;
            elipse(c, rx, ry, dientes, |i| if i % 2 == 0 { 1.03 } else { 0.95 })
        }
        FormaGlobo::Nube => {
            let rxn = rx * 0.94;
            let ryn = ry * 0.94;
            let bultos = ((perimetro_elipse(rxn, ryn) / (tam * 1.5)) as usize).clamp(7, 48);
            let base = elipse(c, rxn, ryn, bultos, |_| 1.0);
            let mut v = Vec::new();
            for i in 0..bultos {
                let (a, b) = (base[i], base[(i + 1) % bultos]);
                let (dx, dy) = (b.0 - a.0, b.1 - a.1);
                let l = (dx * dx + dy * dy).sqrt().max(1e-3);
                // Normal hacia fuera (el contorno va en el sentido del reloj).
                let nrm = (dy / l, -dx / l);
                let alto = l * (0.34 + 0.12 * azar(i as u32 + 7));
                let pasos = 12;
                for k in 0..pasos {
                    let s = k as f32 / pasos as f32;
                    let h = (s * std::f32::consts::PI).sin() * alto;
                    v.push((a.0 + dx * s + nrm.0 * h, a.1 + dy * s + nrm.1 * h));
                }
            }
            v
        }
    };
    let mut extras = Vec::new();
    let mut punta = None;
    if let Some((ox, oy)) = g.cola {
        let p = (t.x + ox, t.y + oy);
        let d = (p.0 - c.0, p.1 - c.1);
        let largo = (d.0 * d.0 + d.1 * d.1).sqrt();
        punta = Some(p);
        let borde = borde_elipse(c, rx, ry, d);
        let fuera = (borde.0 - c.0).hypot(borde.1 - c.1);
        if largo > fuera * 1.02 {
            let u = (d.0 / largo, d.1 / largo);
            let perp = (-u.1, u.0);
            let ancho = (rx.min(ry) * 0.5).min(tam * 1.6).max(tam * 0.35);
            match g.forma {
                FormaGlobo::Nube => {
                    // Burbujas cada vez más pequeñas hasta la punta.
                    let r0 = (rx.min(ry) * 0.2).min(tam * 0.7);
                    let tramo = largo - fuera;
                    let mut pos = fuera + r0 * 0.6;
                    let mut r = r0;
                    while pos < largo && r > 1.5 {
                        let q = (c.0 + u.0 * (pos + r), c.1 + u.1 * (pos + r));
                        let nb = ((r * 0.8) as usize).clamp(12, 64);
                        extras.push(elipse(q, r, r * 0.8, nb, |_| 1.0));
                        pos += r * 2.0 + tramo * 0.08;
                        r *= 0.62;
                    }
                }
                FormaGlobo::Electrico => {
                    let base = (c.0 + u.0 * fuera * 0.75, c.1 + u.1 * fuera * 0.75);
                    let (mut izq, mut der) = (Vec::new(), Vec::new());
                    let tramos = 7;
                    for k in 0..=tramos {
                        let s = k as f32 / tramos as f32;
                        let zig = match k {
                            0 | 1 => 0.0,
                            k if k % 2 == 0 => 1.0,
                            _ => -1.0,
                        } * ancho
                            * 0.45
                            * (1.0 - s);
                        let q = (
                            base.0 + (p.0 - base.0) * s + perp.0 * zig,
                            base.1 + (p.1 - base.1) * s + perp.1 * zig,
                        );
                        let a = ancho * 0.5 * (1.0 - s);
                        izq.push((q.0 + perp.0 * a, q.1 + perp.1 * a));
                        der.push((q.0 - perp.0 * a, q.1 - perp.1 * a));
                    }
                    der.reverse();
                    izq.extend(der);
                    extras.push(izq);
                }
                _ => {
                    // Cola curva: la base se mete en el globo para fundirse.
                    let base = (c.0 + u.0 * fuera * 0.6, c.1 + u.1 * fuera * 0.6);
                    let curva = if g.forma == FormaGlobo::Grito {
                        0.0
                    } else {
                        0.18
                    };
                    let lado = |signo: f32| {
                        let b = (
                            base.0 + perp.0 * ancho * 0.5 * signo,
                            base.1 + perp.1 * ancho * 0.5 * signo,
                        );
                        let m = (
                            (b.0 + p.0) / 2.0 + perp.0 * largo * curva,
                            (b.1 + p.1) / 2.0 + perp.1 * largo * curva,
                        );
                        (0..=16)
                            .map(|k| {
                                let s = k as f32 / 16.0;
                                let (a, bb, cc) = ((1.0 - s).powi(2), 2.0 * s * (1.0 - s), s * s);
                                (a * b.0 + bb * m.0 + cc * p.0, a * b.1 + bb * m.1 + cc * p.1)
                            })
                            .collect::<Vec<_>>()
                    };
                    let mut v = lado(1.0);
                    let mut otro = lado(-1.0);
                    otro.reverse();
                    v.extend(otro.into_iter().skip(1));
                    extras.push(v);
                }
            }
        }
    }
    let mut cj = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
    for &(x, y) in cuerpo.iter().chain(extras.iter().flatten()) {
        cj = [cj[0].min(x), cj[1].min(y), cj[2].max(x), cj[3].max(y)];
    }
    Some(GeometriaGlobo {
        cuerpo,
        extras,
        punta,
        caja: cj,
        discontinuo: g.forma == FormaGlobo::Susurro,
    })
}

/// Cobertura en coma flotante colocada en el documento.
struct Mapa {
    v: Vec<f32>,
    x0: i32,
    y0: i32,
    w: usize,
    h: usize,
}

/// Relleno (cobertura) de un polígono, con 4 subfilas por píxel.
fn rellenar(poli: &[(f32, f32)], m: &mut Mapa) {
    let (x0, y0, w, h) = (m.x0, m.y0, m.w, m.h);
    let l = &mut m.v;
    const SUB: usize = 4;
    let n = poli.len();
    let mut cortes: Vec<f32> = Vec::new();
    for fila in 0..h {
        for s in 0..SUB {
            let y = y0 as f32 + fila as f32 + (s as f32 + 0.5) / SUB as f32;
            cortes.clear();
            for i in 0..n {
                let (a, b) = (poli[i], poli[(i + 1) % n]);
                if (a.1 > y) != (b.1 > y) {
                    cortes.push(a.0 + (y - a.1) / (b.1 - a.1) * (b.0 - a.0));
                }
            }
            cortes.sort_by(|a, b| a.total_cmp(b));
            let base = fila * w;
            for par in cortes.as_chunks::<2>().0 {
                let xa = (par[0] - x0 as f32).clamp(0.0, w as f32);
                let xb = (par[1] - x0 as f32).clamp(0.0, w as f32);
                if xb <= xa {
                    continue;
                }
                let (ia, ib) = (xa.floor() as usize, xb.floor() as usize);
                let peso = 1.0 / SUB as f32;
                if ia == ib {
                    l[base + ia.min(w - 1)] += (xb - xa) * peso;
                    continue;
                }
                l[base + ia] += (ia as f32 + 1.0 - xa) * peso;
                for v in &mut l[base + ia + 1..base + ib] {
                    *v += peso;
                }
                if ib < w {
                    l[base + ib] += (xb - ib as f32) * peso;
                }
            }
        }
    }
}

/// Trazo redondeado de un segmento (cobertura máxima).
fn segmento(a: (f32, f32), b: (f32, f32), r: f32, m: &mut Mapa) {
    let (x0, y0, w, h) = (m.x0, m.y0, m.w, m.h);
    let l = &mut m.v;
    let (bx0, by0) = (a.0.min(b.0) - r - 1.0, a.1.min(b.1) - r - 1.0);
    let (bx1, by1) = (a.0.max(b.0) + r + 1.0, a.1.max(b.1) + r + 1.0);
    let xa = ((bx0.floor() as i32 - x0).max(0)) as usize;
    let ya = ((by0.floor() as i32 - y0).max(0)) as usize;
    let xb = ((bx1.ceil() as i32 - x0).max(0) as usize).min(w);
    let yb = ((by1.ceil() as i32 - y0).max(0) as usize).min(h);
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let l2 = (dx * dx + dy * dy).max(1e-9);
    for y in ya..yb {
        let py = y0 as f32 + y as f32 + 0.5;
        for x in xa..xb {
            let px = x0 as f32 + x as f32 + 0.5;
            let s = (((px - a.0) * dx + (py - a.1) * dy) / l2).clamp(0.0, 1.0);
            let (qx, qy) = (a.0 + dx * s - px, a.1 + dy * s - py);
            let d = (qx * qx + qy * qy).sqrt();
            let c = (r + 0.5 - d).clamp(0.0, 1.0);
            let v = &mut l[y * w + x];
            if c > *v {
                *v = c;
            }
        }
    }
}

/// Borde de un polígono cerrado; discontinuo si `rayas` (largo de raya y hueco).
fn bordear(poli: &[(f32, f32)], r: f32, rayas: Option<(f32, f32)>, m: &mut Mapa) {
    let n = poli.len();
    let mut andado = 0.0f32;
    for i in 0..n {
        let (a, b) = (poli[i], poli[(i + 1) % n]);
        let largo = (b.0 - a.0).hypot(b.1 - a.1);
        match rayas {
            None => segmento(a, b, r, m),
            Some((raya, hueco)) => {
                // Se trocea el segmento según el patrón de rayas.
                let ciclo = raya + hueco;
                let mut s = 0.0;
                while s < largo {
                    let fase = (andado + s) % ciclo;
                    let (pinta, resto) = if fase < raya {
                        (true, raya - fase)
                    } else {
                        (false, ciclo - fase)
                    };
                    let e = (s + resto).min(largo);
                    if pinta {
                        let p =
                            |t: f32| (a.0 + (b.0 - a.0) * t / largo, a.1 + (b.1 - a.1) * t / largo);
                        segmento(p(s), p(e), r, m);
                    }
                    s = e + 1e-3;
                }
            }
        }
        andado += largo;
    }
}

/// Coberturas del relleno y del borde visible del globo.
pub(crate) fn coberturas(
    geo: &GeometriaGlobo,
    grosor: f32,
    lado_max: i64,
) -> Option<(Lienzo, Lienzo)> {
    let m = grosor.max(0.0) + 3.0;
    let [cx0, cy0, cx1, cy1] = geo.caja;
    if !(cx0.is_finite() && cy0.is_finite() && cx1.is_finite() && cy1.is_finite()) {
        return None;
    }
    let x0 = (cx0 - m).floor() as i32;
    let y0 = (cy0 - m).floor() as i32;
    let w = ((cx1 + m).ceil() as i64 - x0 as i64).clamp(1, lado_max) as usize;
    let h = ((cy1 + m).ceil() as i64 - y0 as i64).clamp(1, lado_max) as usize;
    let mapa = || Mapa {
        v: vec![0.0f32; w * h],
        x0,
        y0,
        w,
        h,
    };
    let mut relleno = vec![0.0f32; w * h];
    let mut tmp = mapa();
    for poli in std::iter::once(&geo.cuerpo).chain(&geo.extras) {
        tmp.v.iter_mut().for_each(|v| *v = 0.0);
        rellenar(poli, &mut tmp);
        for (r, t) in relleno.iter_mut().zip(&tmp.v) {
            *r = r.max(t.min(1.0));
        }
    }
    let mut borde = mapa();
    if grosor > 0.0 {
        let rayas = geo
            .discontinuo
            .then_some((grosor * 4.0 + 6.0, grosor * 2.5 + 5.0));
        for poli in std::iter::once(&geo.cuerpo).chain(&geo.extras) {
            bordear(poli, grosor, rayas, &mut borde);
        }
    }
    let mut borde = borde.v;
    let a_u8 = |v: &[f32]| {
        v.iter()
            .map(|&x| (x.clamp(0.0, 1.0) * 255.0 + 0.5) as u8)
            .collect()
    };
    // El borde solo se ve por fuera de la unión.
    for (b, r) in borde.iter_mut().zip(&relleno) {
        *b *= 1.0 - r;
    }
    let lienzo = |alfa| Lienzo { x0, y0, w, h, alfa };
    Some((lienzo(a_u8(&relleno)), lienzo(a_u8(&borde))))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn texto(forma: FormaGlobo) -> Texto {
        Texto {
            contenido: "Hola".into(),
            x: 100.0,
            y: 100.0,
            globo: Some(Globo {
                forma,
                cola: Some((-50.0, 300.0)),
                ..Default::default()
            }),
            ..Default::default()
        }
    }

    #[test]
    fn todas_las_formas_rodean_el_texto() {
        let caja = [100.0, 100.0, 300.0, 160.0];
        for forma in FormaGlobo::TODAS {
            let t = texto(forma);
            let g = geometria(&t, caja).unwrap();
            assert!(g.contiene((200.0, 130.0)), "{forma:?}");
            for esquina in [(100.0, 100.0), (300.0, 160.0)] {
                assert!(g.contiene(esquina), "{forma:?} {esquina:?}");
            }
            assert!(!g.contiene((200.0, -400.0)));
            assert_eq!(g.punta, Some((50.0, 400.0)));
            assert!(!g.extras.is_empty(), "{forma:?} sin cola");
            let (r, b) = coberturas(&g, 4.0, 16384).unwrap();
            assert_eq!((r.w, r.h), (b.w, b.h));
            // Centro relleno, sin borde dentro.
            let i = ((130 - r.y0) as usize) * r.w + (200 - r.x0) as usize;
            assert_eq!(r.alfa[i], 255);
            assert_eq!(b.alfa[i], 0);
            assert!(b.alfa.contains(&255), "{forma:?} sin borde");
        }
    }

    #[test]
    fn sin_globo_no_hay_geometria() {
        let t = Texto::default();
        assert!(geometria(&t, [0.0, 0.0, 10.0, 10.0]).is_none());
    }
}
