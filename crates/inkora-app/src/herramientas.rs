//! Herramientas y sus ajustes.

use inkora_brush::{BrushSettings, PressureCurve};
use inkora_core::Color;

use crate::textos as t;

/// Arrastre medido en puntos de pantalla, independiente del zoom y del DPI.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AjustePunta {
    pub herramienta: Herramienta,
    pub origen: egui::Pos2,
    inicial: (f32, f32),
    pub arrastrando: bool,
    pub tomar_color: bool,
}

impl AjustePunta {
    pub fn nuevo(h: Herramienta, origen: egui::Pos2, a: &BrushSettings, tomar_color: bool) -> Self {
        Self {
            herramienta: h,
            origen,
            inicial: (a.size, a.hardness),
            arrastrando: false,
            tomar_color,
        }
    }

    pub fn mover(&mut self, pos: egui::Pos2, a: &mut BrushSettings) {
        let d = pos - self.origen;
        // Absorber el temblor de un clic y pequeños desvíos del eje elegido.
        let delta = |x: f32| x.signum() * (x.abs() - 4.0).max(0.0);
        let (dx, dy) = (delta(d.x), delta(d.y));
        self.arrastrando |= dx != 0.0 || dy != 0.0;
        a.size = (self.inicial.0 * (dx / 90.0).exp2())
            .clamp(BrushSettings::SIZE_MIN, BrushSettings::SIZE_MAX);
        if a.antialias() {
            a.hardness = (self.inicial.1 + dy / 180.0).clamp(0.0, 1.0);
        }
    }

    pub fn cancelar(self, a: &mut BrushSettings) {
        (a.size, a.hardness) = self.inicial;
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Herramienta {
    Pincel,
    Lapiz,
    Borrador,
    Cuentagotas,
    Mano,
    Lupa,
    GirarVista,
}

impl Herramienta {
    pub const TODAS: [Herramienta; 7] = [
        Herramienta::Pincel,
        Herramienta::Lapiz,
        Herramienta::Borrador,
        Herramienta::Cuentagotas,
        Herramienta::Mano,
        Herramienta::Lupa,
        Herramienta::GirarVista,
    ];

    pub fn nombre(self) -> &'static str {
        match self {
            Herramienta::Pincel => t::H_PINCEL,
            Herramienta::Lapiz => t::H_LAPIZ,
            Herramienta::Borrador => t::H_BORRADOR,
            Herramienta::Cuentagotas => t::H_CUENTAGOTAS,
            Herramienta::Mano => t::H_MANO,
            Herramienta::Lupa => t::H_LUPA,
            Herramienta::GirarVista => t::H_GIRAR,
        }
    }
}

pub struct Herramientas {
    pub activa: Herramienta,
    pub pincel: BrushSettings,
    pub lapiz: BrushSettings,
    pub borrador: BrushSettings,
    /// Curva global de la tableta (se aplica a todas las herramientas).
    pub curva: PressureCurve,
    pub color: Color,
    pub color_secundario: Color,
    pub recientes: Vec<Color>,
}

impl Default for Herramientas {
    fn default() -> Self {
        Self {
            activa: Herramienta::Pincel,
            pincel: BrushSettings::pincel(),
            lapiz: BrushSettings::lapiz(),
            borrador: BrushSettings::borrador(),
            curva: PressureCurve::linear(),
            color: Color::rgb(0.08, 0.08, 0.10),
            color_secundario: Color::WHITE,
            recientes: Vec::new(),
        }
    }
}

impl Herramientas {
    /// Ajustes de la herramienta de pintura indicada.
    pub fn ajustes(&self, h: Herramienta) -> Option<&BrushSettings> {
        match h {
            Herramienta::Pincel => Some(&self.pincel),
            Herramienta::Lapiz => Some(&self.lapiz),
            Herramienta::Borrador => Some(&self.borrador),
            _ => None,
        }
    }

    pub fn ajustes_mut(&mut self, h: Herramienta) -> Option<&mut BrushSettings> {
        match h {
            Herramienta::Pincel => Some(&mut self.pincel),
            Herramienta::Lapiz => Some(&mut self.lapiz),
            Herramienta::Borrador => Some(&mut self.borrador),
            _ => None,
        }
    }

    /// Guarda el color en la lista de recientes (sin duplicados, máx. 16).
    pub fn usar_color(&mut self, c: Color) {
        let c8 = c.to_u8();
        self.recientes.retain(|r| r.to_u8() != c8);
        self.recientes.insert(0, c);
        self.recientes.truncate(16);
    }

    pub fn intercambiar_colores(&mut self) {
        std::mem::swap(&mut self.color, &mut self.color_secundario);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arrastrar_en_dos_ejes_y_cancelar() {
        let mut a = BrushSettings::pincel();
        let original = a.clone();
        let o = egui::pos2(100.0, 100.0);
        let mut g = AjustePunta::nuevo(Herramienta::Pincel, o, &a, true);
        g.mover(o + egui::vec2(2.0, -3.0), &mut a);
        assert!(!g.arrastrando && g.tomar_color);
        assert_eq!(a, original);
        g.mover(o + egui::vec2(-94.0, 0.0), &mut a);
        assert!(g.arrastrando);
        assert_eq!(a.size, original.size / 2.0);
        assert_eq!(a.hardness, original.hardness);
        g.mover(o + egui::vec2(94.0, -94.0), &mut a);
        assert_eq!(a.size, original.size * 2.0);
        assert!((a.hardness - 0.3).abs() < 1e-5);
        g.mover(o + egui::vec2(2000.0, 700.0), &mut a);
        assert_eq!((a.size, a.hardness), (BrushSettings::SIZE_MAX, 1.0));
        g.mover(o + egui::vec2(-2000.0, -700.0), &mut a);
        assert_eq!((a.size, a.hardness), (BrushSettings::SIZE_MIN, 0.0));
        g.cancelar(&mut a);
        assert_eq!(a, original);
    }

    #[test]
    fn lapiz_mantiene_el_borde_duro() {
        let mut a = BrushSettings::lapiz();
        let mut g = AjustePunta::nuevo(Herramienta::Lapiz, egui::Pos2::ZERO, &a, false);
        g.mover(egui::pos2(94.0, -300.0), &mut a);
        assert!(!g.tomar_color);
        assert_eq!((a.size, a.hardness), (6.0, 1.0));
    }
}
