//! Formato nativo `.inkora`: una base SQLite en un solo archivo.
//!
//! Tablas: `meta`, `capas`, `tiles` (16384 bytes por tile, comprimidos con
//! LZ4 y con el tamaño por delante) y `miniatura`. Se usa el diario por
//! defecto con `synchronous=NORMAL`, sin WAL, para que el documento sea un
//! único archivo portable.

use std::fs;
use std::path::{Path, PathBuf};
use std::str::FromStr;
use std::sync::Arc;

use anyhow::{Context, Result, anyhow, bail};
use inkora_core::{BlendMode, Color, Document, Layer, LayerId, Tile, TileCoord, TileRef};
use rayon::prelude::*;
use rusqlite::{Connection, OpenFlags, params};
use rustc_hash::FxHashMap;

use crate::comun::ruta_temporal;
use crate::imagen::miniatura_png;

/// Versión del formato que escribe y entiende esta versión.
const FORMATO: i64 = 1;

const ESQUEMA: &str = "
CREATE TABLE IF NOT EXISTS meta(clave TEXT PRIMARY KEY, valor TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS capas(
    id INTEGER PRIMARY KEY,
    orden INTEGER NOT NULL,
    nombre TEXT NOT NULL,
    visible INTEGER NOT NULL,
    opacidad REAL NOT NULL,
    fusion TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS tiles(
    capa INTEGER NOT NULL,
    tx INTEGER NOT NULL,
    ty INTEGER NOT NULL,
    datos BLOB NOT NULL,
    PRIMARY KEY(capa, tx, ty)
);
CREATE TABLE IF NOT EXISTS miniatura(png BLOB NOT NULL);
";

type Clave = (LayerId, TileCoord);
type Mapa = FxHashMap<Clave, TileRef>;
type FilaTile = (i64, i32, i32, Vec<u8>);

/// Recuerda qué tiles hay escritos en el archivo, para que volver a guardar
/// en la misma ruta solo escriba los que cambiaron.
///
/// Guarda un `Arc` por tile (no solo su dirección): así la dirección no se
/// puede reutilizar para un tile nuevo y, además, cualquier edición posterior
/// copia el tile al escribir (`Arc::make_mut`), con lo que el cambio siempre
/// se detecta con `Arc::ptr_eq`.
#[derive(Default)]
pub struct Guardado {
    ruta: Option<PathBuf>,
    tiles: Mapa,
}

impl Guardado {
    pub fn new() -> Self {
        Self::default()
    }

    /// Ruta del archivo con el que está sincronizado, si hay.
    pub fn ruta(&self) -> Option<&Path> {
        self.ruta.as_deref()
    }

    /// Olvida lo escrito: el próximo guardado será completo.
    pub fn olvidar(&mut self) {
        self.ruta = None;
        self.tiles.clear();
    }

    /// Guarda el documento. En la misma ruta que la vez anterior solo escribe
    /// los tiles cambiados y borra los desaparecidos, todo en una
    /// transacción. En una ruta nueva escribe todo en un temporal junto al
    /// destino y lo renombra de forma atómica.
    pub fn guardar(&mut self, doc: &Document, ruta: &Path) -> Result<()> {
        if self.ruta.as_deref() == Some(ruta) && ruta.is_file() {
            let mut conn = Connection::open(ruta)
                .with_context(|| format!("no se pudo abrir {}", ruta.display()))?;
            conn.execute_batch("PRAGMA synchronous=NORMAL;")?;
            let tx = conn.transaction()?;
            let nuevo = sincronizar(&tx, doc, &self.tiles)?;
            tx.commit()?;
            self.tiles = nuevo;
            return Ok(());
        }
        let tmp = ruta_temporal(ruta)?;
        borrar_con_diario(&tmp);
        match escribir_completo(&tmp, doc) {
            Ok(nuevo) => {
                if let Err(e) = fs::rename(&tmp, ruta) {
                    borrar_con_diario(&tmp);
                    return Err(e)
                        .with_context(|| format!("no se pudo escribir {}", ruta.display()));
                }
                self.ruta = Some(ruta.to_path_buf());
                self.tiles = nuevo;
                Ok(())
            }
            Err(e) => {
                borrar_con_diario(&tmp);
                Err(e)
            }
        }
    }
}

fn borrar_con_diario(ruta: &Path) {
    let _ = fs::remove_file(ruta);
    let mut diario = ruta.as_os_str().to_os_string();
    diario.push("-journal");
    let _ = fs::remove_file(PathBuf::from(diario));
}

fn escribir_completo(tmp: &Path, doc: &Document) -> Result<Mapa> {
    let mut conn =
        Connection::open(tmp).with_context(|| format!("no se pudo crear {}", tmp.display()))?;
    conn.execute_batch("PRAGMA synchronous=NORMAL;")?;
    let tx = conn.transaction()?;
    let nuevo = sincronizar(&tx, doc, &Mapa::default())?;
    tx.commit()?;
    conn.close().map_err(|(_, e)| e)?;
    Ok(nuevo)
}

fn fusion_a_texto(b: BlendMode) -> &'static str {
    match b {
        BlendMode::Normal => "normal",
    }
}

/// Hoy solo existe la fusión normal; los nombres desconocidos caen en ella.
fn fusion_de_texto(_texto: &str) -> BlendMode {
    BlendMode::Normal
}

fn poner_meta(c: &Connection, clave: &str, valor: &str) -> Result<()> {
    c.execute(
        "INSERT OR REPLACE INTO meta(clave, valor) VALUES (?1, ?2)",
        params![clave, valor],
    )?;
    Ok(())
}

fn escribir_capas_y_meta(c: &Connection, doc: &Document) -> Result<()> {
    let [r, g, b, a] = doc.background.to_u8();
    poner_meta(c, "formato", &FORMATO.to_string())?;
    poner_meta(c, "ancho", &doc.width.to_string())?;
    poner_meta(c, "alto", &doc.height.to_string())?;
    poner_meta(c, "fondo", &format!("{r:02X}{g:02X}{b:02X}{a:02X}"))?;
    poner_meta(c, "capa_activa", &doc.active.to_string())?;
    poner_meta(c, "siguiente_id", &doc.next_layer_id().to_string())?;
    poner_meta(c, "version_app", env!("CARGO_PKG_VERSION"))?;

    c.execute("DELETE FROM capas", [])?;
    let mut st = c.prepare(
        "INSERT INTO capas(id, orden, nombre, visible, opacidad, fusion)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
    )?;
    for (orden, l) in doc.layers.iter().enumerate() {
        st.execute(params![
            l.id.0 as i64,
            orden as i64,
            l.name,
            l.visible as i64,
            l.opacity as f64,
            fusion_a_texto(l.blend)
        ])?;
    }
    Ok(())
}

/// Lleva el archivo al estado de `doc` tocando solo lo que cambió respecto
/// a `previo`. Devuelve el mapa de tiles que ya están escritos.
fn sincronizar(c: &Connection, doc: &Document, previo: &Mapa) -> Result<Mapa> {
    c.execute_batch(ESQUEMA)?;
    escribir_capas_y_meta(c, doc)?;

    let mut nuevo = Mapa::default();
    let mut pendientes: Vec<(Clave, TileRef)> = Vec::new();
    for capa in &doc.layers {
        for (&coord, tile) in capa.grid().iter() {
            let clave = (capa.id, coord);
            if previo.get(&clave).is_some_and(|p| Arc::ptr_eq(p, tile)) {
                nuevo.insert(clave, tile.clone());
            } else if !tile.is_empty() {
                // Los tiles transparentes no se guardan: al abrir equivalen
                // a no tener tile.
                nuevo.insert(clave, tile.clone());
                pendientes.push((clave, tile.clone()));
            }
        }
    }

    {
        let mut borrar = c.prepare("DELETE FROM tiles WHERE capa = ?1 AND tx = ?2 AND ty = ?3")?;
        for clave in previo.keys().filter(|k| !nuevo.contains_key(*k)) {
            borrar.execute(params![clave.0.0 as i64, clave.1.x, clave.1.y])?;
        }
    }

    let comprimidos: Vec<(Clave, Vec<u8>)> = pendientes
        .par_iter()
        .map(|(k, t)| (*k, lz4_flex::compress_prepend_size(t.bytes())))
        .collect();
    {
        let mut poner =
            c.prepare("INSERT OR REPLACE INTO tiles(capa, tx, ty, datos) VALUES (?1, ?2, ?3, ?4)")?;
        for (clave, datos) in &comprimidos {
            poner.execute(params![clave.0.0 as i64, clave.1.x, clave.1.y, datos])?;
        }
    }

    c.execute("DELETE FROM miniatura", [])?;
    if doc.width > 0 && doc.height > 0 {
        let png = miniatura_png(doc)?;
        c.execute("INSERT INTO miniatura(png) VALUES (?1)", params![png])?;
    }
    Ok(nuevo)
}

fn leer_meta(c: &Connection, clave: &str) -> Result<String> {
    c.query_row(
        "SELECT valor FROM meta WHERE clave = ?1",
        params![clave],
        |r| r.get::<_, String>(0),
    )
    .with_context(|| format!("falta el dato «{clave}» del documento"))
}

fn leer_meta_num<T>(c: &Connection, clave: &str) -> Result<T>
where
    T: FromStr,
    T::Err: std::fmt::Display,
{
    let valor = leer_meta(c, clave)?;
    valor
        .trim()
        .parse::<T>()
        .map_err(|e| anyhow!("el dato «{clave}» no es válido ({valor}): {e}"))
}

/// Abre la base en solo lectura y comprueba que sea un `.inkora` compatible.
fn abrir_lectura(ruta: &Path) -> Result<Connection> {
    let conn = Connection::open_with_flags(ruta, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .with_context(|| format!("no se pudo abrir {}", ruta.display()))?;
    let formato: i64 = leer_meta_num(&conn, "formato")
        .with_context(|| format!("{} no es un documento de Inkora", ruta.display()))?;
    if formato != FORMATO {
        bail!(
            "{} usa el formato {formato}, que esta versión no entiende",
            ruta.display()
        );
    }
    Ok(conn)
}

/// Tamaño del documento sin cargar sus píxeles.
pub(crate) fn leer_dimensiones(ruta: &Path) -> Result<(u32, u32)> {
    let conn = abrir_lectura(ruta)?;
    Ok((
        leer_meta_num(&conn, "ancho")?,
        leer_meta_num(&conn, "alto")?,
    ))
}

fn decodificar_tile(datos: &[u8]) -> Result<Tile> {
    let Some(cabecera) = datos.first_chunk::<4>() else {
        bail!("bloque demasiado corto");
    };
    if u32::from_le_bytes(*cabecera) as usize != Tile::BYTES {
        bail!("tamaño de tile inesperado");
    }
    let crudo = lz4_flex::decompress_size_prepended(datos)
        .map_err(|e| anyhow!("descompresión LZ4 fallida: {e:?}"))?;
    if crudo.len() != Tile::BYTES {
        bail!("tamaño de tile inesperado tras descomprimir");
    }
    let mut tile = Tile::transparent();
    tile.bytes_mut().copy_from_slice(&crudo);
    Ok(tile)
}

/// Abre un `.inkora`. Valida el formato y devuelve también un [`Guardado`]
/// ya sincronizado con lo leído, para que el siguiente guardado en la misma
/// ruta sea incremental.
pub fn abrir(ruta: &Path) -> Result<(Document, Guardado)> {
    let conn = abrir_lectura(ruta)?;
    let ancho: u32 = leer_meta_num(&conn, "ancho")?;
    let alto: u32 = leer_meta_num(&conn, "alto")?;
    if ancho == 0 || alto == 0 {
        bail!("el documento tiene tamaño cero");
    }
    let [r, g, b, a] = {
        let hex = leer_meta(&conn, "fondo")?;
        let v = u32::from_str_radix(hex.trim(), 16)
            .map_err(|_| anyhow!("el color de fondo «{hex}» no es válido"))?;
        v.to_be_bytes()
    };
    let activa: usize = leer_meta_num(&conn, "capa_activa")?;
    let siguiente: u64 = leer_meta_num(&conn, "siguiente_id")?;

    let mut doc = Document::new(ancho, alto, Color::from_u8(r, g, b, a), "");
    doc.layers.clear();

    let mut indice: FxHashMap<i64, usize> = FxHashMap::default();
    {
        let mut st =
            conn.prepare("SELECT id, nombre, visible, opacidad, fusion FROM capas ORDER BY orden")?;
        let filas = st.query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, i64>(2)?,
                r.get::<_, f64>(3)?,
                r.get::<_, String>(4)?,
            ))
        })?;
        for fila in filas {
            let (id, nombre, visible, opacidad, fusion) = fila?;
            let mut capa = Layer::raster(LayerId(id as u64), nombre);
            capa.visible = visible != 0;
            capa.opacity = (opacidad as f32).clamp(0.0, 1.0);
            capa.blend = fusion_de_texto(&fusion);
            indice.insert(id, doc.layers.len());
            doc.layers.push(capa);
        }
    }
    if doc.layers.is_empty() {
        bail!("el documento no tiene capas");
    }

    let filas: Vec<FilaTile> = {
        let mut st = conn.prepare("SELECT capa, tx, ty, datos FROM tiles")?;
        st.query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, i32>(1)?,
                r.get::<_, i32>(2)?,
                r.get::<_, Vec<u8>>(3)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<FilaTile>>>()?
    };
    let tiles = filas
        .into_par_iter()
        .map(
            |(capa, tx, ty, datos)| -> Result<(i64, TileCoord, TileRef)> {
                let tile = decodificar_tile(&datos)
                    .with_context(|| format!("tile ({tx}, {ty}) de la capa {capa} dañado"))?;
                Ok((capa, TileCoord::new(tx, ty), Arc::new(tile)))
            },
        )
        .collect::<Result<Vec<_>>>()?;

    let mut guardado = Guardado {
        ruta: Some(ruta.to_path_buf()),
        tiles: Mapa::default(),
    };
    for (capa, coord, tile) in tiles {
        if let Some(&i) = indice.get(&capa) {
            doc.layers[i].grid_mut().set(coord, Some(tile.clone()));
            guardado.tiles.insert((LayerId(capa as u64), coord), tile);
        }
    }

    let mayor_id = doc.layers.iter().map(|l| l.id.0).max().unwrap_or(0);
    doc.set_next_layer_id(siguiente.max(mayor_id + 1));
    doc.active = activa.min(doc.layers.len() - 1);
    Ok((doc, guardado))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::comun::ruta_unica;
    use std::collections::BTreeMap;

    fn documento_prueba() -> Document {
        let mut d = Document::new(200, 150, Color::from_u8(250, 240, 230, 255), "Fondo");
        let id = d.new_layer_id();
        d.layers.push(Layer::raster(id, "Línea ñ «2»"));
        let g = d.layers[0].grid_mut();
        g.tile_mut(TileCoord::new(0, 0))
            .set(3, 4, [10, 20, 30, 255]);
        g.tile_mut(TileCoord::new(2, 1)).set(1, 1, [50, 0, 0, 100]);
        d.layers[1].opacity = 0.37;
        d.layers[1].visible = false;
        d.layers[1]
            .grid_mut()
            .tile_mut(TileCoord::new(1, 1))
            .set(7, 7, [0, 0, 128, 128]);
        d.active = 1;
        d
    }

    fn iguales(a: &Document, b: &Document) {
        assert_eq!((a.width, a.height), (b.width, b.height));
        assert_eq!(a.background.to_u8(), b.background.to_u8());
        assert_eq!(a.active, b.active);
        assert_eq!(a.next_layer_id(), b.next_layer_id());
        assert_eq!(a.layers.len(), b.layers.len());
        for (la, lb) in a.layers.iter().zip(&b.layers) {
            assert_eq!(la.id, lb.id);
            assert_eq!(la.name, lb.name);
            assert_eq!(la.visible, lb.visible);
            assert_eq!(la.opacity, lb.opacity);
            assert_eq!(la.blend, lb.blend);
            assert_eq!(la.grid().len(), lb.grid().len());
            for (c, t) in la.grid().iter() {
                assert_eq!(Some(&**t), lb.grid().get(*c).map(|t| &**t), "{c:?}");
            }
        }
    }

    fn datos_tiles(ruta: &Path) -> BTreeMap<(i64, i32, i32), Vec<u8>> {
        let c = Connection::open(ruta).unwrap();
        let mut st = c.prepare("SELECT capa, tx, ty, datos FROM tiles").unwrap();
        st.query_map([], |r| Ok(((r.get(0)?, r.get(1)?, r.get(2)?), r.get(3)?)))
            .unwrap()
            .map(|f| f.unwrap())
            .collect()
    }

    /// Sustituye los datos de un tile por una marca: si el guardado
    /// incremental no lo reescribe, la marca sigue ahí.
    fn marcar(ruta: &Path, capa: i64, tx: i32, ty: i32) {
        let c = Connection::open(ruta).unwrap();
        let n = c
            .execute(
                "UPDATE tiles SET datos = x'AA' WHERE capa = ?1 AND tx = ?2 AND ty = ?3",
                params![capa, tx, ty],
            )
            .unwrap();
        assert_eq!(n, 1);
    }

    #[test]
    fn ida_y_vuelta() {
        let d = documento_prueba();
        let ruta = ruta_unica("ida", "inkora");
        let mut g = Guardado::new();
        g.guardar(&d, &ruta).unwrap();
        let (leido, g2) = abrir(&ruta).unwrap();
        iguales(&d, &leido);
        assert_eq!(g2.ruta(), Some(ruta.as_path()));
        // La miniatura se escribió.
        let c = Connection::open(&ruta).unwrap();
        let n: i64 = c
            .query_row("SELECT length(png) FROM miniatura", [], |r| r.get(0))
            .unwrap();
        assert!(n > 0);
        drop(c);
        let _ = fs::remove_file(&ruta);
    }

    #[test]
    fn guardado_incremental() {
        let mut d = documento_prueba();
        let ruta = ruta_unica("incremental", "inkora");
        let mut g = Guardado::new();
        g.guardar(&d, &ruta).unwrap();
        assert_eq!(datos_tiles(&ruta).len(), 3);
        let id0 = d.layers[0].id.0 as i64;
        let id1 = d.layers[1].id.0 as i64;
        marcar(&ruta, id0, 2, 1);

        // Modifica un tile, borra otro y renombra una capa.
        d.layers[0]
            .grid_mut()
            .tile_mut(TileCoord::new(0, 0))
            .set(9, 9, [1, 2, 3, 255]);
        d.layers[1].grid_mut().set(TileCoord::new(1, 1), None);
        d.layers[1].name = "Renombrada".into();
        g.guardar(&d, &ruta).unwrap();

        let t = datos_tiles(&ruta);
        assert_eq!(t.len(), 2);
        assert!(!t.contains_key(&(id1, 1, 1)));
        assert_eq!(t[&(id0, 2, 1)], vec![0xAA], "no cambió y no se reescribe");
        assert_ne!(t[&(id0, 0, 0)], vec![0xAA]);

        // Un guardado completo deja el archivo igual al documento.
        g.olvidar();
        assert!(g.ruta().is_none());
        g.guardar(&d, &ruta).unwrap();
        let (leido, mut g2) = abrir(&ruta).unwrap();
        iguales(&d, &leido);

        // Un Guardado venido de `abrir` también es incremental.
        marcar(&ruta, id0, 0, 0);
        let mut d2 = leido;
        d2.layers[0]
            .grid_mut()
            .tile_mut(TileCoord::new(2, 1))
            .set(0, 0, [5, 5, 5, 255]);
        g2.guardar(&d2, &ruta).unwrap();
        let t = datos_tiles(&ruta);
        assert_eq!(t[&(id0, 0, 0)], vec![0xAA]);
        assert_ne!(t[&(id0, 2, 1)], vec![0xAA]);

        // Cambiar de ruta escribe todo y no deja el temporal.
        let otra = ruta_unica("incremental-otra", "inkora");
        g2.guardar(&d2, &otra).unwrap();
        assert!(!ruta_temporal(&otra).unwrap().exists());
        iguales(&d2, &abrir(&otra).unwrap().0);

        let _ = fs::remove_file(&ruta);
        let _ = fs::remove_file(&otra);
    }

    #[test]
    fn rechaza_archivos_ajenos() {
        let ruta = ruta_unica("ajeno", "inkora");
        fs::write(&ruta, b"esto no es una base de datos de sqlite").unwrap();
        assert!(abrir(&ruta).is_err());
        let _ = fs::remove_file(&ruta);
    }
}
