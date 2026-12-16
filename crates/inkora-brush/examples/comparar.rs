//! Hoja de comparación: cada pincel con lápiz (presión en campana) y con
//! ratón (presión fija), a su tamaño real. Sirve para ver de un vistazo si
//! los pinceles se distinguen entre sí.
//! Uso: cargo run -p inkora-brush --example comparar --release -- salida.png

use inkora_brush::{Biblioteca, Destino, InputPoint, PressureCurve, Resuelto, Trazo};
use inkora_core::{Color, IRect, TileCoord, TileGrid};

fn trazo(r: &Resuelto, w: u32, h: u32, raton: bool) -> TileGrid {
    let mut r = r.clone();
    if r.ajustes.size > h as f32 * 0.8 {
        r.ajustes.size = h as f32 * 0.8;
    }
    let mut grid = TileGrid::new();
    let d = Destino {
        color: Color::from_u8(30, 30, 40, 255),
        proteger_alfa: false,
        sel: None,
        clip: IRect::new(0, 0, w as i32, h as i32),
    };
    let mut t = Trazo::new(r, PressureCurve::default(), 7);
    if raton && std::env::var_os("SIN_SIMULAR").is_none() {
        t.simular_presion();
    }
    let margen = 20.0;
    let n = 90;
    for i in 0..=n {
        let f = i as f32 / n as f32;
        let x = margen + (w as f32 - 2.0 * margen) * f;
        let y = h as f32 / 2.0 + (f * std::f32::consts::TAU).sin() * (h as f32 * 0.22);
        let p = if raton {
            1.0
        } else {
            (f * std::f32::consts::PI).sin().powf(0.7).max(0.05)
        };
        let mut ip = InputPoint::new(x, y, p);
        // Ratón: arranca despacio, acelera en el centro y frena al final.
        ip.time = if raton {
            let g = f - (f * std::f32::consts::TAU).sin() / std::f32::consts::TAU * 0.8;
            g as f64 * n as f64 * 0.008
        } else {
            i as f64 * 0.008
        };
        if i == 0 {
            t.empezar(ip, &grid, &d);
        } else {
            t.mover(ip, &grid, &d);
        }
    }
    t.terminar(&grid, &d);
    t.confirmar(&mut grid, &d);
    grid
}

fn main() {
    let salida = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "comparar.png".into());
    let filtro = std::env::args().nth(2).unwrap_or_default();
    let b = Biblioteca::integrada();
    let lista: Vec<_> = b
        .pinceles
        .iter()
        .filter(|p| filtro.is_empty() || p.categoria == filtro)
        .collect();
    let (cw, ch) = (300u32, 64u32);
    let etiqueta = 0u32;
    let cols = 2u32; // dos pinceles por fila, cada uno con lápiz y ratón
    let filas = (lista.len() as u32).div_ceil(cols);
    let (w, h) = ((cw * 2 + etiqueta) * cols, ch * filas);
    let mut img = image::RgbaImage::from_pixel(w, h, image::Rgba([250, 248, 244, 255]));
    for (i, p) in lista.iter().enumerate() {
        let r = Resuelto::new(p.ajustes.clone(), &b.recursos);
        for (k, raton) in [false, true].into_iter().enumerate() {
            let g = trazo(&r, cw, ch, raton);
            let ox = (i as u32 % cols) * (cw * 2) + k as u32 * cw;
            let oy = (i as u32 / cols) * ch;
            for y in 0..ch {
                for x in 0..cw {
                    let tc = TileCoord::of_pixel(x as i32, y as i32);
                    let Some(tile) = g.get(tc) else { continue };
                    let (tx, ty) = tc.origin();
                    let px = tile.get(x as i32 - tx, y as i32 - ty);
                    let a = px[3] as u32;
                    if a == 0 {
                        continue;
                    }
                    let d = img.get_pixel_mut(ox + x, oy + y);
                    for j in 0..3 {
                        // premultiplicado sobre el papel
                        let v = px[j] as u32;
                        d.0[j] = (v + d.0[j] as u32 * (255 - a) / 255).min(255) as u8;
                    }
                }
            }
            // separador
            for y in 0..ch {
                img.put_pixel(ox + cw - 1, oy + y, image::Rgba([200, 200, 200, 255]));
            }
        }
        for x in 0..cw * 2 {
            img.put_pixel(
                (i as u32 % cols) * cw * 2 + x,
                (i as u32 / cols) * ch + ch - 1,
                image::Rgba([200, 200, 200, 255]),
            );
        }
        eprintln!("{i:3} {} ({})", p.nombre, p.categoria);
    }
    img.save(&salida).unwrap();
}
