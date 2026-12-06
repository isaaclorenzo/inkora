//! Biblioteca de pinceles: los que trae Inkora y los del usuario.
//!
//! Los pinceles integrados imitan los tipos de herramienta que usan los
//! dibujantes en Krita, Clip Studio Paint o Photoshop (lápices, tintas,
//! rotuladores, acuarelas, óleos, aerógrafos, difuminos y pinceles de
//! decoración), pero están hechos desde cero con las puntas y texturas de
//! [`crate::generador`].

use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::generador;
use crate::settings::{BrushSettings, ModoAngulo, ModoEstabilizador, ModoPincel, ModoTextura};
use crate::tip::Recursos;

/// Un pincel con nombre.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Pincel {
    /// Identificador estable (no cambia al renombrar).
    pub id: String,
    pub nombre: String,
    pub categoria: String,
    #[serde(default)]
    pub ajustes: BrushSettings,
    /// Hecho o importado por el usuario (se puede borrar).
    #[serde(skip)]
    pub de_usuario: bool,
}

/// Categorías en el orden en que se muestran.
pub const CATEGORIAS: &[&str] = &[
    "Lápiz",
    "Tinta",
    "Manga",
    "Rotulador",
    "Pintura",
    "Acuarela",
    "Aerógrafo",
    "Difuminar",
    "Textura",
    "Decoración",
    "Efectos",
    "Borrador",
];

#[derive(Default, Clone)]
pub struct Biblioteca {
    pub pinceles: Vec<Pincel>,
    pub recursos: Recursos,
}

impl Biblioteca {
    /// Pinceles, puntas y texturas que vienen con Inkora.
    pub fn integrada() -> Self {
        let mut recursos = Recursos::default();
        for (id, p) in generador::puntas() {
            recursos.puntas.insert(id.to_string(), Arc::new(p));
        }
        for (id, t) in generador::texturas() {
            recursos.texturas.insert(id.to_string(), Arc::new(t));
        }
        for (id, p) in crate::paquete::puntas() {
            recursos.puntas.insert(id, Arc::new(p));
        }
        Self {
            pinceles: integrados(),
            recursos,
        }
    }

    pub fn buscar(&self, id: &str) -> Option<&Pincel> {
        self.pinceles.iter().find(|p| p.id == id)
    }

    pub fn posicion(&self, id: &str) -> Option<usize> {
        self.pinceles.iter().position(|p| p.id == id)
    }

    /// Categorías con al menos un pincel, en orden.
    pub fn categorias(&self) -> Vec<String> {
        let mut v: Vec<String> = CATEGORIAS
            .iter()
            .filter(|c| self.pinceles.iter().any(|p| p.categoria == **c))
            .map(|c| c.to_string())
            .collect();
        for p in &self.pinceles {
            if !v.contains(&p.categoria) {
                v.push(p.categoria.clone());
            }
        }
        v
    }

    /// Añade o reemplaza un pincel del usuario.
    pub fn poner(&mut self, mut p: Pincel) {
        p.de_usuario = true;
        match self.posicion(&p.id) {
            Some(i) => self.pinceles[i] = p,
            None => self.pinceles.push(p),
        }
    }

    /// Un identificador libre basado en `base`.
    pub fn id_libre(&self, base: &str) -> String {
        let limpio: String = base
            .chars()
            .map(|c| {
                if c.is_alphanumeric() {
                    c.to_ascii_lowercase()
                } else {
                    '-'
                }
            })
            .collect();
        let limpio = limpio.trim_matches('-');
        let base = if limpio.is_empty() { "pincel" } else { limpio };
        let mut id = format!("usuario-{base}");
        let mut n = 2;
        while self.posicion(&id).is_some() {
            id = format!("usuario-{base}-{n}");
            n += 1;
        }
        id
    }
}

fn p(id: &str, nombre: &str, categoria: &str, ajustes: BrushSettings) -> Pincel {
    Pincel {
        id: id.into(),
        nombre: nombre.into(),
        categoria: categoria.into(),
        ajustes,
        de_usuario: false,
    }
}

fn base() -> BrushSettings {
    BrushSettings::default()
}

/// Los pinceles integrados.
pub fn integrados() -> Vec<Pincel> {
    let d = base;
    let mut v = Vec::new();

    // ── Lápiz ──────────────────────────────────────────────────────────
    let grafito = |tam: f32, dureza_tex: f32| BrushSettings {
        punta: "grafito".into(),
        textura: "papel".into(),
        textura_fuerza: dureza_tex,
        // Grano fino, como el diente del papel de dibujo.
        textura_escala: 0.5,
        textura_modo: ModoTextura::Restar,
        size: tam,
        min_size: 0.45,
        spacing: 0.12,
        smoothing: 0.12,
        opacity: 0.9,
        opacity_pressure: true,
        flow: 0.85,
        ..d()
    };
    v.push(p("lapiz-2b", "Lápiz 2B", "Lápiz", grafito(5.0, 0.55)));
    v.push(p(
        "lapiz-hb",
        "Lápiz HB",
        "Lápiz",
        BrushSettings {
            opacity: 0.7,
            ..grafito(3.5, 0.7)
        },
    ));
    v.push(p(
        "lapiz-6b",
        "Lápiz 6B blando",
        "Lápiz",
        BrushSettings {
            min_size: 0.6,
            ..grafito(9.0, 0.45)
        },
    ));
    v.push(p(
        "lapiz-mecanico",
        "Portaminas",
        "Lápiz",
        BrushSettings {
            size: 2.5,
            min_size: 0.7,
            hardness: 0.95,
            spacing: 0.08,
            opacity_pressure: true,
            ..d()
        },
    ));
    v.push(p(
        "lapiz-boceto",
        "Lápiz de boceto",
        "Lápiz",
        BrushSettings {
            opacity: 0.55,
            smoothing: 0.05,
            ..grafito(6.0, 0.5)
        },
    ));
    v.push(p(
        "lapiz-pixel",
        "Lápiz de píxel",
        "Lápiz",
        BrushSettings::lapiz(),
    ));
    v.push(p(
        "lapiz-azul",
        "Lápiz azul de dibujo",
        "Lápiz",
        BrushSettings {
            opacity: 0.5,
            ..grafito(5.0, 0.4)
        },
    ));
    v.push(p(
        "carboncillo",
        "Carboncillo",
        "Lápiz",
        BrushSettings {
            punta: "carboncillo".into(),
            textura: "carbon".into(),
            textura_fuerza: 0.7,
            textura_modo: ModoTextura::Restar,
            size: 34.0,
            min_size: 0.5,
            spacing: 0.08,
            // De lado: la cara ancha de la barra va de través al trazo.
            angulo_modo: ModoAngulo::Direccion,
            angulo: 90.0,
            redondez: 0.7,
            jitter_angulo: 0.05,
            opacity_pressure: true,
            flow: 0.8,
            ..d()
        },
    ));
    v.push(p(
        "pastel",
        "Pastel",
        "Lápiz",
        BrushSettings {
            punta: "tiza".into(),
            textura: "papel-rugoso".into(),
            textura_fuerza: 0.65,
            textura_modo: ModoTextura::Restar,
            size: 28.0,
            min_size: 0.6,
            spacing: 0.1,
            jitter_angulo: 1.0,
            flow: 0.7,
            opacity_pressure: true,
            ..d()
        },
    ));
    v.push(p(
        "lapiz-color",
        "Lápiz de color",
        "Lápiz",
        BrushSettings {
            textura: "papel-rugoso".into(),
            textura_fuerza: 0.7,
            size: 8.0,
            opacity: 0.8,
            ..grafito(8.0, 0.7)
        },
    ));

    // ── Manga ──────────────────────────────────────────────────────────
    // Las plumillas de los mangakas (G, Maru, Saji, Kabura), rotring para
    // viñetas y fondos, rotulador pincel, tramas y efectos. Todas con
    // entrada y salida afiladas como la tinta real.
    let pluma = |tam: f32, min: f32, entra: f32, sale: f32| BrushSettings {
        size: tam,
        min_size: min,
        hardness: 1.0,
        spacing: 0.04,
        smoothing: 0.45,
        estab_velocidad: true,
        entrada: entra,
        salida: sale,
        ..d()
    };
    let m = "Manga";
    v.push(p(
        "manga-pluma-g",
        "Pluma G",
        m,
        pluma(7.0, 0.04, 14.0, 40.0),
    ));
    v.push(p(
        "manga-pluma-g-firme",
        "Pluma G firme",
        m,
        BrushSettings {
            correccion: 0.35,
            ..pluma(6.0, 0.3, 10.0, 28.0)
        },
    ));
    v.push(p(
        "manga-pluma-maru",
        "Pluma Maru",
        m,
        pluma(3.0, 0.12, 8.0, 22.0),
    ));
    v.push(p(
        "manga-pluma-saji",
        "Pluma Saji (cuchara)",
        m,
        pluma(4.5, 0.4, 6.0, 16.0),
    ));
    v.push(p(
        "manga-pluma-kabura",
        "Pluma Kabura (escuela)",
        m,
        pluma(4.0, 0.65, 4.0, 8.0),
    ));
    v.push(p(
        "manga-entintado-limpio",
        "Entintado limpio",
        m,
        BrushSettings {
            estabilizador: ModoEstabilizador::Cuerda,
            smoothing: 0.35,
            correccion: 0.5,
            ..pluma(6.0, 0.08, 16.0, 40.0)
        },
    ));
    v.push(p(
        "manga-pelo",
        "Mechones de pelo",
        m,
        BrushSettings {
            estabilizador: ModoEstabilizador::Promedio,
            smoothing: 0.4,
            correccion: 0.3,
            ..pluma(6.0, 0.02, 30.0, 90.0)
        },
    ));
    v.push(p(
        "manga-lineas-efecto",
        "Líneas de efecto",
        m,
        BrushSettings {
            estabilizador: ModoEstabilizador::Cuerda,
            smoothing: 0.55,
            correccion: 0.7,
            size_pressure: false,
            ..pluma(5.0, 1.0, 60.0, 160.0)
        },
    ));
    v.push(p(
        "manga-rotring-01",
        "Rotring 0.1",
        m,
        BrushSettings {
            size_pressure: false,
            estabilizador: ModoEstabilizador::Cuerda,
            smoothing: 0.3,
            ..pluma(2.0, 1.0, 0.0, 0.0)
        },
    ));
    v.push(p(
        "manga-rotring-05",
        "Rotring 0.5",
        m,
        BrushSettings {
            size_pressure: false,
            estabilizador: ModoEstabilizador::Cuerda,
            smoothing: 0.3,
            ..pluma(6.0, 1.0, 0.0, 0.0)
        },
    ));
    v.push(p(
        "manga-fude",
        "Rotulador pincel (fude)",
        m,
        BrushSettings {
            velocidad_tamano: 0.25,
            hardness: 0.97,
            ..pluma(16.0, 0.03, 20.0, 60.0)
        },
    ));
    v.push(p(
        "manga-kasure",
        "Pincel seco (kasure)",
        m,
        BrushSettings {
            punta: "pincel-seco".into(),
            angulo_modo: ModoAngulo::Direccion,
            spacing: 0.03,
            ..pluma(22.0, 0.15, 20.0, 80.0)
        },
    ));
    v.push(p(
        "manga-relleno",
        "Relleno negro (beta)",
        m,
        BrushSettings {
            size: 60.0,
            hardness: 1.0,
            size_pressure: false,
            smoothing: 0.0,
            spacing: 0.06,
            ..d()
        },
    ));
    v.push(p(
        "manga-corrector",
        "Corrector afilado",
        m,
        BrushSettings {
            modo: ModoPincel::Borrar,
            ..pluma(8.0, 0.05, 20.0, 50.0)
        },
    ));
    let trama = |tex: &str, densidad: f32, tam: f32, dureza: f32| BrushSettings {
        size: tam,
        hardness: dureza,
        spacing: 0.06,
        size_pressure: false,
        smoothing: 0.15,
        textura: tex.into(),
        textura_fuerza: densidad,
        textura_modo: ModoTextura::Umbral,
        ..d()
    };
    v.push(p(
        "manga-trama-20",
        "Trama de puntos 20 %",
        m,
        trama("tono-puntos", 0.2, 90.0, 1.0),
    ));
    v.push(p(
        "manga-trama-40",
        "Trama de puntos 40 %",
        m,
        trama("tono-puntos", 0.4, 90.0, 1.0),
    ));
    v.push(p(
        "manga-trama-60",
        "Trama de puntos 60 %",
        m,
        trama("tono-puntos", 0.6, 90.0, 1.0),
    ));
    v.push(p(
        "manga-trama-gruesa",
        "Trama de puntos gruesa",
        m,
        trama("tono-puntos-grueso", 0.35, 120.0, 1.0),
    ));
    v.push(p(
        "manga-trama-degradado",
        "Trama degradada",
        m,
        BrushSettings {
            spacing: 0.04,
            ..trama("tono-puntos", 0.9, 220.0, 0.0)
        },
    ));
    v.push(p(
        "manga-trama-lineas",
        "Trama de líneas",
        m,
        trama("tono-lineas", 0.3, 90.0, 1.0),
    ));
    v.push(p(
        "manga-trama-diagonal",
        "Trama diagonal",
        m,
        trama("tono-diagonal", 0.3, 90.0, 1.0),
    ));
    v.push(p(
        "manga-trama-cruzada",
        "Trama cruzada",
        m,
        trama("tono-cruzado", 0.35, 90.0, 1.0),
    ));
    v.push(p(
        "manga-trama-arena",
        "Trama de arena",
        m,
        BrushSettings {
            spacing: 0.05,
            ..trama("tono-arena", 0.35, 140.0, 0.4)
        },
    ));
    v.push(p(
        "manga-trama-circulos",
        "Trama de círculos",
        m,
        trama("tono-concentrico", 0.35, 120.0, 1.0),
    ));
    v.push(p(
        "manga-raspado",
        "Raspado de trama",
        m,
        BrushSettings {
            modo: ModoPincel::Borrar,
            size: 50.0,
            hardness: 0.3,
            spacing: 0.05,
            textura: "tono-arena".into(),
            textura_fuerza: 0.75,
            textura_modo: ModoTextura::Restar,
            flow: 0.6,
            ..d()
        },
    ));
    v.push(p(
        "manga-flores",
        "Flores shoujo",
        m,
        BrushSettings {
            punta: "flor".into(),
            size: 60.0,
            spacing: 1.4,
            dispersion: 1.0,
            jitter_tamano: 0.6,
            jitter_angulo: 1.0,
            size_pressure: false,
            smoothing: 0.0,
            ..d()
        },
    ));
    v.push(p(
        "manga-burbujas",
        "Burbujas shoujo",
        m,
        BrushSettings {
            punta: "anillo".into(),
            size: 40.0,
            spacing: 1.6,
            dispersion: 1.4,
            jitter_tamano: 0.8,
            size_pressure: false,
            smoothing: 0.0,
            ..d()
        },
    ));
    v.push(p(
        "manga-kira",
        "Brillos kira-kira",
        m,
        BrushSettings {
            punta: "brillo".into(),
            size: 36.0,
            spacing: 1.8,
            dispersion: 1.5,
            jitter_tamano: 0.75,
            jitter_angulo: 0.15,
            size_pressure: false,
            smoothing: 0.0,
            ..d()
        },
    ));
    v.push(p(
        "manga-humo",
        "Humo y polvo",
        m,
        BrushSettings {
            punta: "nube".into(),
            size: 80.0,
            spacing: 0.3,
            dispersion: 0.4,
            jitter_tamano: 0.4,
            jitter_angulo: 1.0,
            flow: 0.35,
            opacity: 0.8,
            acumular: true,
            size_pressure: false,
            ..d()
        },
    ));

    // ── Tinta ──────────────────────────────────────────────────────────
    let tinta = |tam: f32, min: f32| BrushSettings {
        size: tam,
        min_size: min,
        hardness: 0.95,
        spacing: 0.05,
        smoothing: 0.4,
        ..d()
    };
    v.push(p(
        "pluma-g",
        "Plumilla G",
        "Tinta",
        BrushSettings {
            entrada: 12.0,
            salida: 30.0,
            rugosidad: 0.06,
            ..tinta(6.0, 0.03)
        },
    ));
    v.push(p(
        "pluma-maru",
        "Plumilla Maru",
        "Tinta",
        BrushSettings {
            // La Maru es fina y pareja: casi no engorda con la presión.
            entrada: 6.0,
            salida: 14.0,
            ..tinta(3.0, 0.35)
        },
    ));
    v.push(p(
        "tinta-entintado",
        "Entintado",
        "Tinta",
        BrushSettings {
            velocidad_tamano: 0.25,
            correccion: 0.3,
            salida: 24.0,
            ..tinta(8.0, 0.1)
        },
    ));
    v.push(p(
        "tinta-estabilizada",
        "Tinta estabilizada",
        "Tinta",
        BrushSettings {
            estabilizador: ModoEstabilizador::Cuerda,
            smoothing: 0.5,
            correccion: 0.4,
            ..tinta(7.0, 0.15)
        },
    ));
    v.push(p(
        "tinta-fina",
        "Línea fina",
        "Tinta",
        BrushSettings {
            min_size: 0.4,
            ..tinta(2.0, 0.4)
        },
    ));
    v.push(p(
        "tinta-caligrafia",
        "Caligrafía",
        "Tinta",
        BrushSettings {
            redondez: 0.18,
            angulo: 40.0,
            size: 16.0,
            min_size: 0.5,
            hardness: 1.0,
            spacing: 0.03,
            smoothing: 0.3,
            ..d()
        },
    ));
    v.push(p(
        "tinta-pincel",
        "Pincel de tinta",
        "Tinta",
        BrushSettings {
            punta: "gouache".into(),
            size: 18.0,
            min_size: 0.02,
            spacing: 0.04,
            smoothing: 0.35,
            entrada: 20.0,
            velocidad_tamano: 0.3,
            rugosidad: 0.15,
            agotamiento: 0.25,
            ..d()
        },
    ));
    v.push(p(
        "tinta-seca",
        "Tinta de pincel seco",
        "Tinta",
        BrushSettings {
            punta: "pincel-seco".into(),
            angulo_modo: ModoAngulo::Direccion,
            size: 24.0,
            min_size: 0.3,
            spacing: 0.04,
            flow: 0.9,
            agotamiento: 0.8,
            rugosidad: 0.3,
            textura: "papel-rugoso".into(),
            textura_fuerza: 0.55,
            textura_modo: ModoTextura::Restar,
            ..d()
        },
    ));
    v.push(p(
        "tinta-sumi",
        "Sumi-e",
        "Tinta",
        BrushSettings {
            punta: "cerdas".into(),
            angulo_modo: ModoAngulo::Direccion,
            size: 30.0,
            min_size: 0.05,
            spacing: 0.03,
            flow: 0.8,
            acumular: false,
            entrada: 25.0,
            agotamiento: 0.7,
            rugosidad: 0.25,
            textura: "papel-rugoso".into(),
            textura_fuerza: 0.35,
            textura_modo: ModoTextura::Restar,
            ..d()
        },
    ));
    v.push(p(
        "tinta-lineal",
        "Línea sin presión",
        "Tinta",
        BrushSettings {
            size_pressure: false,
            ..tinta(4.0, 1.0)
        },
    ));

    // ── Rotulador ─────────────────────────────────────────────────────
    v.push(p(
        "rotulador",
        "Rotulador",
        "Rotulador",
        BrushSettings {
            size: 10.0,
            size_pressure: false,
            hardness: 0.9,
            opacity: 0.85,
            spacing: 0.05,
            smoothing: 0.2,
            ..d()
        },
    ));
    v.push(p(
        "rotulador-marcador",
        "Marcador de alcohol",
        "Rotulador",
        BrushSettings {
            size: 26.0,
            size_pressure: false,
            hardness: 0.8,
            opacity: 0.5,
            redondez: 0.45,
            angulo: 30.0,
            spacing: 0.04,
            fusion: "multiply".into(),
            ..d()
        },
    ));
    v.push(p(
        "rotulador-fino",
        "Rotulador fino",
        "Rotulador",
        BrushSettings {
            size: 3.0,
            size_pressure: false,
            hardness: 1.0,
            ..d()
        },
    ));
    v.push(p(
        "rotulador-relleno",
        "Relleno plano",
        "Rotulador",
        BrushSettings {
            size: 40.0,
            size_pressure: false,
            hardness: 1.0,
            antialias: true,
            smoothing: 0.0,
            spacing: 0.05,
            ..d()
        },
    ));
    v.push(p(
        "subrayador",
        "Subrayador",
        "Rotulador",
        BrushSettings {
            size: 24.0,
            size_pressure: false,
            hardness: 1.0,
            redondez: 0.3,
            angulo: 0.0,
            opacity: 0.6,
            fusion: "multiply".into(),
            ..d()
        },
    ));

    // ── Pintura ───────────────────────────────────────────────────────
    v.push(p(
        "pintura-redonda",
        "Pincel redondo",
        "Pintura",
        BrushSettings {
            size: 30.0,
            min_size: 0.2,
            hardness: 0.7,
            opacity_pressure: true,
            flow: 0.9,
            ..d()
        },
    ));
    v.push(p(
        "oleo",
        "Óleo",
        "Pintura",
        BrushSettings {
            punta: "cerdas".into(),
            textura: "lienzo".into(),
            textura_fuerza: 0.35,
            angulo_modo: ModoAngulo::Direccion,
            size: 40.0,
            min_size: 0.5,
            spacing: 0.06,
            mezcla: 0.45,
            flow: 0.9,
            ..d()
        },
    ));
    v.push(p(
        "oleo-plano",
        "Óleo plano",
        "Pintura",
        BrushSettings {
            punta: "cerdas-planas".into(),
            textura: "lienzo".into(),
            textura_fuerza: 0.3,
            angulo_modo: ModoAngulo::Direccion,
            angulo: 90.0,
            size: 44.0,
            min_size: 0.6,
            spacing: 0.04,
            mezcla: 0.35,
            ..d()
        },
    ));
    v.push(p(
        "gouache",
        "Gouache",
        "Pintura",
        BrushSettings {
            punta: "gouache".into(),
            size: 34.0,
            min_size: 0.4,
            spacing: 0.06,
            mezcla: 0.2,
            flow: 0.95,
            ..d()
        },
    ));
    v.push(p(
        "acrilico",
        "Acrílico",
        "Pintura",
        BrushSettings {
            punta: "plano".into(),
            angulo_modo: ModoAngulo::Direccion,
            angulo: 90.0,
            size: 36.0,
            min_size: 0.5,
            spacing: 0.04,
            textura: "lienzo".into(),
            textura_fuerza: 0.2,
            mezcla: 0.15,
            ..d()
        },
    ));
    v.push(p(
        "pintura-seca",
        "Pincel seco",
        "Pintura",
        BrushSettings {
            punta: "pincel-seco".into(),
            angulo_modo: ModoAngulo::Direccion,
            size: 40.0,
            min_size: 0.5,
            spacing: 0.05,
            textura: "papel-rugoso".into(),
            textura_fuerza: 0.35,
            textura_modo: ModoTextura::Restar,
            ..d()
        },
    ));
    v.push(p(
        "pintura-espatula",
        "Espátula",
        "Pintura",
        BrushSettings {
            punta: "plano".into(),
            angulo_modo: ModoAngulo::Direccion,
            size: 50.0,
            size_pressure: false,
            spacing: 0.03,
            mezcla: 0.7,
            ..d()
        },
    ));
    v.push(p(
        "pintura-tonos",
        "Pincel de tonos",
        "Pintura",
        BrushSettings {
            size: 50.0,
            hardness: 0.5,
            min_size: 0.6,
            opacity: 0.6,
            opacity_pressure: true,
            acumular: true,
            flow: 0.25,
            ..d()
        },
    ));
    v.push(p(
        "pintura-sombras",
        "Sombra suave",
        "Pintura",
        BrushSettings {
            size: 60.0,
            hardness: 0.2,
            min_size: 0.5,
            opacity: 0.5,
            opacity_pressure: true,
            fusion: "multiply".into(),
            ..d()
        },
    ));
    v.push(p(
        "pintura-celshading",
        "Sombra de anime",
        "Pintura",
        BrushSettings {
            size: 30.0,
            size_pressure: false,
            hardness: 1.0,
            spacing: 0.05,
            smoothing: 0.3,
            ..d()
        },
    ));

    // ── Acuarela ──────────────────────────────────────────────────────
    let acuarela = || BrushSettings {
        punta: "acuarela".into(),
        textura: "papel-rugoso".into(),
        textura_fuerza: 0.4,
        size: 50.0,
        min_size: 0.5,
        opacity: 0.55,
        flow: 0.35,
        spacing: 0.1,
        acumular: true,
        mezcla: 0.15,
        bordes_humedos: 0.6,
        jitter_angulo: 1.0,
        ..d()
    };
    v.push(p("acuarela", "Acuarela", "Acuarela", acuarela()));
    v.push(p(
        "acuarela-humeda",
        "Acuarela húmeda",
        "Acuarela",
        BrushSettings {
            mezcla: 0.5,
            flow: 0.25,
            bordes_humedos: 0.8,
            size: 70.0,
            ..acuarela()
        },
    ));
    v.push(p(
        "acuarela-lavado",
        "Aguada",
        "Acuarela",
        BrushSettings {
            punta: String::new(),
            hardness: 0.3,
            size: 120.0,
            opacity: 0.35,
            flow: 0.15,
            bordes_humedos: 0.4,
            ..acuarela()
        },
    ));
    v.push(p(
        "acuarela-seca",
        "Acuarela seca",
        "Acuarela",
        BrushSettings {
            textura_fuerza: 0.7,
            textura_modo: ModoTextura::Restar,
            bordes_humedos: 0.2,
            mezcla: 0.0,
            ..acuarela()
        },
    ));
    v.push(p(
        "acuarela-gotas",
        "Gotas de acuarela",
        "Acuarela",
        BrushSettings {
            punta: "salpicadura".into(),
            size: 80.0,
            flow: 0.9,
            spacing: 0.8,
            dispersion: 0.5,
            jitter_tamano: 0.6,
            jitter_angulo: 1.0,
            bordes_humedos: 0.0,
            mezcla: 0.0,
            ..acuarela()
        },
    ));
    v.push(p(
        "tinta-china-diluida",
        "Tinta diluida",
        "Acuarela",
        BrushSettings {
            punta: "gouache".into(),
            bordes_humedos: 0.9,
            opacity: 0.45,
            flow: 0.3,
            size: 40.0,
            ..acuarela()
        },
    ));

    // ── Aerógrafo ─────────────────────────────────────────────────────
    let aero = || BrushSettings {
        size: 80.0,
        min_size: 0.8,
        hardness: 0.0,
        opacity: 1.0,
        flow: 0.08,
        flow_pressure: true,
        spacing: 0.06,
        acumular: true,
        smoothing: 0.1,
        ..d()
    };
    v.push(p("aerografo", "Aerógrafo suave", "Aerógrafo", aero()));
    v.push(p(
        "aerografo-duro",
        "Aerógrafo duro",
        "Aerógrafo",
        BrushSettings {
            hardness: 0.6,
            size: 40.0,
            ..aero()
        },
    ));
    v.push(p(
        "aerografo-grande",
        "Aerógrafo grande",
        "Aerógrafo",
        BrushSettings {
            size: 300.0,
            flow: 0.05,
            ..aero()
        },
    ));
    v.push(p(
        "aerografo-sprite",
        "Spray",
        "Aerógrafo",
        BrushSettings {
            punta: "punteado".into(),
            size: 60.0,
            spacing: 0.25,
            dispersion: 0.3,
            jitter_angulo: 1.0,
            jitter_tamano: 0.3,
            flow: 0.6,
            acumular: false,
            ..aero()
        },
    ));
    v.push(p(
        "aerografo-brillo",
        "Resplandor",
        "Aerógrafo",
        BrushSettings {
            fusion: "color-dodge".into(),
            size: 120.0,
            flow: 0.06,
            ..aero()
        },
    ));
    v.push(p(
        "aerografo-sombra",
        "Sombra de aerógrafo",
        "Aerógrafo",
        BrushSettings {
            fusion: "multiply".into(),
            flow: 0.06,
            ..aero()
        },
    ));

    // ── Difuminar ─────────────────────────────────────────────────────
    let dif = || BrushSettings {
        modo: ModoPincel::Difuminar,
        size: 40.0,
        min_size: 0.6,
        hardness: 0.4,
        opacity: 0.8,
        opacity_pressure: true,
        spacing: 0.08,
        largo_difuminado: 0.7,
        ..d()
    };
    v.push(p("difuminar", "Difuminar", "Difuminar", dif()));
    v.push(p(
        "difuminar-dedo",
        "Dedo",
        "Difuminar",
        BrushSettings {
            largo_difuminado: 0.9,
            hardness: 0.6,
            ..dif()
        },
    ));
    v.push(p(
        "difuminar-suave",
        "Difumino suave",
        "Difuminar",
        BrushSettings {
            hardness: 0.0,
            size: 80.0,
            opacity: 0.5,
            largo_difuminado: 0.4,
            ..dif()
        },
    ));
    v.push(p(
        "difuminar-textura",
        "Difumino con textura",
        "Difuminar",
        BrushSettings {
            punta: "carboncillo".into(),
            textura: "papel".into(),
            textura_fuerza: 0.5,
            jitter_angulo: 1.0,
            ..dif()
        },
    ));
    v.push(p(
        "difuminar-cerdas",
        "Mezclador de cerdas",
        "Difuminar",
        BrushSettings {
            punta: "cerdas".into(),
            angulo_modo: ModoAngulo::Direccion,
            largo_difuminado: 0.85,
            ..dif()
        },
    ));

    // ── Textura ───────────────────────────────────────────────────────
    v.push(p(
        "textura-esponja",
        "Esponja",
        "Textura",
        BrushSettings {
            punta: "esponja".into(),
            size: 60.0,
            spacing: 0.35,
            jitter_angulo: 1.0,
            jitter_opacidad: 0.4,
            size_pressure: false,
            opacity_pressure: true,
            ..d()
        },
    ));
    v.push(p(
        "textura-salpicar",
        "Salpicadura",
        "Textura",
        BrushSettings {
            punta: "salpicadura".into(),
            size: 90.0,
            spacing: 0.9,
            dispersion: 0.6,
            jitter_tamano: 0.5,
            jitter_angulo: 1.0,
            size_pressure: false,
            ..d()
        },
    ));
    v.push(p(
        "textura-roca",
        "Roca",
        "Textura",
        BrushSettings {
            punta: "roca".into(),
            size: 70.0,
            spacing: 0.4,
            jitter_angulo: 1.0,
            jitter_tamano: 0.3,
            jitter_valor: 0.1,
            ..d()
        },
    ));
    v.push(p(
        "textura-nubes",
        "Nubes",
        "Textura",
        BrushSettings {
            punta: "nube".into(),
            size: 140.0,
            spacing: 0.3,
            jitter_angulo: 1.0,
            jitter_tamano: 0.4,
            dispersion: 0.2,
            opacity: 0.7,
            acumular: true,
            flow: 0.5,
            ..d()
        },
    ));
    for (id, nombre, tex, fuerza, modo) in [
        (
            "textura-washi",
            "Papel de arroz",
            "washi",
            0.8,
            ModoTextura::Multiplicar,
        ),
        (
            "textura-kraft",
            "Papel kraft",
            "kraft",
            0.8,
            ModoTextura::Multiplicar,
        ),
        (
            "textura-granulado",
            "Granulado",
            "acuarela-grano",
            0.85,
            ModoTextura::Restar,
        ),
        (
            "textura-lino",
            "Lino",
            "lino",
            0.75,
            ModoTextura::Multiplicar,
        ),
        (
            "textura-vaquero",
            "Tela vaquera",
            "vaquero",
            0.8,
            ModoTextura::Multiplicar,
        ),
        (
            "textura-madera",
            "Madera",
            "madera",
            0.85,
            ModoTextura::Restar,
        ),
        (
            "textura-marmol",
            "Mármol",
            "marmol",
            0.8,
            ModoTextura::Multiplicar,
        ),
        (
            "textura-pergamino",
            "Pergamino",
            "pergamino",
            0.7,
            ModoTextura::Multiplicar,
        ),
        (
            "textura-malla",
            "Malla hexagonal",
            "malla",
            1.0,
            ModoTextura::Multiplicar,
        ),
    ] {
        v.push(p(
            id,
            nombre,
            "Textura",
            BrushSettings {
                size: 70.0,
                hardness: 0.6,
                spacing: 0.08,
                size_pressure: false,
                opacity_pressure: true,
                textura: tex.into(),
                textura_fuerza: fuerza,
                textura_modo: modo,
                ..d()
            },
        ));
    }
    v.push(p(
        "textura-trama",
        "Trama de líneas",
        "Textura",
        BrushSettings {
            size: 50.0,
            hardness: 0.85,
            spacing: 0.08,
            size_pressure: false,
            textura: "trama".into(),
            textura_fuerza: 1.0,
            textura_modo: ModoTextura::Multiplicar,
            ..d()
        },
    ));
    v.push(p(
        "textura-ruido",
        "Ruido",
        "Textura",
        BrushSettings {
            size: 60.0,
            hardness: 0.3,
            textura: "lija".into(),
            textura_fuerza: 0.9,
            textura_modo: ModoTextura::Restar,
            textura_escala: 1.0,
            ..d()
        },
    ));
    v.push(p(
        "textura-cemento",
        "Cemento",
        "Textura",
        BrushSettings {
            size: 80.0,
            hardness: 0.4,
            textura: "cemento".into(),
            textura_fuerza: 0.85,
            textura_modo: ModoTextura::Restar,
            textura_escala: 1.5,
            ..d()
        },
    ));
    v.push(p(
        "textura-pelo",
        "Pelaje",
        "Textura",
        BrushSettings {
            punta: "pelo".into(),
            angulo_modo: ModoAngulo::Direccion,
            angulo: -90.0,
            size: 60.0,
            spacing: 0.15,
            jitter_tamano: 0.2,
            jitter_valor: 0.08,
            ..d()
        },
    ));
    v.push(p(
        "textura-cabello",
        "Cabello",
        "Textura",
        BrushSettings {
            punta: "cerdas-planas".into(),
            angulo_modo: ModoAngulo::Direccion,
            angulo: 90.0,
            size: 30.0,
            min_size: 0.05,
            spacing: 0.02,
            entrada: 20.0,
            opacity: 0.8,
            ..d()
        },
    ));

    // ── Decoración ────────────────────────────────────────────────────
    v.push(p(
        "deco-hojas",
        "Hojas",
        "Decoración",
        BrushSettings {
            punta: "hojas".into(),
            size: 60.0,
            spacing: 0.6,
            dispersion: 0.5,
            jitter_tamano: 0.4,
            jitter_angulo: 1.0,
            jitter_tono: 0.04,
            jitter_valor: 0.15,
            size_pressure: false,
            ..d()
        },
    ));
    v.push(p(
        "deco-hierba",
        "Hierba",
        "Decoración",
        BrushSettings {
            punta: "hierba".into(),
            size: 70.0,
            spacing: 0.25,
            jitter_tamano: 0.3,
            jitter_angulo: 0.03,
            jitter_valor: 0.15,
            jitter_tono: 0.03,
            size_pressure: false,
            ..d()
        },
    ));
    v.push(p(
        "deco-follaje",
        "Follaje",
        "Decoración",
        BrushSettings {
            punta: "follaje".into(),
            size: 80.0,
            spacing: 0.45,
            dispersion: 0.4,
            jitter_angulo: 1.0,
            jitter_tamano: 0.4,
            jitter_valor: 0.2,
            ..d()
        },
    ));
    v.push(p(
        "deco-estrellas",
        "Estrellas",
        "Decoración",
        BrushSettings {
            punta: "estrella".into(),
            size: 30.0,
            spacing: 1.5,
            dispersion: 1.2,
            jitter_tamano: 0.7,
            jitter_angulo: 1.0,
            size_pressure: false,
            ..d()
        },
    ));
    v.push(p(
        "deco-brillos",
        "Destellos",
        "Decoración",
        BrushSettings {
            punta: "brillo".into(),
            size: 40.0,
            spacing: 1.8,
            dispersion: 1.5,
            jitter_tamano: 0.8,
            jitter_opacidad: 0.5,
            size_pressure: false,
            fusion: "linear-dodge".into(),
            ..d()
        },
    ));
    v.push(p(
        "deco-nieve",
        "Nieve",
        "Decoración",
        BrushSettings {
            punta: "copo".into(),
            size: 24.0,
            spacing: 1.2,
            dispersion: 2.0,
            jitter_tamano: 0.7,
            jitter_angulo: 1.0,
            jitter_opacidad: 0.5,
            size_pressure: false,
            ..d()
        },
    ));
    v.push(p(
        "deco-corazones",
        "Corazones",
        "Decoración",
        BrushSettings {
            punta: "corazon".into(),
            size: 30.0,
            spacing: 1.6,
            dispersion: 1.0,
            jitter_tamano: 0.6,
            jitter_angulo: 0.15,
            jitter_tono: 0.05,
            size_pressure: false,
            ..d()
        },
    ));
    v.push(p(
        "deco-burbujas",
        "Burbujas",
        "Decoración",
        BrushSettings {
            punta: "anillo".into(),
            size: 40.0,
            spacing: 1.5,
            dispersion: 1.5,
            jitter_tamano: 0.8,
            size_pressure: false,
            ..d()
        },
    ));
    v.push(p(
        "deco-lluvia",
        "Lluvia",
        "Decoración",
        BrushSettings {
            punta: "lluvia".into(),
            size: 120.0,
            spacing: 0.6,
            dispersion: 0.5,
            jitter_opacidad: 0.4,
            size_pressure: false,
            ..d()
        },
    ));
    v.push(p(
        "deco-confeti",
        "Confeti",
        "Decoración",
        BrushSettings {
            size: 8.0,
            hardness: 1.0,
            redondez: 0.5,
            spacing: 2.0,
            dispersion: 3.0,
            jitter_tamano: 0.5,
            jitter_angulo: 1.0,
            jitter_tono: 0.5,
            jitter_saturacion: 0.2,
            size_pressure: false,
            cantidad: 2,
            ..d()
        },
    ));
    v.push(p(
        "deco-puntos",
        "Puntillismo",
        "Decoración",
        BrushSettings {
            size: 6.0,
            hardness: 0.9,
            spacing: 1.2,
            dispersion: 2.5,
            jitter_tamano: 0.5,
            jitter_valor: 0.1,
            cantidad: 3,
            size_pressure: false,
            ..d()
        },
    ));
    v.push(p(
        "deco-abanico",
        "Abanico",
        "Decoración",
        BrushSettings {
            punta: "abanico".into(),
            angulo_modo: ModoAngulo::Direccion,
            size: 60.0,
            spacing: 0.1,
            jitter_valor: 0.05,
            ..d()
        },
    ));

    // ── Efectos ───────────────────────────────────────────────────────
    // Puntas de imagen del paquete CC0 de rubberduck (OpenGameArt): texturas
    // y efectos para fondos, impactos y ambiente de cómic.
    let fx = |archivo: &str, tam: f32, espacio: f32, disp: f32, giro: f32, jt: f32| BrushSettings {
        punta: crate::paquete::id(archivo),
        size: tam,
        spacing: espacio,
        dispersion: disp,
        jitter_angulo: giro,
        jitter_tamano: jt,
        angulo_modo: if giro > 0.0 {
            ModoAngulo::Aleatorio
        } else {
            ModoAngulo::Fijo
        },
        size_pressure: false,
        opacity_pressure: true,
        smoothing: 0.0,
        ..d()
    };
    let e = "Efectos";
    for (id, nombre, ajustes) in [
        (
            "fx-explosion",
            "Explosión",
            fx("explode", 160.0, 0.35, 0.3, 1.0, 0.4),
        ),
        (
            "fx-estallido",
            "Estallido de partículas",
            fx("explode-particles", 140.0, 0.5, 0.4, 1.0, 0.4),
        ),
        (
            "fx-chispas",
            "Chispas",
            fx("exploding-sparks", 120.0, 0.6, 0.5, 1.0, 0.5),
        ),
        (
            "fx-chispas-finas",
            "Chispas finas",
            fx("exploding-sparks-small", 90.0, 0.7, 0.6, 1.0, 0.5),
        ),
        (
            "fx-fragmentos",
            "Fragmentos brillantes",
            fx("glowing-fragments", 110.0, 0.6, 0.5, 1.0, 0.4),
        ),
        (
            "fx-impacto",
            "Erizo de impacto",
            fx("spikeball", 120.0, 1.2, 0.0, 1.0, 0.3),
        ),
        (
            "fx-estrella",
            "Estrella a mano",
            fx("hand-drawn-star", 60.0, 1.6, 0.9, 1.0, 0.6),
        ),
        (
            "fx-humo",
            "Humo",
            fx("weird-smoke", 150.0, 0.3, 0.3, 1.0, 0.4),
        ),
        (
            "fx-nube",
            "Nube de polvo",
            fx("fuzzy", 140.0, 0.25, 0.3, 1.0, 0.4),
        ),
        (
            "fx-salpicaduras",
            "Salpicaduras",
            fx("splatters", 120.0, 0.7, 0.6, 1.0, 0.5),
        ),
        (
            "fx-gotas",
            "Gotas y manchas",
            fx("splatters2", 100.0, 0.8, 0.7, 1.0, 0.5),
        ),
        (
            "fx-manchas",
            "Manchas",
            fx("patches", 140.0, 0.45, 0.4, 1.0, 0.4),
        ),
        (
            "fx-suciedad",
            "Suciedad",
            fx("dirt", 150.0, 0.4, 0.4, 1.0, 0.4),
        ),
        (
            "fx-grietas",
            "Grietas",
            fx("cracks", 150.0, 0.6, 0.4, 1.0, 0.3),
        ),
        (
            "fx-suelo-agrietado",
            "Suelo agrietado",
            fx("cracks2", 160.0, 0.5, 0.3, 1.0, 0.3),
        ),
        (
            "fx-aranazos",
            "Arañazos",
            fx("scratches", 120.0, 0.6, 0.5, 0.15, 0.4),
        ),
        (
            "fx-rayado",
            "Rayado",
            fx("scratches2", 120.0, 0.45, 0.3, 0.05, 0.3),
        ),
        (
            "fx-tachones",
            "Tachones",
            fx("crosses", 70.0, 0.5, 0.2, 0.2, 0.3),
        ),
        ("fx-roca", "Roca", fx("rocky1", 140.0, 0.4, 0.3, 1.0, 0.4)),
        (
            "fx-piedras",
            "Piedras",
            fx("circles", 120.0, 0.5, 0.4, 1.0, 0.4),
        ),
        (
            "fx-cristales",
            "Cristales",
            fx("crystals", 120.0, 0.5, 0.4, 1.0, 0.4),
        ),
        (
            "fx-lava",
            "Lava y magma",
            fx("lava", 150.0, 0.4, 0.3, 1.0, 0.3),
        ),
        (
            "fx-corteza",
            "Corteza",
            BrushSettings {
                angulo_modo: ModoAngulo::Direccion,
                angulo: 90.0,
                ..fx("bark", 120.0, 0.35, 0.0, 0.03, 0.15)
            },
        ),
        (
            "fx-madera",
            "Veta de madera",
            BrushSettings {
                angulo_modo: ModoAngulo::Direccion,
                ..fx("wood1", 150.0, 0.3, 0.0, 0.02, 0.1)
            },
        ),
        (
            "fx-muro",
            "Muro viejo",
            fx("structure2", 160.0, 0.45, 0.3, 0.0, 0.3),
        ),
        (
            "fx-cascada",
            "Cascada",
            BrushSettings {
                angulo_modo: ModoAngulo::Fijo,
                ..fx("waterfall", 120.0, 0.35, 0.2, 0.0, 0.3)
            },
        ),
        (
            "fx-follaje",
            "Follaje denso",
            fx("nature1", 130.0, 0.45, 0.5, 1.0, 0.4),
        ),
        (
            "fx-hojas",
            "Hojas sueltas",
            fx("vegetal", 110.0, 0.55, 0.6, 1.0, 0.4),
        ),
        (
            "fx-maleza",
            "Maleza",
            fx("spiky", 130.0, 0.45, 0.4, 0.3, 0.4),
        ),
        ("fx-motas", "Motas", fx("flocks", 90.0, 0.6, 0.6, 1.0, 0.5)),
        (
            "fx-burbujas",
            "Espuma y burbujas",
            fx("bubbles", 140.0, 0.45, 0.4, 1.0, 0.4),
        ),
        (
            "fx-burbujas-sueltas",
            "Burbujas sueltas",
            fx("bubbles2", 130.0, 0.6, 0.5, 1.0, 0.4),
        ),
        (
            "fx-grano",
            "Grano fino",
            fx("fine-grain", 160.0, 0.3, 0.3, 1.0, 0.2),
        ),
        (
            "fx-pinceladas",
            "Pinceladas",
            BrushSettings {
                angulo_modo: ModoAngulo::Direccion,
                angulo: 90.0,
                ..fx("painted-style", 110.0, 0.3, 0.1, 0.05, 0.2)
            },
        ),
    ] {
        v.push(p(id, nombre, e, ajustes));
    }

    // ── Pinceles con carácter ──────────────────────────────────────────
    // Borde irregular y carga que se gasta: el trazo cambia a lo largo del
    // recorrido aunque se use el ratón.
    v.push(p(
        "tinta-rugosa",
        "Tinta rugosa",
        "Tinta",
        BrushSettings {
            size: 12.0,
            min_size: 0.25,
            hardness: 0.95,
            spacing: 0.05,
            rugosidad: 0.7,
            agotamiento: 0.75,
            textura: "papel-rugoso".into(),
            textura_fuerza: 0.45,
            textura_modo: ModoTextura::Restar,
            entrada: 6.0,
            ..d()
        },
    ));
    v.push(p(
        "tinta-rotulador-pincel",
        "Rotulador pincel japonés",
        "Tinta",
        BrushSettings {
            size: 14.0,
            min_size: 0.05,
            hardness: 1.0,
            spacing: 0.04,
            smoothing: 0.35,
            estab_velocidad: true,
            velocidad_tamano: 0.35,
            rugosidad: 0.15,
            entrada: 18.0,
            salida: 46.0,
            ..d()
        },
    ));
    v.push(p(
        "tinta-boligrafo",
        "Bolígrafo",
        "Tinta",
        BrushSettings {
            size: 2.6,
            min_size: 0.75,
            hardness: 0.9,
            spacing: 0.06,
            opacity: 0.92,
            opacity_pressure: true,
            rugosidad: 0.25,
            textura: "papel".into(),
            textura_fuerza: 0.25,
            textura_modo: ModoTextura::Restar,
            ..d()
        },
    ));
    v.push(p(
        "tinta-cana",
        "Pluma de caña",
        "Tinta",
        BrushSettings {
            size: 16.0,
            min_size: 0.55,
            hardness: 1.0,
            spacing: 0.03,
            redondez: 0.18,
            angulo: 40.0,
            rugosidad: 0.35,
            agotamiento: 0.55,
            ..d()
        },
    ));
    v.push(p(
        "tinta-temblorosa",
        "Línea temblorosa",
        "Tinta",
        BrushSettings {
            size: 5.0,
            min_size: 0.4,
            hardness: 1.0,
            spacing: 0.04,
            smoothing: 0.0,
            rugosidad: 1.0,
            ..d()
        },
    ));
    v.push(p(
        "tinta-salpicada",
        "Tinta salpicada",
        "Tinta",
        BrushSettings {
            size: 10.0,
            min_size: 0.3,
            hardness: 1.0,
            spacing: 0.3,
            cantidad: 3,
            dispersion: 1.6,
            jitter_tamano: 0.8,
            size_pressure: true,
            ..d()
        },
    ));
    v.push(p(
        "lapiz-cera",
        "Cera",
        "Lápiz",
        BrushSettings {
            size: 18.0,
            min_size: 0.7,
            hardness: 0.9,
            spacing: 0.06,
            rugosidad: 0.5,
            textura: "papel-rugoso".into(),
            textura_fuerza: 0.85,
            textura_escala: 1.4,
            textura_modo: ModoTextura::Restar,
            opacity_pressure: true,
            ..d()
        },
    ));
    v.push(p(
        "lapiz-tiza",
        "Tiza",
        "Lápiz",
        BrushSettings {
            punta: "tiza".into(),
            size: 22.0,
            min_size: 0.7,
            spacing: 0.08,
            rugosidad: 0.4,
            jitter_angulo: 1.0,
            textura: "papel-rugoso".into(),
            textura_fuerza: 0.9,
            textura_modo: ModoTextura::Restar,
            flow: 0.8,
            ..d()
        },
    ));
    v.push(p(
        "rotulador-gastado",
        "Rotulador gastado",
        "Rotulador",
        BrushSettings {
            size: 16.0,
            min_size: 0.85,
            hardness: 0.9,
            spacing: 0.05,
            redondez: 0.45,
            angulo: 30.0,
            agotamiento: 0.9,
            rugosidad: 0.2,
            textura: "papel".into(),
            textura_fuerza: 0.6,
            textura_modo: ModoTextura::Restar,
            ..d()
        },
    ));
    v.push(p(
        "pintura-carga",
        "Pincel cargado",
        "Pintura",
        BrushSettings {
            size: 34.0,
            min_size: 0.5,
            hardness: 0.85,
            spacing: 0.05,
            agotamiento: 0.85,
            rugosidad: 0.3,
            textura: "papel-rugoso".into(),
            textura_fuerza: 0.5,
            textura_modo: ModoTextura::Restar,
            opacity_pressure: true,
            ..d()
        },
    ));
    v.push(p(
        "acuarela-carga",
        "Acuarela que se seca",
        "Acuarela",
        BrushSettings {
            size: 44.0,
            min_size: 0.6,
            hardness: 0.35,
            spacing: 0.06,
            opacity: 0.55,
            flow: 0.35,
            agotamiento: 0.7,
            rugosidad: 0.45,
            bordes_humedos: 0.6,
            textura: "papel-rugoso".into(),
            textura_fuerza: 0.4,
            ..d()
        },
    ));

    // ── Borrador ──────────────────────────────────────────────────────
    v.push(p(
        "borrador",
        "Borrador",
        "Borrador",
        BrushSettings::borrador(),
    ));
    v.push(p(
        "borrador-duro",
        "Borrador duro",
        "Borrador",
        BrushSettings {
            hardness: 1.0,
            size: 20.0,
            size_pressure: false,
            ..BrushSettings::borrador()
        },
    ));
    v.push(p(
        "borrador-suave",
        "Borrador suave",
        "Borrador",
        BrushSettings {
            hardness: 0.0,
            size: 100.0,
            opacity: 0.6,
            opacity_pressure: true,
            ..BrushSettings::borrador()
        },
    ));
    v.push(p(
        "borrador-amasable",
        "Goma moldeable",
        "Borrador",
        BrushSettings {
            punta: "carboncillo".into(),
            textura: "papel".into(),
            textura_fuerza: 0.5,
            opacity: 0.5,
            opacity_pressure: true,
            size: 40.0,
            ..BrushSettings::borrador()
        },
    ));
    v.push(p(
        "borrador-pixel",
        "Borrador de píxel",
        "Borrador",
        BrushSettings {
            antialias: false,
            hardness: 1.0,
            size: 4.0,
            size_pressure: false,
            ..BrushSettings::borrador()
        },
    ));
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_unicos_y_recursos_existentes() {
        let b = Biblioteca::integrada();
        assert!(b.pinceles.len() >= 110, "{}", b.pinceles.len());
        let mut ids = std::collections::HashSet::new();
        for p in &b.pinceles {
            assert!(ids.insert(p.id.clone()), "repetido: {}", p.id);
            assert!(
                CATEGORIAS.contains(&p.categoria.as_str()),
                "{}",
                p.categoria
            );
            if !p.ajustes.punta.is_empty() {
                assert!(
                    b.recursos.puntas.contains_key(&p.ajustes.punta),
                    "{}: {}",
                    p.id,
                    p.ajustes.punta
                );
            }
            if !p.ajustes.textura.is_empty() {
                assert!(
                    b.recursos.texturas.contains_key(&p.ajustes.textura),
                    "{}: {}",
                    p.id,
                    p.ajustes.textura
                );
            }
            assert!(
                inkora_core::BlendMode::de_clave(&p.ajustes.fusion).clave() == p.ajustes.fusion,
                "fusión desconocida en {}: {}",
                p.id,
                p.ajustes.fusion
            );
        }
    }

    #[test]
    fn se_guarda_y_se_lee_en_json() {
        let b = Biblioteca::integrada();
        let p = b.buscar("oleo").unwrap();
        let txt = serde_json::to_string(p).unwrap();
        let q: Pincel = serde_json::from_str(&txt).unwrap();
        assert_eq!(p.ajustes, q.ajustes);
        // Un archivo incompleto también se lee.
        let r: Pincel = serde_json::from_str(
            r#"{"id":"x","nombre":"X","categoria":"Tinta","ajustes":{"size":4}}"#,
        )
        .unwrap();
        assert_eq!(r.ajustes.size, 4.0);
    }

    #[test]
    fn id_libre() {
        let mut b = Biblioteca::integrada();
        let id = b.id_libre("Mi pincel");
        assert_eq!(id, "usuario-mi-pincel");
        b.poner(Pincel {
            id: id.clone(),
            nombre: "Mi pincel".into(),
            categoria: "Tinta".into(),
            ajustes: BrushSettings::default(),
            de_usuario: true,
        });
        assert_eq!(b.id_libre("Mi pincel"), "usuario-mi-pincel-2");
    }
}
