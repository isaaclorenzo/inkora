//! Entrada de lápiz de Inkora.
//!
//! winit no expone ni la inclinación ni la rotación del lápiz, y agrupa varias
//! muestras por fotograma. Esta capa se engancha a la ventana (subclase Win32)
//! y lee `WM_POINTER` con todo su historial, de modo que el motor de pincel
//! recibe cada muestra que entrega la tableta, con presión, inclinación,
//! rotación, botones y marca de tiempo de alta resolución.

#[cfg(windows)]
mod windows_ink;

#[cfg(windows)]
pub use windows_ink::PenInput;

/// Qué dispositivo produjo la muestra.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PointerKind {
    Pen,
    Mouse,
    Touch,
}

/// Momento del trazo al que pertenece la muestra.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PenPhase {
    /// El lápiz está en rango pero sin tocar la superficie.
    Hover,
    /// Primer contacto.
    Down,
    /// Arrastre en contacto.
    Move,
    /// Se levanta el lápiz.
    Up,
    /// El lápiz salió del rango de la tableta o de la ventana.
    Leave,
    /// El sistema canceló el contacto (pérdida de captura, cambio de ventana...).
    Cancel,
}

/// Una muestra del lápiz (o del ratón), en píxeles físicos del área cliente.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PenSample {
    pub x: f64,
    pub y: f64,
    /// 0..=1
    pub pressure: f32,
    /// Grados, -90..=90 (positivo hacia la derecha).
    pub tilt_x: f32,
    /// Grados, -90..=90 (positivo hacia el usuario).
    pub tilt_y: f32,
    /// Grados, 0..360 (giro del lápiz sobre su eje).
    pub rotation: f32,
    /// Marca de tiempo en microsegundos del reloj de alta resolución (QPC).
    pub time_us: u64,
    pub kind: PointerKind,
    pub phase: PenPhase,
    /// Extremo goma del lápiz o botón de borrar pulsado.
    pub eraser: bool,
    /// Botón lateral del lápiz.
    pub barrel: bool,
}

impl PenSample {
    pub fn mouse(x: f64, y: f64, phase: PenPhase) -> Self {
        Self {
            x,
            y,
            pressure: if matches!(phase, PenPhase::Hover | PenPhase::Leave) {
                0.0
            } else {
                1.0
            },
            tilt_x: 0.0,
            tilt_y: 0.0,
            rotation: 0.0,
            time_us: now_us(),
            kind: PointerKind::Mouse,
            phase,
            eraser: false,
            barrel: false,
        }
    }

    pub fn in_contact(&self) -> bool {
        matches!(self.phase, PenPhase::Down | PenPhase::Move)
    }
}

/// Microsegundos del reloj de alta resolución, comparables con [`PenSample::time_us`].
#[cfg(windows)]
pub fn now_us() -> u64 {
    windows_ink::qpc_to_us(windows_ink::qpc_now())
}

#[cfg(not(windows))]
pub fn now_us() -> u64 {
    use std::sync::OnceLock;
    use std::time::Instant;
    static T0: OnceLock<Instant> = OnceLock::new();
    T0.get_or_init(Instant::now).elapsed().as_micros() as u64
}
