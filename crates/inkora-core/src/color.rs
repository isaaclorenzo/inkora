//! Color en sRGB con alfa recto (no premultiplicado), componentes 0..=1.

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Color {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl Color {
    pub const BLACK: Color = Color::rgb(0.0, 0.0, 0.0);
    pub const WHITE: Color = Color::rgb(1.0, 1.0, 1.0);
    pub const TRANSPARENT: Color = Color {
        r: 0.0,
        g: 0.0,
        b: 0.0,
        a: 0.0,
    };

    pub const fn rgb(r: f32, g: f32, b: f32) -> Self {
        Self { r, g, b, a: 1.0 }
    }

    pub fn from_u8(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self {
            r: r as f32 / 255.0,
            g: g as f32 / 255.0,
            b: b as f32 / 255.0,
            a: a as f32 / 255.0,
        }
    }

    /// Píxel RGBA8 premultiplicado.
    pub fn to_premul(self) -> [u8; 4] {
        let a = self.a.clamp(0.0, 1.0);
        let q = |c: f32| (c.clamp(0.0, 1.0) * a * 255.0 + 0.5) as u8;
        [q(self.r), q(self.g), q(self.b), (a * 255.0 + 0.5) as u8]
    }

    /// Desde un píxel premultiplicado.
    pub fn from_premul(p: [u8; 4]) -> Self {
        if p[3] == 0 {
            return Color::TRANSPARENT;
        }
        let a = p[3] as f32 / 255.0;
        let u = |c: u8| (c as f32 / 255.0 / a).min(1.0);
        Self {
            r: u(p[0]),
            g: u(p[1]),
            b: u(p[2]),
            a,
        }
    }

    pub fn to_u8(self) -> [u8; 4] {
        let q = |c: f32| (c.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
        [q(self.r), q(self.g), q(self.b), q(self.a)]
    }

    /// Tono (0..360), saturación y valor (0..1).
    pub fn to_hsv(self) -> (f32, f32, f32) {
        let max = self.r.max(self.g).max(self.b);
        let min = self.r.min(self.g).min(self.b);
        let d = max - min;
        let h = if d <= f32::EPSILON {
            0.0
        } else if max == self.r {
            60.0 * ((self.g - self.b) / d).rem_euclid(6.0)
        } else if max == self.g {
            60.0 * ((self.b - self.r) / d + 2.0)
        } else {
            60.0 * ((self.r - self.g) / d + 4.0)
        };
        let s = if max <= f32::EPSILON { 0.0 } else { d / max };
        (h, s, max)
    }

    pub fn from_hsv(h: f32, s: f32, v: f32, a: f32) -> Self {
        let h = h.rem_euclid(360.0) / 60.0;
        let c = v * s;
        let x = c * (1.0 - (h % 2.0 - 1.0).abs());
        let (r, g, b) = match h as i32 {
            0 => (c, x, 0.0),
            1 => (x, c, 0.0),
            2 => (0.0, c, x),
            3 => (0.0, x, c),
            4 => (x, 0.0, c),
            _ => (c, 0.0, x),
        };
        let m = v - c;
        Self {
            r: r + m,
            g: g + m,
            b: b + m,
            a,
        }
    }

    /// Tono (0..360), saturación y luminosidad (0..1).
    pub fn to_hsl(self) -> (f32, f32, f32) {
        let (h, _, _) = self.to_hsv();
        let max = self.r.max(self.g).max(self.b);
        let min = self.r.min(self.g).min(self.b);
        let l = (max + min) / 2.0;
        let d = max - min;
        let s = if d <= f32::EPSILON {
            0.0
        } else {
            d / (1.0 - (2.0 * l - 1.0).abs())
        };
        (h, s.clamp(0.0, 1.0), l)
    }

    pub fn from_hsl(h: f32, s: f32, l: f32, a: f32) -> Self {
        let v = l + s * l.min(1.0 - l);
        let sv = if v <= f32::EPSILON {
            0.0
        } else {
            2.0 * (1.0 - l / v)
        };
        Self::from_hsv(h, sv, v, a)
    }

    pub fn to_hex(self) -> String {
        let [r, g, b, _] = self.to_u8();
        format!("{r:02X}{g:02X}{b:02X}")
    }

    pub fn from_hex(s: &str) -> Option<Self> {
        let s = s.trim().trim_start_matches('#');
        if s.len() != 6 || !s.is_ascii() {
            return None;
        }
        let v = u32::from_str_radix(s, 16).ok()?;
        Some(Self::from_u8((v >> 16) as u8, (v >> 8) as u8, v as u8, 255))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn premul_ida_y_vuelta() {
        let c = Color::from_u8(200, 100, 50, 128);
        let p = c.to_premul();
        assert_eq!(p[3], 128);
        let d = Color::from_premul(p);
        assert!((d.r - c.r).abs() < 0.01 && (d.g - c.g).abs() < 0.01 && (d.b - c.b).abs() < 0.01);
    }

    #[test]
    fn hsv_y_hsl() {
        for &(r, g, b) in &[
            (1.0, 0.0, 0.0),
            (0.2, 0.6, 0.9),
            (0.5, 0.5, 0.5),
            (0.9, 0.8, 0.1),
        ] {
            let c = Color::rgb(r, g, b);
            let (h, s, v) = c.to_hsv();
            let d = Color::from_hsv(h, s, v, 1.0);
            assert!((d.r - r).abs() < 1e-4 && (d.g - g).abs() < 1e-4 && (d.b - b).abs() < 1e-4);
            let (h, s, l) = c.to_hsl();
            let d = Color::from_hsl(h, s, l, 1.0);
            assert!(
                (d.r - r).abs() < 1e-4 && (d.g - g).abs() < 1e-4 && (d.b - b).abs() < 1e-4,
                "{c:?} -> {d:?}"
            );
        }
    }

    #[test]
    fn hex() {
        assert_eq!(Color::from_hex("#FF8000").unwrap().to_hex(), "FF8000");
        assert!(Color::from_hex("zz").is_none());
    }
}
