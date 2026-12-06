//! Modos de fusión de capa.
//!
//! Fórmulas de la especificación W3C «Compositing and Blending Level 1», que
//! son las que usan Photoshop, Krita y Clip Studio. Los píxeles llegan en
//! RGBA8 premultiplicado; los modos distintos de «Normal» se calculan en
//! coma flotante.

use crate::compose::over_px;
use crate::tile::{Px, Tile};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Hash)]
pub enum BlendMode {
    #[default]
    Normal,
    /// Solo para carpetas: los hijos se funden directamente con lo de debajo.
    PassThrough,
    Multiply,
    Screen,
    Overlay,
    Darken,
    Lighten,
    ColorDodge,
    ColorBurn,
    LinearDodge,
    LinearBurn,
    HardLight,
    SoftLight,
    VividLight,
    LinearLight,
    PinLight,
    HardMix,
    Difference,
    Exclusion,
    Subtract,
    Divide,
    Hue,
    Saturation,
    Color,
    Luminosity,
    DarkerColor,
    LighterColor,
}

impl BlendMode {
    /// Modos que se ofrecen para capas, agrupados como en Photoshop.
    pub const GRUPOS: &'static [&'static [BlendMode]] = &[
        &[BlendMode::Normal],
        &[
            BlendMode::Darken,
            BlendMode::Multiply,
            BlendMode::ColorBurn,
            BlendMode::LinearBurn,
            BlendMode::DarkerColor,
        ],
        &[
            BlendMode::Lighten,
            BlendMode::Screen,
            BlendMode::ColorDodge,
            BlendMode::LinearDodge,
            BlendMode::LighterColor,
        ],
        &[
            BlendMode::Overlay,
            BlendMode::SoftLight,
            BlendMode::HardLight,
            BlendMode::VividLight,
            BlendMode::LinearLight,
            BlendMode::PinLight,
            BlendMode::HardMix,
        ],
        &[
            BlendMode::Difference,
            BlendMode::Exclusion,
            BlendMode::Subtract,
            BlendMode::Divide,
        ],
        &[
            BlendMode::Hue,
            BlendMode::Saturation,
            BlendMode::Color,
            BlendMode::Luminosity,
        ],
    ];

    /// Nombre estable para guardar en archivos.
    pub fn clave(self) -> &'static str {
        use BlendMode::*;
        match self {
            Normal => "normal",
            PassThrough => "pass-through",
            Multiply => "multiply",
            Screen => "screen",
            Overlay => "overlay",
            Darken => "darken",
            Lighten => "lighten",
            ColorDodge => "color-dodge",
            ColorBurn => "color-burn",
            LinearDodge => "linear-dodge",
            LinearBurn => "linear-burn",
            HardLight => "hard-light",
            SoftLight => "soft-light",
            VividLight => "vivid-light",
            LinearLight => "linear-light",
            PinLight => "pin-light",
            HardMix => "hard-mix",
            Difference => "difference",
            Exclusion => "exclusion",
            Subtract => "subtract",
            Divide => "divide",
            Hue => "hue",
            Saturation => "saturation",
            Color => "color",
            Luminosity => "luminosity",
            DarkerColor => "darker-color",
            LighterColor => "lighter-color",
        }
    }

    /// Lee un nombre guardado; los desconocidos caen en «Normal».
    pub fn de_clave(s: &str) -> BlendMode {
        Self::todos()
            .find(|m| m.clave() == s)
            .unwrap_or(BlendMode::Normal)
    }

    pub fn todos() -> impl Iterator<Item = BlendMode> {
        std::iter::once(BlendMode::PassThrough)
            .chain(Self::GRUPOS.iter().flat_map(|g| g.iter().copied()))
    }

    /// Nombre en la interfaz.
    pub fn nombre(self) -> &'static str {
        use BlendMode::*;
        match self {
            Normal => "Normal",
            PassThrough => "Paso a través",
            Multiply => "Multiplicar",
            Screen => "Trama",
            Overlay => "Superponer",
            Darken => "Oscurecer",
            Lighten => "Aclarar",
            ColorDodge => "Sobreexponer color",
            ColorBurn => "Subexponer color",
            LinearDodge => "Añadir (sobreexp. lineal)",
            LinearBurn => "Subexposición lineal",
            HardLight => "Luz fuerte",
            SoftLight => "Luz suave",
            VividLight => "Luz intensa",
            LinearLight => "Luz lineal",
            PinLight => "Luz focal",
            HardMix => "Mezcla definida",
            Difference => "Diferencia",
            Exclusion => "Exclusión",
            Subtract => "Restar",
            Divide => "Dividir",
            Hue => "Tono",
            Saturation => "Saturación",
            Color => "Color",
            Luminosity => "Luminosidad",
            DarkerColor => "Color más oscuro",
            LighterColor => "Color más claro",
        }
    }
}

/// Mezcla de un canal: `b` = fondo, `s` = fuente, ambos en 0..=1 sin premultiplicar.
#[inline]
fn canal(m: BlendMode, b: f32, s: f32) -> f32 {
    use BlendMode::*;
    match m {
        Multiply => b * s,
        Screen => b + s - b * s,
        Overlay => canal(HardLight, s, b),
        Darken => b.min(s),
        Lighten => b.max(s),
        ColorDodge => {
            if b <= 0.0 {
                0.0
            } else if s >= 1.0 {
                1.0
            } else {
                (b / (1.0 - s)).min(1.0)
            }
        }
        ColorBurn => {
            if b >= 1.0 {
                1.0
            } else if s <= 0.0 {
                0.0
            } else {
                1.0 - ((1.0 - b) / s).min(1.0)
            }
        }
        LinearDodge => (b + s).min(1.0),
        LinearBurn => (b + s - 1.0).max(0.0),
        HardLight => {
            if s <= 0.5 {
                b * 2.0 * s
            } else {
                let s2 = 2.0 * s - 1.0;
                b + s2 - b * s2
            }
        }
        SoftLight => {
            if s <= 0.5 {
                b - (1.0 - 2.0 * s) * b * (1.0 - b)
            } else {
                let d = if b <= 0.25 {
                    ((16.0 * b - 12.0) * b + 4.0) * b
                } else {
                    b.sqrt()
                };
                b + (2.0 * s - 1.0) * (d - b)
            }
        }
        VividLight => {
            if s <= 0.5 {
                canal(ColorBurn, b, 2.0 * s)
            } else {
                canal(ColorDodge, b, 2.0 * s - 1.0)
            }
        }
        LinearLight => (b + 2.0 * s - 1.0).clamp(0.0, 1.0),
        PinLight => {
            if s <= 0.5 {
                b.min(2.0 * s)
            } else {
                b.max(2.0 * s - 1.0)
            }
        }
        HardMix => {
            if canal(VividLight, b, s) < 0.5 {
                0.0
            } else {
                1.0
            }
        }
        Difference => (b - s).abs(),
        Exclusion => b + s - 2.0 * b * s,
        Subtract => (b - s).max(0.0),
        Divide => {
            if s <= 0.0 {
                if b > 0.0 { 1.0 } else { 0.0 }
            } else {
                (b / s).min(1.0)
            }
        }
        _ => s,
    }
}

#[inline]
fn lum(c: [f32; 3]) -> f32 {
    0.3 * c[0] + 0.59 * c[1] + 0.11 * c[2]
}

fn clip_color(c: [f32; 3]) -> [f32; 3] {
    let l = lum(c);
    let n = c[0].min(c[1]).min(c[2]);
    let x = c[0].max(c[1]).max(c[2]);
    let mut r = c;
    if n < 0.0 {
        let d = (l - n).max(1e-6);
        for v in &mut r {
            *v = l + (*v - l) * l / d;
        }
    }
    if x > 1.0 {
        let d = (x - l).max(1e-6);
        for v in &mut r {
            *v = l + (*v - l) * (1.0 - l) / d;
        }
    }
    r
}

fn set_lum(c: [f32; 3], l: f32) -> [f32; 3] {
    let d = l - lum(c);
    clip_color([c[0] + d, c[1] + d, c[2] + d])
}

fn sat(c: [f32; 3]) -> f32 {
    c[0].max(c[1]).max(c[2]) - c[0].min(c[1]).min(c[2])
}

fn set_sat(c: [f32; 3], s: f32) -> [f32; 3] {
    let mx = c[0].max(c[1]).max(c[2]);
    let mn = c[0].min(c[1]).min(c[2]);
    if mx - mn <= 1e-6 {
        return [0.0; 3];
    }
    let mut r = [0.0; 3];
    for i in 0..3 {
        r[i] = (c[i] - mn) * s / (mx - mn);
    }
    r
}

/// Mezcla completa (incluidos los modos no separables).
#[inline]
pub fn mezclar(m: BlendMode, b: [f32; 3], s: [f32; 3]) -> [f32; 3] {
    use BlendMode::*;
    match m {
        Hue => set_lum(set_sat(s, sat(b)), lum(b)),
        Saturation => set_lum(set_sat(b, sat(s)), lum(b)),
        Color => set_lum(s, lum(b)),
        Luminosity => set_lum(b, lum(s)),
        DarkerColor => {
            if lum(s) < lum(b) {
                s
            } else {
                b
            }
        }
        LighterColor => {
            if lum(s) > lum(b) {
                s
            } else {
                b
            }
        }
        _ => [
            canal(m, b[0], s[0]),
            canal(m, b[1], s[1]),
            canal(m, b[2], s[2]),
        ],
    }
}

/// Funde un píxel `s` sobre `d` con el modo y la opacidad (0..=255).
/// Con `atop`, el alfa del resultado es el de `d` (máscara de recorte).
#[inline]
pub fn fundir_px(d: &mut Px, s: Px, op: u32, modo: BlendMode, atop: bool) {
    if !atop && matches!(modo, BlendMode::Normal | BlendMode::PassThrough) {
        over_px(d, s, op);
        return;
    }
    if s[3] == 0 || op == 0 {
        return;
    }
    let ab = d[3] as f32 / 255.0;
    if atop && ab <= 0.0 {
        return;
    }
    let as_ = s[3] as f32 / 255.0 * (op as f32 / 255.0);
    let cs = [
        s[0] as f32 / s[3] as f32,
        s[1] as f32 / s[3] as f32,
        s[2] as f32 / s[3] as f32,
    ];
    let cb = if d[3] == 0 {
        [0.0; 3]
    } else {
        [
            d[0] as f32 / d[3] as f32,
            d[1] as f32 / d[3] as f32,
            d[2] as f32 / d[3] as f32,
        ]
    };
    let mezcla = if matches!(modo, BlendMode::Normal | BlendMode::PassThrough) {
        cs
    } else {
        mezclar(modo, cb, cs)
    };
    let (fa, fb, ao) = if atop {
        (ab, 1.0 - as_, ab)
    } else {
        (1.0, 1.0 - as_, as_ + ab * (1.0 - as_))
    };
    for i in 0..3 {
        let cs2 = (1.0 - ab) * cs[i] + ab * mezcla[i];
        let co = as_ * fa * cs2 + ab * fb * cb[i];
        d[i] = (co.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
    }
    d[3] = (ao.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
    // El premultiplicado nunca puede superar el alfa.
    for i in 0..3 {
        d[i] = d[i].min(d[3]);
    }
}

/// Funde un tile entero.
pub fn fundir_tile(dst: &mut Tile, src: &Tile, opacidad: u8, modo: BlendMode, atop: bool) {
    let op = opacidad as u32;
    for (d, s) in dst.px.iter_mut().zip(src.px.iter()) {
        fundir_px(d, *s, op, modo, atop);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn multiplicar_sobre_blanco_y_negro() {
        let mut d = [255, 255, 255, 255];
        fundir_px(&mut d, [128, 64, 0, 255], 255, BlendMode::Multiply, false);
        assert_eq!(d, [128, 64, 0, 255]);
        let mut d = [0, 0, 0, 255];
        fundir_px(&mut d, [128, 64, 0, 255], 255, BlendMode::Screen, false);
        assert_eq!(d, [128, 64, 0, 255]);
    }

    #[test]
    fn sobre_transparente_es_normal() {
        for m in BlendMode::todos() {
            let mut d = [0, 0, 0, 0];
            fundir_px(&mut d, [100, 50, 25, 200], 255, m, false);
            assert_eq!(d, [100, 50, 25, 200], "{m:?}");
        }
    }

    #[test]
    fn recorte_conserva_alfa() {
        let mut d = [0, 0, 100, 100];
        fundir_px(&mut d, [255, 0, 0, 255], 255, BlendMode::Normal, true);
        assert_eq!(d, [100, 0, 0, 100]);
        let mut d = [0, 0, 0, 0];
        fundir_px(&mut d, [255, 0, 0, 255], 255, BlendMode::Normal, true);
        assert_eq!(d, [0, 0, 0, 0]);
    }

    #[test]
    fn claves_ida_y_vuelta() {
        for m in BlendMode::todos() {
            assert_eq!(BlendMode::de_clave(m.clave()), m);
        }
    }
}
