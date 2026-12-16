//! Puntas y texturas generadas por código: Inkora no lleva imágenes de
//! pinceles de terceros, así que no hay problemas de licencia y el
//! ejecutable apenas crece. Todo es determinista.

use crate::engine::Azar;
use crate::tip::{Gris, Punta, Textura};

/// Ruido de valor periódico (repite cada `periodo` celdas) en 0..1.
fn ruido(x: f32, y: f32, periodo: i32, semilla: u32) -> f32 {
    ruido_xy(x, y, periodo, periodo, semilla)
}

/// Como [`ruido`], con un periodo distinto en cada eje.
fn ruido_xy(x: f32, y: f32, px: i32, py: i32, semilla: u32) -> f32 {
    let h = |ix: i32, iy: i32| -> f32 {
        let ix = ix.rem_euclid(px);
        let iy = iy.rem_euclid(py);
        let mut v = (ix as u32).wrapping_mul(0x8DA6_B343)
            ^ (iy as u32).wrapping_mul(0xD816_3841)
            ^ semilla.wrapping_mul(0xCB1A_B31F);
        v ^= v >> 13;
        v = v.wrapping_mul(0x5bd1_e995);
        v ^= v >> 15;
        (v & 0xFFFF) as f32 / 65535.0
    };
    let (x0, y0) = (x.floor(), y.floor());
    let (tx, ty) = (x - x0, y - y0);
    let (sx, sy) = (tx * tx * (3.0 - 2.0 * tx), ty * ty * (3.0 - 2.0 * ty));
    let (ix, iy) = (x0 as i32, y0 as i32);
    let a = h(ix, iy) + (h(ix + 1, iy) - h(ix, iy)) * sx;
    let b = h(ix, iy + 1) + (h(ix + 1, iy + 1) - h(ix, iy + 1)) * sx;
    a + (b - a) * sy
}

/// Ruido fractal periódico en una imagen de `lado` píxeles.
fn fbm(x: f32, y: f32, lado: usize, base: i32, octavas: u32, semilla: u32) -> f32 {
    let mut s = 0.0;
    let mut amp = 0.5;
    let mut total = 0.0;
    let mut periodo = base;
    for o in 0..octavas {
        let f = periodo as f32 / lado as f32;
        s += ruido(x * f, y * f, periodo, semilla + o) * amp;
        total += amp;
        amp *= 0.5;
        periodo *= 2;
    }
    s / total
}

/// Ruido fractal estirado: `base_x` y `base_y` celdas por imagen en cada eje.
/// Para vetas: escalar las coordenadas de [`fbm`] rompería la repetición
/// y la textura dejaría costuras en el lienzo.
fn fbm_xy(
    x: f32,
    y: f32,
    lado: usize,
    base_x: i32,
    base_y: i32,
    octavas: u32,
    semilla: u32,
) -> f32 {
    let mut s = 0.0;
    let mut amp = 0.5;
    let mut total = 0.0;
    let (mut px, mut py) = (base_x, base_y);
    for o in 0..octavas {
        let (fx, fy) = (px as f32 / lado as f32, py as f32 / lado as f32);
        s += ruido_xy(x * fx, y * fy, px, py, semilla + o) * amp;
        total += amp;
        amp *= 0.5;
        px *= 2;
        py *= 2;
    }
    s / total
}

fn imagen(lado: usize, f: impl Fn(f32, f32) -> f32) -> Gris {
    let mut px = vec![0u8; lado * lado];
    for y in 0..lado {
        for x in 0..lado {
            // Coordenadas −1..1 con el centro del píxel.
            let u = (x as f32 + 0.5) / lado as f32 * 2.0 - 1.0;
            let v = (y as f32 + 0.5) / lado as f32 * 2.0 - 1.0;
            px[y * lado + x] = (f(u, v).clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
        }
    }
    Gris::new(lado, lado, px)
}

fn suave(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn disco(u: f32, v: f32, dureza: f32) -> f32 {
    let d = (u * u + v * v).sqrt();
    1.0 - suave(dureza, 1.0, d)
}

/// Pinta puntos (x, y, radio, intensidad) en −1..1 sobre una imagen.
fn puntos(lado: usize, pts: &[(f32, f32, f32, f32)], dureza: f32) -> Gris {
    let mut acc = vec![0f32; lado * lado];
    for &(cx, cy, r, k) in pts {
        let px = |v: f32| (v + 1.0) / 2.0 * lado as f32;
        let (x0, x1) = (
            (px(cx - r) as isize - 1).max(0),
            (px(cx + r) as isize + 2).min(lado as isize),
        );
        let (y0, y1) = (
            (px(cy - r) as isize - 1).max(0),
            (px(cy + r) as isize + 2).min(lado as isize),
        );
        for y in y0..y1 {
            for x in x0..x1 {
                let u = (x as f32 + 0.5) / lado as f32 * 2.0 - 1.0;
                let v = (y as f32 + 0.5) / lado as f32 * 2.0 - 1.0;
                let d = (((u - cx).powi(2) + (v - cy).powi(2)).sqrt() / r.max(1e-4)).min(2.0);
                let m = 1.0 - suave(dureza, 1.0, d);
                let a = &mut acc[y as usize * lado + x as usize];
                *a = (*a + m * k).min(1.0);
            }
        }
    }
    Gris::new(
        lado,
        lado,
        acc.iter().map(|v| (v * 255.0 + 0.5) as u8).collect(),
    )
}

/// Polígono relleno en −1..1 (regla par-impar) con 4×4 muestras.
fn poligono(lado: usize, pol: &[(f32, f32)]) -> Gris {
    let dentro = |x: f32, y: f32| {
        let mut c = false;
        let n = pol.len();
        for i in 0..n {
            let (ax, ay) = pol[i];
            let (bx, by) = pol[(i + 1) % n];
            if (ay > y) != (by > y) && x < ax + (y - ay) / (by - ay) * (bx - ax) {
                c = !c;
            }
        }
        c
    };
    let mut px = vec![0u8; lado * lado];
    for y in 0..lado {
        for x in 0..lado {
            let mut n = 0;
            for sy in 0..4 {
                for sx in 0..4 {
                    let u = (x as f32 + (sx as f32 + 0.5) / 4.0) / lado as f32 * 2.0 - 1.0;
                    let v = (y as f32 + (sy as f32 + 0.5) / 4.0) / lado as f32 * 2.0 - 1.0;
                    if dentro(u, v) {
                        n += 1;
                    }
                }
            }
            px[y * lado + x] = (n * 255 / 16) as u8;
        }
    }
    Gris::new(lado, lado, px)
}

fn estrella(puntas: usize, interior: f32, giro: f32) -> Vec<(f32, f32)> {
    (0..puntas * 2)
        .map(|i| {
            let r = if i % 2 == 0 { 0.95 } else { interior };
            let a = giro + i as f32 * std::f32::consts::PI / puntas as f32
                - std::f32::consts::FRAC_PI_2;
            (a.cos() * r, a.sin() * r)
        })
        .collect()
}

/// Todas las puntas generadas: (identificador, nombre visible, punta).
pub fn puntas() -> Vec<(&'static str, Punta)> {
    let mut v: Vec<(&'static str, Punta)> = Vec::new();
    let mut az = Azar::new(7);
    let lado = 128;

    // Flores de shoujo: cinco y seis pétalos con el centro claro.
    let flor = |petalos: f32, giro: f32| {
        imagen(lado, move |u, w| {
            let r = (u * u + w * w).sqrt();
            let a = w.atan2(u) + giro;
            let borde = 0.5 + 0.45 * (a * petalos * 0.5).cos().abs().powf(0.6);
            let petalo = suave(borde, borde - 0.06, r);
            let centro = suave(0.2, 0.14, r);
            let linea =
                suave(0.03, 0.0, ((a * petalos * 0.5).sin() * r).abs()) * suave(0.2, 0.5, r);
            (petalo * (1.0 - centro * 0.55) - linea * 0.35).clamp(0.0, 1.0)
        })
    };
    v.push((
        "flor",
        Punta::new("Flor", vec![flor(5.0, 0.0), flor(6.0, 0.4), flor(5.0, 1.1)]),
    ));

    v.push((
        "grafito",
        Punta::new(
            "Grafito",
            vec![imagen(lado, |u, w| {
                let x = (u + 1.0) * 64.0;
                let y = (w + 1.0) * 64.0;
                let n = fbm(x, y, 128, 16, 3, 11);
                disco(u, w, 0.55) * (0.55 + 0.6 * n).min(1.0)
            })],
        ),
    ));
    v.push((
        "carboncillo",
        Punta::new(
            "Carboncillo",
            vec![imagen(lado, |u, w| {
                let x = (u + 1.0) * 64.0;
                let y = (w + 1.0) * 64.0;
                let n = fbm(x, y, 128, 8, 4, 23);
                let borde = disco(u * 1.05, w * 1.35, 0.2) * (0.6 + n * 0.8);
                suave(0.35, 0.75, borde * (0.5 + n))
            })],
        ),
    ));
    v.push((
        "tiza",
        Punta::new(
            "Tiza",
            vec![imagen(lado, |u, w| {
                let x = (u + 1.0) * 64.0;
                let y = (w + 1.0) * 64.0;
                let n = fbm(x, y, 128, 32, 2, 31);
                let d = (u * u + w * w).sqrt() + (fbm(x, y, 128, 4, 2, 5) - 0.5) * 0.4;
                if d > 0.92 { 0.0 } else { suave(0.3, 0.55, n) }
            })],
        ),
    ));
    // Cerdas: muchos puntos en una elipse, como un pincel de pelo.
    let cerdas: Vec<(f32, f32, f32, f32)> = (0..70)
        .map(|_| {
            let a = az.f() * std::f32::consts::TAU;
            let r = az.f().sqrt() * 0.85;
            (
                a.cos() * r,
                a.sin() * r * 0.8,
                0.05 + az.f() * 0.06,
                0.5 + az.f() * 0.5,
            )
        })
        .collect();
    v.push((
        "cerdas",
        Punta::new("Cerdas", vec![puntos(lado, &cerdas, 0.3)]),
    ));
    let planas: Vec<(f32, f32, f32, f32)> = (0..48)
        .map(|i| {
            let x = -0.9 + i as f32 / 47.0 * 1.8 + az.s() * 0.02;
            (x, az.s() * 0.12, 0.035 + az.f() * 0.035, 0.4 + az.f() * 0.6)
        })
        .collect();
    v.push((
        "cerdas-planas",
        Punta::new("Cerdas planas", vec![puntos(lado, &planas, 0.2)]),
    ));
    v.push((
        "abanico",
        Punta::new(
            "Abanico",
            vec![{
                let p: Vec<(f32, f32, f32, f32)> = (0..40)
                    .map(|i| {
                        let a = -2.4 + i as f32 / 39.0 * 1.7;
                        let r = 0.75 + az.f() * 0.2;
                        (
                            a.cos() * r,
                            a.sin() * r + 0.6,
                            0.03 + az.f() * 0.03,
                            0.6 + az.f() * 0.4,
                        )
                    })
                    .collect();
                puntos(lado, &p, 0.2)
            }],
        ),
    ));
    v.push((
        "esponja",
        Punta::new(
            "Esponja",
            vec![imagen(lado, |u, w| {
                let x = (u + 1.0) * 64.0;
                let y = (w + 1.0) * 64.0;
                let n = fbm(x, y, 128, 16, 3, 41);
                disco(u, w, 0.5) * suave(0.45, 0.6, n)
            })],
        ),
    ));
    let salpicadura: Vec<(f32, f32, f32, f32)> = (0..55)
        .map(|_| {
            let a = az.f() * std::f32::consts::TAU;
            let r = az.f().powf(0.7) * 0.85;
            let t = 0.015 + az.f().powi(3) * 0.12;
            (a.cos() * r, a.sin() * r, t, 1.0)
        })
        .collect();
    v.push((
        "salpicadura",
        Punta::new("Salpicadura", vec![puntos(lado, &salpicadura, 0.7)]),
    ));
    let punteado: Vec<(f32, f32, f32, f32)> = (0..30)
        .map(|_| {
            let a = az.f() * std::f32::consts::TAU;
            let r = az.f().sqrt() * 0.8;
            (a.cos() * r, a.sin() * r, 0.04, 1.0)
        })
        .collect();
    v.push((
        "punteado",
        Punta::new("Punteado", vec![puntos(lado, &punteado, 0.6)]),
    ));

    // Hojas: varias formas para que cada estampación sea distinta.
    let hoja = |ancho: f32, curva: f32| {
        imagen(lado, move |u, w| {
            let t = (w + 1.0) / 2.0; // 0 arriba, 1 abajo
            let mitad = (t * std::f32::consts::PI).sin().powf(0.8) * ancho;
            let x = u - curva * (t - 0.5).powi(2);
            let dentro = 1.0 - suave(mitad - 0.04, mitad + 0.02, x.abs());
            let nervio = 1.0 - 0.35 * (1.0 - suave(0.0, 0.03, x.abs()));
            dentro * nervio * if w > 0.92 { 0.0 } else { 1.0 }
        })
    };
    v.push((
        "hojas",
        Punta::new(
            "Hojas",
            vec![
                hoja(0.42, 0.3),
                hoja(0.32, -0.4),
                hoja(0.5, 0.1),
                hoja(0.28, 0.6),
            ],
        ),
    ));
    let hierba = |n: usize, semilla: u64| {
        let mut a = Azar::new(semilla);
        let hojas: Vec<(f32, f32, f32)> = (0..n)
            .map(|_| (a.s() * 0.6, a.s() * 0.5, 0.4 + a.f() * 0.55))
            .collect();
        imagen(lado, move |u, w| {
            let mut m: f32 = 0.0;
            for &(x0, inclin, alto) in &hojas {
                let t = (1.0 - w) / 2.0; // 0 abajo, 1 arriba
                if t > alto {
                    continue;
                }
                let cx = x0 + inclin * t * t;
                let ancho = 0.05 * (1.0 - t / alto);
                m = m.max(1.0 - suave(ancho * 0.6, ancho + 0.01, (u - cx).abs()));
            }
            m
        })
    };
    v.push((
        "hierba",
        Punta::new("Hierba", vec![hierba(9, 1), hierba(7, 2), hierba(11, 3)]),
    ));
    v.push((
        "estrella",
        Punta::new("Estrella", vec![poligono(lado, &estrella(5, 0.42, 0.0))]),
    ));
    v.push((
        "brillo",
        Punta::new(
            "Brillo",
            vec![imagen(lado, |u, w| {
                let cruz = (1.0 - suave(0.0, 0.08, u.abs())) * (1.0 - w.abs()).powi(2)
                    + (1.0 - suave(0.0, 0.08, w.abs())) * (1.0 - u.abs()).powi(2);
                let centro = (1.0 - (u * u + w * w).sqrt()).max(0.0).powi(3);
                (cruz + centro).min(1.0)
            })],
        ),
    ));
    v.push((
        "nube",
        Punta::new(
            "Nube",
            vec![imagen(lado, |u, w| {
                let x = (u + 1.0) * 64.0;
                let y = (w + 1.0) * 64.0;
                let n = fbm(x, y, 128, 4, 4, 53);
                disco(u, w, 0.0) * suave(0.25, 0.7, n + 0.25 * disco(u, w, 0.0))
            })],
        ),
    ));
    v.push((
        "acuarela",
        Punta::new(
            "Mancha de acuarela",
            vec![imagen(lado, |u, w| {
                let x = (u + 1.0) * 64.0;
                let y = (w + 1.0) * 64.0;
                let d = (u * u + w * w).sqrt() + (fbm(x, y, 128, 4, 3, 61) - 0.5) * 0.35;
                // Borde más cargado de pigmento.
                let dentro = 1.0 - suave(0.78, 0.86, d);
                let borde = suave(0.55, 0.84, d) * 0.45;
                dentro * (0.5 + borde + fbm(x, y, 128, 16, 2, 67) * 0.15)
            })],
        ),
    ));
    v.push((
        "pincel-seco",
        Punta::new(
            "Pincel seco",
            // Ancha a lo largo de `w` (de través al trazo, que avanza por `u`)
            // y con huecos que solo cambian en `w`: al arrastrarla, cada hueco
            // deja una raya continua, como las cerdas de un pincel casi seco.
            vec![imagen(lado, |u, w| {
                let y = (w + 1.0) * 64.0;
                let rayas = fbm(1.0, y * 3.0, 128, 16, 2, 71);
                disco(u * 1.6, w * 0.9, 0.6) * suave(0.48, 0.6, rayas)
            })],
        ),
    ));
    v.push((
        "gouache",
        Punta::new(
            "Gouache",
            vec![imagen(lado, |u, w| {
                let x = (u + 1.0) * 64.0;
                let y = (w + 1.0) * 64.0;
                let d = (u * u + w * w).sqrt() + (fbm(x, y, 128, 8, 3, 79) - 0.5) * 0.25;
                1.0 - suave(0.8, 0.9, d)
            })],
        ),
    ));
    v.push((
        "plano",
        Punta::new(
            "Plana",
            vec![imagen(lado, |u, w| {
                (1.0 - suave(0.85, 0.95, u.abs())) * (1.0 - suave(0.22, 0.3, w.abs()))
            })],
        ),
    ));
    v.push((
        "trama",
        Punta::new(
            "Trama de líneas",
            vec![imagen(lado, |u, w| {
                let l = ((u + w) * 9.0).rem_euclid(1.0);
                let raya = 1.0 - suave(0.08, 0.18, (l - 0.5).abs());
                raya * disco(u, w, 0.7)
            })],
        ),
    ));
    v.push((
        "pelo",
        Punta::new(
            "Pelaje",
            vec![{
                let mut a = Azar::new(91);
                let pelos: Vec<(f32, f32, f32)> = (0..26)
                    .map(|_| (a.s() * 0.7, a.s() * 0.3, 0.5 + a.f() * 0.45))
                    .collect();
                imagen(lado, move |u, w| {
                    let mut m: f32 = 0.0;
                    for &(x0, inc, largo) in &pelos {
                        let t = (1.0 - w) / 2.0;
                        if t > largo {
                            continue;
                        }
                        let cx = x0 + inc * t;
                        m = m.max(
                            (1.0 - suave(0.004, 0.02, (u - cx).abs())) * (1.0 - t / largo).sqrt(),
                        );
                    }
                    m
                })
            }],
        ),
    ));
    v.push((
        "copo",
        Punta::new(
            "Copo de nieve",
            vec![imagen(lado, |u, w| {
                let a = w.atan2(u);
                let r = (u * u + w * w).sqrt();
                let brazo = (a * 3.0).sin().abs();
                let rama = (1.0 - suave(0.0, 0.06, brazo * r)) * (1.0 - suave(0.8, 0.9, r));
                let ram2 =
                    ((a * 3.0 + 0.6).sin().abs() * r < 0.04 && r > 0.4 && r < 0.65) as i32 as f32;
                rama.max(ram2)
            })],
        ),
    ));
    v.push((
        "corazon",
        Punta::new(
            "Corazón",
            vec![imagen(lado, |u, w| {
                let x = u * 1.15;
                let y = -w * 1.15 + 0.25;
                let f = (x * x + y * y - 0.55).powi(3) - x * x * y * y * y;
                1.0 - suave(-0.004, 0.004, f)
            })],
        ),
    ));
    v.push((
        "anillo",
        Punta::new(
            "Burbuja",
            vec![imagen(lado, |u, w| {
                let r = (u * u + w * w).sqrt();
                let aro = 1.0 - suave(0.04, 0.1, (r - 0.82).abs());
                let reflejo = (1.0
                    - suave(0.0, 0.18, ((u + 0.35).powi(2) + (w + 0.35).powi(2)).sqrt()))
                    * 0.8;
                aro.max(reflejo) * (r < 0.95) as i32 as f32
            })],
        ),
    ));
    v.push((
        "follaje",
        Punta::new(
            "Follaje",
            vec![{
                let mut a = Azar::new(101);
                let p: Vec<(f32, f32, f32, f32)> = (0..40)
                    .map(|_| {
                        let ang = a.f() * std::f32::consts::TAU;
                        let r = a.f().sqrt() * 0.75;
                        (
                            ang.cos() * r,
                            ang.sin() * r,
                            0.08 + a.f() * 0.1,
                            0.7 + a.f() * 0.3,
                        )
                    })
                    .collect();
                puntos(lado, &p, 0.75)
            }],
        ),
    ));
    v.push((
        "roca",
        Punta::new(
            "Roca",
            vec![imagen(lado, |u, w| {
                let x = (u + 1.0) * 64.0;
                let y = (w + 1.0) * 64.0;
                let n = fbm(x, y, 128, 8, 4, 113);
                let d = (u * u + w * w).sqrt() + (fbm(x, y, 128, 2, 2, 7) - 0.5) * 0.5;
                (1.0 - suave(0.75, 0.8, d)) * (0.35 + 0.65 * suave(0.35, 0.7, n))
            })],
        ),
    ));
    v.push((
        "lluvia",
        Punta::new(
            "Lluvia",
            vec![{
                let mut a = Azar::new(131);
                let gotas: Vec<(f32, f32, f32)> = (0..14)
                    .map(|_| (a.s() * 0.85, a.s() * 0.6, 0.15 + a.f() * 0.25))
                    .collect();
                imagen(lado, move |u, w| {
                    let mut m: f32 = 0.0;
                    for &(x0, y0, l) in &gotas {
                        let dy = (w - y0) / l;
                        if dy.abs() > 1.0 {
                            continue;
                        }
                        m = m.max(
                            (1.0 - suave(0.005, 0.018, (u - x0 - (w - y0) * 0.2).abs()))
                                * (1.0 - dy.abs()),
                        );
                    }
                    m
                })
            }],
        ),
    ));
    v
}

/// Texturas de papel generadas: (identificador, textura).
pub fn texturas() -> Vec<(&'static str, Textura)> {
    let lado = 256;
    let tex = |nombre: &str, f: &dyn Fn(f32, f32) -> f32| {
        let mut px = vec![0u8; lado * lado];
        for y in 0..lado {
            for x in 0..lado {
                px[y * lado + x] = (f(x as f32, y as f32).clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
            }
        }
        Textura {
            nombre: nombre.into(),
            img: Gris::new(lado, lado, px),
        }
    };
    vec![
        (
            "papel",
            tex("Papel fino", &|x, y| fbm(x, y, lado, 32, 4, 1) * 1.3 - 0.15),
        ),
        (
            "papel-rugoso",
            tex("Papel de acuarela", &|x, y| {
                let a = fbm(x, y, lado, 8, 3, 2);
                let b = fbm(x, y, lado, 64, 2, 3);
                (a * 0.7 + b * 0.5) * 1.2 - 0.2
            }),
        ),
        (
            "lienzo",
            tex("Lienzo", &|x, y| {
                let t = 2.0 * std::f32::consts::PI / 8.0;
                let urdimbre = ((x * t).sin() * 0.5 + 0.5) * ((y * t * 0.5).cos() * 0.25 + 0.75);
                let trama = ((y * t).sin() * 0.5 + 0.5) * ((x * t * 0.5).cos() * 0.25 + 0.75);
                urdimbre.max(trama) * 0.8 + fbm(x, y, lado, 64, 2, 4) * 0.3
            }),
        ),
        (
            "lija",
            tex("Lija", &|x, y| {
                let n = fbm(x, y, lado, 128, 2, 5);
                suave(0.3, 0.7, n)
            }),
        ),
        (
            "carbon",
            tex("Vetas de carbón", &|x, y| {
                let n = fbm_xy(x, y, lado, 4, 32, 3, 6);
                suave(0.25, 0.75, n)
            }),
        ),
        (
            "cemento",
            tex("Cemento", &|x, y| {
                // Grano fino, manchas medianas y poros redondeados (el ruido
                // de varias octavas evita los poros cuadrados).
                let grano = fbm(x, y, lado, 64, 3, 7);
                let manchas = fbm(x, y, lado, 8, 3, 9);
                let poros = suave(0.14, 0.24, fbm(x, y, lado, 32, 3, 8));
                (0.3 + grano * 0.45 + manchas * 0.3) * poros
            }),
        ),
        // ── Tramas de manga (para el modo «Umbral»): el valor es la función
        //    de punto de imprenta, así la densidad sale del umbral. ──
        (
            "tono-puntos",
            tex("Trama de puntos", &|x, y| punto_trama(x, y, 8.0)),
        ),
        (
            "tono-puntos-grueso",
            tex("Trama de puntos gruesa", &|x, y| punto_trama(x, y, 16.0)),
        ),
        (
            "tono-lineas",
            tex("Trama de líneas horizontales", &|_, y| onda(y / 8.0)),
        ),
        (
            "tono-diagonal",
            tex("Trama de líneas diagonales", &|x, y| onda((x + y) / 8.0)),
        ),
        (
            "tono-cruzado",
            tex("Trama cruzada", &|x, y| {
                onda((x + y) / 8.0).max(onda((x - y) / 8.0))
            }),
        ),
        (
            "tono-arena",
            tex("Trama de arena", &|x, y| ruido(x, y, 256, 41)),
        ),
        (
            "tono-ruido",
            tex("Trama de ruido", &|x, y| {
                ruido(x * 0.5, y * 0.5, 128, 43) * 0.6 + ruido(x, y, 256, 44) * 0.4
            }),
        ),
        (
            "tono-concentrico",
            tex("Trama de círculos", &|x, y| {
                // Anillos que se repiten cada 32 px (256 es múltiplo).
                let (cx, cy) = (x.rem_euclid(32.0) - 16.0, y.rem_euclid(32.0) - 16.0);
                onda((cx * cx + cy * cy).sqrt() / 4.0)
            }),
        ),
        // ── Papeles y superficies ──
        (
            "washi",
            tex("Papel de arroz (washi)", &|x, y| {
                let fibras = fbm_xy(x, y, lado, 2, 48, 3, 51).max(fbm_xy(x, y, lado, 48, 2, 3, 52));
                let base = fbm(x, y, lado, 16, 3, 53);
                0.55 + base * 0.3 + suave(0.62, 0.8, fibras) * 0.45
            }),
        ),
        (
            "kraft",
            tex("Papel kraft", &|x, y| {
                let grano = fbm(x, y, lado, 128, 2, 54);
                let fibra = fbm_xy(x, y, lado, 64, 4, 2, 55);
                0.45 + grano * 0.35 + suave(0.55, 0.85, fibra) * 0.3
            }),
        ),
        (
            "acuarela-grano",
            tex("Granulado de acuarela", &|x, y| {
                let manchas = fbm(x, y, lado, 4, 4, 56);
                let poros = fbm(x, y, lado, 64, 2, 57);
                suave(0.25, 0.8, manchas * 0.7 + poros * 0.45)
            }),
        ),
        (
            "lino",
            tex("Lino", &|x, y| {
                let t = std::f32::consts::TAU / 4.0;
                let a = (x * t).sin() * 0.5 + 0.5;
                let b = (y * t).sin() * 0.5 + 0.5;
                let irregular = fbm_xy(x, y, lado, 8, 64, 2, 58);
                (a * b).sqrt() * 0.6 + irregular * 0.5
            }),
        ),
        (
            "vaquero",
            tex("Tela vaquera", &|x, y| {
                let sarga = onda((x * 2.0 + y) / 8.0);
                sarga * 0.65 + fbm(x, y, lado, 128, 2, 59) * 0.4
            }),
        ),
        (
            "madera",
            tex("Vetas de madera", &|x, y| {
                let n = fbm_xy(x, y, lado, 2, 8, 3, 60);
                let vetas = ((x / lado as f32 * 16.0 + n * 6.0) * std::f32::consts::TAU).sin();
                0.35 + 0.45 * (vetas * 0.5 + 0.5) + fbm_xy(x, y, lado, 4, 64, 2, 61) * 0.3
            }),
        ),
        (
            "marmol",
            tex("Mármol", &|x, y| {
                let n = fbm(x, y, lado, 4, 5, 62);
                let v = ((x + y) / lado as f32 * 4.0 + n * 5.0) * std::f32::consts::PI;
                1.0 - suave(0.0, 0.25, v.sin().abs()) * 0.6
            }),
        ),
        (
            "pergamino",
            tex("Pergamino", &|x, y| {
                let manchas = fbm(x, y, lado, 4, 4, 63);
                let grano = fbm(x, y, lado, 64, 2, 64);
                0.5 + manchas * 0.45 + grano * 0.2
            }),
        ),
        (
            "malla",
            tex("Malla hexagonal", &|x, y| {
                // Panal: tres familias de líneas a 60° (aprox. con periodo
                // 16 px para que repita sin costuras).
                let a = onda(x / 16.0);
                let b = onda((x * 0.5 + y * 0.875) / 16.0);
                let c = onda((x * 0.5 - y * 0.875) / 16.0);
                suave(0.7, 0.9, a.max(b).max(c))
            }),
        ),
        (
            "trama",
            // Líneas diagonales cada 8 px (256 es múltiplo: sin costuras). Al
            // estar en el lienzo, las líneas siguen de un toque al siguiente.
            tex("Trama de líneas", &|x, y| {
                let l = ((x + y) / 8.0).rem_euclid(1.0);
                1.0 - suave(0.14, 0.24, (l - 0.5).abs())
            }),
        ),
    ]
}

/// Función de punto de una trama de imprenta a 45°: 1 en el centro de
/// cada punto, 0 en el hueco. `periodo` debe dividir 256.
fn punto_trama(x: f32, y: f32, periodo: f32) -> f32 {
    let t = std::f32::consts::TAU / periodo;
    ((x + y) * t).cos() * 0.25 + ((x - y) * t).cos() * 0.25 + 0.5
}

/// Onda triangular con periodo 1: 1 en los enteros, 0 a medio camino.
fn onda(t: f32) -> f32 {
    2.0 * (t.rem_euclid(1.0) - 0.5).abs()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn todo_se_genera_y_no_esta_vacio() {
        for (id, p) in puntas() {
            let base = p.cuadros[0].base();
            let suma: u64 = base.px.iter().map(|&v| v as u64).sum();
            assert!(suma > 1000, "punta vacía: {id}");
            assert!(suma < 255 * base.px.len() as u64, "punta llena: {id}");
        }
        for (id, t) in texturas() {
            let min = *t.img.px.iter().min().unwrap();
            let max = *t.img.px.iter().max().unwrap();
            assert!(max - min > 60, "textura plana: {id}");
        }
    }

    /// Las texturas se repiten por el lienzo: el salto entre el último y el
    /// primer píxel (de fila o de columna) no puede notarse más que el
    /// salto normal entre vecinos, o se ven costuras.
    #[test]
    fn las_texturas_no_tienen_costuras() {
        for (id, t) in texturas() {
            let (w, h) = (t.img.w, t.img.h);
            let px = |x: usize, y: usize| t.img.px[y * w + x] as f32;
            // Cada eje se compara con el salto normal entre vecinos de ese eje
            // (las texturas con vetas cambian más deprisa en un sentido).
            let (mut normal_x, mut normal_y, mut costura_x, mut costura_y) = (0.0, 0.0, 0.0, 0.0);
            for y in 0..h {
                for x in 0..w {
                    normal_x += (px((x + 1) % w, y) - px(x, y)).abs();
                    normal_y += (px(x, (y + 1) % h) - px(x, y)).abs();
                }
                costura_x += (px(0, y) - px(w - 1, y)).abs();
            }
            for x in 0..w {
                costura_y += (px(x, 0) - px(x, h - 1)).abs();
            }
            let (normal_x, normal_y) = (normal_x / (w * h) as f32, normal_y / (w * h) as f32);
            let (costura_x, costura_y) = (costura_x / h as f32, costura_y / w as f32);
            assert!(
                costura_x <= normal_x * 2.0 + 3.0,
                "{id}: costura vertical {costura_x:.1} (normal {normal_x:.1})"
            );
            assert!(
                costura_y <= normal_y * 2.0 + 3.0,
                "{id}: costura horizontal {costura_y:.1} (normal {normal_y:.1})"
            );
        }
    }

    #[test]
    fn el_ruido_se_repite() {
        for &(x, y) in &[(0.3f32, 0.7f32), (5.5, 2.25)] {
            let a = ruido(x, y, 8, 3);
            let b = ruido(x + 8.0, y + 16.0, 8, 3);
            assert!((a - b).abs() < 1e-5);
        }
    }
}
