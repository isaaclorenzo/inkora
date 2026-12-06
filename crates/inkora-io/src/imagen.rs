//! Exportación a PNG/JPG, miniatura e importación de imágenes.

use anyhow::{Context, Result, bail};
use image::codecs::jpeg::JpegEncoder;
use image::codecs::png::PngEncoder;
use image::{ExtendedColorType, ImageEncoder};
use inkora_core::compose::mul255;
use inkora_core::{Document, TileCoord, TileGrid};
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

/// Exporta zonas del documento (mesas de trabajo) a PNG, cada una en su
/// archivo. Se compone una sola vez.
pub fn exportar_regiones(
    doc: &Document,
    zonas: &[(inkora_core::IRect, std::path::PathBuf)],
) -> Result<usize> {
    comprobar_tamano(doc)?;
    let mut buf = componer(doc, doc.background.to_premul());
    despremultiplicar(&mut buf);
    let (w, h) = (doc.width as i32, doc.height as i32);
    let mut escritas = 0;
    for (r, ruta) in zonas {
        let r = r.intersect(&inkora_core::IRect::new(0, 0, w, h));
        if r.width() <= 0 || r.height() <= 0 {
            continue;
        }
        let mut sub = Vec::with_capacity((r.width() * r.height() * 4) as usize);
        for y in r.y0..r.y1 {
            let a = ((y * w + r.x0) * 4) as usize;
            sub.extend_from_slice(&buf[a..a + (r.width() * 4) as usize]);
        }
        escribir_atomico(ruta, |wr| {
            PngEncoder::new(wr).write_image(
                &sub,
                r.width() as u32,
                r.height() as u32,
                ExtendedColorType::Rgba8,
            )?;
            Ok(())
        })?;
        escritas += 1;
    }
    Ok(escritas)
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

/// Lee una imagen (PNG, JPG, WebP, BMP, GIF, TIFF) como RGBA8 sin
/// premultiplicar.
pub fn leer_rgba(ruta: &Path) -> Result<(u32, u32, Vec<u8>)> {
    let img = image::open(ruta)
        .with_context(|| format!("no se pudo leer la imagen {}", ruta.display()))?
        .into_rgba8();
    Ok((img.width(), img.height(), img.into_raw()))
}

/// Decodifica una imagen en memoria como RGBA8 sin premultiplicar.
pub fn decodificar_rgba(datos: &[u8]) -> Result<(u32, u32, Vec<u8>)> {
    let img = image::load_from_memory(datos)
        .context("formato de imagen no reconocido")?
        .into_rgba8();
    Ok((img.width(), img.height(), img.into_raw()))
}

/// Codifica RGBA8 sin premultiplicar como PNG.
pub fn png_rgba(w: u32, h: u32, rgba: &[u8]) -> Result<Vec<u8>> {
    let mut png = Vec::new();
    PngEncoder::new(&mut png).write_image(rgba, w, h, ExtendedColorType::Rgba8)?;
    Ok(png)
}

/// Premultiplica RGBA8 y lo trocea en tiles a partir de (`ox`, `oy`) (los
/// tiles totalmente transparentes se omiten).
pub fn rgba_a_tiles(w: u32, h: u32, crudo: &[u8], ox: i32, oy: i32) -> TileGrid {
    let w = w as usize;
    let h = h as usize;
    let mut grid = TileGrid::new();
    for y in 0..h {
        for x in 0..w {
            let o = (y * w + x) * 4;
            let a = crudo[o + 3] as u32;
            if a == 0 {
                continue;
            }
            let (px, py) = (ox + x as i32, oy + y as i32);
            let c = TileCoord::of_pixel(px, py);
            let (tx, ty) = c.origin();
            grid.tile_mut(c).set(
                px - tx,
                py - ty,
                [
                    mul255(crudo[o] as u32, a) as u8,
                    mul255(crudo[o + 1] as u32, a) as u8,
                    mul255(crudo[o + 2] as u32, a) as u8,
                    a as u8,
                ],
            );
        }
    }
    grid
}

/// Lee una imagen, la premultiplica y la trocea en tiles. Devuelve
/// `(ancho, alto, tiles)`.
pub fn importar_imagen(ruta: &Path) -> Result<(u32, u32, TileGrid)> {
    let (w, h, crudo) = leer_rgba(ruta)?;
    Ok((w, h, rgba_a_tiles(w, h, &crudo, 0, 0)))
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
