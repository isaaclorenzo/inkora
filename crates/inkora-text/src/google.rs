//! Catálogo de Google Fonts y descarga de familias desde la aplicación.
//!
//! La lista de familias (nombre, categoría y popularidad) viene dentro del
//! programa; al descargar una, Inkora pide a Google Fonts sus archivos TTF y
//! su licencia y los guarda en la carpeta de fuentes propias.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use anyhow::{Context, Result, bail};

const CATALOGO: &str = include_str!("../datos/google_fonts.json");

#[derive(Clone, Debug)]
pub struct FamiliaGoogle {
    pub nombre: String,
    /// Categoría en las mismas palabras que las del selector.
    pub categoria: &'static str,
    /// Puesto en popularidad (1 = la más usada).
    pub puesto: u32,
}

/// Todas las familias libres de Google Fonts, de la más usada a la menos.
pub fn catalogo() -> &'static [FamiliaGoogle] {
    static LISTA: OnceLock<Vec<FamiliaGoogle>> = OnceLock::new();
    LISTA.get_or_init(|| {
        let v: Vec<(String, String, u32, String)> =
            serde_json::from_str(CATALOGO).unwrap_or_default();
        v.into_iter()
            .map(|(nombre, cat, puesto, escritura)| FamiliaGoogle {
                nombre,
                categoria: match (escritura.as_str(), cat.as_str()) {
                    ("ja", _) => "Japonesa (manga)",
                    ("ko", _) => "Coreana (webtoon)",
                    (_, "Serif") => "Con serifa",
                    (_, "Display") => "Rótulos",
                    (_, "Handwriting") => "Manuscrita",
                    (_, "Monospace") => "Monoespaciada",
                    _ => "Sin serifa",
                },
                puesto,
            })
            .collect()
    })
}

fn agente() -> ureq::Agent {
    use ureq::tls::{RootCerts, TlsConfig};
    ureq::Agent::config_builder()
        .tls_config(
            TlsConfig::builder()
                .root_certs(RootCerts::PlatformVerifier)
                .build(),
        )
        .timeout_global(Some(std::time::Duration::from_secs(120)))
        .user_agent("Inkora")
        .build()
        .new_agent()
}

fn bajar(a: &ureq::Agent, url: &str) -> Result<Vec<u8>> {
    let mut r = a
        .get(url)
        .call()
        .with_context(|| format!("no se pudo conectar con {url}"))?;
    Ok(r.body_mut()
        .with_config()
        .limit(64 * 1024 * 1024)
        .read_to_vec()?)
}

/// Elige los archivos a bajar: normal, negrita, cursiva y negrita cursiva
/// (los estáticos si los hay; si no, la fuente variable).
fn elegir(archivos: &[(String, String)]) -> Vec<(String, String)> {
    let ttf: Vec<&(String, String)> = archivos
        .iter()
        .filter(|(n, _)| {
            let n = n.to_lowercase();
            n.ends_with(".ttf") || n.ends_with(".otf")
        })
        .collect();
    let estaticos: Vec<&&(String, String)> = ttf
        .iter()
        .filter(|(n, _)| !n.contains("VariableFont"))
        .collect();
    let tallo = |n: &str| {
        Path::new(n)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_string()
    };
    let mut v = Vec::new();
    if !estaticos.is_empty() {
        let base = estaticos
            .iter()
            .filter_map(|(n, _)| tallo(n).rsplit_once('-').map(|(b, _)| b.to_string()))
            .min_by_key(|b| b.len());
        for suf in ["Regular", "Bold", "Italic", "BoldItalic"] {
            if let Some(f) = estaticos.iter().find(|(n, _)| {
                base.as_ref()
                    .is_none_or(|b| tallo(n) == format!("{b}-{suf}"))
            }) {
                v.push((**f).clone());
            }
        }
        if v.is_empty() {
            v.push((*estaticos[0]).clone());
        }
    } else if let Some(f) = ttf
        .iter()
        .find(|(n, _)| !n.contains("Italic"))
        .or(ttf.first())
    {
        v.push((*f).clone());
    }
    v.dedup();
    v
}

fn carpeta(destino: &Path, familia: &str) -> PathBuf {
    let limpio: String = familia
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect();
    destino.join(if limpio.is_empty() { "Fuente" } else { &limpio })
}

/// Descarga una familia de Google Fonts a `destino/<Familia>/` (con su
/// licencia). Devuelve los archivos de fuente guardados.
pub fn descargar(familia: &str, destino: &Path) -> Result<Vec<PathBuf>> {
    let a = agente();
    let url = format!(
        "https://fonts.google.com/download/list?family={}",
        familia.replace(' ', "+")
    );
    let cuerpo = bajar(&a, &url)?;
    let texto = String::from_utf8_lossy(&cuerpo);
    let json = texto
        .find('{')
        .map(|i| &texto[i..])
        .context("respuesta inesperada de Google Fonts")?;
    let v: serde_json::Value = serde_json::from_str(json)?;
    let refs: Vec<(String, String)> = v["manifest"]["fileRefs"]
        .as_array()
        .map(|l| {
            l.iter()
                .filter_map(|f| {
                    Some((
                        f["filename"].as_str()?.to_string(),
                        f["url"].as_str()?.to_string(),
                    ))
                })
                .collect()
        })
        .unwrap_or_default();
    let elegidos = elegir(&refs);
    if elegidos.is_empty() {
        bail!("Google Fonts no tiene archivos para «{familia}»");
    }
    let dir = carpeta(destino, familia);
    std::fs::create_dir_all(&dir)?;
    let mut guardados = Vec::new();
    for (nombre, url) in elegidos {
        let datos = bajar(&a, &url)?;
        if crate::fuentes::familias_de(&datos).is_empty() {
            bail!("el archivo {nombre} no es una fuente válida");
        }
        let ruta = dir.join(Path::new(&nombre).file_name().context("nombre vacío")?);
        std::fs::write(&ruta, datos)?;
        guardados.push(ruta);
    }
    if let Some(lic) = v["manifest"]["files"].as_array().and_then(|l| {
        l.iter().find(|f| {
            f["filename"].as_str().is_some_and(|n| {
                n.to_uppercase().starts_with("OFL") || n.to_uppercase().starts_with("LICENSE")
            })
        })
    }) && let (Some(n), Some(c)) = (lic["filename"].as_str(), lic["contents"].as_str())
    {
        let _ = std::fs::write(dir.join(n), c);
    }
    Ok(guardados)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn el_catalogo_tiene_casi_dos_mil_familias() {
        let c = catalogo();
        assert!(c.len() > 1500, "{}", c.len());
        assert!(c.iter().any(|f| f.nombre == "Bangers"));
        assert!(c.iter().any(|f| f.categoria == "Japonesa (manga)"));
        assert!(c.iter().any(|f| f.categoria == "Coreana (webtoon)"));
        // De la más usada a la menos.
        assert!(c.windows(2).all(|w| w[0].puesto <= w[1].puesto));
    }

    #[test]
    fn elige_los_estilos_basicos() {
        let r = |n: &str| (n.to_string(), format!("https://x/{n}"));
        let lista = vec![
            r("static/Roboto_Condensed-Regular.ttf"),
            r("static/Roboto-Thin.ttf"),
            r("static/Roboto-Regular.ttf"),
            r("static/Roboto-Bold.ttf"),
            r("static/Roboto-Italic.ttf"),
            r("static/Roboto-BoldItalic.ttf"),
            r("Roboto-VariableFont_wdth,wght.ttf"),
            r("OFL.txt"),
        ];
        let e: Vec<String> = elegir(&lista).into_iter().map(|x| x.0).collect();
        assert_eq!(
            e,
            [
                "static/Roboto-Regular.ttf",
                "static/Roboto-Bold.ttf",
                "static/Roboto-Italic.ttf",
                "static/Roboto-BoldItalic.ttf"
            ]
        );
        let solo_variable = vec![
            r("Foo-Italic-VariableFont_wght.ttf"),
            r("Foo-VariableFont_wght.ttf"),
        ];
        assert_eq!(elegir(&solo_variable)[0].0, "Foo-VariableFont_wght.ttf");
    }
}

#[cfg(test)]
mod red {
    /// Descarga de verdad (solo con `INKORA_PRUEBA_RED=1`, necesita internet).
    #[test]
    fn descarga_una_familia() {
        if std::env::var_os("INKORA_PRUEBA_RED").is_none() {
            return;
        }
        let dir = std::env::temp_dir().join("inkora-prueba-descarga");
        let _ = std::fs::remove_dir_all(&dir);
        let v = super::descargar("Kosugi Maru", &dir).unwrap();
        assert!(!v.is_empty());
        let v = super::descargar("Open Sans", &dir).unwrap();
        assert_eq!(v.len(), 4, "{v:?}");
        assert!(dir.join("OpenSans").join("OFL.txt").exists());
    }
}
