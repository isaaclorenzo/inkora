//! Composición de capas en CPU (alfa premultiplicado, enteros de 8 bits).
//!
//! Hay una sola implementación de la fusión: la usan la pantalla, el
//! cuentagotas y la exportación, así que lo que se ve es lo que se guarda.
//!
//! Orden: el papel es el fondo inicial (si es opaco) y encima se funden las
//! capas de abajo arriba. Las carpetas se componen aparte (salvo en «Paso a
//! través») y las capas con máscara de recorte se funden sobre su capa base
//! conservando el alfa de esta.

use std::borrow::Cow;

use rayon::prelude::*;

use crate::blend::{BlendMode, fundir_tile};
use crate::document::{Document, LayerKind};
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

/// Modificación temporal de una capa (el trazo en curso, la vista previa de
/// un filtro o de una transformación) que todavía no está en la capa.
pub trait TileOverlay: Sync {
    /// Índice de la capa que modifica.
    fn layer_index(&self) -> usize;
    /// Modifica este tile.
    fn touches(&self, c: TileCoord) -> bool;
    /// Aplica el cambio sobre una copia del tile de la capa.
    fn apply(&self, c: TileCoord, tile: &mut Tile);
}

/// Hijos de cada carpeta, de abajo arriba.
pub struct Arbol {
    raiz: Vec<usize>,
    hijos: Vec<Vec<usize>>,
}

impl Arbol {
    pub fn de(doc: &Document) -> Self {
        let n = doc.layers.len();
        let mut hijos = vec![Vec::new(); n];
        let mut raiz = Vec::new();
        let pos: rustc_hash::FxHashMap<_, _> = doc
            .layers
            .iter()
            .enumerate()
            .map(|(i, l)| (l.id, i))
            .collect();
        for (i, l) in doc.layers.iter().enumerate() {
            match l.parent.and_then(|p| pos.get(&p)) {
                Some(&p) if doc.layers[p].is_group() && p != i => hijos[p].push(i),
                _ => raiz.push(i),
            }
        }
        Self { raiz, hijos }
    }
}

struct Ctx<'a> {
    doc: &'a Document,
    arbol: &'a Arbol,
    c: TileCoord,
    overlay: Option<&'a dyn TileOverlay>,
}

impl Ctx<'_> {
    /// Píxeles propios de la capa `i` en este tile (con la modificación temporal).
    fn contenido(&self, i: usize, prof: usize) -> Option<Cow<'_, Tile>> {
        let l = &self.doc.layers[i];
        match l.kind {
            LayerKind::Raster => {
                let base = l.grid().get(self.c);
                match self
                    .overlay
                    .filter(|o| o.layer_index() == i && o.touches(self.c))
                {
                    None => base.map(|t| Cow::Borrowed(&**t)),
                    Some(o) => {
                        let mut t = base
                            .map(|t| (**t).clone())
                            .unwrap_or_else(Tile::transparent);
                        o.apply(self.c, &mut t);
                        Some(Cow::Owned(t))
                    }
                }
            }
            LayerKind::Group { .. } => {
                if prof > 32 {
                    return None;
                }
                let mut t = Tile::transparent();
                self.lista(&self.arbol.hijos[i], &mut t, prof + 1)
                    .then_some(Cow::Owned(t))
            }
        }
    }

    /// Funde una lista de hermanos sobre `fondo`. Devuelve si dibujó algo.
    fn lista(&self, lista: &[usize], fondo: &mut Tile, prof: usize) -> bool {
        let capas = &self.doc.layers;
        let mut algo = false;
        let mut k = 0;
        while k < lista.len() {
            let i = lista[k];
            // Las capas recortadas que siguen a esta la usan como base.
            let mut fin = k + 1;
            while fin < lista.len() && capas[lista[fin]].clip {
                fin += 1;
            }
            let recortadas = &lista[k + 1..fin];
            k = fin;
            let l = &capas[i];
            if !l.visible || l.opacity <= 0.0 {
                continue;
            }
            let op = l.opacity_u8();
            // Carpeta en «Paso a través»: sus hijos van directos al fondo.
            if l.is_group() && l.blend == BlendMode::PassThrough && recortadas.is_empty() {
                if op == 255 {
                    algo |= self.lista(&self.arbol.hijos[i], fondo, prof + 1);
                } else {
                    let mut copia = fondo.clone();
                    if self.lista(&self.arbol.hijos[i], &mut copia, prof + 1) {
                        mezclar_lineal(fondo, &copia, op);
                        algo = true;
                    }
                }
                continue;
            }
            let Some(base) = self.contenido(i, prof) else {
                continue;
            };
            let base: Cow<'_, Tile> = if recortadas.is_empty() {
                base
            } else {
                let mut b = base.into_owned();
                for &j in recortadas {
                    let lj = &capas[j];
                    if !lj.visible || lj.opacity <= 0.0 {
                        continue;
                    }
                    if let Some(t) = self.contenido(j, prof) {
                        fundir_tile(&mut b, &t, lj.opacity_u8(), lj.blend, true);
                    }
                }
                Cow::Owned(b)
            };
            let modo = if l.blend == BlendMode::PassThrough {
                BlendMode::Normal
            } else {
                l.blend
            };
            fundir_tile(fondo, &base, op, modo, false);
            algo = true;
        }
        algo
    }
}

/// `fondo = fondo + (otro − fondo)·op/255`, canal a canal.
fn mezclar_lineal(fondo: &mut Tile, otro: &Tile, op: u8) {
    let op = op as u32;
    for (d, s) in fondo.px.iter_mut().zip(otro.px.iter()) {
        for ch in 0..4 {
            d[ch] = (mul255(d[ch] as u32, 255 - op) + mul255(s[ch] as u32, op)) as u8;
        }
    }
}

/// ¿Alguna capa tiene algo en el tile?
fn hay_contenido(doc: &Document, c: TileCoord, overlay: Option<&dyn TileOverlay>) -> bool {
    overlay.is_some_and(|o| o.touches(c)) || doc.layers.iter().any(|l| l.grid().get(c).is_some())
}

/// Composición de todas las capas visibles en un tile, sobre el papel si es
/// opaco. `None` si no hay nada (el tile es solo papel).
pub fn compose_tile(
    doc: &Document,
    c: TileCoord,
    overlay: Option<&dyn TileOverlay>,
) -> Option<Tile> {
    compose_con(doc, &Arbol::de(doc), c, overlay)
}

fn compose_con(
    doc: &Document,
    arbol: &Arbol,
    c: TileCoord,
    overlay: Option<&dyn TileOverlay>,
) -> Option<Tile> {
    if !hay_contenido(doc, c, overlay) {
        return None;
    }
    let papel = doc.background.to_premul();
    let mut fondo = if papel[3] == 0 {
        Tile::transparent()
    } else {
        Tile::filled(papel)
    };
    let ctx = Ctx {
        doc,
        arbol,
        c,
        overlay,
    };
    ctx.lista(&arbol.raiz, &mut fondo, 0).then_some(fondo)
}

/// Compone varios tiles en paralelo.
pub fn compose_tiles(
    doc: &Document,
    coords: &[TileCoord],
    overlay: Option<&dyn TileOverlay>,
) -> Vec<(TileCoord, Option<Tile>)> {
    let arbol = Arbol::de(doc);
    coords
        .par_iter()
        .map(|&c| (c, compose_con(doc, &arbol, c, overlay)))
        .collect()
}

/// Composición de una sola capa (o carpeta) aislada, sin papel: para las
/// miniaturas del panel y para fusionar.
pub fn compose_layer_tile(doc: &Document, i: usize, c: TileCoord) -> Option<Tile> {
    let arbol = Arbol::de(doc);
    let ctx = Ctx {
        doc,
        arbol: &arbol,
        c,
        overlay: None,
    };
    ctx.contenido(i, 0).map(Cow::into_owned)
}

/// Composición de un conjunto de capas hermanas (índices de abajo arriba)
/// sin papel, respetando recortes y modos: para «Fusionar visibles» y
/// «Fusionar hacia abajo».
pub fn compose_subset(doc: &Document, lista: &[usize], c: TileCoord) -> Option<Tile> {
    let arbol = Arbol::de(doc);
    let ctx = Ctx {
        doc,
        arbol: &arbol,
        c,
        overlay: None,
    };
    let mut t = Tile::transparent();
    ctx.lista(lista, &mut t, 0).then_some(t)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::color::Color;
    use crate::document::Layer;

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

    fn pintar(d: &mut Document, i: usize, x: i32, y: i32, p: Px) {
        d.layers[i]
            .grid_mut()
            .tile_mut(TileCoord::of_pixel(x, y))
            .set(x.rem_euclid(64), y.rem_euclid(64), p);
    }

    #[test]
    fn recorte_y_trama_sobre_el_papel() {
        let mut d = Document::new(64, 64, Color::WHITE, "Base");
        pintar(&mut d, 0, 1, 1, [0, 0, 0, 255]);
        let id = d.new_layer_id();
        let mut l = Layer::raster(id, "Recortada");
        l.clip = true;
        d.layers.push(l);
        pintar(&mut d, 1, 1, 1, [255, 0, 0, 255]);
        pintar(&mut d, 1, 2, 2, [255, 0, 0, 255]);
        let t = compose_tile(&d, TileCoord::new(0, 0), None).unwrap();
        assert_eq!(t.get(1, 1), [255, 0, 0, 255]);
        // Fuera de la base no se ve: queda el papel.
        assert_eq!(t.get(2, 2), [255, 255, 255, 255]);

        // Trama sobre papel blanco: blanco.
        d.layers[1].clip = false;
        d.layers[1].blend = BlendMode::Screen;
        let t = compose_tile(&d, TileCoord::new(0, 0), None).unwrap();
        assert_eq!(t.get(2, 2), [255, 255, 255, 255]);
    }

    #[test]
    fn carpetas() {
        let mut d = Document::new(64, 64, Color::TRANSPARENT, "A");
        let g = d.new_layer_id();
        d.layers[0].parent = Some(g);
        d.layers.push(Layer::group(g, "Carpeta"));
        pintar(&mut d, 0, 3, 3, [10, 20, 30, 255]);
        let t = compose_tile(&d, TileCoord::new(0, 0), None).unwrap();
        assert_eq!(t.get(3, 3), [10, 20, 30, 255]);
        d.layers[1].visible = false;
        assert!(compose_tile(&d, TileCoord::new(0, 0), None).is_none_or(|t| t.get(3, 3)[3] == 0));
        d.layers[1].visible = true;
        d.layers[1].blend = BlendMode::Normal;
        d.layers[1].opacity = 0.5;
        let t = compose_tile(&d, TileCoord::new(0, 0), None).unwrap();
        assert_eq!(t.get(3, 3)[3], 128);
    }
}
