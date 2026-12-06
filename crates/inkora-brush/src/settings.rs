//! Ajustes de un pincel. Se guardan en JSON (pinceles de usuario) y todos
//! los campos tienen valor por defecto, así que un archivo viejo o
//! incompleto se sigue pudiendo leer.

use serde::{Deserialize, Serialize};

/// Qué hace el pincel con la capa.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, Serialize, Deserialize, Default)]
pub enum ModoPincel {
    #[default]
    Pintar,
    Borrar,
    /// Arrastra y mezcla los colores que ya hay.
    Difuminar,
}

/// De dónde sale el ángulo de la punta.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, Serialize, Deserialize, Default)]
pub enum ModoAngulo {
    #[default]
    Fijo,
    /// Sigue la dirección del trazo.
    Direccion,
    /// Sigue la inclinación del lápiz.
    Inclinacion,
    /// Sigue el giro del lápiz sobre su eje (lápices que lo detectan).
    GiroLapiz,
    Aleatorio,
}

/// Cómo afecta la textura del papel.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, Serialize, Deserialize, Default)]
pub enum ModoTextura {
    /// Multiplica la cobertura: grano suave.
    #[default]
    Multiplicar,
    /// Resta: grano marcado, como el lápiz sobre papel rugoso.
    Restar,
    /// Trama (tono de manga): la cobertura decide el tamaño del punto, como
    /// en una trama de imprenta. La fuerza es la densidad.
    Umbral,
}

/// Cómo estabiliza el trazo.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, Serialize, Deserialize, Default)]
pub enum ModoEstabilizador {
    /// El trazo persigue al lápiz con retraso (como Clip Studio).
    #[default]
    Suavizado,
    /// Cuerda: el trazo solo avanza cuando el lápiz tira de él más allá de
    /// un radio. Curvas muy limpias sin temblor (como «lazy nezumi»).
    Cuerda,
    /// Media ponderada de las últimas muestras (como el estabilizador de Krita).
    Promedio,
}

/// Compatibilidad con la versión anterior.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum BrushKind {
    Pincel,
    Lapiz,
    Borrador,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct BrushSettings {
    pub modo: ModoPincel,
    /// Identificador de la punta ("" = redonda).
    pub punta: String,
    /// Identificador de la textura del papel ("" = sin textura).
    pub textura: String,

    /// Diámetro en píxeles con presión máxima.
    pub size: f32,
    /// Fracción del diámetro con presión mínima (0..=1).
    pub min_size: f32,
    /// Opacidad máxima del trazo (0..=1).
    pub opacity: f32,
    /// Cantidad de pintura que deja cada estampación (0..=1).
    pub flow: f32,
    /// Dureza del borde de la punta redonda (0 = muy suave, 1 = duro).
    pub hardness: f32,
    /// Separación entre estampaciones, en fracción del diámetro.
    pub spacing: f32,
    /// Estabilización del trazo (0..=1).
    pub smoothing: f32,
    pub antialias: bool,

    pub size_pressure: bool,
    pub opacity_pressure: bool,
    pub flow_pressure: bool,
    /// Dureza con la presión (más presión, borde más duro).
    pub hardness_pressure: bool,

    /// Proporción de la punta (1 = circular, 0.1 = muy aplanada).
    pub redondez: f32,
    /// Ángulo en grados.
    pub angulo: f32,
    pub angulo_modo: ModoAngulo,

    /// Variación aleatoria por estampación (0..=1).
    pub jitter_tamano: f32,
    pub jitter_angulo: f32,
    pub jitter_opacidad: f32,
    /// Dispersión: desplazamiento aleatorio en diámetros.
    pub dispersion: f32,
    /// Estampaciones por paso.
    pub cantidad: u8,

    /// Variación de color por estampación (0..=1).
    pub jitter_tono: f32,
    pub jitter_saturacion: f32,
    pub jitter_valor: f32,

    pub textura_escala: f32,
    /// 0..=1
    pub textura_fuerza: f32,
    pub textura_invertir: bool,
    pub textura_modo: ModoTextura,

    /// Las estampaciones se suman entre sí (aerógrafo, acuarela por capas).
    pub acumular: bool,
    /// Mezcla con los colores del lienzo (0..=1), como el óleo.
    pub mezcla: f32,
    /// Persistencia del color al difuminar (0..=1).
    pub largo_difuminado: f32,
    /// Modo de fusión del trazo (clave de `BlendMode`).
    pub fusion: String,

    /// Adelgaza el trazo con la velocidad (−1..=1; negativo engrosa).
    pub velocidad_tamano: f32,
    /// Longitud de la entrada afilada, en píxeles.
    pub entrada: f32,
    /// Bordes húmedos de acuarela (0..=1).
    pub bordes_humedos: f32,

    /// Tipo de estabilización (la fuerza es `smoothing`).
    pub estabilizador: ModoEstabilizador,
    /// Menos estabilización cuanto más rápido va el lápiz: los trazos
    /// rápidos no se quedan atrás y los lentos salen limpios.
    pub estab_velocidad: bool,
    /// Corrección posterior (0..=1): al soltar, el trazo se rehace a partir
    /// de una versión suavizada de todo el recorrido.
    pub correccion: f32,
    /// Longitud de la salida afilada, en píxeles (se aplica al soltar).
    pub salida: f32,
    /// Borde irregular (0..=1): el grosor ondula a lo largo del trazo, como
    /// la tinta en un papel con fibra o un pincel que no carga parejo.
    pub rugosidad: f32,
    /// Carga (0..=1): la pintura se gasta a lo largo del trazo y el final
    /// sale seco y entrecortado, como un pincel de verdad.
    pub agotamiento: f32,
}

impl Default for BrushSettings {
    fn default() -> Self {
        Self {
            modo: ModoPincel::Pintar,
            punta: String::new(),
            textura: String::new(),
            size: 18.0,
            min_size: 0.1,
            opacity: 1.0,
            flow: 1.0,
            hardness: 0.8,
            spacing: 0.08,
            smoothing: 0.25,
            antialias: true,
            size_pressure: true,
            opacity_pressure: false,
            flow_pressure: false,
            hardness_pressure: false,
            redondez: 1.0,
            angulo: 0.0,
            angulo_modo: ModoAngulo::Fijo,
            jitter_tamano: 0.0,
            jitter_angulo: 0.0,
            jitter_opacidad: 0.0,
            dispersion: 0.0,
            cantidad: 1,
            jitter_tono: 0.0,
            jitter_saturacion: 0.0,
            jitter_valor: 0.0,
            textura_escala: 1.0,
            textura_fuerza: 0.0,
            textura_invertir: false,
            textura_modo: ModoTextura::Multiplicar,
            acumular: false,
            mezcla: 0.0,
            largo_difuminado: 0.75,
            fusion: "normal".into(),
            velocidad_tamano: 0.0,
            entrada: 0.0,
            bordes_humedos: 0.0,
            estabilizador: ModoEstabilizador::Suavizado,
            estab_velocidad: false,
            correccion: 0.0,
            salida: 0.0,
            rugosidad: 0.0,
            agotamiento: 0.0,
        }
    }
}

impl BrushSettings {
    pub fn pincel() -> Self {
        Self::default()
    }

    pub fn lapiz() -> Self {
        Self {
            size: 3.0,
            min_size: 0.3,
            hardness: 1.0,
            spacing: 0.1,
            smoothing: 0.15,
            antialias: false,
            opacity_pressure: true,
            ..Self::default()
        }
    }

    pub fn borrador() -> Self {
        Self {
            modo: ModoPincel::Borrar,
            size: 40.0,
            min_size: 0.3,
            hardness: 0.6,
            smoothing: 0.1,
            ..Self::default()
        }
    }

    pub fn antialias(&self) -> bool {
        self.antialias
    }

    pub fn erases(&self) -> bool {
        self.modo == ModoPincel::Borrar
    }

    /// El trazo se pinta estampación a estampación sobre una copia de la
    /// capa (en vez de acumular solo el alfa con un único color).
    pub fn directo(&self) -> bool {
        self.modo == ModoPincel::Difuminar
            || self.acumular
            || self.mezcla > 0.0
            || self.jitter_tono > 0.0
            || self.jitter_saturacion > 0.0
            || self.jitter_valor > 0.0
    }

    pub fn tiene_dinamicas(&self) -> bool {
        self.jitter_tamano > 0.0
            || self.jitter_angulo > 0.0
            || self.jitter_opacidad > 0.0
            || self.dispersion > 0.0
            || self.cantidad > 1
    }

    pub const SIZE_MIN: f32 = 0.5;
    pub const SIZE_MAX: f32 = 2000.0;
}
