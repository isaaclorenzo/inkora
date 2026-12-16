//! Hoja de muestra de los globos y onomatopeyas: `cargo run -p inkora-text
//! --example globos --release -- salida.png`.

use std::path::PathBuf;

use inkora_core::{Alineacion, Color, FormaGlobo, Globo, Texto};
use inkora_text::{Fuentes, dibujar};

fn main() {
    let salida = std::env::args().nth(1).unwrap_or("globos.png".into());
    let raiz = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets/fuentes");
    let mut f = Fuentes::cargar(
        Some(&raiz),
        &std::env::temp_dir().join("inkora-globos"),
        false,
    );
    let (w, h) = (1500u32, 1000u32);
    let mut img = image::RgbaImage::from_pixel(w, h, image::Rgba([235, 232, 225, 255]));
    let mut textos = Vec::new();
    for (i, forma) in FormaGlobo::TODAS.into_iter().enumerate() {
        let (col, fila) = (i % 4, i / 4);
        textos.push(Texto {
            contenido: format!("{}\n¡Qué tal!", forma.nombre()),
            familia: "Comic Neue".into(),
            tam: 30.0,
            alineacion: Alineacion::Centro,
            x: 90.0 + col as f32 * 360.0,
            y: 90.0 + fila as f32 * 330.0,
            globo: Some(Globo {
                forma,
                cola: forma.con_cola().then_some((-30.0, 200.0)),
                ..Default::default()
            }),
            ..Default::default()
        });
    }
    textos.push(Texto {
        contenido: "¡BOOM!".into(),
        familia: "Bangers".into(),
        tam: 110.0,
        color: Color::rgb(1.0, 0.85, 0.1),
        contorno: 6.0,
        color_contorno: Color::rgb(0.85, 0.1, 0.05),
        relieve: 9.0,
        x: 1110.0,
        y: 420.0,
        ..Default::default()
    });
    textos.push(Texto {
        contenido: "ドドド".into(),
        familia: "Dela Gothic One".into(),
        tam: 90.0,
        contorno: 7.0,
        x: 1080.0,
        y: 620.0,
        ..Default::default()
    });
    for t in &textos {
        let (g, _) = dibujar(&mut f, t);
        for (c, tile) in g.iter() {
            let (ox, oy) = c.origin();
            for y in 0..64 {
                for x in 0..64 {
                    let (px, py) = (ox + x, oy + y);
                    if px < 0 || py < 0 || px >= w as i32 || py >= h as i32 {
                        continue;
                    }
                    let s = tile.get(x, y);
                    let d = img.get_pixel_mut(px as u32, py as u32);
                    let a = s[3] as f32 / 255.0;
                    for k in 0..3 {
                        d.0[k] = (s[k] as f32 + d.0[k] as f32 * (1.0 - a)).round() as u8;
                    }
                }
            }
        }
    }
    img.save(&salida).expect("guardar");
}
