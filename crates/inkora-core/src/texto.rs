//! Texto editable de una capa de texto.
//!
//! Una capa de texto es una capa normal cuyos píxeles se generan a partir de
//! un [`Texto`]. El texto es una propiedad más de la capa (como el nombre o
//! la opacidad), así que el historial, duplicar y guardar lo conservan sin
//! nada especial. La regla que mantiene todo coherente: si algo cambia los
//! píxeles de la capa sin pasar por el texto (pintar, filtros, girar...), la
//! capa deja de ser de texto («se rasteriza»).

use crate::color::Color;
use crate::transform::Afin;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Alineacion {
    #[default]
    Izquierda,
    Centro,
    Derecha,
}

impl Alineacion {
    pub const TODAS: [Alineacion; 3] = [Self::Izquierda, Self::Centro, Self::Derecha];

    pub fn id(self) -> &'static str {
        match self {
            Self::Izquierda => "izquierda",
            Self::Centro => "centro",
            Self::Derecha => "derecha",
        }
    }

    pub fn desde_id(s: &str) -> Self {
        Self::TODAS
            .into_iter()
            .find(|a| a.id() == s)
            .unwrap_or_default()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Texto {
    pub contenido: String,
    /// Nombre de la familia tipográfica.
    pub familia: String,
    /// Tamaño del cuerpo en píxeles del documento.
    pub tam: f32,
    pub color: Color,
    pub negrita: bool,
    pub cursiva: bool,
    pub alineacion: Alineacion,
    /// Distancia entre líneas, en veces el tamaño (1,2 es lo normal).
    pub interlineado: f32,
    /// Espacio extra entre letras, en fracciones del tamaño.
    pub espaciado: f32,
    /// Escritura vertical (columnas de derecha a izquierda, como el manga).
    pub vertical: bool,
    /// Ancho de la caja (alto en vertical): el texto se parte en líneas al
    /// llegar a él. `None`: solo se parte con los saltos de línea.
    pub caja: Option<f32>,
    /// Esquina superior izquierda (en vertical, superior derecha) del texto.
    pub x: f32,
    pub y: f32,
    /// Grosor del contorno en píxeles (0: sin contorno).
    pub contorno: f32,
    pub color_contorno: Color,
}

impl Default for Texto {
    fn default() -> Self {
        Self {
            contenido: String::new(),
            familia: "Comic Neue".into(),
            tam: 48.0,
            color: Color::BLACK,
            negrita: false,
            cursiva: false,
            alineacion: Alineacion::Izquierda,
            interlineado: 1.2,
            espaciado: 0.0,
            vertical: false,
            caja: None,
            x: 0.0,
            y: 0.0,
            contorno: 0.0,
            color_contorno: Color::WHITE,
        }
    }
}

impl Texto {
    /// Nombre corto para la capa: la primera línea del texto.
    pub fn nombre_capa(&self) -> String {
        let linea = self.contenido.lines().find(|l| !l.trim().is_empty());
        let linea = linea.unwrap_or("").trim();
        let mut n: String = linea.chars().take(28).collect();
        if linea.chars().count() > 28 {
            n.push('…');
        }
        n
    }

    /// El mismo texto tras transformar el lienzo con `m`, si la
    /// transformación lo permite sin deformarlo (traslación y escala
    /// uniforme sin giro). `None`: hay que rasterizar la capa.
    pub fn transformado(&self, m: &Afin) -> Option<Texto> {
        let uniforme = m.b.abs() < 1e-9
            && m.c.abs() < 1e-9
            && m.a > 0.0
            && (m.a - m.d).abs() < 1e-6 * m.a.max(1.0);
        if !uniforme {
            return None;
        }
        let s = m.a as f32;
        let (x, y) = m.aplicar((self.x as f64, self.y as f64));
        Some(Texto {
            x: x as f32,
            y: y as f32,
            tam: self.tam * s,
            caja: self.caja.map(|c| c * s),
            contorno: self.contorno * s,
            ..self.clone()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transformar_solo_si_no_deforma() {
        let t = Texto {
            x: 10.0,
            y: 20.0,
            tam: 30.0,
            caja: Some(100.0),
            ..Default::default()
        };
        let m = Afin::traslacion(-5.0, 7.0);
        let r = t.transformado(&m).unwrap();
        assert_eq!((r.x, r.y, r.tam), (5.0, 27.0, 30.0));
        let r = t.transformado(&Afin::escala(2.0, 2.0)).unwrap();
        assert_eq!((r.x, r.y, r.tam, r.caja), (20.0, 40.0, 60.0, Some(200.0)));
        assert!(t.transformado(&Afin::escala(-1.0, 1.0)).is_none());
        assert!(t.transformado(&Afin::escala(2.0, 1.0)).is_none());
        assert!(t.transformado(&Afin::rotacion(0.3)).is_none());
    }

    #[test]
    fn nombre_de_la_capa() {
        let t = Texto {
            contenido: "\n  ¡BOOM!  \nsegunda".into(),
            ..Default::default()
        };
        assert_eq!(t.nombre_capa(), "¡BOOM!");
    }
}
