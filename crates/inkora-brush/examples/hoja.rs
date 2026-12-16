//! Genera una hoja PNG con la vista previa de todos los pinceles integrados.
//! Uso: cargo run -p inkora-brush --example hoja --release -- salida.png

use inkora_brush::{Biblioteca, Resuelto, vista_previa};
use inkora_core::Color;

fn main() {
    let salida = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "pinceles.png".into());
    let b = Biblioteca::integrada();
    let (cw, ch) = (240u32, 70u32);
    let cols = 4u32;
    let filas = (b.pinceles.len() as u32).div_ceil(cols);
    let (w, h) = (cw * cols, ch * filas);
    let mut img = image::RgbaImage::from_pixel(w, h, image::Rgba([250, 248, 244, 255]));
    for (i, p) in b.pinceles.iter().enumerate() {
        let r = Resuelto::new(p.ajustes.clone(), &b.recursos);
        let px = vista_previa(&r, cw - 8, ch - 8, Color::from_u8(30, 30, 40, 255));
        let (ox, oy) = ((i as u32 % cols) * cw + 4, (i as u32 / cols) * ch + 4);
        for y in 0..ch - 8 {
            for x in 0..cw - 8 {
                let k = ((y * (cw - 8) + x) * 4) as usize;
                let a = px[k + 3] as u32;
                let d = img.get_pixel_mut(ox + x, oy + y);
                for c in 0..3 {
                    d.0[c] = ((px[k + c] as u32 * a + d.0[c] as u32 * (255 - a)) / 255) as u8;
                }
            }
        }
        eprintln!("{i:3} {} ({})", p.nombre, p.categoria);
    }
    img.save(&salida).unwrap();
}
