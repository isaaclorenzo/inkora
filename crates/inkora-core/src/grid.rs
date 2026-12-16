//! Cuadrícula dispersa de tiles: solo existen los tiles con contenido.

use rustc_hash::FxHashMap;
use std::sync::Arc;

use crate::rect::IRect;
use crate::tile::{Px, TILE, Tile, TileCoord, TileRef};

#[derive(Clone, Default)]
pub struct TileGrid {
    tiles: FxHashMap<TileCoord, TileRef>,
}

impl TileGrid {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn get(&self, c: TileCoord) -> Option<&TileRef> {
        self.tiles.get(&c)
    }

    /// Tile para escribir: se crea transparente si no existe y se copia si
    /// está compartido con el historial o con una instantánea.
    pub fn tile_mut(&mut self, c: TileCoord) -> &mut Tile {
        let t = self.tiles.entry(c).or_insert_with(Tile::empty_ref);
        Arc::make_mut(t)
    }

    /// Sustituye el tile y devuelve el anterior. `None` lo elimina.
    pub fn set(&mut self, c: TileCoord, t: Option<TileRef>) -> Option<TileRef> {
        match t {
            Some(t) => self.tiles.insert(c, t),
            None => self.tiles.remove(&c),
        }
    }

    pub fn iter(&self) -> impl Iterator<Item = (&TileCoord, &TileRef)> {
        self.tiles.iter()
    }

    pub fn coords(&self) -> impl Iterator<Item = TileCoord> + '_ {
        self.tiles.keys().copied()
    }

    pub fn len(&self) -> usize {
        self.tiles.len()
    }

    pub fn is_empty(&self) -> bool {
        self.tiles.is_empty()
    }

    /// Píxel premultiplicado en coordenadas de documento.
    pub fn pixel(&self, x: i32, y: i32) -> Px {
        let c = TileCoord::of_pixel(x, y);
        match self.tiles.get(&c) {
            Some(t) => t.get(x - c.x * TILE, y - c.y * TILE),
            None => [0; 4],
        }
    }

    /// Caja que contiene todos los tiles.
    pub fn bounds(&self) -> IRect {
        self.tiles
            .keys()
            .fold(IRect::EMPTY, |r, &c| r.union(&IRect::of_tile(c)))
    }

    /// Caja exacta de los píxeles con alfa (vacía si no hay nada).
    pub fn bounds_contenido(&self) -> IRect {
        let mut r = IRect::EMPTY;
        for (c, t) in &self.tiles {
            let (ox, oy) = c.origin();
            let (mut x0, mut y0, mut x1, mut y1) = (TILE, TILE, 0, 0);
            for y in 0..TILE {
                for x in 0..TILE {
                    if t.px[(y * TILE + x) as usize][3] != 0 {
                        x0 = x0.min(x);
                        y0 = y0.min(y);
                        x1 = x1.max(x + 1);
                        y1 = y1.max(y + 1);
                    }
                }
            }
            if x1 > x0 {
                r = r.union(&IRect::new(ox + x0, oy + y0, ox + x1, oy + y1));
            }
        }
        r
    }

    /// Conserva solo los tiles para los que `f` devuelve `true`.
    pub fn retain(&mut self, mut f: impl FnMut(TileCoord) -> bool) {
        self.tiles.retain(|c, _| f(*c));
    }

    /// Memoria aproximada de los píxeles (los tiles compartidos cuentan entero).
    pub fn bytes(&self) -> usize {
        self.tiles.len() * Tile::BYTES
    }

    /// Elimina los tiles indicados que hayan quedado totalmente transparentes.
    pub fn prune(&mut self, coords: impl IntoIterator<Item = TileCoord>) {
        for c in coords {
            if self.tiles.get(&c).is_some_and(|t| t.is_empty()) {
                self.tiles.remove(&c);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copia_al_escribir() {
        let mut g = TileGrid::new();
        let c = TileCoord::new(1, -2);
        g.tile_mut(c).set(3, 4, [10, 20, 30, 255]);
        let instantanea = g.clone();
        g.tile_mut(c).set(3, 4, [1, 2, 3, 255]);
        assert_eq!(instantanea.pixel(64 + 3, -128 + 4), [10, 20, 30, 255]);
        assert_eq!(g.pixel(64 + 3, -128 + 4), [1, 2, 3, 255]);
        // El tile vacío compartido nunca se modifica.
        assert!(Tile::empty_ref().is_empty());
    }

    #[test]
    fn poda() {
        let mut g = TileGrid::new();
        g.tile_mut(TileCoord::new(0, 0));
        g.tile_mut(TileCoord::new(1, 0)).set(0, 0, [0, 0, 0, 1]);
        g.prune([TileCoord::new(0, 0), TileCoord::new(1, 0)]);
        assert_eq!(g.len(), 1);
    }
}
