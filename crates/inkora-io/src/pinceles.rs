//! Importación de pinceles de otros programas y carpeta de pinceles del
//! usuario.
//!
//! Formatos que se leen:
//! - GIMP: `.gbr` (punta), `.gih` (punta animada), `.pat` (textura).
//! - Photoshop: `.abr` versiones 1, 2, 6 y 10 (puntas de muestra).
//! - Krita: `.kpp` (ajustes del preset) y `.bundle` (paquete con puntas,
//!   texturas y presets).
//! - Clip Studio Paint: `.sut` (la imagen de la punta y los ajustes básicos).
//! - Imágenes `.png`, `.jpg`, `.webp`… como punta o como textura.
//!
//! Lo importado se copia a la carpeta del usuario
//! (`%APPDATA%\Inkora\pinceles`): las puntas y texturas como PNG en gris y
//! cada pincel como un `.json` legible y editable a mano.

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, anyhow, bail};
use inkora_brush::{Biblioteca, BrushSettings, Gris, ModoPincel, Pincel, Punta, Textura};
use std::sync::Arc;

/// Lado máximo de una punta importada (las más grandes se reducen).
const LADO_MAX: usize = 768;

/// Lo que sale de un archivo de pinceles.
#[derive(Default)]
pub struct Paquete {
    pub puntas: Vec<PuntaImportada>,
    pub texturas: Vec<(String, Gris)>,
    pub pinceles: Vec<PincelImportado>,
}

pub struct PuntaImportada {
    pub nombre: String,
    pub cuadros: Vec<Gris>,
    /// Separación del archivo original, en fracción del diámetro.
    pub espaciado: Option<f32>,
}

/// Ajustes de un preset y el nombre (o archivo) de su punta, si usa una.
pub struct PincelImportado {
    pub nombre: String,
    pub ajustes: BrushSettings,
    pub punta: Option<String>,
}

/// Extensiones que entiende [`importar`].
pub const EXTENSIONES: &[&str] = &[
    "abr", "gbr", "gih", "pat", "kpp", "bundle", "sut", "png", "jpg", "jpeg", "webp", "bmp",
];

pub fn importar(ruta: &Path) -> Result<Paquete> {
    let datos = fs::read(ruta).with_context(|| format!("no se pudo leer {}", ruta.display()))?;
    let nombre = ruta
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "Pincel".into());
    let ext = ruta
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    match ext.as_str() {
        "sut" => sut::leer(ruta, &nombre),
        _ => importar_datos(&datos, &ext, &nombre),
    }
}

/// Importa desde memoria según la extensión.
pub fn importar_datos(datos: &[u8], ext: &str, nombre: &str) -> Result<Paquete> {
    let mut p = Paquete::default();
    match ext {
        "gbr" => {
            let (n, g, esp) = gimp::gbr(datos)?.0;
            p.puntas.push(PuntaImportada {
                nombre: if n.is_empty() { nombre.into() } else { n },
                cuadros: vec![reducir(g)],
                espaciado: esp,
            });
        }
        "gih" => {
            let (n, cuadros, esp) = gimp::gih(datos)?;
            p.puntas.push(PuntaImportada {
                nombre: if n.is_empty() { nombre.into() } else { n },
                cuadros: cuadros.into_iter().map(reducir).collect(),
                espaciado: esp,
            });
        }
        "pat" => {
            let (n, g) = gimp::pat(datos)?;
            p.texturas
                .push((if n.is_empty() { nombre.into() } else { n }, g));
        }
        "abr" => {
            for (i, (n, g, esp)) in abr::leer(datos)?.into_iter().enumerate() {
                p.puntas.push(PuntaImportada {
                    nombre: if n.is_empty() {
                        format!("{nombre} {}", i + 1)
                    } else {
                        n
                    },
                    cuadros: vec![reducir(g)],
                    espaciado: esp,
                });
            }
        }
        "kpp" => p.pinceles.push(krita::kpp(datos, nombre)?),
        "bundle" | "zip" => krita::bundle(datos, &mut p)?,
        _ => {
            let g = desde_imagen(datos)?;
            p.puntas.push(PuntaImportada {
                nombre: nombre.into(),
                cuadros: vec![reducir(g)],
                espaciado: None,
            });
        }
    }
    if p.puntas.is_empty() && p.texturas.is_empty() && p.pinceles.is_empty() {
        bail!("el archivo no contiene pinceles que Inkora pueda usar");
    }
    Ok(p)
}

/// Convierte una imagen en máscara: con transparencia se usa el alfa; si es
/// opaca, lo oscuro pinta (como en Photoshop y GIMP).
pub fn desde_imagen(datos: &[u8]) -> Result<Gris> {
    let img = image::load_from_memory(datos)
        .context("imagen no válida")?
        .to_rgba8();
    Ok(mascara_rgba(
        img.width() as usize,
        img.height() as usize,
        img.as_raw(),
    ))
}

pub fn mascara_rgba(w: usize, h: usize, rgba: &[u8]) -> Gris {
    let con_alfa = rgba.as_chunks::<4>().0.iter().any(|p| p[3] < 250);
    let px = rgba
        .as_chunks::<4>()
        .0
        .iter()
        .map(|p| {
            let lum = (p[0] as u32 * 54 + p[1] as u32 * 183 + p[2] as u32 * 19) >> 8;
            if con_alfa { p[3] } else { (255 - lum) as u8 }
        })
        .collect();
    Gris::new(w, h, px)
}

/// Textura (gris) desde una imagen: claro = papel que deja pintar.
pub fn textura_desde_imagen(datos: &[u8]) -> Result<Gris> {
    let img = image::load_from_memory(datos)
        .context("imagen no válida")?
        .to_luma8();
    Ok(Gris::new(
        img.width() as usize,
        img.height() as usize,
        img.into_raw(),
    ))
}

/// Recorta el borde vacío y reduce si es muy grande.
fn reducir(g: Gris) -> Gris {
    let g = recortar(g);
    let lado = g.w.max(g.h);
    if lado <= LADO_MAX {
        return g;
    }
    let f = LADO_MAX as f32 / lado as f32;
    let (w, h) = (
        ((g.w as f32 * f).round() as usize).max(1),
        ((g.h as f32 * f).round() as usize).max(1),
    );
    let img = image::GrayImage::from_raw(g.w as u32, g.h as u32, g.px).expect("tamaño");
    let r = image::imageops::resize(
        &img,
        w as u32,
        h as u32,
        image::imageops::FilterType::Triangle,
    );
    Gris::new(w, h, r.into_raw())
}

fn recortar(g: Gris) -> Gris {
    let (mut x0, mut y0, mut x1, mut y1) = (g.w, g.h, 0, 0);
    for y in 0..g.h {
        for x in 0..g.w {
            if g.px[y * g.w + x] > 2 {
                x0 = x0.min(x);
                y0 = y0.min(y);
                x1 = x1.max(x + 1);
                y1 = y1.max(y + 1);
            }
        }
    }
    if x1 <= x0 || (x0 == 0 && y0 == 0 && x1 == g.w && y1 == g.h) {
        return g;
    }
    // Un píxel de margen para el filtrado.
    let (x0, y0) = (x0.saturating_sub(1), y0.saturating_sub(1));
    let (x1, y1) = ((x1 + 1).min(g.w), (y1 + 1).min(g.h));
    let (w, h) = (x1 - x0, y1 - y0);
    let mut px = Vec::with_capacity(w * h);
    for y in y0..y1 {
        px.extend_from_slice(&g.px[y * g.w + x0..y * g.w + x1]);
    }
    Gris::new(w, h, px)
}

// ───────────────────────────── lectura binaria ─────────────────────────────

struct Lector<'a> {
    d: &'a [u8],
    pos: usize,
}

impl<'a> Lector<'a> {
    fn new(d: &'a [u8]) -> Self {
        Self { d, pos: 0 }
    }
    fn quedan(&self) -> usize {
        self.d.len().saturating_sub(self.pos)
    }
    fn bytes(&mut self, n: usize) -> Result<&'a [u8]> {
        if self.quedan() < n {
            bail!("archivo cortado");
        }
        let s = &self.d[self.pos..self.pos + n];
        self.pos += n;
        Ok(s)
    }
    fn saltar(&mut self, n: usize) -> Result<()> {
        self.bytes(n).map(|_| ())
    }
    fn u8(&mut self) -> Result<u8> {
        Ok(self.bytes(1)?[0])
    }
    fn u16(&mut self) -> Result<u16> {
        let b = self.bytes(2)?;
        Ok(u16::from_be_bytes([b[0], b[1]]))
    }
    fn u32(&mut self) -> Result<u32> {
        let b = self.bytes(4)?;
        Ok(u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
    }
    fn i32(&mut self) -> Result<i32> {
        Ok(self.u32()? as i32)
    }
}

fn texto_c(b: &[u8]) -> String {
    let fin = b.iter().position(|&c| c == 0).unwrap_or(b.len());
    String::from_utf8_lossy(&b[..fin]).trim().to_string()
}

fn tamano_valido(w: usize, h: usize) -> Result<()> {
    if w == 0 || h == 0 || w > 10_000 || h > 10_000 {
        bail!("tamaño de punta no válido ({w}×{h})");
    }
    Ok(())
}

// ─────────────────────────────────── GIMP ───────────────────────────────────

mod gimp {
    use super::*;

    /// Nombre, máscara y espaciado de una punta GIMP.
    pub type PuntaGbr = (String, Gris, Option<f32>);

    /// Lee un `.gbr`. Devuelve (nombre, máscara, espaciado) y los bytes usados.
    pub fn gbr(d: &[u8]) -> Result<(PuntaGbr, usize)> {
        let mut l = Lector::new(d);
        let cab = l.u32()? as usize;
        let version = l.u32()?;
        let w = l.u32()? as usize;
        let h = l.u32()? as usize;
        let bytes = l.u32()? as usize;
        tamano_valido(w, h)?;
        let (espaciado, usado) = match version {
            1 => (None, 20),
            2 | 3 => {
                if l.bytes(4)? != b"GIMP" {
                    bail!("no es un pincel de GIMP");
                }
                (Some(l.u32()? as f32 / 100.0), 28)
            }
            v => bail!("versión de .gbr desconocida ({v})"),
        };
        if cab < usado {
            bail!("cabecera de .gbr no válida");
        }
        let nombre = texto_c(l.bytes(cab - usado)?);
        let n = w * h;
        let datos = l.bytes(n * bytes)?;
        let px = match bytes {
            1 => datos.to_vec(),
            // Pincel de color: se usa el alfa.
            4 => datos.as_chunks::<4>().0.iter().map(|p| p[3]).collect(),
            // GIMP 2.x con 16 bits por canal (versión 3): byte alto.
            2 => datos.as_chunks::<2>().0.iter().map(|p| p[0]).collect(),
            b => bail!("formato de píxel de .gbr no soportado ({b} bytes)"),
        };
        Ok((
            (nombre, Gris::new(w, h, px), espaciado.filter(|e| *e > 0.0)),
            l.pos,
        ))
    }

    pub fn gih(d: &[u8]) -> Result<(String, Vec<Gris>, Option<f32>)> {
        // Dos líneas de texto y luego los .gbr seguidos.
        let mut lineas = 0;
        let mut pos = 0;
        while lineas < 2 && pos < d.len() {
            if d[pos] == b'\n' {
                lineas += 1;
            }
            pos += 1;
        }
        let cabecera = String::from_utf8_lossy(&d[..pos]);
        let nombre = cabecera.lines().next().unwrap_or("").trim().to_string();
        let n: usize = cabecera
            .lines()
            .nth(1)
            .and_then(|l| l.split_whitespace().next())
            .and_then(|v| v.parse().ok())
            .unwrap_or(1);
        let mut cuadros = Vec::new();
        let mut esp = None;
        for _ in 0..n.min(512) {
            if pos >= d.len() {
                break;
            }
            let ((_, g, e), usado) = gbr(&d[pos..])?;
            pos += usado;
            esp = esp.or(e);
            cuadros.push(g);
        }
        if cuadros.is_empty() {
            bail!("el .gih no tiene imágenes");
        }
        Ok((nombre, cuadros, esp))
    }

    pub fn pat(d: &[u8]) -> Result<(String, Gris)> {
        let mut l = Lector::new(d);
        let cab = l.u32()? as usize;
        let _version = l.u32()?;
        let w = l.u32()? as usize;
        let h = l.u32()? as usize;
        let bytes = l.u32()? as usize;
        tamano_valido(w, h)?;
        if l.bytes(4)? != b"GPAT" || cab < 24 {
            bail!("no es una textura de GIMP");
        }
        let nombre = texto_c(l.bytes(cab - 24)?);
        let datos = l.bytes(w * h * bytes)?;
        let px = match bytes {
            1 | 2 => datos.chunks_exact(bytes).map(|p| p[0]).collect(),
            3 | 4 => datos
                .chunks_exact(bytes)
                .map(|p| ((p[0] as u32 * 54 + p[1] as u32 * 183 + p[2] as u32 * 19) >> 8) as u8)
                .collect(),
            b => bail!("formato de .pat no soportado ({b} bytes)"),
        };
        Ok((nombre, Gris::new(w, h, px)))
    }
}

// ──────────────────────────────── Photoshop ────────────────────────────────

mod abr {
    use super::*;

    pub fn leer(d: &[u8]) -> Result<Vec<(String, Gris, Option<f32>)>> {
        let mut l = Lector::new(d);
        let version = l.u16()?;
        match version {
            1 | 2 => v12(&mut l, version),
            6 | 10 => {
                let sub = l.u16()?;
                v6(&mut l, sub)
            }
            v => bail!("versión de .abr no soportada ({v})"),
        }
    }

    fn v12(l: &mut Lector, version: u16) -> Result<Vec<(String, Gris, Option<f32>)>> {
        let n = l.u16()?;
        let mut out = Vec::new();
        for _ in 0..n {
            if l.quedan() < 6 {
                break;
            }
            let tipo = l.u16()?;
            let tam = l.u32()? as usize;
            let siguiente = l.pos + tam;
            if tipo == 2 {
                let r = (|| -> Result<(String, Gris, Option<f32>)> {
                    l.saltar(4)?;
                    let esp = l.u16()? as f32 / 100.0;
                    let nombre = if version == 2 {
                        ucs2(l)?
                    } else {
                        String::new()
                    };
                    l.saltar(1 + 8)?;
                    let (top, left, bottom, right) = (l.i32()?, l.i32()?, l.i32()?, l.i32()?);
                    let prof = l.u16()?;
                    let comp = l.u8()?;
                    let g = muestra(l, top, left, bottom, right, prof, comp)?;
                    Ok((nombre, g, (esp > 0.0).then_some(esp)))
                })();
                match r {
                    Ok(v) => out.push(v),
                    Err(e) => log::warn!("punta de .abr ignorada: {e}"),
                }
            }
            // Tipo 1 = punta calculada (redonda): Inkora ya la tiene.
            l.pos = siguiente.min(l.d.len());
        }
        Ok(out)
    }

    fn ucs2(l: &mut Lector) -> Result<String> {
        let n = l.u32()? as usize;
        let b = l.bytes(n * 2)?;
        let u: Vec<u16> = b
            .as_chunks::<2>()
            .0
            .iter()
            .map(|c| u16::from_be_bytes(*c))
            .collect();
        Ok(String::from_utf16_lossy(&u)
            .trim_end_matches('\0')
            .trim()
            .to_string())
    }

    /// Busca una sección `8BIM` con la clave dada y devuelve su contenido.
    fn seccion<'a>(l: &mut Lector<'a>, clave: &[u8; 4]) -> Result<Option<&'a [u8]>> {
        while l.quedan() >= 12 {
            let firma = l.bytes(4)?;
            if firma != b"8BIM" {
                bail!("estructura de .abr no válida");
            }
            let k = l.bytes(4)?;
            let tam = l.u32()? as usize;
            let tam_par = tam.min(l.quedan());
            let datos = l.bytes(tam_par)?;
            // Las secciones van alineadas a par.
            if tam % 2 == 1 && l.quedan() > 0 {
                l.saltar(1)?;
            }
            if k == clave {
                return Ok(Some(datos));
            }
        }
        Ok(None)
    }

    fn v6(l: &mut Lector, sub: u16) -> Result<Vec<(String, Gris, Option<f32>)>> {
        let Some(samp) = seccion(l, b"samp")? else {
            bail!("el .abr no tiene puntas de muestra");
        };
        let mut s = Lector::new(samp);
        let mut out = Vec::new();
        while s.quedan() > 4 {
            let tam = s.u32()? as usize;
            let tam4 = tam.div_ceil(4) * 4;
            let siguiente = s.pos + tam4;
            let r = (|| -> Result<Gris> {
                s.saltar(if sub == 1 { 47 } else { 301 })?;
                let (top, left, bottom, right) = (s.i32()?, s.i32()?, s.i32()?, s.i32()?);
                let prof = s.u16()?;
                let comp = s.u8()?;
                muestra(&mut s, top, left, bottom, right, prof, comp)
            })();
            match r {
                Ok(g) => out.push((String::new(), g, None)),
                Err(e) => log::warn!("punta de .abr ignorada: {e}"),
            }
            s.pos = siguiente.min(samp.len());
        }
        Ok(out)
    }

    fn muestra(
        l: &mut Lector,
        top: i32,
        left: i32,
        bottom: i32,
        right: i32,
        prof: u16,
        comp: u8,
    ) -> Result<Gris> {
        let w = (right - left).max(0) as usize;
        let h = (bottom - top).max(0) as usize;
        tamano_valido(w, h)?;
        let bpp = (prof as usize / 8).max(1);
        let fila = w * bpp;
        let mut px = vec![0u8; fila * h];
        if comp == 0 {
            px.copy_from_slice(l.bytes(fila * h)?);
        } else {
            let mut largos = Vec::with_capacity(h);
            for _ in 0..h {
                largos.push(l.u16()? as usize);
            }
            for (y, n) in largos.into_iter().enumerate() {
                let datos = l.bytes(n)?;
                packbits(datos, &mut px[y * fila..(y + 1) * fila]);
            }
        }
        let px = if bpp == 1 {
            px
        } else {
            px.chunks_exact(bpp).map(|p| p[0]).collect()
        };
        Ok(Gris::new(w, h, px))
    }

    /// Descompresión PackBits (RLE de Apple, la que usa Photoshop).
    pub fn packbits(src: &[u8], dst: &mut [u8]) {
        let (mut i, mut o) = (0, 0);
        while i < src.len() && o < dst.len() {
            let n = src[i] as i8;
            i += 1;
            if n == -128 {
                continue;
            }
            if n < 0 {
                let k = (1 - n as i32) as usize;
                let v = src.get(i).copied().unwrap_or(0);
                i += 1;
                for _ in 0..k {
                    if o < dst.len() {
                        dst[o] = v;
                        o += 1;
                    }
                }
            } else {
                let k = n as usize + 1;
                for _ in 0..k {
                    if i < src.len() && o < dst.len() {
                        dst[o] = src[i];
                        o += 1;
                    }
                    i += 1;
                }
            }
        }
    }
}

// ───────────────────────────────── Krita ──────────────────────────────────

mod krita {
    use super::*;

    /// Textos de los trozos tEXt / zTXt / iTXt de un PNG.
    pub fn textos_png(d: &[u8]) -> Vec<(String, String)> {
        let mut v = Vec::new();
        if d.len() < 8 || &d[..8] != b"\x89PNG\r\n\x1a\n" {
            return v;
        }
        let mut p = 8;
        while p + 8 <= d.len() {
            let n = u32::from_be_bytes([d[p], d[p + 1], d[p + 2], d[p + 3]]) as usize;
            let tipo = &d[p + 4..p + 8];
            let ini = p + 8;
            let fin = ini + n;
            if fin > d.len() {
                break;
            }
            let c = &d[ini..fin];
            let cero = c.iter().position(|&b| b == 0);
            if let Some(z) = cero {
                let clave = String::from_utf8_lossy(&c[..z]).into_owned();
                let resto = &c[z + 1..];
                let texto = match tipo {
                    b"tEXt" => Some(String::from_utf8_lossy(resto).into_owned()),
                    b"zTXt" => resto
                        .get(1..)
                        .and_then(|z| miniz_oxide::inflate::decompress_to_vec_zlib(z).ok())
                        .map(|b| String::from_utf8_lossy(&b).into_owned()),
                    b"iTXt" => itxt(resto),
                    _ => None,
                };
                if let Some(t) = texto {
                    v.push((clave, t));
                }
            }
            if tipo == b"IEND" {
                break;
            }
            p = fin + 4;
        }
        v
    }

    fn itxt(r: &[u8]) -> Option<String> {
        let comp = *r.first()?;
        let r = r.get(2..)?;
        // Etiqueta de idioma y clave traducida, ambas terminadas en cero.
        let a = r.iter().position(|&b| b == 0)?;
        let r = &r[a + 1..];
        let b = r.iter().position(|&b| b == 0)?;
        let r = &r[b + 1..];
        if comp == 1 {
            miniz_oxide::inflate::decompress_to_vec_zlib(r)
                .ok()
                .map(|b| String::from_utf8_lossy(&b).into_owned())
        } else {
            Some(String::from_utf8_lossy(r).into_owned())
        }
    }

    /// Valor de un atributo XML `nombre="…"` dentro de `s`.
    pub fn atributo<'a>(s: &'a str, nombre: &str) -> Option<&'a str> {
        let pat = format!("{nombre}=\"");
        let mut desde = 0;
        while let Some(i) = s[desde..].find(&pat) {
            let i = desde + i;
            // Que no sea el final de otro nombre (p. ej. «xname=»).
            let antes = s[..i].chars().last();
            if antes.is_none_or(|c| c.is_whitespace() || c == '<') {
                let ini = i + pat.len();
                let fin = s[ini..].find('"')? + ini;
                return Some(&s[ini..fin]);
            }
            desde = i + pat.len();
        }
        None
    }

    fn desescapar(s: &str) -> String {
        s.replace("&lt;", "<")
            .replace("&gt;", ">")
            .replace("&quot;", "\"")
            .replace("&apos;", "'")
            .replace("&amp;", "&")
    }

    /// Valor de `<param name="X" ...>valor</param>` (con o sin CDATA).
    fn param(xml: &str, nombre: &str) -> Option<String> {
        let pat = format!("name=\"{nombre}\"");
        let i = xml.find(&pat)?;
        let ini = xml[i..].find('>')? + i + 1;
        let fin = xml[ini..].find("</param>")? + ini;
        let v = xml[ini..fin].trim();
        let v = v
            .strip_prefix("<![CDATA[")
            .and_then(|v| v.strip_suffix("]]>"))
            .unwrap_or(v);
        Some(desescapar(v))
    }

    fn num(xml: &str, nombre: &str) -> Option<f32> {
        param(xml, nombre).and_then(|v| v.trim().parse().ok())
    }

    pub fn kpp(d: &[u8], nombre_archivo: &str) -> Result<PincelImportado> {
        let textos = textos_png(d);
        let xml = textos
            .iter()
            .find(|(k, _)| k == "preset")
            .map(|(_, v)| v.clone())
            .ok_or_else(|| anyhow!("el .kpp no contiene un preset de Krita"))?;
        let nombre = atributo(&xml, "name")
            .map(desescapar)
            .filter(|n| !n.is_empty())
            .unwrap_or_else(|| nombre_archivo.replace('_', " "));
        let paintop = atributo(&xml, "paintopid")
            .unwrap_or("paintbrush")
            .to_string();
        let mut s = BrushSettings::default();
        let def = param(&xml, "brush_definition").unwrap_or_default();
        let mut punta = None;
        if !def.is_empty() {
            if let Some(d) = atributo(&def, "diameter").and_then(|v| v.parse::<f32>().ok()) {
                s.size = d;
            }
            if let Some(v) = atributo(&def, "spacing").and_then(|v| v.parse::<f32>().ok()) {
                s.spacing = v.clamp(0.02, 10.0);
            }
            if let Some(v) = atributo(&def, "angle").and_then(|v| v.parse::<f32>().ok()) {
                s.angulo = v.to_degrees();
            }
            if let Some(v) = atributo(&def, "ratio").and_then(|v| v.parse::<f32>().ok()) {
                s.redondez = v.clamp(0.02, 1.0);
            }
            if let Some(v) = atributo(&def, "hfade").and_then(|v| v.parse::<f32>().ok()) {
                // En Krita, fade 1 = borde duro.
                s.hardness = v.clamp(0.0, 1.0);
            }
            let tipo = atributo(&def, "type").unwrap_or("");
            if tipo != "auto_brush" {
                punta = atributo(&def, "filename").map(|f| f.to_string());
                if let Some(e) = atributo(&def, "scale").and_then(|v| v.parse::<f32>().ok())
                    && let Some(base) =
                        atributo(&def, "BrushWidth").and_then(|v| v.parse::<f32>().ok())
                {
                    s.size = base * e;
                }
            }
        }
        if let Some(v) = num(&xml, "OpacityValue") {
            s.opacity = v.clamp(0.01, 1.0);
        }
        if let Some(v) = num(&xml, "FlowValue") {
            s.flow = v.clamp(0.01, 1.0);
        }
        s.size_pressure = param(&xml, "PressureSize").is_some_and(|v| v == "true")
            || param(&xml, "PressureSize").is_none();
        s.opacity_pressure = param(&xml, "PressureOpacity").is_some_and(|v| v == "true");
        s.flow_pressure = param(&xml, "PressureFlow").is_some_and(|v| v == "true");
        if param(&xml, "CompositeOp").is_some_and(|v| v == "erase")
            || param(&xml, "EraserMode").is_some_and(|v| v == "true")
        {
            s.modo = ModoPincel::Borrar;
        }
        match paintop.as_str() {
            "colorsmudge" => {
                if param(&xml, "SmudgeRateValue").is_some()
                    && num(&xml, "ColorRateValue").unwrap_or(0.0) <= 0.01
                {
                    s.modo = ModoPincel::Difuminar;
                } else {
                    s.mezcla = num(&xml, "SmudgeRateValue").unwrap_or(0.5).clamp(0.0, 1.0) * 0.7;
                }
            }
            "spraybrush" => {
                s.dispersion = 0.8;
                s.cantidad = 4;
            }
            "airbrush" => s.acumular = true,
            _ => {}
        }
        if param(&xml, "Texture/Pattern/Enabled").is_some_and(|v| v == "true") {
            s.textura = "papel".into();
            s.textura_fuerza = 0.5;
        }
        s.size = s
            .size
            .clamp(BrushSettings::SIZE_MIN, BrushSettings::SIZE_MAX);
        Ok(PincelImportado {
            nombre,
            ajustes: s,
            punta,
        })
    }

    pub fn bundle(d: &[u8], p: &mut Paquete) -> Result<()> {
        let archivos = zip::leer(d)?;
        for (ruta, datos) in &archivos {
            let nombre = Path::new(ruta)
                .file_stem()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_default();
            let ext = Path::new(ruta)
                .extension()
                .map(|e| e.to_string_lossy().to_ascii_lowercase())
                .unwrap_or_default();
            let carpeta = ruta.split('/').next().unwrap_or("");
            let r: Result<()> = (|| {
                match (carpeta, ext.as_str()) {
                    ("brushes", "gbr") => {
                        let ((_, g, e), _) = gimp::gbr(datos)?;
                        p.puntas.push(PuntaImportada {
                            nombre: archivo(ruta),
                            cuadros: vec![reducir(g)],
                            espaciado: e,
                        });
                    }
                    ("brushes", "gih") => {
                        let (_, c, e) = gimp::gih(datos)?;
                        p.puntas.push(PuntaImportada {
                            nombre: archivo(ruta),
                            cuadros: c.into_iter().map(reducir).collect(),
                            espaciado: e,
                        });
                    }
                    ("brushes", "png") => p.puntas.push(PuntaImportada {
                        nombre: archivo(ruta),
                        cuadros: vec![reducir(desde_imagen(datos)?)],
                        espaciado: None,
                    }),
                    ("patterns", "pat") => p.texturas.push(gimp::pat(datos)?),
                    ("patterns", "png" | "jpg") => p
                        .texturas
                        .push((nombre.clone(), textura_desde_imagen(datos)?)),
                    ("paintoppresets", "kpp") => p.pinceles.push(kpp(datos, &nombre)?),
                    _ => {}
                }
                Ok(())
            })();
            if let Err(e) = r {
                log::warn!("{ruta}: {e}");
            }
        }
        Ok(())
    }

    /// Nombre de archivo con extensión: así lo cita el preset.
    fn archivo(ruta: &str) -> String {
        ruta.rsplit('/').next().unwrap_or(ruta).to_string()
    }
}

/// Lector ZIP mínimo (sin cifrado; almacenado o deflate), suficiente para los
/// paquetes de Krita.
mod zip {
    use super::*;

    fn u16le(d: &[u8], p: usize) -> usize {
        u16::from_le_bytes([d[p], d[p + 1]]) as usize
    }
    fn u32le(d: &[u8], p: usize) -> usize {
        u32::from_le_bytes([d[p], d[p + 1], d[p + 2], d[p + 3]]) as usize
    }

    pub fn leer(d: &[u8]) -> Result<Vec<(String, Vec<u8>)>> {
        // Fin del directorio central: firma 0x06054b50 cerca del final.
        let desde = d.len().saturating_sub(22 + 65_535);
        let eocd = (desde..d.len().saturating_sub(21))
            .rev()
            .find(|&i| d[i..i + 4] == [0x50, 0x4b, 0x05, 0x06])
            .ok_or_else(|| anyhow!("no es un archivo ZIP"))?;
        let n = u16le(d, eocd + 10);
        let mut p = u32le(d, eocd + 16);
        let mut out = Vec::new();
        for _ in 0..n {
            if p + 46 > d.len() || d[p..p + 4] != [0x50, 0x4b, 0x01, 0x02] {
                bail!("directorio ZIP dañado");
            }
            let metodo = u16le(d, p + 10);
            let comp = u32le(d, p + 20);
            let tam = u32le(d, p + 24);
            let ln = u16le(d, p + 28);
            let le = u16le(d, p + 30);
            let lc = u16le(d, p + 32);
            let local = u32le(d, p + 42);
            let nombre = String::from_utf8_lossy(&d[p + 46..p + 46 + ln]).into_owned();
            p += 46 + ln + le + lc;
            if nombre.ends_with('/') || tam > 64 << 20 {
                continue;
            }
            if local + 30 > d.len() {
                continue;
            }
            let ini = local + 30 + u16le(d, local + 26) + u16le(d, local + 28);
            let Some(datos) = d.get(ini..ini + comp) else {
                continue;
            };
            let contenido = match metodo {
                0 => datos.to_vec(),
                8 => match miniz_oxide::inflate::decompress_to_vec_with_limit(datos, tam.max(1)) {
                    Ok(v) => v,
                    Err(_) => continue,
                },
                _ => continue,
            };
            out.push((nombre, contenido));
        }
        Ok(out)
    }
}

// ────────────────────────────── Clip Studio ───────────────────────────────

mod sut {
    use super::*;
    use rusqlite::{Connection, OpenFlags};

    /// La imagen de la punta va como PNG dentro de un bloque binario: se toma
    /// desde la última firma PNG hasta el final del último IEND.
    fn png_incrustado(b: &[u8]) -> Option<&[u8]> {
        const FIRMA: &[u8] = b"\x89PNG";
        const FIN: &[u8] = b"IEND";
        let ini = b.windows(4).rposition(|w| w == FIRMA)?;
        let fin = b.windows(4).rposition(|w| w == FIN)? + 8;
        (fin > ini && fin <= b.len()).then(|| &b[ini..fin])
    }

    pub fn leer(ruta: &Path, nombre_archivo: &str) -> Result<Paquete> {
        let c = Connection::open_with_flags(ruta, OpenFlags::SQLITE_OPEN_READ_ONLY)
            .context("no es un archivo de Clip Studio válido")?;
        let mut p = Paquete::default();
        let nombre: String = c
            .query_row(
                "SELECT NodeName FROM Node WHERE NodeName IS NOT NULL LIMIT 1",
                [],
                |r| r.get(0),
            )
            .unwrap_or_else(|_| nombre_archivo.to_string());
        let mut st = c.prepare("SELECT FileData FROM MaterialFile")?;
        let blobs: Vec<Vec<u8>> = st
            .query_map([], |r| r.get::<_, Vec<u8>>(0))?
            .filter_map(|r| r.ok())
            .collect();
        let mut cuadros = Vec::new();
        for b in &blobs {
            if let Some(png) = png_incrustado(b)
                && let Ok(g) = desde_imagen(png)
            {
                cuadros.push(reducir(g));
            }
        }
        let mut ajustes = BrushSettings::default();
        // Ajustes básicos de la variante (si las columnas existen).
        let leer_f = |col: &str| -> Option<f64> {
            c.query_row(&format!("SELECT {col} FROM Variant LIMIT 1"), [], |r| {
                r.get::<_, f64>(0)
            })
            .ok()
        };
        if let Some(v) = leer_f("BrushSize") {
            ajustes.size = (v as f32).clamp(BrushSettings::SIZE_MIN, BrushSettings::SIZE_MAX);
        }
        if let Some(v) = leer_f("Opacity") {
            ajustes.opacity = (v as f32 / 100.0).clamp(0.01, 1.0);
        }
        if let Some(v) = leer_f("BrushHardness") {
            ajustes.hardness = (v as f32 / 100.0).clamp(0.0, 1.0);
        }
        if let Some(v) = leer_f("BrushInterval") {
            ajustes.spacing = (v as f32 / 100.0).clamp(0.02, 5.0);
        }
        if let Some(v) = leer_f("BrushThickness") {
            ajustes.redondez = (v as f32 / 100.0).clamp(0.05, 1.0);
        }
        if let Some(v) = leer_f("BrushRotation") {
            ajustes.angulo = v as f32;
        }
        let tiene_punta = !cuadros.is_empty();
        if tiene_punta {
            p.puntas.push(PuntaImportada {
                nombre: nombre.clone(),
                cuadros,
                espaciado: None,
            });
        }
        p.pinceles.push(PincelImportado {
            nombre: nombre.clone(),
            ajustes,
            punta: tiene_punta.then_some(nombre),
        });
        Ok(p)
    }
}

// ──────────────────────────── carpeta del usuario ────────────────────────────

/// `%APPDATA%\Inkora\pinceles` (o el equivalente en otros sistemas).
pub fn carpeta_usuario() -> PathBuf {
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("XDG_DATA_HOME").map(PathBuf::from))
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("Inkora").join("pinceles")
}

fn guardar_gris(ruta: &Path, g: &Gris) -> Result<()> {
    let img = image::GrayImage::from_raw(g.w as u32, g.h as u32, g.px.clone())
        .ok_or_else(|| anyhow!("imagen no válida"))?;
    img.save(ruta)?;
    Ok(())
}

fn leer_gris(ruta: &Path) -> Result<Gris> {
    let img = image::open(ruta)?.to_luma8();
    Ok(Gris::new(
        img.width() as usize,
        img.height() as usize,
        img.into_raw(),
    ))
}

fn id_archivo(s: &str) -> String {
    let t: String = s
        .chars()
        .map(|c| {
            if c.is_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect();
    let t = t.trim_matches('-').to_string();
    if t.is_empty() { "x".into() } else { t }
}

fn libre(dir: &Path, base: &str, ext: &str) -> String {
    let mut id = base.to_string();
    let mut n = 2;
    while dir.join(format!("{id}.{ext}")).exists() {
        id = format!("{base}-{n}");
        n += 1;
    }
    id
}

/// Carga en la biblioteca las puntas, texturas y pinceles del usuario.
/// Devuelve los avisos de archivos que no se pudieron leer.
pub fn cargar_usuario(b: &mut Biblioteca, dir: &Path) -> Vec<String> {
    let mut avisos = Vec::new();
    let leer_dir = |d: PathBuf| -> Vec<PathBuf> {
        let mut v: Vec<PathBuf> = fs::read_dir(d)
            .map(|r| r.filter_map(|e| e.ok().map(|e| e.path())).collect())
            .unwrap_or_default();
        v.sort();
        v
    };
    // Las puntas con varios cuadros se guardan como nombre.0.png, nombre.1.png…
    let mut grupos: Vec<(String, Vec<Gris>)> = Vec::new();
    for ruta in leer_dir(dir.join("puntas")) {
        if ruta.extension().is_none_or(|e| e != "png") {
            continue;
        }
        let stem = ruta
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        let id = match stem.rsplit_once('.') {
            Some((a, n)) if n.parse::<u32>().is_ok() => a.to_string(),
            _ => stem.clone(),
        };
        match leer_gris(&ruta) {
            Ok(g) => match grupos.iter_mut().find(|(i, _)| *i == id) {
                Some((_, v)) => v.push(g),
                None => grupos.push((id, vec![g])),
            },
            Err(e) => avisos.push(format!("{}: {e}", ruta.display())),
        }
    }
    for (id, cuadros) in grupos {
        let p = Punta::new(id.replace('-', " "), cuadros);
        b.recursos.puntas.insert(format!("u:{id}"), Arc::new(p));
    }
    for ruta in leer_dir(dir.join("texturas")) {
        if ruta.extension().is_none_or(|e| e != "png") {
            continue;
        }
        let id = ruta
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        match leer_gris(&ruta) {
            Ok(img) => {
                b.recursos.texturas.insert(
                    format!("u:{id}"),
                    Arc::new(Textura {
                        nombre: id.replace('-', " "),
                        img,
                    }),
                );
            }
            Err(e) => avisos.push(format!("{}: {e}", ruta.display())),
        }
    }
    for ruta in leer_dir(dir.to_path_buf()) {
        if ruta.extension().is_none_or(|e| e != "json") {
            continue;
        }
        let r = fs::read_to_string(&ruta)
            .map_err(anyhow::Error::from)
            .and_then(|t| serde_json::from_str::<Pincel>(&t).map_err(Into::into));
        match r {
            Ok(mut p) => {
                if p.id.is_empty() {
                    p.id = format!(
                        "usuario-{}",
                        ruta.file_stem().unwrap_or_default().to_string_lossy()
                    );
                }
                b.poner(p);
            }
            Err(e) => avisos.push(format!("{}: {e}", ruta.display())),
        }
    }
    avisos
}

/// Guarda (o sobrescribe) un pincel del usuario.
pub fn guardar_pincel(dir: &Path, p: &Pincel) -> Result<()> {
    fs::create_dir_all(dir)?;
    let txt = serde_json::to_string_pretty(p)?;
    let ruta = dir.join(format!("{}.json", id_archivo(&p.id)));
    fs::write(&ruta, txt).with_context(|| format!("no se pudo guardar {}", ruta.display()))
}

pub fn borrar_pincel(dir: &Path, id: &str) -> Result<()> {
    let ruta = dir.join(format!("{}.json", id_archivo(id)));
    if ruta.exists() {
        fs::remove_file(ruta)?;
    }
    Ok(())
}

/// Guarda una punta nueva y devuelve su identificador en la biblioteca.
pub fn guardar_punta(dir: &Path, nombre: &str, cuadros: &[Gris]) -> Result<String> {
    let d = dir.join("puntas");
    fs::create_dir_all(&d)?;
    let base = libre(&d, &id_archivo(nombre), "png");
    // Evita choque con nombre.0.png de otra punta.
    let base = if d.join(format!("{base}.0.png")).exists() {
        libre(&d, &format!("{base}-b"), "png")
    } else {
        base
    };
    if cuadros.len() == 1 {
        guardar_gris(&d.join(format!("{base}.png")), &cuadros[0])?;
    } else {
        for (i, g) in cuadros.iter().enumerate() {
            guardar_gris(&d.join(format!("{base}.{i}.png")), g)?;
        }
    }
    Ok(format!("u:{base}"))
}

pub fn guardar_textura(dir: &Path, nombre: &str, g: &Gris) -> Result<String> {
    let d = dir.join("texturas");
    fs::create_dir_all(&d)?;
    let base = libre(&d, &id_archivo(nombre), "png");
    guardar_gris(&d.join(format!("{base}.png")), g)?;
    Ok(format!("u:{base}"))
}

/// Resultado de instalar un paquete importado.
pub struct Instalado {
    pub pinceles: Vec<String>,
    pub puntas: usize,
    pub texturas: usize,
}

/// Copia lo importado a la carpeta del usuario y lo añade a la biblioteca.
/// Cada punta suelta (sin preset que la use) se convierte en un pincel.
pub fn instalar(
    b: &mut Biblioteca,
    dir: &Path,
    paquete: Paquete,
    categoria: &str,
) -> Result<Instalado> {
    let mut ids_punta: Vec<(String, String, Option<f32>)> = Vec::new();
    for pt in &paquete.puntas {
        let id = guardar_punta(dir, &pt.nombre, &pt.cuadros)?;
        let mut punta = Punta::new(pt.nombre.clone(), pt.cuadros.clone());
        punta.espaciado = pt.espaciado;
        b.recursos.puntas.insert(id.clone(), Arc::new(punta));
        ids_punta.push((pt.nombre.clone(), id, pt.espaciado));
    }
    let mut ids_tex = Vec::new();
    for (n, g) in &paquete.texturas {
        let id = guardar_textura(dir, n, g)?;
        b.recursos.texturas.insert(
            id.clone(),
            Arc::new(Textura {
                nombre: n.clone(),
                img: g.clone(),
            }),
        );
        ids_tex.push(id);
    }
    let mut usadas = vec![false; ids_punta.len()];
    let mut nuevos = Vec::new();
    for pi in paquete.pinceles {
        let mut ajustes = pi.ajustes;
        if let Some(f) = &pi.punta {
            let sin_ext = f.rsplit_once('.').map_or(f.as_str(), |(a, _)| a);
            if let Some(k) = ids_punta.iter().position(|(n, _, _)| {
                n == f || n == sin_ext || n.rsplit_once('.').is_some_and(|(a, _)| a == sin_ext)
            }) {
                ajustes.punta = ids_punta[k].1.clone();
                usadas[k] = true;
            }
        }
        let id = b.id_libre(&pi.nombre);
        let p = Pincel {
            id: id.clone(),
            nombre: pi.nombre,
            categoria: categoria.into(),
            ajustes,
            de_usuario: true,
        };
        guardar_pincel(dir, &p)?;
        b.poner(p);
        nuevos.push(id);
    }
    for (k, (nombre, id_punta, esp)) in ids_punta.iter().enumerate() {
        if usadas[k] {
            continue;
        }
        let ajustes = BrushSettings {
            punta: id_punta.clone(),
            size: 60.0,
            min_size: 0.3,
            spacing: esp.unwrap_or(0.15).clamp(0.02, 5.0),
            hardness: 1.0,
            ..BrushSettings::default()
        };
        let id = b.id_libre(nombre);
        let p = Pincel {
            id: id.clone(),
            nombre: nombre.clone(),
            categoria: categoria.into(),
            ajustes,
            de_usuario: true,
        };
        guardar_pincel(dir, &p)?;
        b.poner(p);
        nuevos.push(id);
    }
    // Las texturas sueltas quedan disponibles en el editor de pinceles.
    Ok(Instalado {
        pinceles: nuevos,
        puntas: paquete.puntas.len(),
        texturas: ids_tex.len(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gbr_v2(nombre: &str, w: u32, h: u32, px: &[u8]) -> Vec<u8> {
        let mut v = Vec::new();
        let n = nombre.as_bytes();
        let cab = 28 + n.len() as u32 + 1;
        for x in [cab, 2, w, h, 1] {
            v.extend_from_slice(&x.to_be_bytes());
        }
        v.extend_from_slice(b"GIMP");
        v.extend_from_slice(&25u32.to_be_bytes());
        v.extend_from_slice(n);
        v.push(0);
        v.extend_from_slice(px);
        v
    }

    /// ABR v1 con una punta de 3×2 comprimida con RLE.
    fn abr_v1_muestra() -> Vec<u8> {
        // Una punta de 3×2 comprimida.
        let mut cuerpo = Vec::new();
        cuerpo.extend_from_slice(&0u32.to_be_bytes()); // misc
        cuerpo.extend_from_slice(&25u16.to_be_bytes()); // espaciado
        cuerpo.push(1); // antialias
        cuerpo.extend_from_slice(&[0; 8]); // límites cortos
        for v in [0i32, 0, 2, 3] {
            cuerpo.extend_from_slice(&v.to_be_bytes());
        }
        cuerpo.extend_from_slice(&8u16.to_be_bytes());
        cuerpo.push(1); // RLE
        cuerpo.extend_from_slice(&2u16.to_be_bytes());
        cuerpo.extend_from_slice(&2u16.to_be_bytes());
        cuerpo.extend_from_slice(&[0xFE, 200]); // fila 1: 200 200 200
        cuerpo.extend_from_slice(&[0xFE, 10]);
        let mut d = Vec::new();
        d.extend_from_slice(&1u16.to_be_bytes());
        d.extend_from_slice(&1u16.to_be_bytes());
        d.extend_from_slice(&2u16.to_be_bytes());
        d.extend_from_slice(&(cuerpo.len() as u32).to_be_bytes());
        d.extend_from_slice(&cuerpo);
        d
    }

    /// KPP de Krita: un PNG con el preajuste en un bloque tEXt.
    fn kpp_muestra() -> Vec<u8> {
        let xml = r#"<Preset paintopid="paintbrush" name="Tinta &amp; agua"><param type="string" name="brush_definition"><![CDATA[<Brush type="auto_brush" spacing="0.05" angle="0" randomness="0" density="1" useAutoSpacing="0"><MaskGenerator diameter="42" ratio="0.5" hfade="0.9" vfade="0.9" spikes="2" type="circle" antialiasEdges="1"/></Brush>]]></param><param type="string" name="OpacityValue"><![CDATA[0.8]]></param><param name="CompositeOp" type="string"><![CDATA[normal]]></param></Preset>"#;
        let mut png = b"\x89PNG\r\n\x1a\n".to_vec();
        let mut chunk = b"preset\0".to_vec();
        chunk.extend_from_slice(xml.as_bytes());
        png.extend_from_slice(&(chunk.len() as u32).to_be_bytes());
        png.extend_from_slice(b"tEXt");
        png.extend_from_slice(&chunk);
        png.extend_from_slice(&[0; 4]);
        png
    }

    /// Archivos rotos, truncados o que no son lo que dicen: deben dar un
    /// error, nunca tumbar el programa.
    #[test]
    fn archivos_rotos_no_tumban_el_programa() {
        let mut semilla = 0x1234_5678u32;
        let mut azar = move || {
            semilla = semilla.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (semilla >> 24) as u8
        };
        let px: Vec<u8> = (0..64).map(|i| i * 4).collect();
        let validos: Vec<Vec<u8>> = vec![
            gbr_v2("Roto", 8, 8, &px),
            abr_v1_muestra(),
            kpp_muestra(),
            b"8BIM".to_vec(),
            b"PK\x03\x04".to_vec(),
            b"\x89PNG\r\n\x1a\n".to_vec(),
        ];
        let exts = [
            "abr", "kpp", "bundle", "sut", "gbr", "gih", "png", "jpg", "zip",
        ];
        for ext in exts {
            for base in &validos {
                // Todos los cortes posibles de un archivo bueno.
                for n in 0..base.len() {
                    let _ = importar_datos(&base[..n], ext, "roto");
                }
                // Y versiones con bytes cambiados al azar.
                for _ in 0..40 {
                    let mut d = base.clone();
                    for _ in 0..4 {
                        let i = azar() as usize % d.len();
                        d[i] = azar();
                    }
                    let _ = importar_datos(&d, ext, "roto");
                }
            }
            // Basura pura de varios tamaños.
            for n in [0usize, 1, 7, 64, 600] {
                let d: Vec<u8> = (0..n).map(|_| azar()).collect();
                let _ = importar_datos(&d, ext, "roto");
            }
        }
    }

    #[test]
    fn lee_gbr_y_gih() {
        let px: Vec<u8> = (0..16).map(|i| i * 16).collect();
        let d = gbr_v2("Prueba", 4, 4, &px);
        let ((n, g, esp), usado) = gimp::gbr(&d).unwrap();
        assert_eq!(n, "Prueba");
        assert_eq!((g.w, g.h), (4, 4));
        assert_eq!(g.px, px);
        assert_eq!(esp, Some(0.25));
        assert_eq!(usado, d.len());
        let mut gih =
            b"Animada\n2 ncells:2 cellwidth:4 cellheight:4 dim:1 rank0:2 selection0:random\n"
                .to_vec();
        gih.extend_from_slice(&d);
        gih.extend_from_slice(&d);
        let (n, c, _) = gimp::gih(&gih).unwrap();
        assert_eq!(n, "Animada");
        assert_eq!(c.len(), 2);
    }

    #[test]
    fn packbits() {
        let src = [0xFEu8, 7, 2, 1, 2, 3];
        let mut dst = [0u8; 6];
        abr::packbits(&src, &mut dst);
        assert_eq!(dst, [7, 7, 7, 1, 2, 3]);
    }

    #[test]
    fn lee_abr_v1_con_rle() {
        let d = abr_v1_muestra();
        let v = abr::leer(&d).unwrap();
        assert_eq!(v.len(), 1);
        assert_eq!(v[0].1.px, vec![200, 200, 200, 10, 10, 10]);
        assert_eq!(v[0].2, Some(0.25));
    }

    #[test]
    fn lee_kpp_de_texto_png() {
        let png = kpp_muestra();
        let p = krita::kpp(&png, "archivo").unwrap();
        assert_eq!(p.nombre, "Tinta & agua");
        assert_eq!(p.ajustes.size, 42.0);
        assert!((p.ajustes.opacity - 0.8).abs() < 1e-6);
        assert!((p.ajustes.redondez - 0.5).abs() < 1e-6);
        assert!((p.ajustes.spacing - 0.05).abs() < 1e-6);
    }

    #[test]
    fn imagen_como_punta() {
        // Imagen opaca: lo negro pinta.
        let rgba = [0u8, 0, 0, 255, 255, 255, 255, 255];
        let g = mascara_rgba(2, 1, &rgba);
        assert_eq!(g.px, vec![255, 0]);
        // Con transparencia: manda el alfa.
        let rgba = [255u8, 255, 255, 128, 0, 0, 0, 0];
        assert_eq!(mascara_rgba(2, 1, &rgba).px, vec![128, 0]);
    }

    #[test]
    fn instala_y_vuelve_a_cargar() {
        let dir = std::env::temp_dir().join(format!("inkora-pinceles-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let mut b = Biblioteca::integrada();
        let n0 = b.pinceles.len();
        let px: Vec<u8> = (0..64).map(|i| (i * 4) as u8).collect();
        let paquete = importar_datos(&gbr_v2("Hoja", 8, 8, &px), "gbr", "hoja").unwrap();
        let r = instalar(&mut b, &dir, paquete, "Importados").unwrap();
        assert_eq!(r.pinceles.len(), 1);
        assert_eq!(b.pinceles.len(), n0 + 1);
        let mut b2 = Biblioteca::integrada();
        let avisos = cargar_usuario(&mut b2, &dir);
        assert!(avisos.is_empty(), "{avisos:?}");
        let p = b2.buscar(&r.pinceles[0]).unwrap();
        assert!(p.de_usuario);
        assert!(
            b2.recursos.puntas.contains_key(&p.ajustes.punta),
            "{}",
            p.ajustes.punta
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn zip_almacenado() {
        // ZIP mínimo hecho a mano con un archivo sin comprimir.
        let nombre = b"brushes/a.txt";
        let datos = b"hola";
        let mut z = Vec::new();
        z.extend_from_slice(&[0x50, 0x4b, 0x03, 0x04]);
        z.extend_from_slice(&[20, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        z.extend_from_slice(&(datos.len() as u32).to_le_bytes());
        z.extend_from_slice(&(datos.len() as u32).to_le_bytes());
        z.extend_from_slice(&(nombre.len() as u16).to_le_bytes());
        z.extend_from_slice(&0u16.to_le_bytes());
        z.extend_from_slice(nombre);
        z.extend_from_slice(datos);
        let cd = z.len();
        z.extend_from_slice(&[0x50, 0x4b, 0x01, 0x02]);
        z.extend_from_slice(&[20, 0, 20, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        z.extend_from_slice(&(datos.len() as u32).to_le_bytes());
        z.extend_from_slice(&(datos.len() as u32).to_le_bytes());
        z.extend_from_slice(&(nombre.len() as u16).to_le_bytes());
        z.extend_from_slice(&[0; 12]);
        z.extend_from_slice(&0u32.to_le_bytes());
        z.extend_from_slice(nombre);
        let tam_cd = z.len() - cd;
        z.extend_from_slice(&[0x50, 0x4b, 0x05, 0x06, 0, 0, 0, 0, 1, 0, 1, 0]);
        z.extend_from_slice(&(tam_cd as u32).to_le_bytes());
        z.extend_from_slice(&(cd as u32).to_le_bytes());
        z.extend_from_slice(&[0, 0]);
        let v = zip::leer(&z).unwrap();
        assert_eq!(v, vec![("brushes/a.txt".to_string(), b"hola".to_vec())]);
    }
}
