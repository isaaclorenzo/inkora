//! Maquetación del texto: dónde va cada glifo y dónde está cada carácter
//! (para el cursor y la selección), en coordenadas del documento.

use cosmic_text::{Attrs, Buffer, CacheKey, Family, Metrics, Shaping, Style, Weight, Wrap};
use inkora_core::{Alineacion, Texto};

use crate::Fuentes;

/// Un glifo listo para dibujar.
#[derive(Clone, Debug)]
pub struct Glifo {
    pub clave: CacheKey,
    /// Origen del glifo (pluma y línea base) en píxeles del documento.
    pub x: i32,
    pub y: i32,
    /// Glifo girado 90° (rayas y paréntesis en vertical): el punto `origen`
    /// del glifo sin girar (dibujado con la pluma en 0, 0) va a `destino`.
    pub giro: Option<((f32, f32), (f32, f32))>,
}

/// Una línea (en vertical, una columna) para colocar el cursor.
#[derive(Clone, Debug)]
pub struct Linea {
    /// Bytes del contenido que ocupa: `ini..fin`.
    pub ini: usize,
    pub fin: usize,
    /// Extremos a lo largo de la línea (x en horizontal, y en vertical).
    pub a0: f32,
    pub a1: f32,
    /// Extremos a lo ancho (y en horizontal, x en vertical).
    pub c0: f32,
    pub c1: f32,
    /// Cada carácter o grupo: bytes y extremos a lo largo de la línea.
    pub celdas: Vec<(usize, usize, f32, f32)>,
}

#[derive(Clone, Debug, Default)]
pub struct Maqueta {
    pub vertical: bool,
    pub glifos: Vec<Glifo>,
    pub lineas: Vec<Linea>,
    /// Caja del texto: x0, y0, x1, y1.
    pub caja: [f32; 4],
    /// La familia no tiene negrita: hay que engrosar al dibujar.
    pub negrita_falsa: bool,
    /// El globo de diálogo, si lo hay (lo rellena el dibujo).
    pub globo: Option<crate::globo::GeometriaGlobo>,
}

impl Maqueta {
    /// Línea donde cae el byte `b`.
    fn linea_de(&self, b: usize) -> Option<usize> {
        let dentro = self.lineas.iter().position(|l| l.ini <= b && b < l.fin);
        dentro
            .or_else(|| self.lineas.iter().rposition(|l| l.ini <= b && b <= l.fin))
            .or_else(|| (!self.lineas.is_empty()).then(|| self.lineas.len() - 1))
    }

    fn pos_en(l: &Linea, b: usize) -> f32 {
        for &(i, f, a0, _) in &l.celdas {
            if b <= i || (b > i && b < f) {
                return a0;
            }
        }
        l.a1
    }

    /// Segmento del cursor delante del byte `b`.
    pub fn cursor(&self, b: usize) -> ((f32, f32), (f32, f32)) {
        let Some(li) = self.linea_de(b) else {
            let [x0, y0, x1, y1] = self.caja;
            return if self.vertical {
                ((x0, y0), (x1, y0))
            } else {
                ((x0, y0), (x0, y1))
            };
        };
        let l = &self.lineas[li];
        let a = Self::pos_en(l, b);
        if self.vertical {
            ((l.c0, a), (l.c1, a))
        } else {
            ((a, l.c0), (a, l.c1))
        }
    }

    /// Byte más cercano a un punto del documento.
    pub fn indice_en(&self, p: (f32, f32)) -> usize {
        let (a, c) = if self.vertical {
            (p.1, p.0)
        } else {
            (p.0, p.1)
        };
        let dist = |l: &Linea| {
            if c < l.c0 {
                l.c0 - c
            } else if c > l.c1 {
                c - l.c1
            } else {
                0.0
            }
        };
        let Some(l) = self
            .lineas
            .iter()
            .min_by(|x, y| dist(x).total_cmp(&dist(y)))
        else {
            return 0;
        };
        for &(i, _, a0, a1) in &l.celdas {
            if a < (a0 + a1) / 2.0 {
                return i;
            }
        }
        l.fin
    }

    /// Byte en la línea anterior (`-1`) o siguiente (`+1`) a la misma altura.
    pub fn mover_linea(&self, b: usize, delta: isize) -> usize {
        let Some(li) = self.linea_de(b) else {
            return b;
        };
        let destino = li as isize + delta;
        if destino < 0 {
            return self.lineas[0].ini;
        }
        if destino as usize >= self.lineas.len() {
            return self.lineas[self.lineas.len() - 1].fin;
        }
        let a = Self::pos_en(&self.lineas[li], b);
        let l = &self.lineas[destino as usize];
        let c = (l.c0 + l.c1) / 2.0;
        self.indice_en(if self.vertical { (c, a) } else { (a, c) })
    }

    /// Principio y final de la línea donde está `b`.
    pub fn extremos_linea(&self, b: usize) -> (usize, usize) {
        self.linea_de(b)
            .map_or((b, b), |i| (self.lineas[i].ini, self.lineas[i].fin))
    }

    /// Rectángulos (x0, y0, x1, y1) que cubren la selección `a..b`.
    pub fn seleccion(&self, a: usize, b: usize) -> Vec<[f32; 4]> {
        let (a, b) = (a.min(b), a.max(b));
        let mut v = Vec::new();
        if a == b {
            return v;
        }
        for l in &self.lineas {
            let (i, f) = (a.max(l.ini), b.min(l.fin));
            if i >= f && !(l.ini == l.fin && a <= l.ini && l.ini < b) {
                continue;
            }
            let p0 = Self::pos_en(l, i);
            let mut p1 = Self::pos_en(l, f);
            if p1 - p0 < 2.0 {
                // Línea vacía o salto: una marca pequeña.
                p1 = p0 + (l.c1 - l.c0) * 0.25;
            }
            v.push(if self.vertical {
                [l.c0, p0, l.c1, p1]
            } else {
                [p0, l.c0, p1, l.c1]
            });
        }
        v
    }
}

fn atributos<'a>(f: &Fuentes, t: &'a Texto, familia: &'a str) -> (Attrs<'a>, bool) {
    let fam = f.buscar(familia);
    let negrita_falsa = t.negrita && fam.is_some_and(|f| !f.negrita);
    let attrs = Attrs::new()
        .family(Family::Name(familia))
        .weight(if t.negrita {
            Weight::BOLD
        } else {
            Weight::NORMAL
        })
        .style(if t.cursiva {
            Style::Italic
        } else {
            Style::Normal
        })
        .letter_spacing(t.espaciado * t.tam);
    (attrs, negrita_falsa)
}

fn tam_valido(t: &Texto) -> f32 {
    if t.tam.is_finite() {
        t.tam.clamp(1.0, 4000.0)
    } else {
        48.0
    }
}

/// Maqueta el texto.
pub fn maquetar(f: &mut Fuentes, t: &Texto) -> Maqueta {
    let tam = tam_valido(t);
    let t = &Texto {
        tam,
        interlineado: t.interlineado.clamp(0.3, 5.0),
        ..t.clone()
    };
    if t.vertical {
        vertical(f, t)
    } else {
        horizontal(f, t)
    }
}

/// Inicio (en bytes) de cada línea del contenido.
fn inicios(s: &str) -> Vec<usize> {
    let mut v = vec![0];
    v.extend(s.match_indices('\n').map(|(i, _)| i + 1));
    v
}

fn horizontal(f: &mut Fuentes, t: &Texto) -> Maqueta {
    let familia = f.resolver(&t.familia).to_string();
    let (attrs, negrita_falsa) = atributos(f, t, &familia);
    let alto_linea = t.tam * t.interlineado;
    let fs = &mut f.fs;
    let mut buf = Buffer::new(fs, Metrics::new(t.tam, alto_linea));
    let caja = t.caja.filter(|c| c.is_finite() && *c > 1.0);
    buf.set_wrap(
        fs,
        if caja.is_some() {
            Wrap::WordOrGlyph
        } else {
            Wrap::None
        },
    );
    buf.set_size(fs, caja, None);
    buf.set_text(fs, &t.contenido, &attrs, Shaping::Advanced, None);
    buf.shape_until_scroll(fs, false);
    let inicio = inicios(&t.contenido);
    let runs: Vec<_> = buf.layout_runs().collect();
    let ancho_max = runs.iter().map(|r| r.line_w).fold(0.0f32, f32::max);
    let referencia = caja.unwrap_or(ancho_max);
    let mut m = Maqueta {
        negrita_falsa,
        ..Default::default()
    };
    let mut alto = 0.0f32;
    for (k, r) in runs.iter().enumerate() {
        let off = inicio.get(r.line_i).copied().unwrap_or(0);
        let dx = match t.alineacion {
            Alineacion::Izquierda => 0.0,
            Alineacion::Centro => ((referencia - r.line_w) / 2.0).max(0.0),
            Alineacion::Derecha => (referencia - r.line_w).max(0.0),
        };
        let x0 = t.x + dx;
        let ultima_de_su_linea = runs.get(k + 1).is_none_or(|s| s.line_i != r.line_i);
        let ini = r.glyphs.iter().map(|g| g.start).min().unwrap_or(0) + off;
        let fin = if ultima_de_su_linea {
            off + r.text.len()
        } else {
            r.glyphs.iter().map(|g| g.end).max().unwrap_or(0) + off
        };
        let c0 = t.y + r.line_top;
        let mut celdas: Vec<(usize, usize, f32, f32)> = r
            .glyphs
            .iter()
            .map(|g| (off + g.start, off + g.end, x0 + g.x, x0 + g.x + g.w))
            .collect();
        celdas.sort_by_key(|c| c.0);
        m.lineas.push(Linea {
            ini: if r.glyphs.is_empty() { off } else { ini },
            fin,
            a0: x0,
            a1: x0 + r.line_w,
            c0,
            c1: c0 + r.line_height,
            celdas,
        });
        for g in r.glyphs {
            let p = g.physical((x0, t.y + r.line_y), 1.0);
            m.glifos.push(Glifo {
                clave: p.cache_key,
                x: p.x,
                y: p.y,
                giro: None,
            });
        }
        alto = alto.max(r.line_top + r.line_height);
    }
    if m.lineas.is_empty() {
        m.lineas.push(Linea {
            ini: 0,
            fin: 0,
            a0: t.x,
            a1: t.x,
            c0: t.y,
            c1: t.y + alto_linea,
            celdas: Vec::new(),
        });
    }
    let alto = alto.max(alto_linea);
    m.caja = [t.x, t.y, t.x + referencia.max(t.tam * 0.25), t.y + alto];
    m
}

/// Caracteres que en vertical se giran 90° (rayas, guiones, paréntesis...).
fn se_gira(c: char) -> bool {
    matches!(
        c,
        'ー' | '－'
            | '—'
            | '―'
            | '–'
            | '-'
            | '‐'
            | '…'
            | '‥'
            | '～'
            | '〜'
            | '~'
            | '='
            | '＝'
            | '('
            | ')'
            | '（'
            | '）'
            | '['
            | ']'
            | '［'
            | '］'
            | '{'
            | '}'
            | '｛'
            | '｝'
            | '「'
            | '」'
            | '『'
            | '』'
            | '【'
            | '】'
            | '〈'
            | '〉'
            | '《'
            | '》'
            | '<'
            | '>'
            | '〔'
            | '〕'
            | '→'
            | '←'
            | ':'
            | ';'
            | '：'
            | '；'
    )
}

/// Puntuación que en vertical va arriba a la derecha de su casilla.
fn arriba_derecha(c: char) -> f32 {
    match c {
        '、' | '。' | '，' | '．' => 0.6,
        'ぁ' | 'ぃ' | 'ぅ' | 'ぇ' | 'ぉ' | 'っ' | 'ゃ' | 'ゅ' | 'ょ' | 'ゎ' | 'ァ' | 'ィ'
        | 'ゥ' | 'ェ' | 'ォ' | 'ッ' | 'ャ' | 'ュ' | 'ョ' | 'ヮ' | 'ヵ' | 'ヶ' => 0.1,
        _ => 0.0,
    }
}

/// Carácter de ancho completo (ideogramas, kana, hangul): ocupa un cuadrado.
fn ancho_completo(c: char) -> bool {
    let u = c as u32;
    (0x1100..=0x11FF).contains(&u)
        || (0x2E80..=0xA4CF).contains(&u)
        || (0xAC00..=0xD7A3).contains(&u)
        || (0xF900..=0xFAFF).contains(&u)
        || (0xFE30..=0xFE4F).contains(&u)
        || (0xFF00..=0xFF60).contains(&u)
        || (0xFFE0..=0xFFE6).contains(&u)
        || (0x20000..=0x3FFFD).contains(&u)
}

fn vertical(f: &mut Fuentes, t: &Texto) -> Maqueta {
    let familia = f.resolver(&t.familia).to_string();
    let (attrs, negrita_falsa) = atributos(f, t, &familia);
    let tam = t.tam;
    let ancho_col = tam * t.interlineado;
    let limite = t.caja.filter(|c| c.is_finite() && *c > tam);
    let extra = t.espaciado * tam;
    // Primero se reparten los glifos en columnas (posición a lo largo).
    struct Pieza {
        ini: usize,
        fin: usize,
        y0: f32,
        y1: f32,
        clave: CacheKey,
        avance: f32,
        gira: bool,
        sube: f32,
        col: usize,
    }
    let mut piezas: Vec<Pieza> = Vec::new();
    let mut columnas: Vec<(usize, usize, f32)> = Vec::new(); // ini, fin, largo
    let fs = &mut f.fs;
    let attrs_sin_espacio = attrs.clone().letter_spacing(0.0);
    let mut off = 0usize;
    for linea in t.contenido.split('\n') {
        let mut buf = Buffer::new(fs, Metrics::new(tam, tam));
        buf.set_wrap(fs, Wrap::None);
        buf.set_size(fs, None, None);
        buf.set_text(fs, linea, &attrs_sin_espacio, Shaping::Advanced, None);
        buf.shape_until_scroll(fs, false);
        let mut col_ini = off;
        let mut y = 0.0f32;
        for r in buf.layout_runs() {
            for g in r.glyphs {
                let c = linea[g.start..g.end].chars().next().unwrap_or(' ');
                let gira = se_gira(c);
                let alto = if gira || !ancho_completo(c) {
                    g.w.max(tam * 0.3)
                } else {
                    tam
                } + extra;
                if limite.is_some_and(|h| y + alto > h) && y > 0.0 {
                    columnas.push((col_ini, off + g.start, y));
                    col_ini = off + g.start;
                    y = 0.0;
                }
                // El glifo sin girar dibujado con la pluma en (0, 0).
                let p = g.physical((-g.x, 0.0), 1.0);
                piezas.push(Pieza {
                    ini: off + g.start,
                    fin: off + g.end,
                    y0: y,
                    y1: y + alto,
                    clave: p.cache_key,
                    avance: g.w,
                    gira,
                    sube: arriba_derecha(c),
                    col: columnas.len(),
                });
                y += alto;
            }
        }
        columnas.push((col_ini, off + linea.len(), y));
        off += linea.len() + 1;
    }
    let n = columnas.len().max(1);
    let x_der = t.x;
    let centro = |k: usize| x_der - (k as f32 + 0.5) * ancho_col;
    let mut m = Maqueta {
        vertical: true,
        negrita_falsa,
        ..Default::default()
    };
    for (k, &(ini, fin, largo)) in columnas.iter().enumerate() {
        let cx = centro(k);
        let mut celdas: Vec<(usize, usize, f32, f32)> = piezas
            .iter()
            .filter(|p| p.col == k)
            .map(|p| (p.ini, p.fin, t.y + p.y0, t.y + p.y1))
            .collect();
        celdas.sort_by_key(|c| c.0);
        m.lineas.push(Linea {
            ini,
            fin,
            a0: t.y,
            a1: t.y + largo,
            c0: cx - ancho_col / 2.0,
            c1: cx + ancho_col / 2.0,
            celdas,
        });
    }
    for p in &piezas {
        let cx = centro(p.col);
        let alto = p.y1 - p.y0;
        let medio = t.y + p.y0 + alto / 2.0;
        if p.gira {
            // Centro del cuadro del glifo sin girar → centro de la casilla.
            m.glifos.push(Glifo {
                clave: p.clave,
                x: 0,
                y: 0,
                giro: Some(((p.avance / 2.0, -0.38 * tam), (cx, medio))),
            });
        } else {
            let dx = p.sube * tam;
            let pluma_x = cx - p.avance / 2.0 + dx;
            let base = medio + 0.38 * tam - dx;
            m.glifos.push(Glifo {
                clave: p.clave,
                x: pluma_x.round() as i32,
                y: base.round() as i32,
                giro: None,
            });
        }
    }
    let largo = columnas.iter().map(|c| c.2).fold(0.0f32, f32::max);
    let largo = limite.map_or(largo, |h| h.max(largo)).max(tam);
    m.caja = [x_der - n as f32 * ancho_col, t.y, x_der, t.y + largo];
    m
}
