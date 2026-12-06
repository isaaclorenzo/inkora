//! Base de datos de fuentes: las que trae Inkora, las propias y las del sistema.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use cosmic_text::{FontSystem, SwashCache, fontdb};

use crate::{CATEGORIA_PROPIAS, CATEGORIA_SISTEMA};

#[derive(Clone, Copy, PartialEq, Eq, Debug, PartialOrd, Ord)]
pub enum Origen {
    /// Viene con Inkora.
    Incluida,
    /// Añadida por el usuario (arrastrada, importada o descargada).
    Propia,
    /// Instalada en el sistema.
    Sistema,
}

#[derive(Clone, Debug)]
pub struct Familia {
    pub nombre: String,
    pub categoria: String,
    pub origen: Origen,
    /// Tiene una variante negrita de verdad (si no, se engruesa).
    pub negrita: bool,
    /// Tiene una variante cursiva de verdad (si no, se inclina).
    pub cursiva: bool,
}

pub struct Fuentes {
    pub(crate) fs: FontSystem,
    pub(crate) cache: SwashCache,
    familias: Vec<Familia>,
    incluidas: Option<PathBuf>,
    propias: PathBuf,
    /// Categoría de cada familia incluida (de `catalogo.json`).
    categorias: HashMap<String, String>,
}

/// Familia por defecto del texto nuevo (la de los bocadillos de cómic).
pub const POR_DEFECTO: &str = "Comic Neue";

impl Fuentes {
    /// Carga las fuentes. `incluidas` es la carpeta de las que trae Inkora,
    /// `propias` la del usuario (se crea al instalar la primera) y `sistema`
    /// dice si se buscan también las instaladas en el sistema.
    pub fn cargar(incluidas: Option<&Path>, propias: &Path, sistema: bool) -> Self {
        let mut db = fontdb::Database::new();
        let mut categorias = HashMap::new();
        if let Some(dir) = incluidas {
            db.load_fonts_dir(dir);
            if let Ok(texto) = std::fs::read_to_string(dir.join("catalogo.json"))
                && let Ok(v) = serde_json::from_str::<serde_json::Value>(&texto)
                && let Some(lista) = v["familias"].as_array()
            {
                for f in lista {
                    if let (Some(n), Some(c)) = (f["familia"].as_str(), f["categoria"].as_str()) {
                        categorias.insert(n.to_string(), c.to_string());
                    }
                }
            }
        }
        if propias.is_dir() {
            db.load_fonts_dir(propias);
        }
        if sistema {
            db.load_system_fonts();
        }
        let fs = FontSystem::new_with_locale_and_db("es-ES".into(), db);
        let mut f = Self {
            fs,
            cache: SwashCache::new(),
            familias: Vec::new(),
            incluidas: incluidas.map(Path::to_path_buf),
            propias: propias.to_path_buf(),
            categorias,
        };
        f.refrescar();
        f
    }

    /// Todas las familias, ordenadas por nombre.
    pub fn familias(&self) -> &[Familia] {
        &self.familias
    }

    pub fn buscar(&self, nombre: &str) -> Option<&Familia> {
        self.familias
            .binary_search_by(|f| clave(&f.nombre).cmp(&clave(nombre)))
            .ok()
            .map(|i| &self.familias[i])
    }

    /// La familia pedida si existe; si no, la de por defecto (o la primera).
    pub fn resolver<'a>(&'a self, nombre: &'a str) -> &'a str {
        if self.buscar(nombre).is_some() {
            nombre
        } else if self.buscar(POR_DEFECTO).is_some() {
            POR_DEFECTO
        } else {
            self.familias.first().map_or(nombre, |f| f.nombre.as_str())
        }
    }

    pub fn carpeta_propias(&self) -> &Path {
        &self.propias
    }

    /// Instala un archivo de fuente (TTF, OTF, TTC) del usuario: lo copia a
    /// su carpeta de fuentes y lo carga. Devuelve las familias que trae.
    pub fn instalar(&mut self, archivo: &Path) -> Result<Vec<String>> {
        let datos = std::fs::read(archivo)
            .with_context(|| format!("no se pudo leer {}", archivo.display()))?;
        let familias = familias_de(&datos);
        if familias.is_empty() {
            bail!("{} no es una fuente TrueType u OpenType", archivo.display());
        }
        std::fs::create_dir_all(&self.propias)?;
        let nombre = archivo.file_name().context("ruta sin nombre de archivo")?;
        let destino = self.propias.join(nombre);
        if destino != archivo {
            std::fs::write(&destino, &datos)?;
        }
        self.cargar_archivos(&[destino]);
        Ok(familias)
    }

    /// Carga archivos que ya están en la carpeta de fuentes propias (por
    /// ejemplo, recién descargados).
    pub fn cargar_archivos(&mut self, archivos: &[PathBuf]) {
        for a in archivos {
            if let Err(e) = self.fs.db_mut().load_font_file(a) {
                log::warn!("no se pudo cargar la fuente {}: {e}", a.display());
            }
        }
        self.refrescar();
    }

    fn refrescar(&mut self) {
        let incluidas = self.incluidas.clone();
        let propias = self.propias.clone();
        let mut mapa: BTreeMap<String, Familia> = BTreeMap::new();
        for cara in self.fs.db().faces() {
            let Some((nombre, _)) = cara.families.first() else {
                continue;
            };
            if nombre.is_empty() || nombre.starts_with('.') {
                continue;
            }
            let ruta = match &cara.source {
                fontdb::Source::File(p) => Some(p.as_path()),
                fontdb::Source::SharedFile(p, _) => Some(p.as_path()),
                fontdb::Source::Binary(_) => None,
            };
            let origen = match ruta {
                Some(p) if incluidas.as_deref().is_some_and(|d| p.starts_with(d)) => {
                    Origen::Incluida
                }
                Some(p) if p.starts_with(&propias) => Origen::Propia,
                None => Origen::Propia,
                _ => Origen::Sistema,
            };
            let negrita = cara.weight.0 >= 600 && cara.style == fontdb::Style::Normal;
            let cursiva = cara.style != fontdb::Style::Normal;
            let categoria = match origen {
                Origen::Incluida => self
                    .categorias
                    .get(nombre)
                    .cloned()
                    .unwrap_or_else(|| CATEGORIA_PROPIAS.to_string()),
                Origen::Propia => CATEGORIA_PROPIAS.to_string(),
                Origen::Sistema => CATEGORIA_SISTEMA.to_string(),
            };
            let e = mapa.entry(clave(nombre)).or_insert_with(|| Familia {
                nombre: nombre.clone(),
                categoria: categoria.clone(),
                origen,
                negrita: false,
                cursiva: false,
            });
            // Si la misma familia está en varios sitios, manda la incluida.
            if origen < e.origen {
                e.origen = origen;
                e.categoria = categoria;
            }
            e.negrita |= negrita;
            e.cursiva |= cursiva;
        }
        self.familias = mapa.into_values().collect();
    }
}

/// Clave de orden y búsqueda: sin mayúsculas.
fn clave(s: &str) -> String {
    s.to_lowercase()
}

/// Familias que contiene un archivo de fuente (vacío si no es una fuente).
pub fn familias_de(datos: &[u8]) -> Vec<String> {
    let mut db = fontdb::Database::new();
    db.load_font_data(datos.to_vec());
    let mut v: Vec<String> = db
        .faces()
        .filter_map(|c| c.families.first().map(|f| f.0.clone()))
        .collect();
    v.sort();
    v.dedup();
    v
}
