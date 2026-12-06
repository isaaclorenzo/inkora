//! Puntas de efectos de «60 free GIMP & Krita brushes» (rubberduck,
//! OpenGameArt, CC0). Cada una es una tira PNG en escala de grises con sus
//! cuadros de izquierda a derecha; el gris es la cobertura.

use crate::tip::{Gris, Punta};
use rayon::prelude::*;

macro_rules! tira {
    ($id:literal, $cuadros:expr, $espaciado:expr) => {
        (
            $id,
            $cuadros,
            $espaciado,
            include_bytes!(concat!("../../../assets/pinceles-cc0/", $id, ".png")) as &[u8],
        )
    };
}

/// (archivo, cuadros, separación recomendada, PNG)
const TIRAS: &[(&str, usize, f32, &[u8])] = &[
    tira!("bark", 5, 0.4),
    tira!("bubbles", 5, 0.2),
    tira!("bubbles2", 5, 0.4),
    tira!("circles", 7, 0.4),
    tira!("cracks", 6, 0.2),
    tira!("cracks2", 6, 0.5),
    tira!("crosses", 6, 0.45),
    tira!("crystals", 7, 0.5),
    tira!("dirt", 5, 0.4),
    tira!("explode", 7, 0.5),
    tira!("explode-particles", 6, 0.5),
    tira!("exploding-sparks", 6, 0.4),
    tira!("exploding-sparks-small", 7, 0.3),
    tira!("fine-grain", 3, 0.2),
    tira!("flocks", 4, 0.2),
    tira!("fuzzy", 1, 0.5),
    tira!("glowing-fragments", 5, 0.35),
    tira!("hand-drawn-star", 1, 0.5),
    tira!("lava", 6, 0.45),
    tira!("nature1", 6, 0.4),
    tira!("painted-style", 5, 0.55),
    tira!("patches", 6, 0.45),
    tira!("rocky1", 5, 0.5),
    tira!("scratches", 6, 0.45),
    tira!("scratches2", 6, 0.5),
    tira!("spikeball", 1, 0.35),
    tira!("spiky", 8, 0.5),
    tira!("splatters", 7, 0.5),
    tira!("splatters2", 8, 0.6),
    tira!("structure2", 6, 0.45),
    tira!("vegetal", 7, 0.4),
    tira!("waterfall", 6, 0.6),
    tira!("weird-smoke", 7, 0.5),
    tira!("wood1", 6, 0.4),
];

/// Identificador de la punta de un archivo del paquete.
pub fn id(archivo: &str) -> String {
    format!("fx-{archivo}")
}

fn decodificar(png: &[u8], cuadros: usize) -> Option<Vec<Gris>> {
    let img = image::load_from_memory_with_format(png, image::ImageFormat::Png)
        .ok()?
        .to_luma8();
    let (w, h) = (img.width() as usize / cuadros.max(1), img.height() as usize);
    if w == 0 || h == 0 {
        return None;
    }
    Some(
        (0..cuadros)
            .map(|k| {
                let mut px = Vec::with_capacity(w * h);
                for y in 0..h {
                    let fila = &img.as_raw()[y * img.width() as usize..][..img.width() as usize];
                    px.extend_from_slice(&fila[k * w..(k + 1) * w]);
                }
                Gris::new(w, h, px)
            })
            .collect(),
    )
}

/// Todas las puntas del paquete, ya decodificadas.
pub fn puntas() -> Vec<(String, Punta)> {
    TIRAS
        .par_iter()
        .filter_map(|&(archivo, cuadros, espaciado, png)| {
            let imagenes = decodificar(png, cuadros)?;
            let mut p = Punta::new(archivo, imagenes);
            p.espaciado = Some(espaciado);
            Some((id(archivo), p))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn todas_las_tiras_se_decodifican() {
        let p = puntas();
        assert_eq!(p.len(), TIRAS.len());
        for (id, punta) in &p {
            assert!(!punta.cuadros.is_empty(), "{id}");
            let g = punta.cuadros[0].base();
            assert!(g.px.iter().any(|&v| v > 128), "{id} vacía");
        }
    }
}
