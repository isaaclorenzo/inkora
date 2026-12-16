//! Capas de texto: edición en el lienzo, vista previa y paso al historial.
//!
//! Mientras se escribe, el texto se dibuja como vista previa de su capa. Al
//! confirmar se registra un solo paso del historial: la capa nueva entera,
//! o los píxeles y el texto nuevo de una capa que ya existía. Cualquier otra
//! operación confirma antes el texto en curso (`asentar`).

use std::sync::{Arc, Mutex, MutexGuard};

use inkora_core::{Edit, Layer, LayerId, LayerProps, Texto, TileGrid};
use inkora_text::{Fuentes, Maqueta};

use super::Lienzo;
use crate::textos as t;

/// Fuentes cargadas (se cargan en segundo plano al arrancar).
static FUENTES: Mutex<Option<Fuentes>> = Mutex::new(None);

pub fn fuentes() -> MutexGuard<'static, Option<Fuentes>> {
    FUENTES.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn poner_fuentes(f: Fuentes) {
    *fuentes() = Some(f);
}

/// Texto que se está escribiendo.
pub struct EdicionTexto {
    pub capa: LayerId,
    /// La capa se creó para este texto y aún no está en el historial.
    pub nueva: bool,
    /// Propiedades de la capa al empezar (si ya existía).
    pub antes: Option<LayerProps>,
    pub texto: Texto,
    /// Cursor y otro extremo de la selección (bytes del contenido).
    pub cursor: usize,
    pub ancla: usize,
    pub maqueta: Maqueta,
    /// Momento del último cambio (el cursor no parpadea mientras se escribe).
    pub tocado: std::time::Instant,
}

impl EdicionTexto {
    fn nueva(capa: LayerId, nueva: bool, antes: Option<LayerProps>, texto: Texto) -> Self {
        let n = texto.contenido.len();
        Self {
            capa,
            nueva,
            antes,
            texto,
            cursor: n,
            ancla: n,
            maqueta: Maqueta::default(),
            tocado: std::time::Instant::now(),
        }
    }

    pub fn hay_seleccion(&self) -> bool {
        self.cursor != self.ancla
    }

    pub fn seleccionado(&self) -> &str {
        let (a, b) = self.rango();
        &self.texto.contenido[a..b]
    }

    fn rango(&self) -> (usize, usize) {
        (self.cursor.min(self.ancla), self.cursor.max(self.ancla))
    }

    fn borrar_seleccion(&mut self) -> bool {
        if !self.hay_seleccion() {
            return false;
        }
        let (a, b) = self.rango();
        self.texto.contenido.replace_range(a..b, "");
        self.cursor = a;
        self.ancla = a;
        true
    }

    /// Escribe `s` en el cursor (sustituye lo seleccionado).
    pub fn insertar(&mut self, s: &str) {
        let limpio: String = s
            .replace("\r\n", "\n")
            .replace('\r', "\n")
            .chars()
            .filter(|c| *c == '\n' || *c == '\t' || !c.is_control())
            .collect();
        if limpio.is_empty() && !self.hay_seleccion() {
            return;
        }
        self.borrar_seleccion();
        self.texto.contenido.insert_str(self.cursor, &limpio);
        self.cursor += limpio.len();
        self.ancla = self.cursor;
        self.tocado = std::time::Instant::now();
    }

    /// Retroceso (`atras`) o Supr; con `palabra`, hasta el borde de palabra.
    pub fn borrar(&mut self, atras: bool, palabra: bool) {
        self.tocado = std::time::Instant::now();
        if self.borrar_seleccion() {
            return;
        }
        let destino = if atras {
            if palabra {
                palabra_anterior(&self.texto.contenido, self.cursor)
            } else {
                caracter_anterior(&self.texto.contenido, self.cursor)
            }
        } else if palabra {
            palabra_siguiente(&self.texto.contenido, self.cursor)
        } else {
            caracter_siguiente(&self.texto.contenido, self.cursor)
        };
        let (a, b) = (destino.min(self.cursor), destino.max(self.cursor));
        self.texto.contenido.replace_range(a..b, "");
        self.cursor = a;
        self.ancla = a;
    }

    /// Lleva el cursor a `b` (con `extender`, amplía la selección).
    pub fn ir(&mut self, b: usize, extender: bool) {
        let b = ajustar(&self.texto.contenido, b);
        self.cursor = b;
        if !extender {
            self.ancla = b;
        }
        self.tocado = std::time::Instant::now();
    }

    pub fn izquierda(&self, palabra: bool) -> usize {
        if palabra {
            palabra_anterior(&self.texto.contenido, self.cursor)
        } else {
            caracter_anterior(&self.texto.contenido, self.cursor)
        }
    }

    pub fn derecha(&self, palabra: bool) -> usize {
        if palabra {
            palabra_siguiente(&self.texto.contenido, self.cursor)
        } else {
            caracter_siguiente(&self.texto.contenido, self.cursor)
        }
    }

    pub fn seleccionar_todo(&mut self) {
        self.ancla = 0;
        self.cursor = self.texto.contenido.len();
    }
}

/// Lleva un índice al borde de carácter más cercano por la izquierda.
fn ajustar(s: &str, mut b: usize) -> usize {
    b = b.min(s.len());
    while !s.is_char_boundary(b) {
        b -= 1;
    }
    b
}

fn caracter_anterior(s: &str, b: usize) -> usize {
    s[..ajustar(s, b)]
        .char_indices()
        .next_back()
        .map_or(0, |(i, _)| i)
}

fn caracter_siguiente(s: &str, b: usize) -> usize {
    let b = ajustar(s, b);
    s[b..].chars().next().map_or(b, |c| b + c.len_utf8())
}

fn palabra_anterior(s: &str, b: usize) -> usize {
    let mut i = ajustar(s, b);
    // Primero los espacios, luego la palabra.
    while i > 0 {
        let j = caracter_anterior(s, i);
        if !s[j..i].chars().all(char::is_whitespace) {
            break;
        }
        i = j;
    }
    while i > 0 {
        let j = caracter_anterior(s, i);
        if s[j..i].chars().all(char::is_whitespace) {
            break;
        }
        i = j;
    }
    i
}

fn palabra_siguiente(s: &str, b: usize) -> usize {
    let mut i = ajustar(s, b);
    while i < s.len() && !s[i..].starts_with(char::is_whitespace) {
        i = caracter_siguiente(s, i);
    }
    while i < s.len() && s[i..].starts_with(char::is_whitespace) {
        i = caracter_siguiente(s, i);
    }
    i
}

impl Lienzo {
    /// Índice de la capa del texto en edición.
    fn capa_texto(&self) -> Option<usize> {
        self.texto.as_ref().and_then(|e| self.doc.index_of(e.capa))
    }

    /// Empieza a escribir. Con `existente` se edita esa capa de texto; si
    /// no, se crea una capa nueva con `plantilla`. Devuelve si se pudo.
    pub fn editar_texto(&mut self, existente: Option<usize>, plantilla: Texto) -> bool {
        self.asentar();
        if fuentes().is_none() {
            self.avisar(t::AV_FUENTES_CARGANDO);
            return false;
        }
        let edicion = match existente {
            Some(i) => {
                let Some(l) = self.doc.layers.get(i) else {
                    return false;
                };
                let Some(texto) = l.texto.as_deref().cloned() else {
                    return false;
                };
                if self.doc.effectively_locked(i) {
                    self.avisar(t::AV_BLOQUEADA);
                    return false;
                }
                self.doc.active = i;
                EdicionTexto::nueva(l.id, false, Some(LayerProps::of(l)), texto)
            }
            None => {
                // Capa provisional: entra en el historial al confirmar.
                let id = self.doc.new_layer_id();
                let mut capa = Layer::raster(id, t::CAPA_TEXTO);
                capa.texto = Some(Arc::new(plantilla.clone()));
                let (index, padre) = self.hueco_nuevo();
                capa.parent = padre;
                self.doc.layers.insert(index, capa);
                self.doc.active = index;
                EdicionTexto::nueva(id, true, None, plantilla)
            }
        };
        self.texto = Some(edicion);
        self.actualizar_texto();
        true
    }

    /// Vuelve a dibujar el texto en edición (vista previa de su capa).
    pub fn actualizar_texto(&mut self) {
        let Some(i) = self.capa_texto() else {
            self.texto = None;
            return;
        };
        let Some(e) = self.texto.as_mut() else {
            return;
        };
        let (grid, maqueta) = {
            let mut f = fuentes();
            let Some(f) = f.as_mut() else {
                return;
            };
            inkora_text::dibujar(f, &e.texto)
        };
        e.maqueta = maqueta;
        if e.nueva {
            let n = e.texto.nombre_capa();
            self.doc.layers[i].name = if n.is_empty() {
                t::CAPA_TEXTO.into()
            } else {
                n
            };
        }
        let mut r: inkora_core::filters::Resultado = self.doc.layers[i]
            .grid()
            .coords()
            .map(|c| (c, None))
            .collect();
        for (c, tile) in grid.iter() {
            r.insert(*c, Some((**tile).clone()));
        }
        self.poner_previa(i, r);
    }

    /// Termina la edición y la registra en el historial.
    pub fn confirmar_texto(&mut self) {
        let Some(e) = self.texto.take() else {
            return;
        };
        let Some(i) = self.doc.index_of(e.capa) else {
            self.cancelar_previa();
            return;
        };
        let vacio = e.texto.contenido.trim().is_empty();
        if vacio {
            self.cancelar_previa();
            if e.nueva {
                self.quitar_provisional(i);
            } else {
                // Una capa de texto que se queda sin texto se borra.
                self.marcar_capa(i);
                let capa = self.doc.layers.remove(i);
                self.doc.active = i
                    .saturating_sub(1)
                    .min(self.doc.layers.len().saturating_sub(1));
                self.registrar(
                    t::HIS_BORRAR_CAPA,
                    Edit::RemoveLayer {
                        index: i,
                        layer: capa,
                    },
                );
            }
            return;
        }
        let Some((_, r)) = self.previa.take() else {
            return;
        };
        self.sucios.extend(r.keys().copied());
        let nombre_auto = e.texto.nombre_capa();
        let nuevo = Arc::new(e.texto);
        if e.nueva {
            let mut g = TileGrid::new();
            for (c, tile) in r {
                if let Some(tile) = tile.filter(|t| !t.is_empty()) {
                    g.set(c, Some(Arc::new(tile)));
                }
            }
            let l = &mut self.doc.layers[i];
            l.set_grid(g);
            l.texto = Some(nuevo);
            l.name = nombre_auto;
            let capa = l.clone();
            self.registrar(
                t::HIS_TEXTO,
                Edit::AddLayer {
                    index: i,
                    layer: capa,
                },
            );
            return;
        }
        let antes = e
            .antes
            .unwrap_or_else(|| LayerProps::of(&self.doc.layers[i]));
        let l = &mut self.doc.layers[i];
        let id = l.id;
        let cambios = inkora_core::filters::confirmar(l.grid_mut(), r);
        let mut despues = antes.clone();
        // El nombre sigue al texto si era el automático.
        if antes
            .texto
            .as_ref()
            .is_some_and(|v| v.nombre_capa() == antes.name)
        {
            despues.name = nombre_auto;
        }
        despues.texto = Some(nuevo);
        despues.apply(l);
        if cambios.is_empty() && despues == antes {
            return;
        }
        let mut pasos = vec![Edit::Pixels {
            layer: id,
            changes: cambios,
        }];
        if despues != antes {
            pasos.push(Edit::Props {
                layer: id,
                before: antes,
                after: despues,
            });
        }
        self.registrar(t::HIS_EDITAR_TEXTO, Edit::Group(pasos));
    }

    /// Abandona la edición sin cambiar nada.
    pub fn cancelar_texto(&mut self) {
        let Some(e) = self.texto.take() else {
            return;
        };
        self.cancelar_previa();
        if e.nueva
            && let Some(i) = self.doc.index_of(e.capa)
        {
            self.quitar_provisional(i);
        }
    }

    fn quitar_provisional(&mut self, i: usize) {
        self.marcar_capa(i);
        self.doc.layers.remove(i);
        self.doc.active = i
            .saturating_sub(1)
            .min(self.doc.layers.len().saturating_sub(1));
    }

    /// Convierte una capa de texto en una capa de píxeles normal.
    pub fn rasterizar_texto(&mut self, i: usize) -> bool {
        let Some(l) = self.doc.layers.get(i) else {
            return false;
        };
        if l.texto.is_none() {
            return false;
        }
        let antes = LayerProps::of(l);
        let mut despues = antes.clone();
        despues.texto = None;
        let id = l.id;
        despues.apply(&mut self.doc.layers[i]);
        self.registrar(
            t::HIS_RASTERIZAR,
            Edit::Props {
                layer: id,
                before: antes,
                after: despues,
            },
        );
        true
    }

    /// Capa de texto visible más alta bajo un punto del documento.
    pub fn texto_en(&self, p: (f64, f64)) -> Option<usize> {
        let (x, y) = (p.0.floor() as i32, p.1.floor() as i32);
        (0..self.doc.layers.len()).rev().find(|&i| {
            let l = &self.doc.layers[i];
            let b = l.grid().bounds_contenido();
            l.texto.is_some()
                && self.doc.effectively_visible(i)
                && !b.is_empty()
                && x >= b.x0 - 6
                && x < b.x1 + 6
                && y >= b.y0 - 6
                && y < b.y1 + 6
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ed(s: &str) -> EdicionTexto {
        EdicionTexto::nueva(
            LayerId(1),
            true,
            None,
            Texto {
                contenido: s.into(),
                ..Default::default()
            },
        )
    }

    #[test]
    fn escribir_borrar_y_seleccionar() {
        let mut e = ed("hola");
        e.insertar(" mundo");
        assert_eq!(e.texto.contenido, "hola mundo");
        e.borrar(true, true);
        assert_eq!(e.texto.contenido, "hola ");
        e.borrar(true, false);
        assert_eq!(e.texto.contenido, "hola");
        e.ir(0, false);
        e.ir(2, true);
        assert_eq!(e.seleccionado(), "ho");
        e.insertar("¡¡");
        assert_eq!(e.texto.contenido, "¡¡la");
        e.ir(2, false); // en medio de «¡»: se ajusta al borde
        assert_eq!(e.cursor, 2);
        e.borrar(false, false);
        assert_eq!(e.texto.contenido, "¡la");
        e.seleccionar_todo();
        e.insertar("a\r\nb\u{7}c");
        assert_eq!(e.texto.contenido, "a\nbc");
        e.ir(0, false);
        assert_eq!(e.derecha(true), 2);
        e.ir(4, false);
        assert_eq!(e.izquierda(true), 2);
    }

    #[test]
    fn palabras_con_acentos_y_japones() {
        let s = "ドーン  ¡pum!";
        assert_eq!(palabra_siguiente(s, 0), "ドーン  ".len());
        assert_eq!(palabra_anterior(s, s.len()), "ドーン  ".len());
        assert_eq!(caracter_anterior(s, 3), 0);
        assert_eq!(caracter_siguiente(s, 0), 3);
    }
}
