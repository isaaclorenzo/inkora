//! Recuperación: copias automáticas de documentos sin guardar.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use crate::nativo::leer_dimensiones;

/// Un documento que quedó en la carpeta de recuperación.
#[derive(Clone, Debug)]
pub struct Recuperable {
    pub ruta: PathBuf,
    pub modificado: SystemTime,
    pub ancho: u32,
    pub alto: u32,
}

/// Carpeta donde se guardan las copias de recuperación (`base/recuperacion`).
pub fn carpeta_recuperacion(base: &Path) -> PathBuf {
    base.join("recuperacion")
}

/// Copias recuperables, la más reciente primero. Los archivos corruptos o
/// que no son documentos de Inkora se ignoran.
pub fn listar_recuperables(base: &Path) -> Vec<Recuperable> {
    let Ok(entradas) = fs::read_dir(carpeta_recuperacion(base)) else {
        return Vec::new();
    };
    let mut lista: Vec<Recuperable> = entradas
        .flatten()
        .filter_map(|e| {
            let ruta = e.path();
            if ruta.extension().is_none_or(|x| x != "ink" && x != "inkora") {
                return None;
            }
            let modificado = e.metadata().ok()?.modified().ok()?;
            match leer_dimensiones(&ruta) {
                Ok((ancho, alto)) => Some(Recuperable {
                    ruta,
                    modificado,
                    ancho,
                    alto,
                }),
                Err(e) => {
                    log::warn!("copia de recuperación ignorada ({}): {e:#}", ruta.display());
                    None
                }
            }
        })
        .collect();
    lista.sort_by_key(|r| std::cmp::Reverse(r.modificado));
    lista
}

/// Borra una copia de recuperación (y su diario de SQLite, si quedó).
pub fn borrar_recuperacion(ruta: &Path) {
    if let Err(e) = fs::remove_file(ruta)
        && e.kind() != std::io::ErrorKind::NotFound
    {
        log::warn!("no se pudo borrar {}: {e}", ruta.display());
    }
    let mut diario = ruta.as_os_str().to_os_string();
    diario.push("-journal");
    let _ = fs::remove_file(PathBuf::from(diario));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::comun::ruta_unica;
    use crate::nativo::Guardado;
    use inkora_core::{Color, Document};

    #[test]
    fn lista_y_borra() {
        let base = ruta_unica("recuperacion", "dir");
        let carpeta = carpeta_recuperacion(&base);
        assert!(listar_recuperables(&base).is_empty());
        fs::create_dir_all(&carpeta).unwrap();

        let doc = Document::new(80, 60, Color::WHITE, "Capa");
        let buena = carpeta.join("a.inkora");
        Guardado::new().guardar(&doc, &buena).unwrap();
        fs::write(carpeta.join("rota.inkora"), b"basura").unwrap();
        fs::write(carpeta.join("otro.txt"), b"hola").unwrap();

        let lista = listar_recuperables(&base);
        assert_eq!(lista.len(), 1);
        assert_eq!((lista[0].ancho, lista[0].alto), (80, 60));
        assert_eq!(lista[0].ruta, buena);

        borrar_recuperacion(&buena);
        assert!(listar_recuperables(&base).is_empty());
        let _ = fs::remove_dir_all(&base);
    }
}
