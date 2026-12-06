//! Utilidades compartidas: composición a un búfer plano y escritura atómica.

use std::fs::{self, File};
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, anyhow};
use inkora_core::compose::{compose_tile, over_px};
use inkora_core::{Document, TILE, TileCoord};
use rayon::prelude::*;

/// Píxel RGBA8 premultiplicado.
pub(crate) type Px = [u8; 4];

/// Compone todas las capas visibles sobre el papel y devuelve RGBA8
/// premultiplicado, fila a fila (`ancho * alto * 4` bytes). Trabaja en
/// paralelo por filas de tiles.
pub(crate) fn componer(doc: &Document, papel: Px) -> Vec<u8> {
    let w = doc.width as usize;
    let h = doc.height as usize;
    let t = TILE as usize;
    let mut buf = vec![0u8; w * h * 4];
    if w == 0 || h == 0 {
        return buf;
    }
    buf.par_chunks_mut(t * w * 4)
        .enumerate()
        .for_each(|(ty, filas)| {
            for p in filas.as_chunks_mut::<4>().0 {
                p.copy_from_slice(&papel);
            }
            for tx in 0..w.div_ceil(t) {
                let coord = TileCoord::new(tx as i32, ty as i32);
                let Some(tile) = compose_tile(doc, coord, None) else {
                    continue;
                };
                let ancho = t.min(w - tx * t);
                for (y, fila) in filas.chunks_exact_mut(w * 4).enumerate() {
                    for x in 0..ancho {
                        let o = (tx * t + x) * 4;
                        let mut d = [fila[o], fila[o + 1], fila[o + 2], fila[o + 3]];
                        over_px(&mut d, tile.px[y * t + x], 255);
                        fila[o..o + 4].copy_from_slice(&d);
                    }
                }
            }
        });
    buf
}

/// Premultiplicado -> alfa recto, con redondeo, en el sitio.
pub(crate) fn despremultiplicar(px: &mut [u8]) {
    px.par_chunks_mut(16384).for_each(|trozo| {
        for p in trozo.as_chunks_mut::<4>().0 {
            let a = p[3] as u32;
            match a {
                0 => p.fill(0),
                255 => {}
                _ => {
                    for c in &mut p[..3] {
                        *c = ((*c as u32 * 255 + a / 2) / a).min(255) as u8;
                    }
                }
            }
        }
    });
}

/// Ruta de un archivo temporal junto al destino (`nombre.ext.tmp`).
pub(crate) fn ruta_temporal(ruta: &Path) -> Result<PathBuf> {
    let mut nombre = ruta
        .file_name()
        .ok_or_else(|| anyhow!("la ruta {} no tiene nombre de archivo", ruta.display()))?
        .to_os_string();
    nombre.push(".tmp");
    Ok(ruta.with_file_name(nombre))
}

fn escribir(tmp: &Path, f: impl FnOnce(&mut BufWriter<File>) -> Result<()>) -> Result<()> {
    let mut w = BufWriter::new(
        File::create(tmp).with_context(|| format!("no se pudo crear {}", tmp.display()))?,
    );
    f(&mut w)?;
    w.flush()?;
    Ok(())
}

/// Escribe en un temporal junto al destino y lo renombra, para no dejar un
/// archivo a medias si algo falla.
pub(crate) fn escribir_atomico(
    ruta: &Path,
    f: impl FnOnce(&mut BufWriter<File>) -> Result<()>,
) -> Result<()> {
    let tmp = ruta_temporal(ruta)?;
    if let Err(e) = escribir(&tmp, f) {
        let _ = fs::remove_file(&tmp);
        return Err(e);
    }
    if let Err(e) = fs::rename(&tmp, ruta) {
        let _ = fs::remove_file(&tmp);
        return Err(e).with_context(|| format!("no se pudo escribir {}", ruta.display()));
    }
    Ok(())
}

/// Ruta única en la carpeta temporal para las pruebas.
#[cfg(test)]
pub(crate) fn ruta_unica(nombre: &str, ext: &str) -> PathBuf {
    use std::sync::atomic::{AtomicU64, Ordering};
    static CONTADOR: AtomicU64 = AtomicU64::new(0);
    let n = CONTADOR.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!(
        "inkora-io-{nombre}-{}-{n}.{ext}",
        std::process::id()
    ))
}
