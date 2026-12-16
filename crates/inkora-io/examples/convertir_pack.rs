//! Convierte puntas GBR/GIH en tiras PNG en escala de grises (un cuadro tras
//! otro, de izquierda a derecha) para incluirlas en Inkora.
//! Uso: cargo run -p inkora-io --example convertir_pack -- <carpeta entrada> <carpeta salida> [lado máximo] [hoja.png]

use std::path::PathBuf;

fn main() {
    let mut a = std::env::args().skip(1);
    let entrada = PathBuf::from(a.next().expect("carpeta de entrada"));
    let salida = PathBuf::from(a.next().expect("carpeta de salida"));
    let lado: usize = a.next().map_or(128, |s| s.parse().unwrap());
    let hoja = a.next();
    std::fs::create_dir_all(&salida).unwrap();
    let mut rutas: Vec<_> = std::fs::read_dir(&entrada)
        .unwrap()
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| matches!(p.extension().and_then(|e| e.to_str()), Some("gbr" | "gih")))
        .collect();
    rutas.sort();
    let mut miniaturas = Vec::new();
    for r in &rutas {
        let p = match inkora_io::pinceles::importar(r) {
            Ok(p) => p,
            Err(e) => {
                eprintln!("{}: {e:#}", r.display());
                continue;
            }
        };
        let Some(punta) = p.puntas.first() else {
            continue;
        };
        let id = r.file_stem().unwrap().to_string_lossy().to_lowercase();
        // Todos los cuadros al mismo tamaño (el mayor), escalados a `lado`.
        let w0 = punta.cuadros.iter().map(|g| g.w).max().unwrap();
        let h0 = punta.cuadros.iter().map(|g| g.h).max().unwrap();
        let k = (lado as f32 / w0.max(h0) as f32).min(1.0);
        let (w, h) = (
            ((w0 as f32 * k).round() as u32).max(1),
            ((h0 as f32 * k).round() as u32).max(1),
        );
        let n = punta.cuadros.len().min(16) as u32;
        let mut tira = image::GrayImage::new(w * n, h);
        for (i, g) in punta.cuadros.iter().take(n as usize).enumerate() {
            let mut lienzo = image::GrayImage::new(w0 as u32, h0 as u32);
            let (ox, oy) = ((w0 - g.w) / 2, (h0 - g.h) / 2);
            for y in 0..g.h {
                for x in 0..g.w {
                    lienzo.put_pixel(
                        (ox + x) as u32,
                        (oy + y) as u32,
                        image::Luma([g.px[y * g.w + x]]),
                    );
                }
            }
            let c = image::imageops::resize(&lienzo, w, h, image::imageops::FilterType::Lanczos3);
            image::imageops::overlay(&mut tira, &c, (i as u32 * w) as i64, 0);
        }
        let destino = salida.join(format!("{id}.png"));
        tira.save(&destino).unwrap();
        println!(
            "{id} {n} {w}x{h} {:?} {} bytes",
            punta.espaciado,
            std::fs::metadata(&destino).unwrap().len()
        );
        let primera = image::imageops::crop_imm(&tira, 0, 0, w, h).to_image();
        miniaturas.push((id, primera));
    }
    if let Some(hoja) = hoja {
        let c = 120u32;
        let cols = 8u32;
        let filas = (miniaturas.len() as u32).div_ceil(cols);
        let mut img = image::RgbImage::from_pixel(cols * c, filas * c, image::Rgb([255, 255, 255]));
        for (i, (_, m)) in miniaturas.iter().enumerate() {
            let k = (100.0 / m.width().max(m.height()) as f32).min(1.0);
            let m = image::imageops::resize(
                m,
                (m.width() as f32 * k).max(1.0) as u32,
                (m.height() as f32 * k).max(1.0) as u32,
                image::imageops::FilterType::Triangle,
            );
            let (ox, oy) = ((i as u32 % cols) * c + 10, (i as u32 / cols) * c + 4);
            for (x, y, p) in m.enumerate_pixels() {
                let v = 255 - p.0[0];
                img.put_pixel(ox + x, oy + y, image::Rgb([v, v, v]));
            }
        }
        img.save(hoja).unwrap();
    }
}
