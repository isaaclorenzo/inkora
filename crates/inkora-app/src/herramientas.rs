//! Herramientas y sus ajustes.

use inkora_brush::{BrushSettings, PressureCurve};
use inkora_core::Color;

use crate::textos as t;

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
