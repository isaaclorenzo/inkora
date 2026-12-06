//! Composición de capas en CPU (alfa premultiplicado, enteros de 8 bits).
//!
//! Hay una sola implementación de la fusión: la usan la pantalla, el
//! cuentagotas y la exportación, así que lo que se ve es lo que se guarda.

use rayon::prelude::*;

use crate::document::Document;
use crate::tile::{Px, Tile, TileCoord};

/// a·b/255 redondeado, exacto para 0..=255.
#[inline(always)]
pub fn mul255(a: u32, b: u32) -> u32 {
    let t = a * b + 128;
    (t + (t >> 8)) >> 8
}

/// `src` sobre `dst` con una opacidad extra (0..=255). Ambos premultiplicados.
#[inline(always)]
pub fn over_px(d: &mut Px, s: Px, op: u32) {
    let sa = mul255(s[3] as u32, op);
    if sa == 0 {
        return;
    }
    let inv = 255 - sa;
    if op == 255 {
        d[0] = (s[0] as u32 + mul255(d[0] as u32, inv)) as u8;
        d[1] = (s[1] as u32 + mul255(d[1] as u32, inv)) as u8;
        d[2] = (s[2] as u32 + mul255(d[2] as u32, inv)) as u8;
    } else {
        d[0] = (mul255(s[0] as u32, op) + mul255(d[0] as u32, inv)) as u8;
        d[1] = (mul255(s[1] as u32, op) + mul255(d[1] as u32, inv)) as u8;
        d[2] = (mul255(s[2] as u32, op) + mul255(d[2] as u32, inv)) as u8;
    }
    d[3] = (sa + mul255(d[3] as u32, inv)) as u8;
}

pub fn over_tile(dst: &mut Tile, src: &Tile, opacity: u8) {
    let op = opacity as u32;
    for (d, s) in dst.px.iter_mut().zip(src.px.iter()) {
        over_px(d, *s, op);
    }
}

/// Modificación temporal de una capa durante un trazo (el búfer del trazo
/// todavía no se ha fusionado con la capa).
pub trait TileOverlay: Sync {
    /// Índice de la capa que modifica.
    fn layer_index(&self) -> usize;
    /// El trazo toca este tile.
    fn touches(&self, c: TileCoord) -> bool;
    /// Aplica el trazo sobre una copia del tile de la capa.
    fn apply(&self, c: TileCoord, tile: &mut Tile);
}

/// Composición de todas las capas visibles en un tile, sin el fondo del
/// papel (lo pone el shader). `None` si el resultado es transparente.
pub fn compose_tile(
    doc: &Document,
    c: TileCoord,
    overlay: Option<&dyn TileOverlay>,
) -> Option<Tile> {
    let mut out: Option<Tile> = None;
    for (i, layer) in doc.layers.iter().enumerate() {
        if !layer.visible || layer.opacity <= 0.0 {
            continue;
        }
        let op = (layer.opacity.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
        let base = layer.grid().get(c);
        let ov = overlay.filter(|o| o.layer_index() == i && o.touches(c));
        match (base, ov) {
            (None, None) => {}
            (Some(t), None) => blend_into(&mut out, t, op),
            (b, Some(o)) => {
                let mut t = b.map(|t| (**t).clone()).unwrap_or_else(Tile::transparent);
                o.apply(c, &mut t);
                blend_into(&mut out, &t, op);
            }
        }
    }
    out
}

fn blend_into(out: &mut Option<Tile>, t: &Tile, op: u8) {
    match out {
        None if op == 255 => *out = Some(t.clone()),
        None => {
            let mut o = Tile::transparent();
            over_tile(&mut o, t, op);
            *out = Some(o);
        }
        Some(o) => over_tile(o, t, op),
    }
}

/// Compone varios tiles en paralelo.
pub fn compose_tiles(
    doc: &Document,
    coords: &[TileCoord],
    overlay: Option<&dyn TileOverlay>,
) -> Vec<(TileCoord, Option<Tile>)> {
    coords
        .par_iter()
        .map(|&c| (c, compose_tile(doc, c, overlay)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mul255_exacto() {
        for a in 0..=255u32 {
            for b in 0..=255u32 {
                assert_eq!(mul255(a, b), (a * b + 127) / 255, "{a}·{b}");
            }
        }
    }

    #[test]
    fn sobre_opaco_y_semitransparente() {
        let mut d = [0, 0, 255, 255];
        over_px(&mut d, [255, 0, 0, 255], 255);
        assert_eq!(d, [255, 0, 0, 255]);
        let mut d = [0, 0, 255, 255];
        over_px(&mut d, [128, 0, 0, 128], 255);
        assert_eq!(d, [128, 0, 127, 255]);
        let mut d = [0, 0, 0, 0];
        over_px(&mut d, [255, 255, 255, 255], 128);
        assert_eq!(d, [128, 128, 128, 128]);
    }
}
