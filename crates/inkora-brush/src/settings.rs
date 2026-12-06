//! Ajustes de cada herramienta de pintura.

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum BrushKind {
    /// Punta suave con antialias.
    Pincel,
    /// Punta dura, sin antialias.
    Lapiz,
    /// Borra con la forma del pincel.
    Borrador,
}

#[derive(Clone, Debug, PartialEq)]
pub struct BrushSettings {
    pub kind: BrushKind,
    /// Diámetro en píxeles con presión máxima.
    pub size: f32,
    /// Fracción del diámetro con presión mínima (0..=1).
    pub min_size: f32,
    /// Opacidad máxima del trazo (0..=1).
    pub opacity: f32,
    /// Cantidad de pintura que deja cada estampación (0..=1).
    pub flow: f32,
    /// Dureza del borde (0 = muy suave, 1 = duro).
    pub hardness: f32,
    /// Separación entre estampaciones, en fracción del diámetro.
    pub spacing: f32,
    /// Suavizado del trazo (0..=1).
    pub smoothing: f32,
    pub size_pressure: bool,
    pub opacity_pressure: bool,
    pub flow_pressure: bool,
}

impl BrushSettings {
    pub fn pincel() -> Self {
        Self {
            kind: BrushKind::Pincel,
            size: 18.0,
            min_size: 0.1,
            opacity: 1.0,
            flow: 1.0,
            hardness: 0.8,
            spacing: 0.08,
            smoothing: 0.25,
            size_pressure: true,
            opacity_pressure: false,
            flow_pressure: false,
        }
    }

    pub fn lapiz() -> Self {
        Self {
            kind: BrushKind::Lapiz,
            size: 3.0,
            min_size: 0.3,
            opacity: 1.0,
            flow: 1.0,
            hardness: 1.0,
            spacing: 0.1,
            smoothing: 0.15,
            size_pressure: true,
            opacity_pressure: true,
            flow_pressure: false,
        }
    }

    pub fn borrador() -> Self {
        Self {
            kind: BrushKind::Borrador,
            size: 40.0,
            min_size: 0.3,
            opacity: 1.0,
            flow: 1.0,
            hardness: 0.6,
            spacing: 0.08,
            smoothing: 0.1,
            size_pressure: true,
            opacity_pressure: false,
            flow_pressure: false,
        }
    }

    pub fn antialias(&self) -> bool {
        self.kind != BrushKind::Lapiz
    }

    pub fn erases(&self) -> bool {
        self.kind == BrushKind::Borrador
    }

    pub const SIZE_MIN: f32 = 0.5;
    pub const SIZE_MAX: f32 = 2000.0;
}
