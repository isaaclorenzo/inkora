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

/// Forma de un globo de diálogo.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum FormaGlobo {
    /// El bocadillo clásico.
    #[default]
    Ovalado,
    /// Pensamiento: nube con burbujas en lugar de cola.
    Nube,
    /// Grito: borde de picos.
    Grito,
    /// Susurro: borde discontinuo.
    Susurro,
    /// Rectángulo de esquinas redondeadas (webtoon).
    Redondeado,
    /// Cartela del narrador: rectángulo sin cola.
    Cartela,
    /// Voz de una máquina, radio o teléfono: borde en zigzag.
    Electrico,
}

impl FormaGlobo {
    pub const TODAS: [FormaGlobo; 7] = [
        Self::Ovalado,
        Self::Nube,
        Self::Grito,
        Self::Susurro,
        Self::Redondeado,
        Self::Cartela,
        Self::Electrico,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Self::Ovalado => "ovalado",
            Self::Nube => "nube",
            Self::Grito => "grito",
            Self::Susurro => "susurro",
            Self::Redondeado => "redondeado",
            Self::Cartela => "cartela",
            Self::Electrico => "electrico",
        }
    }

    pub fn desde_id(s: &str) -> Self {
        Self::TODAS
            .into_iter()
            .find(|a| a.id() == s)
            .unwrap_or_default()
    }

    pub fn nombre(self) -> &'static str {
        match self {
            Self::Ovalado => "Diálogo",
            Self::Nube => "Pensamiento",
            Self::Grito => "Grito",
            Self::Susurro => "Susurro",
            Self::Redondeado => "Webtoon",
            Self::Cartela => "Cartela",
            Self::Electrico => "Radio / máquina",
        }
    }

    /// Lleva cola al crearse.
    pub fn con_cola(self) -> bool {
        self != Self::Cartela
    }
}

/// Globo de diálogo alrededor de un texto. Se ajusta solo al texto: crece
/// mientras se escribe.
#[derive(Clone, Debug, PartialEq)]
pub struct Globo {
    pub forma: FormaGlobo,
    /// Punta de la cola, relativa a la posición del texto (`x`, `y`).
    pub cola: Option<(f32, f32)>,
    /// Grosor del borde en píxeles.
    pub grosor: f32,
    pub borde: Color,
    pub relleno: Color,
    /// Espacio entre el texto y el borde, en veces el tamaño de la letra.
    pub holgura: f32,
}

impl Default for Globo {
    fn default() -> Self {
        Self {
            forma: FormaGlobo::Ovalado,
            cola: None,
            grosor: 4.0,
            borde: Color::BLACK,
            relleno: Color::WHITE,
            holgura: 0.6,
        }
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
    /// Relieve de las letras (onomatopeyas en 3D): desplazamiento en
    /// píxeles hacia abajo a la derecha (0: sin relieve).
    pub relieve: f32,
    pub color_relieve: Color,
    /// Globo de diálogo alrededor del texto.
    pub globo: Option<Globo>,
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
            relieve: 0.0,
            color_relieve: Color::BLACK,
            globo: None,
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
            relieve: self.relieve * s,
            globo: self.globo.as_ref().map(|g| Globo {
                cola: g.cola.map(|(cx, cy)| (cx * s, cy * s)),
                grosor: g.grosor * s,
                ..g.clone()
            }),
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
