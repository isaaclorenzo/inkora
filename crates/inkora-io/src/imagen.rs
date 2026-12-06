//! Exportación a PNG/JPG, miniatura e importación de imágenes.

use std::sync::Arc;

use anyhow::{Result, bail};
use image::codecs::jpeg::JpegEncoder;
use image::codecs::png::PngEncoder;
use image::{ExtendedColorType, ImageEncoder};
use inkora_core::compose::mul255;
use inkora_core::{Document, TILE, Tile, TileCoord, TileGrid};
use rayon::prelude::*;
use std::path::Path;

use crate::comun::{componer, despremultiplicar, escribir_atomico};

/// Calidad de la exportación a JPG.
const CALIDAD_JPG: u8 = 92;
/// Lado máximo de la miniatura, en píxeles.
const LADO_MINIATURA: usize = 256;

fn comprobar_tamano(doc: &Document) -> Result<()> {
    if doc.width == 0 || doc.height == 0 {
        bail!("el documento no tiene tamaño");
    }
    Ok(())
}

/// Exporta el documento a PNG RGBA de alfa recto: todas las capas visibles
/// sobre el papel (si el papel es transparente, el PNG conserva la
/// transparencia).
pub fn exportar_png(doc: &Document, ruta: &Path) -> Result<()> {
    comprobar_tamano(doc)?;
    let mut buf = componer(doc, doc.background.to_premul());
    despremultiplicar(&mut buf);
    escribir_atomico(ruta, |w| {
        PngEncoder::new(w).write_image(&buf, doc.width, doc.height, ExtendedColorType::Rgba8)?;
        Ok(())
    })
}

/// Exporta el documento a JPG (calidad 92). Lo transparente se aplana sobre
/// blanco.
pub fn exportar_jpg(doc: &Document, ruta: &Path) -> Result<()> {
    comprobar_tamano(doc)?;
    let buf = componer(doc, doc.background.to_premul());
    let mut rgb = vec![0u8; buf.len() / 4 * 3];
    rgb.par_chunks_exact_mut(3)
        .zip(buf.par_chunks_exact(4))
        .for_each(|(o, p)| {
            // Premultiplicado sobre blanco opaco: c + (255 - a).
            let falta = 255 - p[3];
            o[0] = p[0].saturating_add(falta);
            o[1] = p[1].saturating_add(falta);
            o[2] = p[2].saturating_add(falta);
        });
    escribir_atomico(ruta, |w| {
        JpegEncoder::new_with_quality(w, CALIDAD_JPG).write_image(
            &rgb,
            doc.width,
            doc.height,
            ExtendedColorType::Rgb8,
        )?;
        Ok(())
    })
}

/// PNG de la miniatura (lado máximo 256 px) del documento compuesto sobre el
/// papel. Reducción por promedio de cajas.
pub(crate) fn miniatura_png(doc: &Document) -> Result<Vec<u8>> {
    comprobar_tamano(doc)?;
    let w = doc.width as usize;
    let h = doc.height as usize;
    let mayor = w.max(h);
    let (tw, th) = if mayor <= LADO_MINIATURA {
        (w, h)
    } else {
        (
            (w * LADO_MINIATURA / mayor).max(1),
            (h * LADO_MINIATURA / mayor).max(1),
        )
    };
    let origen = componer(doc, doc.background.to_premul());
    let mut destino = vec![0u8; tw * th * 4];
    destino
        .par_chunks_exact_mut(tw * 4)
        .enumerate()
        .for_each(|(y, fila)| {
            let y0 = y * h / th;
            let y1 = ((y + 1) * h / th).max(y0 + 1).min(h);
            for (x, p) in fila.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                let x0 = x * w / tw;
                let x1 = ((x + 1) * w / tw).max(x0 + 1).min(w);
                let mut suma = [0u32; 4];
                for sy in y0..y1 {
                    for sx in x0..x1 {
                        let o = (sy * w + sx) * 4;
                        for (s, v) in suma.iter_mut().zip(&origen[o..o + 4]) {
                            *s += *v as u32;
                        }
                    }
                }
                let n = ((y1 - y0) * (x1 - x0)) as u32;
                for (d, s) in p.iter_mut().zip(suma) {
                    *d = ((s + n / 2) / n) as u8;
                }
            }
        });
    despremultiplicar(&mut destino);
    let mut png = Vec::new();
    PngEncoder::new(&mut png).write_image(
        &destino,
        tw as u32,
        th as u32,
        ExtendedColorType::Rgba8,
    )?;
    Ok(png)
}

/// Lee un PNG o JPG, lo premultiplica y lo trocea en tiles (los tiles
/// totalmente transparentes se omiten). Devuelve `(ancho, alto, tiles)`.
pub fn importar_imagen(ruta: &Path) -> Result<(u32, u32, TileGrid)> {
    let img = image::open(ruta)?.into_rgba8();
    let (ancho, alto) = (img.width(), img.height());
    let w = ancho as usize;
    let h = alto as usize;
    let t = TILE as usize;
    let crudo = img.as_raw();
    let mut grid = TileGrid::new();
    for ty in 0..h.div_ceil(t) {
        for tx in 0..w.div_ceil(t) {
            let mut tile = Tile::transparent();
            let mut hay = false;
            for y in 0..t.min(h - ty * t) {
                for x in 0..t.min(w - tx * t) {
                    let o = ((ty * t + y) * w + tx * t + x) * 4;
                    let a = crudo[o + 3] as u32;
                    if a == 0 {
                        continue;
                    }
                    tile.px[y * t + x] = [
                        mul255(crudo[o] as u32, a) as u8,
                        mul255(crudo[o + 1] as u32, a) as u8,
                        mul255(crudo[o + 2] as u32, a) as u8,
                        a as u8,
                    ];
                    hay = true;
                }
            }
            if hay {
                grid.set(TileCoord::new(tx as i32, ty as i32), Some(Arc::new(tile)));
            }
        }
    }
    Ok((ancho, alto, grid))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::comun::ruta_unica;
    use inkora_core::Color;

    #[test]
    fn exporta_png_con_semitransparencia() {
        let mut d = Document::new(70, 70, Color::TRANSPARENT, "Capa");
        let g = d.layers[0].grid_mut();
        g.tile_mut(TileCoord::new(0, 0)).set(5, 5, [64, 0, 0, 128]);
        g.tile_mut(TileCoord::new(1, 1))
            .set(2, 3, [10, 20, 30, 255]);
        let ruta = ruta_unica("png", "png");
        exportar_png(&d, &ruta).unwrap();
        let img = image::open(&ruta).unwrap().into_rgba8();
        assert_eq!((img.width(), img.height()), (70, 70));
        assert_eq!(img.get_pixel(5, 5).0, [128, 0, 0, 128]);
        assert_eq!(img.get_pixel(66, 67).0, [10, 20, 30, 255]);
        assert_eq!(img.get_pixel(0, 0).0, [0, 0, 0, 0]);
        let _ = std::fs::remove_file(&ruta);
    }

    #[test]
    fn exporta_jpg_y_miniatura() {
        let mut d = Document::new(300, 120, Color::TRANSPARENT, "Capa");
        d.layers[0]
            .grid_mut()
            .tile_mut(TileCoord::new(0, 0))
            .set(1, 1, [0, 0, 0, 255]);
        let ruta = ruta_unica("jpg", "jpg");
        exportar_jpg(&d, &ruta).unwrap();
        let img = image::open(&ruta).unwrap().into_rgb8();
        assert_eq!((img.width(), img.height()), (300, 120));
        // Lo transparente queda blanco (con tolerancia de JPEG).
        assert!(img.get_pixel(200, 100).0.iter().all(|&c| c >= 250));
        let _ = std::fs::remove_file(&ruta);

        let png = miniatura_png(&d).unwrap();
        let mini = image::load_from_memory(&png).unwrap();
        assert_eq!((mini.width(), mini.height()), (256, 102));
    }

    #[test]
    fn importa_imagen() {
        let mut img = image::RgbaImage::new(100, 70);
        img.put_pixel(70, 65, image::Rgba([200, 100, 50, 128]));
        let ruta = ruta_unica("importar", "png");
        img.save(&ruta).unwrap();
        let (w, h, grid) = importar_imagen(&ruta).unwrap();
        assert_eq!((w, h), (100, 70));
        assert_eq!(grid.len(), 1);
        assert_eq!(
            grid.pixel(70, 65),
            [
                mul255(200, 128) as u8,
                mul255(100, 128) as u8,
                mul255(50, 128) as u8,
                128
            ]
        );
        assert_eq!(grid.pixel(0, 0), [0, 0, 0, 0]);
        let _ = std::fs::remove_file(&ruta);
    }
}
