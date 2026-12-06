//! Rectángulos enteros en píxeles, semiabiertos: [x0, x1) × [y0, y1).

use crate::tile::{TILE, TileCoord};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct IRect {
    pub x0: i32,
    pub y0: i32,
    pub x1: i32,
    pub y1: i32,
}

impl IRect {
    pub const EMPTY: IRect = IRect {
        x0: 0,
        y0: 0,
        x1: 0,
        y1: 0,
    };

    pub const fn new(x0: i32, y0: i32, x1: i32, y1: i32) -> Self {
        Self { x0, y0, x1, y1 }
    }

    pub fn from_size(w: u32, h: u32) -> Self {
        Self::new(0, 0, w as i32, h as i32)
    }

    /// Rectángulo que cubre un círculo (o caja) de coma flotante.
    pub fn around(cx: f32, cy: f32, r: f32) -> Self {
        Self::new(
            (cx - r).floor() as i32 - 1,
            (cy - r).floor() as i32 - 1,
            (cx + r).ceil() as i32 + 2,
            (cy + r).ceil() as i32 + 2,
        )
    }

    pub fn is_empty(&self) -> bool {
        self.x1 <= self.x0 || self.y1 <= self.y0
    }

    pub fn width(&self) -> i32 {
        (self.x1 - self.x0).max(0)
    }

    pub fn height(&self) -> i32 {
        (self.y1 - self.y0).max(0)
    }

    pub fn union(&self, o: &IRect) -> IRect {
        if self.is_empty() {
            return *o;
        }
        if o.is_empty() {
            return *self;
        }
        IRect::new(
            self.x0.min(o.x0),
            self.y0.min(o.y0),
            self.x1.max(o.x1),
            self.y1.max(o.y1),
        )
    }

    pub fn intersect(&self, o: &IRect) -> IRect {
        let r = IRect::new(
            self.x0.max(o.x0),
            self.y0.max(o.y0),
            self.x1.min(o.x1),
            self.y1.min(o.y1),
        );
        if r.is_empty() { IRect::EMPTY } else { r }
    }

    pub fn contains(&self, x: i32, y: i32) -> bool {
        x >= self.x0 && x < self.x1 && y >= self.y0 && y < self.y1
    }

    /// Tiles que toca el rectángulo.
    pub fn tiles(&self) -> impl Iterator<Item = TileCoord> + use<> {
        let (tx0, ty0, tx1, ty1) = if self.is_empty() {
            (0, 0, 0, 0)
        } else {
            (
                self.x0.div_euclid(TILE),
                self.y0.div_euclid(TILE),
                (self.x1 - 1).div_euclid(TILE) + 1,
                (self.y1 - 1).div_euclid(TILE) + 1,
            )
        };
        (ty0..ty1).flat_map(move |y| (tx0..tx1).map(move |x| TileCoord::new(x, y)))
    }

    /// Rectángulo en píxeles de un tile.
    pub fn of_tile(c: TileCoord) -> IRect {
        let (x, y) = c.origin();
        IRect::new(x, y, x + TILE, y + TILE)
    }
}
