//! Tiles de 64×64 píxeles RGBA8 con alfa premultiplicado.

use std::sync::{Arc, OnceLock};

/// Lado de un tile en píxeles.
pub const TILE: i32 = 64;
/// Píxeles por tile.
pub const TILE_PIXELS: usize = (TILE * TILE) as usize;

/// Píxel RGBA8 premultiplicado.
pub type Px = [u8; 4];

#[derive(Clone, PartialEq, Eq)]
pub struct Tile {
    pub px: Box<[Px; TILE_PIXELS]>,
}

pub type TileRef = Arc<Tile>;

impl Tile {
    pub fn transparent() -> Self {
        Self {
            px: Box::new([[0; 4]; TILE_PIXELS]),
        }
    }

    pub fn filled(c: Px) -> Self {
        Self {
            px: Box::new([c; TILE_PIXELS]),
        }
    }

    /// Tile transparente compartido (no se debe modificar: se clona al escribir).
    pub fn empty_ref() -> TileRef {
        static VACIO: OnceLock<TileRef> = OnceLock::new();
        VACIO.get_or_init(|| Arc::new(Tile::transparent())).clone()
    }

    /// Todos los píxeles son transparentes.
    pub fn is_empty(&self) -> bool {
        self.px.iter().all(|p| p[3] == 0)
    }

    #[inline]
    pub fn get(&self, x: i32, y: i32) -> Px {
        self.px[(y * TILE + x) as usize]
    }

    #[inline]
    pub fn set(&mut self, x: i32, y: i32, p: Px) {
        self.px[(y * TILE + x) as usize] = p;
    }

    /// Los bytes del tile, fila a fila (256 bytes por fila).
    pub fn bytes(&self) -> &[u8] {
        self.px.as_flattened()
    }

    pub fn bytes_mut(&mut self) -> &mut [u8] {
        self.px.as_flattened_mut()
    }

    /// Bytes que ocupa un tile en memoria.
    pub const BYTES: usize = TILE_PIXELS * 4;
}

impl std::fmt::Debug for Tile {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "Tile({} px opacos)",
            self.px.iter().filter(|p| p[3] != 0).count()
        )
    }
}

/// Coordenada de un tile (en unidades de tile, no de píxel).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, PartialOrd, Ord)]
pub struct TileCoord {
    pub x: i32,
    pub y: i32,
}

impl TileCoord {
    pub const fn new(x: i32, y: i32) -> Self {
        Self { x, y }
    }

    /// Tile que contiene el píxel (x, y).
    pub fn of_pixel(x: i32, y: i32) -> Self {
        Self {
            x: x.div_euclid(TILE),
            y: y.div_euclid(TILE),
        }
    }

    /// Esquina superior izquierda del tile, en píxeles.
    pub fn origin(self) -> (i32, i32) {
        (self.x * TILE, self.y * TILE)
    }
}
