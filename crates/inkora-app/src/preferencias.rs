//! Preferencias que se recuerdan entre sesiones, en
//! `%APPDATA%\Inkora\ajustes.toml`. Todo tiene valor por defecto: un archivo
//! viejo, incompleto o dañado nunca impide arrancar.

use std::collections::BTreeMap;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

/// Un tamaño de documento guardado por el usuario.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PreajusteDoc {
    pub nombre: String,
    pub ancho: u32,
    pub alto: u32,
    pub dpi: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum EstiloCursor {
    /// Contorno del tamaño del pincel.
    #[default]
    Contorno,
    /// Contorno y cruz en el centro.
    ContornoCruz,
    /// Solo una cruz (precisión).
    Cruz,
    /// Un punto.
    Punto,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Tema {
    #[default]
    Oscuro,
    Medio,
    Claro,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Preferencias {
    // Interfaz
    pub tema: Tema,
    /// Multiplica el tamaño de toda la interfaz (0.75..=2).
    pub escala: f32,
    pub ancho_panel: f32,
    /// Gris del fondo del área de trabajo (0..=255).
    pub fondo_trabajo: u8,
    pub cursor: EstiloCursor,
    /// Mostrar el contorno del pincel también al pintar.
    pub cursor_al_pintar: bool,

    // Rendimiento
    /// Memoria máxima del historial en MB.
    pub historial_mb: u32,
    pub historial_pasos: u32,
    pub gpu_dedicada: bool,

    // Archivos
    /// Minutos entre copias de seguridad (0 = nunca).
    pub autoguardado_min: u32,
    pub recientes: Vec<PathBuf>,
    pub carpeta: Option<PathBuf>,

    // Tableta
    /// Puntos de la curva de presión (x, y) en 0..1.
    pub curva: Vec<(f32, f32)>,

    // Pinceles
    pub pincel: String,
    pub borrador: String,
    /// Ajustes cambiados de los pinceles (id → JSON de `BrushSettings`).
    pub ajustes_pinceles: BTreeMap<String, String>,
    pub favoritos: Vec<String>,

    // Documento nuevo
    pub preajustes: Vec<PreajusteDoc>,
    pub ultimo_ancho: u32,
    pub ultimo_alto: u32,
    pub ultimo_dpi: f32,

    // Relleno
    pub tolerancia: f32,

    /// Atajos cambiados por el usuario (id del comando → atajos, "" = ninguno).
    pub atajos: BTreeMap<String, Vec<String>>,

    // Colores
    pub color: [u8; 3],
    pub color_secundario: [u8; 3],
    pub muestras: Vec<[u8; 3]>,

    // Cómic y manga
    pub ver_guias: bool,
    pub panel_comic: bool,
    /// Secciones desplegadas de los paneles (interfaz minimalista: lo
    /// secundario empieza plegado).
    pub ver_color: bool,
    pub ver_paleta: bool,
    pub ver_pinceles: bool,
    pub ver_historial: bool,
    /// La interfaz minimalista ya se aplicó una vez a estas preferencias
    /// (las de versiones anteriores no lo tienen: se pliega lo secundario).
    #[serde(default)]
    pub minimalista: bool,

    // Texto
    pub texto_familia: String,
    pub texto_tam: f32,
    /// Familias usadas hace poco (la primera, la última).
    pub fuentes_recientes: Vec<String>,
    pub fuentes_favoritas: Vec<String>,

    // Página de inicio
    pub inicio_al_arrancar: bool,
    /// Trabajos quitados de la página de inicio (los archivos siguen ahí).
    pub inicio_ocultos: Vec<PathBuf>,

    /// Presión simulada con el ratón.
    pub presion_raton: bool,

    // Actualizaciones
    pub buscar_actualizaciones: bool,
    /// Última comprobación automática (segundos desde 1970).
    pub ultima_busqueda: u64,
    /// Dirección de la que leer la última versión (vacía: la de fábrica).
    pub fuente_actualizaciones: String,
}

impl Default for Preferencias {
    fn default() -> Self {
        Self {
            tema: Tema::Oscuro,
            escala: 1.0,
            ancho_panel: 300.0,
            fondo_trabajo: 58,
            cursor: EstiloCursor::Contorno,
            cursor_al_pintar: true,
            historial_mb: 1024,
            historial_pasos: 200,
            gpu_dedicada: false,
            autoguardado_min: 2,
            recientes: Vec::new(),
            carpeta: None,
            curva: vec![(0.0, 0.0), (1.0, 1.0)],
            pincel: "pluma-g".into(),
            borrador: "borrador".into(),
            ajustes_pinceles: BTreeMap::new(),
            favoritos: Vec::new(),
            preajustes: Vec::new(),
            ultimo_ancho: 2480,
            ultimo_alto: 3508,
            ultimo_dpi: 300.0,
            tolerancia: 0.1,
            atajos: BTreeMap::new(),
            color: [20, 20, 26],
            color_secundario: [255, 255, 255],
            muestras: Vec::new(),
            ver_guias: true,
            panel_comic: false,
            ver_color: true,
            ver_paleta: false,
            ver_pinceles: true,
            ver_historial: false,
            minimalista: true,
            texto_familia: "Comic Neue".into(),
            texto_tam: 48.0,
            fuentes_recientes: Vec::new(),
            fuentes_favoritas: Vec::new(),
            inicio_al_arrancar: true,
            presion_raton: true,
            inicio_ocultos: Vec::new(),
            buscar_actualizaciones: true,
            ultima_busqueda: 0,
            fuente_actualizaciones: String::new(),
        }
    }
}

pub fn carpeta() -> PathBuf {
    std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from))
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
        .unwrap_or_else(|| PathBuf::from("."))
        .join("Inkora")
}

fn ruta() -> PathBuf {
    carpeta().join("ajustes.toml")
}

impl Preferencias {
    pub fn cargar() -> Self {
        let r = ruta();
        match std::fs::read_to_string(&r) {
            Ok(t) => match toml::from_str::<Preferencias>(&t) {
                Ok(p) => p.sanear(),
                Err(e) => {
                    log::warn!(
                        "Preferencias dañadas ({}), se usan las de fábrica: {e}",
                        r.display()
                    );
                    // Se conserva una copia por si el usuario la quiere revisar.
                    let _ = std::fs::copy(&r, r.with_extension("toml.dañado"));
                    Self::default()
                }
            },
            Err(_) => Self::default(),
        }
    }

    fn sanear(mut self) -> Self {
        self.escala = if self.escala.is_finite() {
            self.escala.clamp(0.75, 2.0)
        } else {
            1.0
        };
        self.ancho_panel = self.ancho_panel.clamp(220.0, 600.0);
        self.historial_mb = self.historial_mb.clamp(64, 16384);
        self.historial_pasos = self.historial_pasos.clamp(10, 2000);
        self.tolerancia = self.tolerancia.clamp(0.0, 1.0);
        if self.curva.len() < 2 {
            self.curva = vec![(0.0, 0.0), (1.0, 1.0)];
        }
        self.recientes.truncate(30);
        self
    }

    pub fn guardar(&self) {
        let r = ruta();
        let res = (|| -> anyhow::Result<()> {
            if let Some(d) = r.parent() {
                std::fs::create_dir_all(d)?;
            }
            let txt = toml::to_string_pretty(self)?;
            // Escritura atómica: primero a un temporal.
            let tmp = r.with_extension("toml.tmp");
            std::fs::write(&tmp, txt)?;
            std::fs::rename(&tmp, &r)?;
            Ok(())
        })();
        if let Err(e) = res {
            log::warn!("No se pudieron guardar las preferencias: {e:#}");
        }
    }

    /// Añade un archivo a la lista de recientes.
    pub fn reciente(&mut self, ruta: &std::path::Path) {
        self.recientes.retain(|r| r != ruta);
        self.recientes.insert(0, ruta.to_path_buf());
        self.recientes.truncate(30);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ida_y_vuelta_y_archivo_incompleto() {
        let mut p = Preferencias::default();
        p.atajos
            .insert("capa.nueva".into(), vec!["Ctrl+Mayús+N".into()]);
        p.ajustes_pinceles.insert("oleo".into(), "{}".into());
        let t = toml::to_string_pretty(&p).unwrap();
        let q: Preferencias = toml::from_str(&t).unwrap();
        assert_eq!(p, q);
        let r: Preferencias = toml::from_str("escala = 9.0\n").unwrap();
        assert_eq!(r.sanear().escala, 2.0);
    }
}
