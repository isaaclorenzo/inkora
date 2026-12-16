//! Formato nativo `.ink` (antes `.inkora`): una base SQLite en un solo archivo.
//!
//! Tablas: `meta`, `capas`, `tiles` (16384 bytes por tile, comprimidos con
//! LZ4 y con el tamaño por delante), `referencias` (imágenes de referencia en
//! PNG) y `miniatura`. Se usa el diario por defecto con `synchronous=NORMAL`,
//! sin WAL, para que el documento sea un único archivo portable.
//!
//! Formato 1: capas planas con nombre, visibilidad, opacidad y fusión.
//! Formato 2: carpetas, bloqueos, máscara de recorte, capa de referencia,
//! etiqueta de color, resolución e imágenes de referencia. Los archivos del
//! formato 1 se siguen abriendo y, al guardarlos, se actualizan.

use std::fs;
use std::path::{Path, PathBuf};
use std::str::FromStr;
use std::sync::Arc;

use anyhow::{Context, Result, anyhow, bail};
use inkora_core::{
    Alineacion, BlendMode, Color, Document, FormaGlobo, Globo, Guias, IRect, Layer, LayerId,
    LayerKind, Mesa, Reference, Texto, Tile, TileCoord, TileRef,
};
use rayon::prelude::*;
use rusqlite::{Connection, OpenFlags, params};
use rustc_hash::FxHashMap;

use crate::comun::ruta_temporal;
use crate::imagen::miniatura_png;

/// Versión del formato que escribe y entiende esta versión.
const FORMATO: i64 = 2;

const ESQUEMA: &str = "
CREATE TABLE IF NOT EXISTS meta(clave TEXT PRIMARY KEY, valor TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS capas(
    id INTEGER PRIMARY KEY,
    orden INTEGER NOT NULL,
    nombre TEXT NOT NULL,
    visible INTEGER NOT NULL,
    opacidad REAL NOT NULL,
    fusion TEXT NOT NULL,
    padre INTEGER,
    tipo TEXT NOT NULL DEFAULT 'raster',
    abierta INTEGER NOT NULL DEFAULT 1,
    bloqueo_alfa INTEGER NOT NULL DEFAULT 0,
    bloqueada INTEGER NOT NULL DEFAULT 0,
    recorte INTEGER NOT NULL DEFAULT 0,
    referencia INTEGER NOT NULL DEFAULT 0,
    etiqueta INTEGER NOT NULL DEFAULT 0,
    texto TEXT
);
CREATE TABLE IF NOT EXISTS referencias(
    orden INTEGER PRIMARY KEY,
    nombre TEXT NOT NULL,
    ancho INTEGER NOT NULL,
    alto INTEGER NOT NULL,
    png BLOB NOT NULL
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

/// Columnas que el formato 2 añadió a `capas`, con su definición.
const COLUMNAS_V2: &[(&str, &str)] = &[
    ("padre", "INTEGER"),
    ("tipo", "TEXT NOT NULL DEFAULT 'raster'"),
    ("abierta", "INTEGER NOT NULL DEFAULT 1"),
    ("bloqueo_alfa", "INTEGER NOT NULL DEFAULT 0"),
    ("bloqueada", "INTEGER NOT NULL DEFAULT 0"),
    ("recorte", "INTEGER NOT NULL DEFAULT 0"),
    ("referencia", "INTEGER NOT NULL DEFAULT 0"),
    ("etiqueta", "INTEGER NOT NULL DEFAULT 0"),
    // Capas de texto (añadida sin cambiar de formato: quien no la conoce la ignora).
    ("texto", "TEXT"),
];

fn columnas(c: &Connection, tabla: &str) -> Result<Vec<String>> {
    let mut st = c.prepare(&format!("PRAGMA table_info({tabla})"))?;
    let v = st
        .query_map([], |r| r.get::<_, String>(1))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(v)
}

/// Pone al día un archivo del formato 1 (añade las columnas nuevas).
fn migrar(c: &Connection) -> Result<()> {
    let hay = columnas(c, "capas")?;
    for (col, def) in COLUMNAS_V2 {
        if !hay.iter().any(|h| h == col) {
            c.execute_batch(&format!("ALTER TABLE capas ADD COLUMN {col} {def};"))?;
        }
    }
    Ok(())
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
    poner_meta(c, "dpi", &doc.dpi.to_string())?;
    poner_meta(c, "version_app", env!("CARGO_PKG_VERSION"))?;
    poner_meta(c, "extras", &extras_json(doc))?;

    c.execute("DELETE FROM capas", [])?;
    let mut st = c.prepare(
        "INSERT INTO capas(id, orden, nombre, visible, opacidad, fusion, padre, tipo, abierta,
                           bloqueo_alfa, bloqueada, recorte, referencia, etiqueta, texto)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)",
    )?;
    for (orden, l) in doc.layers.iter().enumerate() {
        let (tipo, abierta) = match l.kind {
            LayerKind::Raster => ("raster", true),
            LayerKind::Group { abierta } => ("grupo", abierta),
        };
        st.execute(params![
            l.id.0 as i64,
            orden as i64,
            l.name,
            l.visible as i64,
            l.opacity as f64,
            l.blend.clave(),
            l.parent.map(|p| p.0 as i64),
            tipo,
            abierta as i64,
            l.lock_alpha as i64,
            l.locked as i64,
            l.clip as i64,
            l.reference as i64,
            l.label as i64,
            l.texto.as_deref().map(texto_json),
        ])?;
    }
    Ok(())
}

fn color_json(c: inkora_core::Color) -> serde_json::Value {
    serde_json::json!([c.r, c.g, c.b, c.a])
}

fn color_de_json(v: &serde_json::Value, defecto: inkora_core::Color) -> inkora_core::Color {
    let n = |i: usize| {
        v.get(i)
            .and_then(|x| x.as_f64())
            .map(|x| (x as f32).clamp(0.0, 1.0))
    };
    match (n(0), n(1), n(2), n(3)) {
        (Some(r), Some(g), Some(b), Some(a)) => inkora_core::Color { r, g, b, a },
        _ => defecto,
    }
}

/// El texto de una capa de texto, en JSON.
fn texto_json(t: &Texto) -> String {
    serde_json::json!({
        "contenido": t.contenido,
        "familia": t.familia,
        "tam": t.tam,
        "color": color_json(t.color),
        "negrita": t.negrita,
        "cursiva": t.cursiva,
        "alineacion": t.alineacion.id(),
        "interlineado": t.interlineado,
        "espaciado": t.espaciado,
        "vertical": t.vertical,
        "caja": t.caja,
        "x": t.x,
        "y": t.y,
        "contorno": t.contorno,
        "color_contorno": color_json(t.color_contorno),
        "relieve": t.relieve,
        "color_relieve": color_json(t.color_relieve),
        "globo": t.globo.as_ref().map(|g| serde_json::json!({
            "forma": g.forma.id(),
            "cola": g.cola.map(|(x, y)| [x, y]),
            "grosor": g.grosor,
            "borde": color_json(g.borde),
            "relleno": color_json(g.relleno),
            "holgura": g.holgura,
        })),
    })
    .to_string()
}

fn texto_de_json(s: &str) -> Option<Texto> {
    let v: serde_json::Value = serde_json::from_str(s).ok()?;
    let d = Texto::default();
    let num = |k: &str, def: f32| {
        v[k].as_f64()
            .map(|x| x as f32)
            .filter(|x| x.is_finite())
            .unwrap_or(def)
    };
    let si = |k: &str| v[k].as_bool().unwrap_or(false);
    Some(Texto {
        contenido: v["contenido"].as_str()?.to_string(),
        familia: v["familia"].as_str().unwrap_or(&d.familia).to_string(),
        tam: num("tam", d.tam).clamp(1.0, 4000.0),
        color: color_de_json(&v["color"], d.color),
        negrita: si("negrita"),
        cursiva: si("cursiva"),
        alineacion: Alineacion::desde_id(v["alineacion"].as_str().unwrap_or("")),
        interlineado: num("interlineado", d.interlineado),
        espaciado: num("espaciado", 0.0),
        vertical: si("vertical"),
        caja: v["caja"]
            .as_f64()
            .map(|x| x as f32)
            .filter(|x| x.is_finite() && *x > 0.0),
        x: num("x", 0.0),
        y: num("y", 0.0),
        contorno: num("contorno", 0.0).max(0.0),
        color_contorno: color_de_json(&v["color_contorno"], d.color_contorno),
        relieve: num("relieve", 0.0).clamp(0.0, 500.0),
        color_relieve: color_de_json(&v["color_relieve"], d.color_relieve),
        globo: globo_de_json(&v["globo"]),
    })
}

fn globo_de_json(v: &serde_json::Value) -> Option<Globo> {
    v.as_object()?;
    let d = Globo::default();
    let num = |k: &str, def: f32| {
        v[k].as_f64()
            .map(|x| x as f32)
            .filter(|x| x.is_finite())
            .unwrap_or(def)
    };
    let cola = v["cola"].as_array().and_then(|a| {
        let x = a.first()?.as_f64()? as f32;
        let y = a.get(1)?.as_f64()? as f32;
        (x.is_finite() && y.is_finite()).then_some((x, y))
    });
    Some(Globo {
        forma: FormaGlobo::desde_id(v["forma"].as_str().unwrap_or("")),
        cola,
        grosor: num("grosor", d.grosor).clamp(0.0, 200.0),
        borde: color_de_json(&v["borde"], d.borde),
        relleno: color_de_json(&v["relleno"], d.relleno),
        holgura: num("holgura", d.holgura).clamp(0.0, 10.0),
    })
}

fn escribir_referencias(c: &Connection, doc: &Document) -> Result<()> {
    // Solo se reescriben si cambiaron (se compara por nombre y tamaño).
    let previas: Vec<(String, i64, i64)> = {
        let mut st = c.prepare("SELECT nombre, ancho, alto FROM referencias ORDER BY orden")?;
        st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
            .collect::<rusqlite::Result<Vec<_>>>()?
    };
    let actuales: Vec<(String, i64, i64)> = doc
        .references
        .iter()
        .map(|r| (r.name.clone(), r.width as i64, r.height as i64))
        .collect();
    if previas == actuales {
        return Ok(());
    }
    c.execute("DELETE FROM referencias", [])?;
    let mut st = c.prepare(
        "INSERT INTO referencias(orden, nombre, ancho, alto, png) VALUES (?1, ?2, ?3, ?4, ?5)",
    )?;
    for (i, r) in doc.references.iter().enumerate() {
        let png = crate::imagen::png_rgba(r.width, r.height, &r.rgba)?;
        st.execute(params![
            i as i64,
            r.name,
            r.width as i64,
            r.height as i64,
            png
        ])?;
    }
    Ok(())
}

/// Lleva el archivo al estado de `doc` tocando solo lo que cambió respecto
/// a `previo`. Devuelve el mapa de tiles que ya están escritos.
fn sincronizar(c: &Connection, doc: &Document, previo: &Mapa) -> Result<Mapa> {
    c.execute_batch(ESQUEMA)?;
    migrar(c)?;
    escribir_capas_y_meta(c, doc)?;
    escribir_referencias(c, doc)?;

    let mut nuevo = Mapa::default();
    let mut pendientes: Vec<(Clave, TileRef)> = Vec::new();
    for capa in doc.layers.iter().filter(|l| !l.is_group()) {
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

fn rect_json(r: IRect) -> serde_json::Value {
    serde_json::json!([r.x0, r.y0, r.x1, r.y1])
}

fn rect_de(v: &serde_json::Value) -> Option<IRect> {
    let a = v.as_array()?;
    let n = |i: usize| a.get(i)?.as_i64().map(|x| x as i32);
    Some(IRect::new(n(0)?, n(1)?, n(2)?, n(3)?))
}

/// Guías, trazados y mesas de trabajo en JSON (lo que no son píxeles).
fn extras_json(doc: &Document) -> String {
    use serde_json::json;
    let p = |q: (f32, f32)| json!([q.0, q.1]);
    let trazados: Vec<_> = doc
        .trazados
        .iter()
        .map(|t| {
            json!({
                "nombre": t.nombre,
                "cerrado": t.cerrado,
                "nodos": t.nodos.iter().map(|n| json!([p(n.p), p(n.entrada), p(n.salida)])).collect::<Vec<_>>(),
            })
        })
        .collect();
    let mesas: Vec<_> = doc
        .mesas
        .iter()
        .map(|m| json!({"nombre": m.nombre, "rect": rect_json(m.rect)}))
        .collect();
    json!({
        "guias": doc.guias.map(|g| json!({"acabado": rect_json(g.acabado), "marco": rect_json(g.marco)})),
        "trazados": trazados,
        "mesas": mesas,
    })
    .to_string()
}

fn leer_extras(doc: &mut Document, texto: &str) {
    use inkora_core::trazado::{Nodo, Trazado};
    let Ok(v) = serde_json::from_str::<serde_json::Value>(texto) else {
        log::warn!("extras del documento ilegibles");
        return;
    };
    if let Some(g) = v.get("guias").filter(|g| !g.is_null())
        && let (Some(a), Some(m)) = (
            g.get("acabado").and_then(rect_de),
            g.get("marco").and_then(rect_de),
        )
    {
        doc.guias = Some(Guias {
            acabado: a,
            marco: m,
        });
    }
    let punto = |v: &serde_json::Value| -> Option<(f32, f32)> {
        let a = v.as_array()?;
        Some((a.first()?.as_f64()? as f32, a.get(1)?.as_f64()? as f32))
    };
    for t in v
        .get("trazados")
        .and_then(|t| t.as_array())
        .into_iter()
        .flatten()
    {
        let mut tr = Trazado::nuevo(
            t.get("nombre")
                .and_then(|n| n.as_str())
                .unwrap_or("Trazado"),
        );
        tr.cerrado = t.get("cerrado").and_then(|c| c.as_bool()).unwrap_or(false);
        for n in t
            .get("nodos")
            .and_then(|n| n.as_array())
            .into_iter()
            .flatten()
        {
            let Some(a) = n.as_array() else { continue };
            if let (Some(p), Some(e), Some(s)) = (
                a.first().and_then(punto),
                a.get(1).and_then(punto),
                a.get(2).and_then(punto),
            ) {
                tr.nodos.push(Nodo {
                    p,
                    entrada: e,
                    salida: s,
                });
            }
        }
        doc.trazados.push(tr);
    }
    for m in v
        .get("mesas")
        .and_then(|m| m.as_array())
        .into_iter()
        .flatten()
    {
        if let Some(r) = m.get("rect").and_then(rect_de) {
            doc.mesas.push(Mesa {
                nombre: m
                    .get("nombre")
                    .and_then(|n| n.as_str())
                    .unwrap_or("Mesa")
                    .to_string(),
                rect: r,
            });
        }
    }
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

/// Abre la base en solo lectura y comprueba que sea un documento de Inkora
/// compatible. Devuelve también la versión del formato.
fn abrir_lectura(ruta: &Path) -> Result<(Connection, i64)> {
    let conn = Connection::open_with_flags(ruta, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .with_context(|| format!("no se pudo abrir {}", ruta.display()))?;
    let formato: i64 = leer_meta_num(&conn, "formato")
        .with_context(|| format!("{} no es un documento de Inkora", ruta.display()))?;
    if !(1..=FORMATO).contains(&formato) {
        bail!(
            "{} usa el formato {formato}, que es de una versión más nueva de Inkora. Actualiza el programa para abrirlo.",
            ruta.display()
        );
    }
    Ok((conn, formato))
}

/// Tamaño del documento sin cargar sus píxeles.
pub(crate) fn leer_dimensiones(ruta: &Path) -> Result<(u32, u32)> {
    let (conn, _) = abrir_lectura(ruta)?;
    Ok((
        leer_meta_num(&conn, "ancho")?,
        leer_meta_num(&conn, "alto")?,
    ))
}

/// Lo que muestra la página de inicio de un documento, sin cargar sus capas.
#[derive(Clone, Debug)]
pub struct Vistazo {
    pub ancho: u32,
    pub alto: u32,
    pub dpi: f32,
    pub capas: usize,
    /// Miniatura (RGBA, lado máximo 256 px), si el archivo la tiene.
    pub miniatura: Option<(u32, u32, Vec<u8>)>,
}

/// Lee tamaño, número de capas y miniatura de un `.ink` (rápido: no toca
/// los tiles).
pub fn vistazo(ruta: &Path) -> Result<Vistazo> {
    let (conn, _) = abrir_lectura(ruta)?;
    let ancho = leer_meta_num(&conn, "ancho")?;
    let alto = leer_meta_num(&conn, "alto")?;
    let dpi = leer_meta_num::<f32>(&conn, "dpi")
        .ok()
        .filter(|d| d.is_finite() && *d > 0.0)
        .unwrap_or(72.0);
    let capas = conn
        .query_row("SELECT count(*) FROM capas", [], |r| r.get::<_, i64>(0))
        .unwrap_or(0)
        .max(0) as usize;
    let miniatura = conn
        .query_row("SELECT png FROM miniatura LIMIT 1", [], |r| {
            r.get::<_, Vec<u8>>(0)
        })
        .ok()
        .and_then(|png| crate::imagen::decodificar_rgba(&png).ok())
        .filter(|(w, h, _)| *w <= 1024 && *h <= 1024);
    Ok(Vistazo {
        ancho,
        alto,
        dpi,
        capas,
        miniatura,
    })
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
    let (conn, formato) = abrir_lectura(ruta)?;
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
    if let Ok(dpi) = leer_meta_num::<f32>(&conn, "dpi")
        && dpi.is_finite()
        && dpi > 0.0
    {
        doc.dpi = dpi;
    }
    if let Ok(extras) = leer_meta(&conn, "extras") {
        leer_extras(&mut doc, &extras);
    }

    let mut indice: FxHashMap<i64, usize> = FxHashMap::default();
    {
        let v2 = formato >= 2;
        let consulta = if v2 {
            "SELECT id, nombre, visible, opacidad, fusion, padre, tipo, abierta, bloqueo_alfa,
                    bloqueada, recorte, referencia, etiqueta FROM capas ORDER BY orden"
        } else {
            "SELECT id, nombre, visible, opacidad, fusion FROM capas ORDER BY orden"
        };
        let mut st = conn.prepare(consulta)?;
        let filas = st.query_map([], |r| {
            let id = r.get::<_, i64>(0)?;
            let nombre = r.get::<_, String>(1)?;
            let tipo = if v2 {
                r.get::<_, String>(6)?
            } else {
                "raster".into()
            };
            let mut capa = if tipo == "grupo" {
                Layer::group(LayerId(id as u64), nombre)
            } else {
                Layer::raster(LayerId(id as u64), nombre)
            };
            capa.visible = r.get::<_, i64>(2)? != 0;
            capa.opacity = (r.get::<_, f64>(3)? as f32).clamp(0.0, 1.0);
            capa.blend = BlendMode::de_clave(&r.get::<_, String>(4)?);
            if v2 {
                capa.parent = r.get::<_, Option<i64>>(5)?.map(|p| LayerId(p as u64));
                if let LayerKind::Group { abierta } = &mut capa.kind {
                    *abierta = r.get::<_, i64>(7)? != 0;
                }
                capa.lock_alpha = r.get::<_, i64>(8)? != 0;
                capa.locked = r.get::<_, i64>(9)? != 0;
                capa.clip = r.get::<_, i64>(10)? != 0;
                capa.reference = r.get::<_, i64>(11)? != 0;
                capa.label = r.get::<_, i64>(12)?.clamp(0, 255) as u8;
            }
            if capa.blend == BlendMode::PassThrough && !capa.is_group() {
                capa.blend = BlendMode::Normal;
            }
            Ok(capa)
        })?;
        for capa in filas {
            let capa = capa?;
            indice.insert(capa.id.0 as i64, doc.layers.len());
            doc.layers.push(capa);
        }
    }
    if doc.layers.is_empty() {
        bail!("el documento no tiene capas");
    }
    if columnas(&conn, "capas")?.iter().any(|c| c == "texto") {
        let mut st = conn.prepare("SELECT id, texto FROM capas WHERE texto IS NOT NULL")?;
        let filas = st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))?;
        for f in filas {
            let (id, json) = f?;
            if let (Some(&i), Some(t)) = (indice.get(&id), texto_de_json(&json))
                && !doc.layers[i].is_group()
            {
                doc.layers[i].texto = Some(std::sync::Arc::new(t));
            }
        }
    }
    // Un padre que no existe o que no es carpeta se ignora.
    let carpetas: Vec<LayerId> = doc
        .layers
        .iter()
        .filter(|l| l.is_group())
        .map(|l| l.id)
        .collect();
    for l in &mut doc.layers {
        if l.parent
            .is_some_and(|p| !carpetas.contains(&p) || p == l.id)
        {
            l.parent = None;
        }
    }

    if formato >= 2 {
        let mut st = conn.prepare("SELECT nombre, png FROM referencias ORDER BY orden")?;
        let filas = st
            .query_map([], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, Vec<u8>>(1)?))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        for (nombre, png) in filas {
            match image::load_from_memory(&png) {
                Ok(img) => {
                    let img = img.to_rgba8();
                    doc.references.push(Reference {
                        name: nombre,
                        width: img.width(),
                        height: img.height(),
                        rgba: Arc::new(img.into_raw()),
                    });
                }
                Err(e) => log::warn!("referencia «{nombre}» dañada: {e}"),
            }
        }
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
        if let Some(&i) = indice.get(&capa)
            && !doc.layers[i].is_group()
        {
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
            assert_eq!(la.parent, lb.parent);
            assert_eq!(la.kind, lb.kind);
            assert_eq!(
                (la.lock_alpha, la.locked, la.clip, la.reference, la.label),
                (lb.lock_alpha, lb.locked, lb.clip, lb.reference, lb.label)
            );
            assert_eq!(la.texto, lb.texto);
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
    fn guias_trazados_y_mesas_se_guardan() {
        use inkora_core::trazado::{Nodo, Trazado};
        let mut d = documento_prueba();
        d.guias = Some(Guias {
            acabado: IRect::new(10, 10, 90, 110),
            marco: IRect::new(20, 20, 80, 100),
        });
        let mut t = Trazado::nuevo("Contorno");
        t.nodos.push(Nodo::esquina((1.0, 2.0)));
        t.nodos.push(Nodo::suave((30.5, 40.0), (35.0, 50.0)));
        t.cerrado = true;
        d.trazados.push(t.clone());
        d.mesas.push(Mesa {
            nombre: "Portada".into(),
            rect: IRect::new(0, 0, 64, 64),
        });
        let ruta = ruta_unica("extras", "ink");
        Guardado::new().guardar(&d, &ruta).unwrap();
        let (leido, _) = abrir(&ruta).unwrap();
        assert_eq!(leido.guias, d.guias);
        assert_eq!(leido.trazados, vec![t]);
        assert_eq!(leido.mesas, d.mesas);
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
    fn carpetas_propiedades_y_referencias() {
        let mut d = documento_prueba();
        let gid = d.new_layer_id();
        let mut g = Layer::group(gid, "Carpeta");
        g.blend = BlendMode::PassThrough;
        d.layers.push(g);
        d.layers[1].parent = Some(gid);
        d.layers[1].blend = BlendMode::Multiply;
        d.layers[1].lock_alpha = true;
        d.layers[1].clip = true;
        d.layers[0].reference = true;
        d.layers[0].locked = true;
        d.layers[0].label = 3;
        d.dpi = 600.0;
        d.references.push(Reference {
            name: "Pose".into(),
            width: 2,
            height: 1,
            rgba: Arc::new(vec![255, 0, 0, 255, 0, 0, 255, 128]),
        });
        let ruta = ruta_unica("v2", "ink");
        Guardado::new().guardar(&d, &ruta).unwrap();
        let (l, _) = abrir(&ruta).unwrap();
        iguales(&d, &l);
        assert_eq!(l.dpi, 600.0);
        assert_eq!(l.references.len(), 1);
        assert_eq!(*l.references[0].rgba, *d.references[0].rgba);
        let _ = fs::remove_file(&ruta);
    }

    #[test]
    fn abre_y_actualiza_el_formato_1() {
        let ruta = ruta_unica("v1", "inkora");
        {
            let c = Connection::open(&ruta).unwrap();
            c.execute_batch(
                "CREATE TABLE meta(clave TEXT PRIMARY KEY, valor TEXT NOT NULL);
                 CREATE TABLE capas(id INTEGER PRIMARY KEY, orden INTEGER NOT NULL, nombre TEXT NOT NULL,
                     visible INTEGER NOT NULL, opacidad REAL NOT NULL, fusion TEXT NOT NULL);
                 CREATE TABLE tiles(capa INTEGER NOT NULL, tx INTEGER NOT NULL, ty INTEGER NOT NULL,
                     datos BLOB NOT NULL, PRIMARY KEY(capa, tx, ty));
                 CREATE TABLE miniatura(png BLOB NOT NULL);
                 INSERT INTO meta VALUES ('formato','1'),('ancho','64'),('alto','32'),
                     ('fondo','FFFFFFFF'),('capa_activa','0'),('siguiente_id','2');
                 INSERT INTO capas VALUES (1, 0, 'Vieja', 1, 0.5, 'normal');",
            )
            .unwrap();
        }
        let (mut d, mut g) = abrir(&ruta).unwrap();
        assert_eq!(d.layers[0].name, "Vieja");
        assert_eq!(d.layers[0].opacity, 0.5);
        d.layers[0].clip = true;
        g.guardar(&d, &ruta).unwrap();
        let (d2, _) = abrir(&ruta).unwrap();
        assert!(d2.layers[0].clip);
        let _ = fs::remove_file(&ruta);
    }

    #[test]
    fn vistazo_lee_tamano_capas_y_miniatura() {
        let ruta = ruta_unica("vistazo", "ink");
        let d = documento_prueba();
        Guardado::new().guardar(&d, &ruta).unwrap();
        let v = vistazo(&ruta).unwrap();
        assert_eq!((v.ancho, v.alto), (d.width, d.height));
        assert_eq!(v.capas, d.layers.len());
        let (w, h, px) = v.miniatura.expect("miniatura");
        assert!(w > 0 && h > 0 && px.len() == (w * h * 4) as usize);
        assert!(vistazo(&ruta.with_extension("no-existe")).is_err());
    }

    #[test]
    fn guarda_las_capas_de_texto() {
        let ruta = ruta_unica("texto", "ink");
        let mut d = Document::new(200, 100, Color::WHITE, "Fondo");
        let id = d.new_layer_id();
        let mut l = Layer::raster(id, "¡Pum!");
        l.texto = Some(std::sync::Arc::new(Texto {
            contenido: "¡Pum!\n\"comillas\" y \\barras\\ ドン".into(),
            familia: "Bangers".into(),
            tam: 72.5,
            color: Color::rgb(1.0, 0.2, 0.1),
            negrita: true,
            cursiva: false,
            alineacion: Alineacion::Centro,
            interlineado: 1.1,
            espaciado: 0.05,
            vertical: true,
            caja: Some(300.0),
            x: 12.5,
            y: -3.0,
            contorno: 4.0,
            color_contorno: Color::WHITE,
            relieve: 6.0,
            color_relieve: Color::rgb(0.5, 0.0, 0.0),
            globo: Some(Globo {
                forma: FormaGlobo::Grito,
                cola: Some((-40.0, 120.0)),
                ..Default::default()
            }),
        }));
        l.grid_mut()
            .tile_mut(TileCoord::new(0, 0))
            .set(1, 1, [9, 9, 9, 255]);
        d.layers.push(l);
        let mut g = Guardado::new();
        g.guardar(&d, &ruta).unwrap();
        let (d2, _) = abrir(&ruta).unwrap();
        iguales(&d, &d2);
        // Guardado incremental: quitar el texto también se guarda.
        d.layers[1].texto = None;
        g.guardar(&d, &ruta).unwrap();
        let (d3, _) = abrir(&ruta).unwrap();
        assert!(d3.layers[1].texto.is_none());
        let _ = fs::remove_file(&ruta);
    }

    #[test]
    fn rechaza_archivos_ajenos() {
        let ruta = ruta_unica("ajeno", "inkora");
        fs::write(&ruta, b"esto no es una base de datos de sqlite").unwrap();
        assert!(abrir(&ruta).is_err());
        let _ = fs::remove_file(&ruta);
    }
}
