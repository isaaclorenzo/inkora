//! El documento abierto: píxeles, historial, vista, selección y lo que se
//! está haciendo en vivo (trazo, transformación, vista previa de filtros).
//!
//! La composición se hace en CPU solo en los tiles sucios y se sube a la
//! textura del lienzo antes de pintar cada fotograma.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

use inkora_brush::{Destino, InputPoint, PressureCurve, Resuelto, Trazo};
use inkora_core::compose::{TileOverlay, compose_layer_tile, compose_subset, compose_tiles};
use inkora_core::fill::{self, TipoDegradado};
use inkora_core::filters::{self, Filtro, Reemplazo, Resultado};
use inkora_core::transform::{self, Afin, Interpolacion};
use inkora_core::{
    Color, DocState, Document, Edit, History, IRect, Layer, LayerId, LayerKind, LayerProps, Mask,
    MaskOp, Reference, Tile, TileCoord, TileGrid, Vista,
};
use inkora_io::Guardado;
use inkora_render::{Dibujo, LienzoGpu};
use rayon::prelude::*;
use rustc_hash::FxHashSet;

use crate::herramientas::Muestra;
use crate::textos as t;

mod texto;
pub use texto::{EdicionTexto, fuentes, poner_fuentes};

struct TrazoVivo {
    trazo: Trazo,
    capa: usize,
    color: Color,
    proteger_alfa: bool,
    nombre: &'static str,
}

/// Dónde se suelta una capa arrastrada en el panel.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Soltar {
    Encima,
    Debajo,
    Dentro,
}

/// Transformación libre o movimiento en curso.
pub struct Transformacion {
    pub capa: usize,
    /// Caja del contenido que se transforma.
    pub origen: IRect,
    pub m: Afin,
    sel: Option<Mask>,
    /// Último resultado calculado y su matriz.
    calculada: Option<Afin>,
    /// Solo mover (herramienta Mover): sin asas.
    pub solo_mover: bool,
}

pub struct Lienzo {
    /// Trazado de la Pluma que se está editando y si admite puntos nuevos.
    pub trazado_activo: Option<usize>,
    pub trazado_abierto: bool,
    pub mesa_activa: Option<usize>,
    /// Guías, trazados y mesas al empezar el gesto o la edición en curso.
    extras_antes: Option<inkora_core::Extras>,
    /// `version` tras el último cambio de papel (para juntar los seguidos).
    papel_version: Option<u64>,
    pub doc: Document,
    pub historial: History,
    pub vista: Vista,
    vista_iniciada: bool,
    trazo: Option<TrazoVivo>,
    /// Resultado provisional de un filtro, relleno o transformación.
    previa: Option<(usize, Resultado)>,
    pub transformacion: Option<Transformacion>,
    /// Selección anterior (para «Volver a seleccionar»).
    sel_anterior: Option<Mask>,
    /// Borde de la selección en píxeles del documento.
    pub contorno: Vec<[(i32, i32); 2]>,
    /// Tiles que hay que recomponer y subir.
    sucios: FxHashSet<TileCoord>,
    /// Tiles con contenido en la GPU.
    subidos: FxHashSet<TileCoord>,
    /// Hay cambios sin guardar.
    pub modificado: bool,
    revision_guardada: Option<u64>,
    pub simetria: bool,
    /// Aumenta con cada cambio (autoguardado y miniaturas).
    pub version: u64,
    /// Número de capa para el nombre de la siguiente.
    siguiente_capa: u32,
    /// La textura de la GPU tiene el documento anterior: hay que vaciarla.
    reiniciar_gpu: bool,
    /// Archivo del documento, si ya se guardó o se abrió.
    pub ruta: Option<PathBuf>,
    pub guardado: Guardado,
    /// Mensaje breve para el usuario («la capa está bloqueada»…).
    pub aviso: Option<(String, Instant)>,
    /// Nombre de un documento que aún no se ha guardado.
    pub titulo: String,
    /// Semilla del siguiente trazo (variaciones distintas en cada uno).
    semilla: u64,
    /// Texto que se está escribiendo con la herramienta Texto.
    pub texto: Option<EdicionTexto>,
}

impl Lienzo {
    pub fn nuevo(ancho: u32, alto: u32, papel: Color, dpi: f32) -> Self {
        let mut doc = Document::new(ancho, alto, papel, &format!("{} 1", t::CAPA));
        doc.dpi = dpi;
        Self::desde(doc, None, Guardado::new())
    }

    /// Documento abierto de un archivo (o recuperado, con `ruta = None`).
    pub fn desde(doc: Document, ruta: Option<PathBuf>, guardado: Guardado) -> Self {
        let siguiente_capa = doc.layers.len() as u32 + 1;
        let sucios = doc.content_tiles();
        let mut l = Self {
            doc,
            historial: History::default(),
            vista: Vista::default(),
            vista_iniciada: false,
            trazo: None,
            previa: None,
            transformacion: None,
            sel_anterior: None,
            contorno: Vec::new(),
            sucios,
            subidos: FxHashSet::default(),
            modificado: false,
            revision_guardada: Some(0),
            simetria: false,
            version: 0,
            siguiente_capa,
            reiniciar_gpu: true,
            ruta,
            guardado,
            aviso: None,
            titulo: t::SIN_TITULO.to_string(),
            semilla: 1,
            texto: None,
            trazado_activo: None,
            trazado_abierto: false,
            mesa_activa: None,
            extras_antes: None,
            papel_version: None,
        };
        l.actualizar_contorno();
        l
    }

    fn cambio(&mut self) {
        self.modificado = true;
        self.version += 1;
    }

    pub fn marcar_guardado(&mut self) {
        self.modificado = false;
        self.revision_guardada = Some(self.historial.revision());
        self.papel_version = None;
    }

    /// Para cambios que no pasan por el historial (trazados, mesas, guías).
    pub fn marcar_modificado(&mut self) {
        self.revision_guardada = None;
        self.cambio();
    }

    pub fn avisar(&mut self, texto: impl Into<String>) {
        self.aviso = Some((texto.into(), Instant::now()));
    }

    /// Nombre del documento para el título y los diálogos.
    pub fn nombre(&self) -> String {
        self.ruta
            .as_deref()
            .and_then(|r| r.file_stem())
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| self.titulo.clone())
    }

    /// Hay algo en curso que impide otras operaciones.
    pub fn ocupado(&self) -> bool {
        self.trazo.is_some() || self.transformacion.is_some()
    }

    /// Termina lo que esté en curso (trazo o transformación) antes de otra operación.
    pub fn asentar(&mut self) {
        self.confirmar_texto();
        self.terminar_trazo();
        if self.transformacion.is_some() {
            self.aplicar_transformacion();
        }
    }

    pub fn bounds(&self) -> IRect {
        self.doc.bounds()
    }

    // ----- Vista -----------------------------------------------------------

    /// Ajusta la vista al tamaño del visor (píxeles físicos).
    pub fn visor(&mut self, visor: (f64, f64)) {
        if !self.vista_iniciada {
            self.vista = Vista::ajustada(self.tam_f(), visor);
            self.vista_iniciada = true;
        } else {
            self.vista.redimensionar(visor);
        }
    }

    pub fn ajustar_vista(&mut self) {
        self.vista = Vista::ajustada(self.tam_f(), self.vista.visor);
    }

    pub fn tam_f(&self) -> (f64, f64) {
        (self.doc.width as f64, self.doc.height as f64)
    }

    pub fn dibujo(&self, cuadro: f32) -> Dibujo {
        let p = self.doc.background.to_premul();
        Dibujo {
            vista: self.vista,
            papel: [
                p[0] as f32 / 255.0,
                p[1] as f32 / 255.0,
                p[2] as f32 / 255.0,
                p[3] as f32 / 255.0,
            ],
            cuadro,
        }
    }

    // ----- Comprobaciones --------------------------------------------------

    /// La capa activa admite cambios de píxeles; si no, avisa y devuelve `None`.
    fn capa_editable_sin_rasterizar(&mut self) -> Option<usize> {
        let i = self.doc.active;
        let l = self.doc.layers.get(i)?;
        if l.is_group() {
            self.avisar(t::AV_CARPETA);
            return None;
        }
        if self.doc.effectively_locked(i) {
            self.avisar(t::AV_BLOQUEADA);
            return None;
        }
        if !self.doc.effectively_visible(i) {
            self.avisar(t::AV_OCULTA);
            return None;
        }
        Some(i)
    }

    /// Capa activa si se puede pintar en ella. Una capa de texto se convierte
    /// antes en píxeles (paso propio del historial), como en Photoshop.
    fn capa_editable(&mut self) -> Option<usize> {
        let i = self.capa_editable_sin_rasterizar()?;
        if self.rasterizar_texto(i) {
            self.avisar(t::AV_TEXTO_RASTERIZADO);
        }
        Some(i)
    }

    // ----- Trazos ----------------------------------------------------------

    pub fn pintando(&self) -> bool {
        self.trazo.is_some()
    }

    pub fn empezar_trazo(
        &mut self,
        p: InputPoint,
        pincel: Resuelto,
        curva: &PressureCurve,
        color: Color,
        simular_presion: bool,
    ) -> bool {
        self.asentar();
        let Some(capa) = self.capa_editable() else {
            return false;
        };
        let borra = pincel.ajustes.erases();
        self.semilla = self
            .semilla
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        let mut trazo = Trazo::new(pincel, curva.clone(), self.semilla);
        trazo.fijar_zoom(self.vista.zoom as f32);
        trazo.simetria = self.simetria;
        if simular_presion {
            trazo.simular_presion();
        }
        let proteger_alfa = self.doc.layers[capa].lock_alpha;
        let mut tv = TrazoVivo {
            trazo,
            capa,
            color,
            proteger_alfa,
            nombre: if borra { t::HIS_BORRAR } else { t::HIS_TRAZO },
        };
        let d = Destino {
            color,
            proteger_alfa,
            sel: self.doc.selection.as_ref(),
            clip: self.doc.bounds(),
        };
        tv.trazo.empezar(p, self.doc.layers[capa].grid(), &d);
        self.sucios.extend(tv.trazo.sucios());
        self.trazo = Some(tv);
        true
    }

    pub fn seguir_trazo(&mut self, p: InputPoint) {
        let Some(tv) = self.trazo.as_mut() else {
            return;
        };
        let d = Destino {
            color: tv.color,
            proteger_alfa: tv.proteger_alfa,
            sel: self.doc.selection.as_ref(),
            clip: self.doc.bounds(),
        };
        tv.trazo.mover(p, self.doc.layers[tv.capa].grid(), &d);
        self.sucios.extend(tv.trazo.sucios());
    }

    /// Cada fotograma con el lápiz apoyado: el estabilizador alcanza al
    /// lápiz quieto. Devuelve si hace falta otro fotograma.
    pub fn esperar_trazo(&mut self, ahora: f64) -> bool {
        let Some(tv) = self.trazo.as_mut() else {
            return false;
        };
        if tv.capa >= self.doc.layers.len() {
            return false;
        }
        let d = Destino {
            color: tv.color,
            proteger_alfa: tv.proteger_alfa,
            sel: self.doc.selection.as_ref(),
            clip: self.doc.bounds(),
        };
        let falta = tv.trazo.esperar(ahora, self.doc.layers[tv.capa].grid(), &d);
        self.sucios.extend(tv.trazo.sucios());
        falta
    }

    /// Fusiona el trazo con la capa y lo registra en el historial.
    pub fn terminar_trazo(&mut self) {
        let Some(mut tv) = self.trazo.take() else {
            return;
        };
        if tv.capa >= self.doc.layers.len() {
            return;
        }
        let d = Destino {
            color: tv.color,
            proteger_alfa: tv.proteger_alfa,
            sel: self.doc.selection.as_ref(),
            clip: self.doc.bounds(),
        };
        tv.trazo.terminar(self.doc.layers[tv.capa].grid(), &d);
        self.sucios.extend(tv.trazo.sucios());
        self.sucios.extend(tv.trazo.tiles());
        let sel = self.doc.selection.clone();
        let d = Destino {
            sel: sel.as_ref(),
            ..d
        };
        let capa = &mut self.doc.layers[tv.capa];
        let id = capa.id;
        let cambios = tv.trazo.confirmar(capa.grid_mut(), &d);
        if !cambios.is_empty() {
            self.historial.push(
                tv.nombre,
                Edit::Pixels {
                    layer: id,
                    changes: cambios,
                },
            );
            self.cambio();
        }
    }

    /// Color visible en un punto del documento (cuentagotas).
    pub fn muestrear(&self, p: (f64, f64), solo_capa: bool) -> Option<Color> {
        let (x, y) = (p.0.floor() as i32, p.1.floor() as i32);
        if !self.doc.bounds().contains(x, y) {
            return None;
        }
        let c = if solo_capa {
            let px = self.doc.active_layer().grid().pixel(x, y);
            if px[3] == 0 {
                return None;
            }
            Color::from_premul(px)
        } else {
            self.doc.sample_merged(x, y)
        };
        Some(Color { a: 1.0, ..c })
    }

    // ----- Historial -------------------------------------------------------

    pub fn deshacer(&mut self) {
        self.confirmar_texto();
        self.cerrar_extras(t::HIS_EXTRAS);
        if self.ocupado() {
            self.cancelar_transformacion();
            return;
        }
        self.cancelar_previa();
        let papel = self.doc.background;
        if let Some(a) = self.historial.undo(&mut self.doc) {
            self.reiniciar_gpu |= papel != self.doc.background;
            self.afectado(a);
        }
    }

    pub fn rehacer(&mut self) {
        self.confirmar_texto();
        self.cerrar_extras(t::HIS_EXTRAS);
        if self.ocupado() {
            return;
        }
        self.cancelar_previa();
        let papel = self.doc.background;
        if let Some(a) = self.historial.redo(&mut self.doc) {
            self.reiniciar_gpu |= papel != self.doc.background;
            self.afectado(a);
        }
    }

    fn afectado(&mut self, a: inkora_core::Affected) {
        match a {
            inkora_core::Affected::Tiles(t) => self.sucios.extend(t),
            inkora_core::Affected::All => {
                // El tamaño del documento pudo cambiar: se comprueba al subir.
                self.marcar_todo();
                self.actualizar_contorno();
            }
            inkora_core::Affected::Selection => self.actualizar_contorno(),
            inkora_core::Affected::Extras => {}
        }
        self.cambio();
        self.modificado = self.revision_guardada != Some(self.historial.revision());
    }

    /// Recompone todo el documento.
    pub fn marcar_todo(&mut self) {
        self.sucios.extend(self.doc.content_tiles());
        self.sucios.extend(self.subidos.iter().copied());
    }

    fn marcar_capa(&mut self, i: usize) {
        if i >= self.doc.layers.len() {
            return;
        }
        for j in self.doc.block(i) {
            self.sucios.extend(self.doc.layers[j].grid().coords());
        }
    }

    fn registrar(&mut self, nombre: &str, e: Edit) {
        self.historial.push(nombre.to_string(), e);
        self.cambio();
    }

    // ----- Capas -----------------------------------------------------------

    fn nombre_capa(&mut self) -> String {
        let n = self.siguiente_capa;
        self.siguiente_capa += 1;
        format!("{} {n}", t::CAPA)
    }

    /// Dónde va una capa nueva: encima de la activa y en su misma carpeta
    /// (dentro de la carpeta si la activa es una carpeta abierta).
    fn hueco_nuevo(&self) -> (usize, Option<LayerId>) {
        if self.doc.layers.is_empty() {
            return (0, None);
        }
        let i = self.doc.active;
        let l = &self.doc.layers[i];
        match l.kind {
            LayerKind::Group { abierta: true } => (i, Some(l.id)),
            _ => (i + 1, l.parent),
        }
    }

    fn insertar(&mut self, mut capa: Layer, nombre: &str) {
        let (index, padre) = self.hueco_nuevo();
        capa.parent = padre;
        self.doc.layers.insert(index, capa.clone());
        self.doc.active = index;
        self.marcar_capa(index);
        self.registrar(nombre, Edit::AddLayer { index, layer: capa });
    }

    pub fn nueva_capa(&mut self) {
        self.asentar();
        let id = self.doc.new_layer_id();
        let nombre = self.nombre_capa();
        self.insertar(Layer::raster(id, nombre), t::HIS_NUEVA_CAPA);
    }

    /// Capa nueva encima de la activa para un generador (tramas, líneas,
    /// viñetas). Devuelve su índice.
    pub fn capa_generada(&mut self, nombre: &str) -> usize {
        self.asentar();
        let id = self.doc.new_layer_id();
        self.insertar(Layer::raster(id, nombre), t::HIS_NUEVA_CAPA);
        self.doc.active
    }

    /// Cambia las guías de página.
    pub fn poner_guias(&mut self, g: Option<inkora_core::Guias>) {
        if self.doc.guias != g {
            self.abrir_extras();
            self.doc.guias = g;
            self.cerrar_extras(if g.is_some() {
                "Guías de página"
            } else {
                "Quitar guías"
            });
        }
    }

    /// Empieza a editar guías, trazados o mesas: recuerda cómo estaban.
    /// Si ya había una edición abierta, se sigue con ella.
    pub fn abrir_extras(&mut self) {
        if self.extras_antes.is_none() {
            self.extras_antes = Some(self.doc.extras());
        }
    }

    /// Termina la edición abierta con `abrir_extras` y la registra como un
    /// solo paso del historial (si algo cambió).
    pub fn cerrar_extras(&mut self, nombre: &str) {
        let Some(antes) = self.extras_antes.take() else {
            return;
        };
        let despues = self.doc.extras();
        if antes != despues {
            self.registrar(
                nombre,
                Edit::Extras {
                    before: Box::new(antes),
                    after: Box::new(despues),
                },
            );
        }
    }

    pub fn nueva_carpeta(&mut self) {
        self.asentar();
        let id = self.doc.new_layer_id();
        let n = self.doc.layers.iter().filter(|l| l.is_group()).count() + 1;
        let mut c = Layer::group(id, format!("{} {n}", t::CARPETA));
        c.blend = inkora_core::BlendMode::PassThrough;
        self.insertar(c, t::HIS_NUEVA_CARPETA);
    }

    /// Añade una capa con píxeles importados encima de la activa.
    pub fn importar_capa(&mut self, nombre: String, grid: TileGrid) {
        self.asentar();
        let id = self.doc.new_layer_id();
        let mut capa = Layer::raster(id, nombre);
        capa.set_grid(grid);
        self.insertar(capa, t::HIS_IMPORTAR);
    }

    pub fn duplicar_capa(&mut self) {
        self.asentar();
        let i = self.doc.active;
        let bloque = self.doc.block(i);
        // Copia de la capa (o de la carpeta con todo su contenido) con ids nuevos.
        let mut mapa = rustc_hash::FxHashMap::default();
        let mut copias = Vec::new();
        for j in bloque.clone() {
            let mut c = self.doc.layers[j].clone();
            let nuevo = self.doc.new_layer_id();
            mapa.insert(c.id, nuevo);
            c.id = nuevo;
            copias.push(c);
        }
        for c in &mut copias {
            if let Some(p) = c.parent
                && let Some(n) = mapa.get(&p)
            {
                c.parent = Some(*n);
            }
        }
        if let Some(ultima) = copias.last_mut() {
            ultima.name = format!("{} {}", ultima.name, t::COPIA);
        }
        let antes = DocState::of(&self.doc);
        let pos = bloque.end;
        for (k, c) in copias.into_iter().enumerate() {
            self.doc.layers.insert(pos + k, c);
        }
        self.doc.active = pos + bloque.len() - 1;
        self.marcar_capa(self.doc.active);
        self.registrar_lienzo(t::HIS_DUPLICAR_CAPA, antes);
    }

    pub fn borrar_capa(&mut self) {
        self.asentar();
        let i = self.doc.active;
        let bloque = self.doc.block(i);
        // Siempre queda al menos una capa de píxeles donde pintar.
        let queda_raster = self
            .doc
            .layers
            .iter()
            .enumerate()
            .any(|(j, l)| !bloque.contains(&j) && !l.is_group());
        if !queda_raster {
            self.avisar(t::AV_ULTIMA_CAPA);
            return;
        }
        let antes = DocState::of(&self.doc);
        self.marcar_capa(i);
        self.doc.layers.drain(bloque.clone());
        self.doc.active = bloque
            .start
            .saturating_sub(1)
            .min(self.doc.layers.len() - 1);
        self.registrar_lienzo(t::HIS_BORRAR_CAPA, antes);
    }

    /// Registra un cambio que puede tocar todo el documento.
    fn registrar_lienzo(&mut self, nombre: &str, antes: DocState) {
        let despues = DocState::of(&self.doc);
        self.registrar(
            nombre,
            Edit::Canvas {
                before: Box::new(antes),
                after: Box::new(despues),
            },
        );
        self.marcar_todo();
    }

    /// Mueve la capa (o carpeta) activa una posición entre sus hermanas:
    /// `+1` sube, `−1` baja. Al llegar a una carpeta abierta entra en ella;
    /// al pasar el borde de su carpeta sale.
    pub fn mover_capa(&mut self, sentido: isize) {
        self.asentar();
        let i = self.doc.active;
        let antes = self.doc.structure();
        let bloque = self.doc.block(i);
        let padre = self.doc.layers[i].parent;
        if sentido > 0 {
            let arriba = bloque.end;
            if arriba >= self.doc.layers.len() {
                return;
            }
            if self.doc.layers[arriba].parent != padre {
                // Arriba está el final de la carpeta que nos contiene: salir.
                let Some(p) = padre else { return };
                let Some(pi) = self.doc.index_of(p) else {
                    return;
                };
                let nuevo_padre = self.doc.layers[pi].parent;
                let mut orden = antes.clone();
                let mov: Vec<_> = orden.drain(bloque.clone()).collect();
                let pi2 = pi - bloque.len();
                for (k, (id, par)) in mov.into_iter().enumerate() {
                    let par = if k == bloque.len() - 1 {
                        nuevo_padre
                    } else {
                        par
                    };
                    orden.insert(pi2 + 1 + k, (id, par));
                }
                return self.aplicar_orden(antes, orden);
            }
            let bloque_arriba = self.doc.block(arriba);
            let mut orden = antes.clone();
            if let LayerKind::Group { abierta: true } = self.doc.layers[arriba].kind {
                // Entra en la carpeta, abajo del todo.
                let gid = self.doc.layers[arriba].id;
                let mov: Vec<_> = orden.drain(bloque.clone()).collect();
                let destino = bloque_arriba.start - bloque.len();
                for (k, (id, par)) in mov.into_iter().enumerate() {
                    let par = if k == bloque.len() - 1 {
                        Some(gid)
                    } else {
                        par
                    };
                    orden.insert(destino + k, (id, par));
                }
            } else {
                let mov: Vec<_> = orden.drain(bloque.clone()).collect();
                let destino = bloque_arriba.end - bloque.len();
                for (k, e) in mov.into_iter().enumerate() {
                    orden.insert(destino + k, e);
                }
            }
            self.aplicar_orden(antes, orden);
        } else {
            if bloque.start == 0 {
                return;
            }
            let abajo = bloque.start - 1;
            let mut orden = antes.clone();
            let p_abajo = self.doc.layers[abajo].parent;
            if p_abajo != padre {
                // Debajo empieza otra cosa: o salimos de nuestra carpeta.
                if padre.is_some() && Some(self.doc.layers[abajo].id) != padre {
                    // `abajo` está fuera de nuestra carpeta: salir por abajo.
                    let gi = padre.and_then(|p| self.doc.index_of(p));
                    let Some(gi) = gi else { return };
                    let gstart = self.doc.block(gi).start;
                    let nuevo_padre = self.doc.layers[gi].parent;
                    let mov: Vec<_> = orden.drain(bloque.clone()).collect();
                    for (k, (id, par)) in mov.into_iter().enumerate() {
                        let par = if k == bloque.len() - 1 {
                            nuevo_padre
                        } else {
                            par
                        };
                        orden.insert(gstart + k, (id, par));
                    }
                    return self.aplicar_orden(antes, orden);
                }
                return;
            }
            let bloque_abajo = self.doc.block(abajo);
            let mov: Vec<_> = orden.drain(bloque.clone()).collect();
            if let LayerKind::Group { abierta: true } = self.doc.layers[abajo].kind {
                // Entra en la carpeta de abajo, arriba del todo (justo bajo su entrada).
                let gid = self.doc.layers[abajo].id;
                for (k, (id, par)) in mov.into_iter().enumerate() {
                    let par = if k == bloque.len() - 1 {
                        Some(gid)
                    } else {
                        par
                    };
                    orden.insert(abajo + k, (id, par));
                }
            } else {
                for (k, e) in mov.into_iter().enumerate() {
                    orden.insert(bloque_abajo.start + k, e);
                }
            }
            self.aplicar_orden(antes, orden);
        }
    }

    /// Lleva la capa activa arriba o abajo del todo dentro de su carpeta.
    pub fn mover_capa_extremo(&mut self, arriba: bool) {
        self.asentar();
        // Se mueve paso a paso sin registrar y al final se registra una vez.
        let inicial = self.doc.structure();
        for _ in 0..self.doc.layers.len() {
            let padre = self.doc.active_layer().parent;
            let antes = self.doc.active;
            let bloque = self.doc.block(antes);
            // Parar en el borde de la carpeta.
            let vecino = if arriba {
                bloque.end
            } else {
                bloque.start.wrapping_sub(1)
            };
            match self.doc.layers.get(vecino) {
                Some(l) if l.parent == padre => {}
                _ => break,
            }
            // Sin entrar en carpetas: se salta el bloque entero.
            let vb = self.doc.block(vecino);
            let antes_orden = self.doc.structure();
            let mut orden = antes_orden.clone();
            let mov: Vec<_> = orden.drain(bloque.clone()).collect();
            let destino = if arriba {
                vb.end - bloque.len()
            } else {
                vb.start
            };
            for (k, e) in mov.into_iter().enumerate() {
                orden.insert(destino + k, e);
            }
            if antes_orden == orden {
                break;
            }
            self.doc.apply_structure(&orden);
        }
        let final_ = self.doc.structure();
        if final_ != inicial {
            // `aplicar_orden` vuelve a aplicar el orden final (no cambia nada)
            // y lo registra como un solo paso.
            self.aplicar_orden(inicial, final_);
        }
    }

    /// Reordena según `orden` y lo registra como un paso.
    fn aplicar_orden(
        &mut self,
        antes: Vec<(LayerId, Option<LayerId>)>,
        orden: Vec<(LayerId, Option<LayerId>)>,
    ) {
        if antes == orden {
            return;
        }
        self.doc.apply_structure(&orden);
        self.marcar_todo();
        self.registrar(
            t::HIS_MOVER_CAPA,
            Edit::Structure {
                before: antes,
                after: orden,
            },
        );
    }

    /// Arrastrar en el panel: coloca la capa `desde` (con su contenido si es
    /// una carpeta) encima o debajo de `sobre`, o dentro si `sobre` es una carpeta.
    pub fn soltar_capa(&mut self, desde: usize, sobre: usize, donde: Soltar) {
        self.asentar();
        if desde == sobre || desde >= self.doc.layers.len() || sobre >= self.doc.layers.len() {
            return;
        }
        let id = self.doc.layers[desde].id;
        // No se puede meter una carpeta dentro de sí misma.
        if self.doc.layers[sobre].id == id || self.doc.is_ancestor(id, sobre) {
            return;
        }
        let antes = self.doc.structure();
        let bloque = self.doc.block(desde);
        let mut orden = antes.clone();
        let mov: Vec<_> = orden.drain(bloque.clone()).collect();
        let sobre_id = self.doc.layers[sobre].id;
        // Posiciones en `orden`, que ya no tiene el bloque que se mueve.
        let pos = |id: LayerId| orden.iter().position(|(i, _)| *i == id);
        let Some(pos_sobre) = pos(sobre_id) else {
            return;
        };
        let (destino, padre) = match donde {
            Soltar::Dentro if self.doc.layers[sobre].is_group() => (pos_sobre, Some(sobre_id)),
            Soltar::Debajo => {
                // Debajo de todo el bloque de `sobre` (si es carpeta, de su
                // contenido), sin contar lo que se mueve: puede estar dentro.
                let primera = self
                    .doc
                    .block(sobre)
                    .find(|j| !bloque.contains(j))
                    .map_or(sobre_id, |j| self.doc.layers[j].id);
                (
                    pos(primera).unwrap_or(pos_sobre),
                    self.doc.layers[sobre].parent,
                )
            }
            _ => (pos_sobre + 1, self.doc.layers[sobre].parent),
        };
        let n = mov.len();
        for (k, (lid, par)) in mov.into_iter().enumerate() {
            let par = if k == n - 1 { padre } else { par };
            orden.insert(destino + k, (lid, par));
        }
        self.aplicar_orden(antes, orden);
        if let Some(i) = self.doc.index_of(id) {
            self.doc.active = i;
        }
    }

    /// Mete la capa activa en una carpeta nueva.
    pub fn agrupar(&mut self) {
        self.asentar();
        let i = self.doc.active;
        let antes = DocState::of(&self.doc);
        let bloque = self.doc.block(i);
        let padre = self.doc.layers[i].parent;
        let gid = self.doc.new_layer_id();
        let n = self.doc.layers.iter().filter(|l| l.is_group()).count() + 1;
        let mut g = Layer::group(gid, format!("{} {n}", t::CARPETA));
        g.blend = inkora_core::BlendMode::PassThrough;
        g.parent = padre;
        self.doc.layers[i].parent = Some(gid);
        self.doc.layers.insert(bloque.end, g);
        self.doc.active = bloque.end;
        self.registrar_lienzo(t::HIS_AGRUPAR, antes);
    }

    /// Saca el contenido de la carpeta activa y la elimina.
    pub fn desagrupar(&mut self) {
        self.asentar();
        let i = self.doc.active;
        let l = &self.doc.layers[i];
        let gi = if l.is_group() {
            Some(i)
        } else {
            l.parent.and_then(|p| self.doc.index_of(p))
        };
        let Some(gi) = gi else { return };
        if self.doc.layers.len() <= 1 {
            self.avisar(t::AV_ULTIMA_CAPA);
            return;
        }
        let antes = DocState::of(&self.doc);
        let gid = self.doc.layers[gi].id;
        let padre = self.doc.layers[gi].parent;
        for l in &mut self.doc.layers {
            if l.parent == Some(gid) {
                l.parent = padre;
            }
        }
        self.doc.layers.remove(gi);
        self.doc.active = gi.saturating_sub(1).min(self.doc.layers.len() - 1);
        self.registrar_lienzo(t::HIS_DESAGRUPAR, antes);
    }

    /// Cambia una propiedad de la capa activa y lo registra.
    pub fn cambiar_props(&mut self, i: usize, f: impl FnOnce(&mut LayerProps)) {
        let Some(l) = self.doc.layers.get(i) else {
            return;
        };
        let antes = LayerProps::of(l);
        let mut p = antes.clone();
        f(&mut p);
        self.props_en_vivo(i, &p);
        self.registrar_props(i, antes);
    }

    /// Cambia propiedades de una capa sin registrarlo (vista previa en vivo).
    pub fn props_en_vivo(&mut self, i: usize, p: &LayerProps) {
        let Some(l) = self.doc.layers.get_mut(i) else {
            return;
        };
        let antes = LayerProps::of(l);
        if antes == *p {
            return;
        }
        p.apply(l);
        let visual = antes.visible != p.visible
            || antes.opacity != p.opacity
            || antes.blend != p.blend
            || antes.clip != p.clip;
        if visual {
            // Un recorte o modo cambia también lo que hay encima.
            self.marcar_todo();
        }
    }

    /// Registra en el historial un cambio de propiedades ya aplicado.
    pub fn registrar_props(&mut self, i: usize, antes: LayerProps) {
        let Some(l) = self.doc.layers.get(i) else {
            return;
        };
        let despues = LayerProps::of(l);
        if despues == antes {
            return;
        }
        let nombre = if antes.name != despues.name {
            t::HIS_RENOMBRAR
        } else if antes.visible != despues.visible {
            t::HIS_VISIBILIDAD
        } else if antes.blend != despues.blend {
            t::HIS_FUSION
        } else if antes.opacity != despues.opacity {
            t::HIS_OPACIDAD
        } else {
            t::HIS_PROPIEDADES
        };
        let id = l.id;
        self.registrar(
            nombre,
            Edit::Props {
                layer: id,
                before: antes,
                after: despues,
            },
        );
    }

    /// Abre o cierra una carpeta en el panel (no es un cambio del dibujo).
    pub fn alternar_carpeta(&mut self, i: usize) {
        if let Some(l) = self.doc.layers.get_mut(i)
            && let LayerKind::Group { abierta } = &mut l.kind
        {
            *abierta = !*abierta;
        }
    }

    pub fn activar_capa(&mut self, i: usize) {
        if i < self.doc.layers.len() && !self.pintando() {
            if self.transformacion.is_some() {
                self.aplicar_transformacion();
            }
            self.doc.active = i;
        }
    }

    /// Activa la capa visible de arriba (+1) o de abajo (−1) en el panel.
    pub fn activar_vecina(&mut self, paso: isize) {
        let mut i = self.doc.active as isize;
        loop {
            i += paso;
            if i < 0 || i as usize >= self.doc.layers.len() {
                return;
            }
            if !self.doc.hidden_in_panel(i as usize) {
                self.activar_capa(i as usize);
                return;
            }
        }
    }

    /// Combina la capa activa con la de debajo (respetando modos y recortes).
    pub fn fusionar_abajo(&mut self) {
        self.asentar();
        let i = self.doc.active;
        if self.doc.layers[i].is_group() {
            return self.fusionar_carpeta(i);
        }
        let bloque = self.doc.block(i);
        if bloque.start == 0 {
            return;
        }
        let abajo = bloque.start - 1;
        let l_abajo = &self.doc.layers[abajo];
        if l_abajo.is_group() || l_abajo.parent != self.doc.layers[i].parent {
            self.avisar(t::AV_FUSIONAR);
            return;
        }
        if self.doc.effectively_locked(abajo) {
            self.avisar(t::AV_BLOQUEADA);
            return;
        }
        let antes = DocState::of(&self.doc);
        // La de arriba sin recorte si la base es la de abajo: se compone el par.
        let lista = [abajo, i];
        let mut coords: FxHashSet<TileCoord> = self.doc.layers[abajo].grid().coords().collect();
        coords.extend(self.doc.layers[i].grid().coords());
        let base_visible = self.doc.layers[abajo].visible;
        let resultado = self.componer_lista(&lista, &coords);
        let l = &mut self.doc.layers[abajo];
        let mut g = TileGrid::new();
        for (c, t) in resultado {
            g.set(c, Some(Arc::new(t)));
        }
        l.set_grid(g);
        l.texto = None;
        // La capa resultante queda con opacidad 100 % y modo normal: ya está aplicado.
        l.opacity = 1.0;
        l.blend = inkora_core::BlendMode::Normal;
        l.visible = base_visible;
        self.doc.layers.remove(i);
        self.doc.active = abajo;
        self.registrar_lienzo(t::HIS_FUSIONAR, antes);
    }

    /// Convierte una carpeta en una sola capa con su contenido.
    fn fusionar_carpeta(&mut self, gi: usize) {
        let antes = DocState::of(&self.doc);
        let bloque = self.doc.block(gi);
        let coords: FxHashSet<TileCoord> = bloque
            .clone()
            .flat_map(|j| self.doc.layers[j].grid().coords().collect::<Vec<_>>())
            .collect();
        let doc = &self.doc;
        let tiles: Vec<(TileCoord, Tile)> = coords
            .par_iter()
            .filter_map(|&c| compose_layer_tile(doc, gi, c).map(|t| (c, t)))
            .filter(|(_, t)| !t.is_empty())
            .collect();
        let g = &self.doc.layers[gi];
        let mut nueva = Layer::raster(g.id, g.name.clone());
        nueva.parent = g.parent;
        nueva.visible = g.visible;
        let mut grid = TileGrid::new();
        for (c, t) in tiles {
            grid.set(c, Some(Arc::new(t)));
        }
        nueva.set_grid(grid);
        self.doc.layers.drain(bloque.clone());
        self.doc.layers.insert(bloque.start, nueva);
        self.doc.active = bloque.start;
        self.registrar_lienzo(t::HIS_FUSIONAR, antes);
    }

    fn componer_lista(
        &self,
        lista: &[usize],
        coords: &FxHashSet<TileCoord>,
    ) -> Vec<(TileCoord, Tile)> {
        let doc = &self.doc;
        coords
            .par_iter()
            .filter_map(|&c| compose_subset(doc, lista, c).map(|t| (c, t)))
            .filter(|(_, t)| !t.is_empty())
            .collect()
    }

    /// Todas las capas visibles en una sola (las ocultas se conservan).
    pub fn fusionar_visibles(&mut self, acoplar: bool) {
        self.asentar();
        let antes = DocState::of(&self.doc);
        let raiz: Vec<usize> = (0..self.doc.layers.len())
            .filter(|&i| self.doc.layers[i].parent.is_none())
            .filter(|&i| acoplar || self.doc.layers[i].visible)
            .collect();
        if raiz.is_empty() {
            return;
        }
        let coords = self.doc.content_tiles();
        let mut tiles = self.componer_lista(&raiz, &coords);
        if acoplar {
            // Acoplar: sobre el papel, sin transparencia si el papel es opaco.
            let papel = self.doc.background.to_premul();
            if papel[3] > 0 {
                let todas: Vec<TileCoord> = self.doc.bounds().tiles().collect();
                let mut mapa: rustc_hash::FxHashMap<TileCoord, Tile> = tiles.into_iter().collect();
                tiles = todas
                    .into_iter()
                    .map(|c| {
                        let mut f = Tile::filled(papel);
                        if let Some(t) = mapa.remove(&c) {
                            inkora_core::compose::over_tile(&mut f, &t, 255);
                        }
                        (c, f)
                    })
                    .collect();
            }
        }
        let id = self.doc.new_layer_id();
        let mut nueva = Layer::raster(
            id,
            if acoplar {
                t::FONDO.to_string()
            } else {
                t::FUSIONADA.to_string()
            },
        );
        let mut g = TileGrid::new();
        for (c, t) in tiles {
            g.set(c, Some(Arc::new(t)));
        }
        nueva.set_grid(g);
        let quitar: FxHashSet<LayerId> = if acoplar {
            self.doc.layers.iter().map(|l| l.id).collect()
        } else {
            // Las visibles (y todo lo que contienen las carpetas visibles).
            let mut s = FxHashSet::default();
            for &r in &raiz {
                for j in self.doc.block(r) {
                    s.insert(self.doc.layers[j].id);
                }
            }
            s
        };
        let pos = self
            .doc
            .layers
            .iter()
            .position(|l| quitar.contains(&l.id))
            .unwrap_or(0);
        self.doc.layers.retain(|l| !quitar.contains(&l.id));
        let pos = pos.min(self.doc.layers.len());
        self.doc.layers.insert(pos, nueva);
        self.doc.active = pos;
        self.registrar_lienzo(
            if acoplar {
                t::HIS_ACOPLAR
            } else {
                t::HIS_FUSIONAR_VISIBLES
            },
            antes,
        );
    }

    // ----- Selección ---------------------------------------------------------

    pub fn hay_seleccion(&self) -> bool {
        self.doc.selection.as_ref().is_some_and(|s| !s.is_empty())
    }

    pub fn actualizar_contorno(&mut self) {
        self.contorno = match &self.doc.selection {
            Some(s) => s.contorno(),
            None => Vec::new(),
        };
    }

    /// Cambia la selección y lo registra.
    pub fn poner_seleccion(&mut self, nueva: Option<Mask>, nombre: &str) {
        let nueva = nueva.filter(|m| !m.is_empty());
        let antes = self.doc.selection.clone();
        if antes.is_none() && nueva.is_none() {
            return;
        }
        if antes.is_some() {
            self.sel_anterior = antes.clone();
        }
        self.doc.selection = nueva.clone();
        self.actualizar_contorno();
        self.registrar(
            nombre,
            Edit::Selection {
                before: antes,
                after: nueva,
            },
        );
    }

    /// Combina una selección nueva con la actual.
    pub fn seleccionar(&mut self, m: Mask, op: MaskOp) {
        self.asentar();
        let nueva = match (&self.doc.selection, op) {
            (Some(actual), op) if op != MaskOp::Replace => {
                let mut a = actual.clone();
                a.combine(&m, op);
                a
            }
            (None, MaskOp::Subtract | MaskOp::Intersect) => return,
            _ => m,
        };
        self.poner_seleccion(Some(nueva), t::HIS_SELECCION);
    }

    pub fn seleccionar_todo(&mut self) {
        let m = Mask::rect(self.doc.bounds());
        self.poner_seleccion(Some(m), t::HIS_SELECCION);
    }

    pub fn deseleccionar(&mut self) {
        self.asentar();
        self.poner_seleccion(None, t::HIS_DESELECCIONAR);
    }

    pub fn reseleccionar(&mut self) {
        if let Some(m) = self.sel_anterior.clone() {
            self.poner_seleccion(Some(m), t::HIS_SELECCION);
        }
    }

    pub fn invertir_seleccion(&mut self) {
        let b = self.doc.bounds();
        let m = match &self.doc.selection {
            Some(s) => s.invert(b),
            None => Mask::rect(b),
        };
        self.poner_seleccion(Some(m), t::HIS_SELECCION);
    }

    pub fn modificar_seleccion(&mut self, f: impl FnOnce(&Mask, IRect) -> Mask) {
        let Some(s) = self.doc.selection.clone() else {
            self.avisar(t::AV_SIN_SELECCION);
            return;
        };
        let m = f(&s, self.doc.bounds());
        self.poner_seleccion(Some(m), t::HIS_SELECCION);
    }

    /// Selecciona lo pintado en la capa activa (según su alfa).
    pub fn seleccionar_capa(&mut self, op: MaskOp) {
        let i = self.doc.active;
        let doc = &self.doc;
        let coords: Vec<TileCoord> = doc.layers[i].grid().coords().collect();
        let tiles: Vec<(TileCoord, Tile)> = coords
            .par_iter()
            .filter_map(|&c| compose_layer_tile(doc, i, c).map(|t| (c, t)))
            .collect();
        let mut m = Mask::new();
        for (c, t) in tiles {
            let (ox, oy) = c.origin();
            for (k, p) in t.px.iter().enumerate() {
                if p[3] > 0 {
                    m.set(ox + k as i32 % 64, oy + k as i32 / 64, p[3]);
                }
            }
        }
        let b = self.doc.bounds();
        let mut dentro = Mask::rect(b);
        dentro.combine(&m, MaskOp::Intersect);
        self.seleccionar(dentro, op);
    }

    // ----- Píxeles con vista previa -----------------------------------------

    /// Muestra un resultado provisional en la capa `capa`.
    pub fn poner_previa(&mut self, capa: usize, r: Resultado) {
        if let Some((_, viejo)) = &self.previa {
            self.sucios.extend(viejo.keys().copied());
        }
        self.sucios.extend(r.keys().copied());
        self.previa = Some((capa, r));
    }

    pub fn cancelar_previa(&mut self) {
        if let Some((_, r)) = self.previa.take() {
            self.sucios.extend(r.keys().copied());
        }
    }

    /// Aplica de verdad la vista previa y la registra.
    pub fn confirmar_previa(&mut self, nombre: &str) {
        let Some((capa, r)) = self.previa.take() else {
            return;
        };
        if capa >= self.doc.layers.len() {
            return;
        }
        self.sucios.extend(r.keys().copied());
        let l = &mut self.doc.layers[capa];
        let id = l.id;
        let cambios = filters::confirmar(l.grid_mut(), r);
        if !cambios.is_empty() {
            self.registrar(
                nombre,
                Edit::Pixels {
                    layer: id,
                    changes: cambios,
                },
            );
        }
    }

    /// Aplica un resultado directamente (sin vista previa).
    fn aplicar_resultado(&mut self, capa: usize, r: Resultado, nombre: &str) {
        self.poner_previa(capa, r);
        self.confirmar_previa(nombre);
    }

    /// Calcula la vista previa de un filtro sobre la capa activa.
    pub fn previa_filtro(&mut self, f: &Filtro) -> bool {
        let Some(capa) = self.capa_editable() else {
            return false;
        };
        let r = filters::aplicar(
            self.doc.layers[capa].grid(),
            f,
            self.doc.selection.as_ref(),
            self.doc.bounds(),
        );
        self.poner_previa(capa, r);
        true
    }

    pub fn aplicar_filtro(&mut self, f: &Filtro, nombre: &str) {
        self.asentar();
        if self.previa_filtro(f) {
            self.confirmar_previa(nombre);
        }
    }

    /// Rellena una máscara (por ejemplo, la forma de un trazado) con un color.
    pub fn rellenar_mascara(&mut self, m: &Mask, color: Color, nombre: &str) {
        self.asentar();
        let Some(capa) = self.capa_editable() else {
            return;
        };
        let m = match &self.doc.selection {
            Some(sel) => {
                let mut x = m.clone();
                x.combine(sel, MaskOp::Intersect);
                x
            }
            None => m.clone(),
        };
        let la = self.doc.layers[capa].lock_alpha;
        let r = fill::pintar_mascara(self.doc.layers[capa].grid(), &m, color.to_premul(), la);
        self.aplicar_resultado(capa, r, nombre);
    }

    /// Rellena la selección (o toda la capa) con un color.
    pub fn rellenar_seleccion(&mut self, color: Color) {
        self.asentar();
        let Some(capa) = self.capa_editable() else {
            return;
        };
        let m = self
            .doc
            .selection
            .clone()
            .unwrap_or_else(|| Mask::rect(self.doc.bounds()));
        let la = self.doc.layers[capa].lock_alpha;
        let r = fill::pintar_mascara(self.doc.layers[capa].grid(), &m, color.to_premul(), la);
        self.aplicar_resultado(capa, r, t::HIS_RELLENAR);
    }

    /// Borra lo seleccionado (o toda la capa).
    pub fn borrar_contenido(&mut self) {
        self.asentar();
        let Some(capa) = self.capa_editable() else {
            return;
        };
        let m = self
            .doc
            .selection
            .clone()
            .unwrap_or_else(|| Mask::rect(self.doc.bounds()));
        let r = fill::borrar_mascara(self.doc.layers[capa].grid(), &m);
        self.aplicar_resultado(capa, r, t::HIS_BORRAR_CONTENIDO);
    }

    /// Píxeles donde buscan color el bote y la varita.
    fn referencia(&self, m: Muestra) -> TileGrid {
        let doc = &self.doc;
        let lista: Vec<usize> = match m {
            Muestra::Capa => return doc.active_layer().grid().clone(),
            Muestra::Todas => (0..doc.layers.len())
                .filter(|&i| doc.layers[i].parent.is_none())
                .collect(),
            Muestra::Referencia => {
                let v: Vec<usize> = (0..doc.layers.len())
                    .filter(|&i| doc.layers[i].reference && doc.layers[i].parent.is_none())
                    .collect();
                if v.is_empty() {
                    return doc.active_layer().grid().clone();
                }
                v
            }
        };
        let coords: Vec<TileCoord> = doc.content_tiles().into_iter().collect();
        let tiles: Vec<(TileCoord, Tile)> = coords
            .par_iter()
            .filter_map(|&c| compose_subset(doc, &lista, c).map(|t| (c, t)))
            .collect();
        let mut g = TileGrid::new();
        for (c, t) in tiles {
            g.set(c, Some(Arc::new(t)));
        }
        g
    }

    /// Región de color parecido (varita y bote).
    pub fn region(&self, p: (f64, f64), tolerancia: f32, contiguo: bool, m: Muestra) -> Mask {
        let r = self.referencia(m);
        let s = (p.0.floor() as i32, p.1.floor() as i32);
        let mut reg = fill::region(&r, s, tolerancia, contiguo, self.doc.bounds());
        reg.prune();
        reg
    }

    /// Bote de pintura.
    pub fn rellenar(
        &mut self,
        p: (f64, f64),
        color: Color,
        tolerancia: f32,
        contiguo: bool,
        m: Muestra,
        expandir: i32,
    ) {
        self.asentar();
        let Some(capa) = self.capa_editable() else {
            return;
        };
        let mut reg = self.region(p, tolerancia, contiguo, m);
        if reg.is_empty() {
            return;
        }
        if expandir != 0 {
            reg = reg.grow(expandir, self.doc.bounds());
        }
        if let Some(s) = &self.doc.selection {
            reg.combine(s, MaskOp::Intersect);
        }
        let la = self.doc.layers[capa].lock_alpha;
        let r = fill::pintar_mascara(self.doc.layers[capa].grid(), &reg, color.to_premul(), la);
        self.aplicar_resultado(capa, r, t::HIS_RELLENAR);
    }

    /// Vista previa de un degradado de `p0` a `p1`.
    pub fn previa_degradado(
        &mut self,
        tipo: TipoDegradado,
        p0: (f64, f64),
        p1: (f64, f64),
        c0: Color,
        c1: Color,
    ) -> bool {
        let Some(capa) = self.capa_editable() else {
            return false;
        };
        let la = self.doc.layers[capa].lock_alpha;
        let r = fill::degradado(
            self.doc.layers[capa].grid(),
            tipo,
            (p0.0 as f32, p0.1 as f32),
            (p1.0 as f32, p1.1 as f32),
            c0.to_premul(),
            c1.to_premul(),
            self.doc.selection.as_ref(),
            self.doc.bounds(),
            la,
        );
        self.poner_previa(capa, r);
        true
    }

    // ----- Transformaciones ----------------------------------------------------

    /// Empieza a transformar la capa activa (o lo seleccionado en ella).
    pub fn empezar_transformacion(&mut self, solo_mover: bool) -> bool {
        self.terminar_trazo();
        if self.transformacion.is_some() {
            return true;
        }
        self.cancelar_previa();
        let Some(capa) = self.capa_editable_sin_rasterizar() else {
            return false;
        };
        let grid = self.doc.layers[capa].grid();
        let sel = self.doc.selection.clone();
        let origen = match &sel {
            Some(s) => s.bounds().intersect(&grid.bounds_contenido()),
            None => grid.bounds_contenido(),
        };
        if origen.is_empty() {
            self.avisar(t::AV_NADA_QUE_TRANSFORMAR);
            return false;
        }
        self.transformacion = Some(Transformacion {
            capa,
            origen,
            m: Afin::default(),
            sel,
            calculada: None,
            solo_mover,
        });
        true
    }

    /// Recalcula la vista previa si la matriz cambió. `rapida` usa vecino
    /// más próximo (mientras se arrastra).
    pub fn actualizar_transformacion(&mut self, rapida: bool) {
        let Some(tr) = self.transformacion.as_mut() else {
            return;
        };
        if tr.calculada == Some(tr.m) {
            return;
        }
        tr.calculada = Some(tr.m);
        let interp = if rapida || es_traslacion_entera(&tr.m) {
            Interpolacion::Cercano
        } else {
            Interpolacion::Bilineal
        };
        let capa = tr.capa;
        let m = tr.m;
        let sel = tr.sel.clone();
        let r = transform::transformar(
            self.doc.layers[capa].grid(),
            sel.as_ref(),
            &m,
            interp,
            self.doc.bounds(),
        );
        self.poner_previa(capa, r);
    }

    pub fn aplicar_transformacion(&mut self) {
        let Some(mut tr) = self.transformacion.take() else {
            return;
        };
        if tr.m.es_identidad() {
            self.cancelar_previa();
            return;
        }
        // Resultado definitivo con buena interpolación.
        tr.calculada = None;
        let m = tr.m;
        let capa = tr.capa;
        let sel = tr.sel.clone();
        self.transformacion = Some(tr);
        self.actualizar_transformacion(false);
        self.transformacion = None;
        let Some((_, r)) = self.previa.take() else {
            return;
        };
        let l = &mut self.doc.layers[capa];
        let id = l.id;
        self.sucios.extend(r.keys().copied());
        let cambios = filters::confirmar(l.grid_mut(), r);
        let mut pasos = vec![Edit::Pixels {
            layer: id,
            changes: cambios,
        }];
        let habia_sel = sel.is_some();
        if let Some(s) = sel {
            let nueva = if es_traslacion_entera(&m) {
                s.translated(m.tx.round() as i32, m.ty.round() as i32)
            } else {
                s.transformada(&m, self.doc.bounds())
            };
            let nueva = Some(nueva).filter(|m| !m.is_empty());
            pasos.push(Edit::Selection {
                before: Some(s),
                after: nueva.clone(),
            });
            self.doc.selection = nueva;
            self.actualizar_contorno();
        }
        // Una capa de texto movida sigue siendo de texto; si se deforma, se
        // convierte en píxeles.
        if let Some(texto) = self.doc.layers[capa].texto.clone() {
            let antes = LayerProps::of(&self.doc.layers[capa]);
            let mut despues = antes.clone();
            despues.texto = if es_traslacion_entera(&m) && !habia_sel {
                texto.transformado(&m).map(Arc::new)
            } else {
                None
            };
            if despues.texto.is_none() {
                self.avisar(t::AV_TEXTO_RASTERIZADO);
            }
            despues.apply(&mut self.doc.layers[capa]);
            pasos.push(Edit::Props {
                layer: id,
                before: antes,
                after: despues,
            });
        }
        self.registrar(t::HIS_TRANSFORMAR, Edit::Group(pasos));
    }

    pub fn cancelar_transformacion(&mut self) {
        if self.transformacion.take().is_some() {
            self.cancelar_previa();
        }
    }

    /// Voltea o gira la capa activa (lo seleccionado si hay selección).
    pub fn transformar_capa(&mut self, m: Afin, nombre: &str) {
        self.asentar();
        let Some(capa) = self.capa_editable() else {
            return;
        };
        let sel = self.doc.selection.clone();
        let r = transform::transformar(
            self.doc.layers[capa].grid(),
            sel.as_ref(),
            &m,
            Interpolacion::Cercano,
            self.doc.bounds(),
        );
        self.aplicar_resultado(capa, r, nombre);
    }

    /// Centro de lo que se transformaría (la selección o el contenido).
    pub fn centro_contenido(&self) -> (f64, f64) {
        let b = match &self.doc.selection {
            Some(s) => s.bounds(),
            None => self.doc.active_layer().grid().bounds_contenido(),
        };
        let b = if b.is_empty() { self.doc.bounds() } else { b };
        ((b.x0 + b.x1) as f64 / 2.0, (b.y0 + b.y1) as f64 / 2.0)
    }

    // ----- Lienzo entero ----------------------------------------------------------

    /// Aplica `m` a todas las capas y cambia el tamaño del documento.
    fn transformar_lienzo(
        &mut self,
        m: Afin,
        (ancho, alto, dpi): (u32, u32, f32),
        interp: Interpolacion,
        nombre: &str,
    ) {
        self.asentar();
        self.cancelar_previa();
        let antes = DocState::of(&self.doc);
        let clip = IRect::new(0, 0, ancho as i32, alto as i32);
        self.mover_extras(&m);
        let identidad = m.es_identidad();
        let nuevas: Vec<Option<TileGrid>> = self
            .doc
            .layers
            .par_iter()
            .map(|l| {
                if l.is_group() || identidad {
                    None
                } else {
                    Some(transform::transformar_capa(l.grid(), &m, interp, clip))
                }
            })
            .collect();
        for (l, g) in self.doc.layers.iter_mut().zip(nuevas) {
            // El texto sigue al lienzo si no se deforma (recortar, escalar);
            // si se gira o voltea, la capa pasa a ser de píxeles.
            l.texto = l.texto.take().and_then(|t| {
                if identidad {
                    Some(t)
                } else {
                    t.transformado(&m).map(Arc::new)
                }
            });
            if let Some(g) = g {
                l.set_grid(g);
            } else if identidad && !l.is_group() {
                // Solo cambia el tamaño: se recorta lo que queda fuera.
                let mut g = l.grid().clone();
                g.retain(|c| !IRect::of_tile(c).intersect(&clip).is_empty());
                l.set_grid(g);
            }
        }
        self.doc.selection = self
            .doc
            .selection
            .take()
            .map(|s| {
                if identidad {
                    s
                } else {
                    s.transformada(&m, clip)
                }
            })
            .filter(|s| !s.is_empty());
        self.doc.width = ancho;
        self.doc.height = alto;
        self.doc.dpi = dpi;
        self.actualizar_contorno();
        self.reiniciar_gpu = true;
        self.registrar_lienzo(nombre, antes);
        self.ajustar_vista();
    }

    pub fn tamano_imagen(&mut self, ancho: u32, alto: u32, dpi: f32, interp: Interpolacion) {
        let (w, h) = (self.doc.width as f64, self.doc.height as f64);
        let m = Afin::escala(ancho as f64 / w, alto as f64 / h);
        self.transformar_lienzo(m, (ancho, alto, dpi), interp, t::HIS_TAMANO_IMAGEN);
    }

    /// `ancla`: (0, 0) arriba a la izquierda, (0.5, 0.5) centro…
    /// Guías, trazados y mesas siguen al lienzo cuando se gira o se recorta.
    fn mover_extras(&mut self, m: &Afin) {
        if m.es_identidad() {
            return;
        }
        let caja = |r: IRect| {
            let pts = [
                m.aplicar((r.x0 as f64, r.y0 as f64)),
                m.aplicar((r.x1 as f64, r.y0 as f64)),
                m.aplicar((r.x1 as f64, r.y1 as f64)),
                m.aplicar((r.x0 as f64, r.y1 as f64)),
            ];
            let x0 = pts.iter().map(|p| p.0).fold(f64::MAX, f64::min);
            let y0 = pts.iter().map(|p| p.1).fold(f64::MAX, f64::min);
            let x1 = pts.iter().map(|p| p.0).fold(f64::MIN, f64::max);
            let y1 = pts.iter().map(|p| p.1).fold(f64::MIN, f64::max);
            IRect::new(
                x0.round() as i32,
                y0.round() as i32,
                x1.round() as i32,
                y1.round() as i32,
            )
        };
        if let Some(g) = &mut self.doc.guias {
            g.acabado = caja(g.acabado);
            g.marco = caja(g.marco);
        }
        for mesa in &mut self.doc.mesas {
            mesa.rect = caja(mesa.rect);
        }
        let pt = |q: &mut (f32, f32)| {
            let r = m.aplicar((q.0 as f64, q.1 as f64));
            *q = (r.0 as f32, r.1 as f32);
        };
        for t in &mut self.doc.trazados {
            for n in &mut t.nodos {
                pt(&mut n.p);
                pt(&mut n.entrada);
                pt(&mut n.salida);
            }
        }
    }

    pub fn tamano_lienzo(&mut self, ancho: u32, alto: u32, ancla: (f64, f64)) {
        let dx = ((ancho as f64 - self.doc.width as f64) * ancla.0).round();
        let dy = ((alto as f64 - self.doc.height as f64) * ancla.1).round();
        self.transformar_lienzo(
            Afin::traslacion(dx, dy),
            (ancho, alto, self.doc.dpi),
            Interpolacion::Cercano,
            t::HIS_TAMANO_LIENZO,
        );
    }

    pub fn recortar_a_seleccion(&mut self) {
        let Some(s) = &self.doc.selection else {
            self.avisar(t::AV_SIN_SELECCION);
            return;
        };
        let b = s.bounds().intersect(&self.doc.bounds());
        if b.is_empty() {
            return;
        }
        self.transformar_lienzo(
            Afin::traslacion(-b.x0 as f64, -b.y0 as f64),
            (b.width() as u32, b.height() as u32, self.doc.dpi),
            Interpolacion::Cercano,
            t::HIS_RECORTAR,
        );
    }

    /// Recorta (o agranda) el lienzo con la herramienta Recortar. `girado`:
    /// el marco estaba girado, se interpola.
    pub fn recortar(&mut self, m: Afin, (ancho, alto): (u32, u32), girado: bool) {
        let interp = if girado {
            Interpolacion::Bilineal
        } else {
            Interpolacion::Cercano
        };
        self.transformar_lienzo(m, (ancho, alto, self.doc.dpi), interp, t::HIS_RECORTAR);
    }

    /// Gira el lienzo en cuartos de vuelta (1 = 90° a la derecha).
    pub fn girar_lienzo(&mut self, cuartos: i32) {
        let (w, h) = (self.doc.width as f64, self.doc.height as f64);
        let c = cuartos.rem_euclid(4);
        let (m, nw, nh) = match c {
            1 => (
                Afin::traslacion(h, 0.0).tras(&Afin::rotacion(std::f64::consts::FRAC_PI_2)),
                h,
                w,
            ),
            2 => (
                Afin::traslacion(w, h).tras(&Afin::rotacion(std::f64::consts::PI)),
                w,
                h,
            ),
            3 => (
                Afin::traslacion(0.0, w).tras(&Afin::rotacion(-std::f64::consts::FRAC_PI_2)),
                h,
                w,
            ),
            _ => return,
        };
        self.transformar_lienzo(
            m,
            (nw as u32, nh as u32, self.doc.dpi),
            Interpolacion::Cercano,
            t::HIS_GIRAR_LIENZO,
        );
    }

    pub fn voltear_lienzo(&mut self, horizontal: bool) {
        let (w, h) = (self.doc.width as f64, self.doc.height as f64);
        let m = if horizontal {
            Afin::traslacion(w, 0.0).tras(&Afin::escala(-1.0, 1.0))
        } else {
            Afin::traslacion(0.0, h).tras(&Afin::escala(1.0, -1.0))
        };
        let tam = (self.doc.width, self.doc.height, self.doc.dpi);
        self.transformar_lienzo(m, tam, Interpolacion::Cercano, t::HIS_VOLTEAR_LIENZO);
    }

    pub fn cambiar_papel(&mut self, c: Color) {
        if self.doc.background == c {
            return;
        }
        self.asentar();
        self.reiniciar_gpu = true;
        self.marcar_todo();
        // Cambios seguidos (arrastrar en el selector) son un solo paso.
        let seguido = self.papel_version == Some(self.version)
            && self.historial.last_name() == Some(t::HIS_PAPEL);
        if seguido {
            self.doc.background = c;
            self.historial.amend_last_canvas(&self.doc);
            self.cambio();
        } else {
            let antes = DocState::of(&self.doc);
            self.doc.background = c;
            self.registrar_lienzo(t::HIS_PAPEL, antes);
        }
        self.papel_version = Some(self.version);
    }

    // ----- Portapapeles ---------------------------------------------------------

    /// RGBA sin premultiplicar de lo seleccionado (capa activa o todo).
    pub fn copiar(&self, combinado: bool) -> Option<(u32, u32, Vec<u8>)> {
        let doc = &self.doc;
        let i = doc.active;
        let caja = match &doc.selection {
            Some(s) => s.bounds(),
            None if combinado => doc.bounds(),
            None => doc.layers[i].grid().bounds_contenido(),
        }
        .intersect(&doc.bounds());
        if caja.is_empty() {
            return None;
        }
        let (w, h) = (caja.width() as usize, caja.height() as usize);
        let coords: Vec<TileCoord> = caja.tiles().collect();
        let tiles: Vec<(TileCoord, Tile)> = coords
            .par_iter()
            .filter_map(|&c| {
                let t = if combinado {
                    inkora_core::compose::compose_tile(doc, c, None)
                } else {
                    compose_layer_tile(doc, i, c)
                };
                t.map(|t| (c, t))
            })
            .collect();
        let mut out = vec![0u8; w * h * 4];
        for (c, tile) in tiles {
            let (ox, oy) = c.origin();
            let area = IRect::of_tile(c).intersect(&caja);
            for y in area.y0..area.y1 {
                for x in area.x0..area.x1 {
                    let mut p = tile.get(x - ox, y - oy);
                    if let Some(s) = &doc.selection {
                        let k = s.get(x, y) as u32;
                        p = p.map(|v| ((v as u32 * k + 127) / 255) as u8);
                    }
                    let o = (((y - caja.y0) as usize) * w + (x - caja.x0) as usize) * 4;
                    if p[3] > 0 {
                        out[o..o + 4].copy_from_slice(&recto(p));
                    }
                }
            }
        }
        Some((w as u32, h as u32, out))
    }

    /// Pega una imagen como capa nueva centrada en `centro` (píxeles del documento).
    pub fn pegar(&mut self, w: u32, h: u32, rgba: &[u8], centro: (f64, f64), nombre: String) {
        let ox = (centro.0 - w as f64 / 2.0).round() as i32;
        let oy = (centro.1 - h as f64 / 2.0).round() as i32;
        let grid = inkora_io::rgba_a_tiles(w, h, rgba, ox, oy);
        self.importar_capa(nombre, grid);
    }

    // ----- Referencias -------------------------------------------------------------

    pub fn anadir_referencia(&mut self, r: Reference) {
        self.doc.references.push(r);
        self.marcar_modificado();
    }

    pub fn quitar_referencia(&mut self, i: usize) {
        if i < self.doc.references.len() {
            self.doc.references.remove(i);
            self.marcar_modificado();
        }
    }

    // ----- GPU ---------------------------------------------------------------

    /// Recompone los tiles sucios y los sube. Devuelve cuántos se subieron.
    pub fn subir(
        &mut self,
        gpu: &mut LienzoGpu,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
    ) -> usize {
        if self.reiniciar_gpu || gpu.tam() != (self.doc.width, self.doc.height) {
            gpu.recrear(device, self.doc.width, self.doc.height);
            self.reiniciar_gpu = false;
            self.subidos.clear();
            self.sucios.extend(self.doc.content_tiles());
        }
        if self.sucios.is_empty() {
            return 0;
        }
        let limites = self.doc.bounds();
        let coords: Vec<TileCoord> = self
            .sucios
            .drain()
            .filter(|c| !IRect::of_tile(*c).intersect(&limites).is_empty())
            .collect();
        let sel = self.doc.selection.as_ref();
        let destino = self.trazo.as_ref().map(|tv| Destino {
            color: tv.color,
            proteger_alfa: tv.proteger_alfa,
            sel,
            clip: limites,
        });
        let overlay: Option<Box<dyn TileOverlay + '_>> = match (&self.trazo, &destino, &self.previa)
        {
            (Some(tv), Some(d), _) => Some(tv.trazo.overlay(tv.capa, d)),
            (_, _, Some((capa, r))) => Some(Box::new(Reemplazo {
                capa: *capa,
                tiles: r,
            })),
            _ => None,
        };
        let compuestos = compose_tiles(&self.doc, &coords, overlay.as_deref());
        drop(overlay);
        let n = compuestos.len();
        for (c, tile) in compuestos {
            if tile.is_some() {
                self.subidos.insert(c);
            } else if !self.subidos.remove(&c) {
                // Ya estaba transparente en la GPU.
                continue;
            }
            gpu.subir_tile(queue, c, tile.as_ref());
        }
        gpu.actualizar_mips(device, queue);
        n
    }

    /// Miniatura RGBA (sin premultiplicar) de la capa `i` en un cuadro de `lado`.
    pub fn miniatura(&self, i: usize, lado: usize) -> (usize, usize, Vec<u8>) {
        let (w, h) = (self.doc.width as f64, self.doc.height as f64);
        let esc = (lado as f64 / w.max(h)).min(1.0);
        let (tw, th) = (
            ((w * esc).round() as usize).max(1),
            ((h * esc).round() as usize).max(1),
        );
        let mut out = vec![0u8; tw * th * 4];
        let l = &self.doc.layers[i];
        let mut cache: rustc_hash::FxHashMap<TileCoord, Option<Tile>> = Default::default();
        // Varias muestras por píxel de la miniatura: las líneas finas no
        // desaparecen al reducir (se refuerza el alfa con el máximo).
        let n = ((1.0 / esc).ceil() as usize).clamp(1, 4);
        let mut leer = |dx: i32, dy: i32| -> [u8; 4] {
            if dx < 0 || dy < 0 || dx >= self.doc.width as i32 || dy >= self.doc.height as i32 {
                return [0; 4];
            }
            let c = TileCoord::of_pixel(dx, dy);
            let (ox, oy) = c.origin();
            if l.is_group() {
                let t = cache
                    .entry(c)
                    .or_insert_with(|| compose_layer_tile(&self.doc, i, c));
                t.as_ref().map_or([0; 4], |t| t.get(dx - ox, dy - oy))
            } else {
                l.grid().get(c).map_or([0; 4], |t| t.get(dx - ox, dy - oy))
            }
        };
        for y in 0..th {
            for x in 0..tw {
                let mut suma = [0u32; 4];
                let mut max = 0u8;
                for sy in 0..n {
                    for sx in 0..n {
                        let dx = ((x as f64 + (sx as f64 + 0.5) / n as f64) / esc) as i32;
                        let dy = ((y as f64 + (sy as f64 + 0.5) / n as f64) / esc) as i32;
                        let p = leer(dx, dy);
                        for k in 0..4 {
                            suma[k] += p[k] as u32;
                        }
                        max = max.max(p[3]);
                    }
                }
                if max == 0 {
                    continue;
                }
                let m = (n * n) as u32;
                let media = suma.map(|v| v / m);
                // Color medio (premultiplicado) con el alfa reforzado.
                let a = (media[3]).max(max as u32 * 3 / 4).min(255);
                let k = a as f32 / media[3].max(1) as f32;
                let p = [
                    (media[0] as f32 * k).min(a as f32) as u8,
                    (media[1] as f32 * k).min(a as f32) as u8,
                    (media[2] as f32 * k).min(a as f32) as u8,
                    a as u8,
                ];
                let o = (y * tw + x) * 4;
                out[o..o + 4].copy_from_slice(&recto(p));
            }
        }
        (tw, th, out)
    }

    /// Firma barata del contenido de una capa (cambia si cambia algún tile).
    pub fn firma(&self, i: usize) -> u64 {
        let mut f = 0u64;
        for j in self.doc.block(i) {
            let g = self.doc.layers[j].grid();
            f = f.wrapping_add(g.len() as u64).rotate_left(7);
            for (c, t) in g.iter() {
                let p = Arc::as_ptr(t) as u64;
                f = f
                    .wrapping_add(p ^ ((c.x as u64) << 32) ^ (c.y as u64))
                    .rotate_left(5);
            }
        }
        f
    }
}

/// Píxel premultiplicado → alfa recto.
fn recto(p: [u8; 4]) -> [u8; 4] {
    let a = p[3] as u32;
    let c = |v: u8| {
        (v as u32 * 255 + a / 2)
            .checked_div(a)
            .map_or(0, |x| x.min(255) as u8)
    };
    [c(p[0]), c(p[1]), c(p[2]), p[3]]
}

fn es_traslacion_entera(m: &Afin) -> bool {
    m.a == 1.0
        && m.b == 0.0
        && m.c == 0.0
        && m.d == 1.0
        && m.tx.fract() == 0.0
        && m.ty.fract() == 0.0
}

/// Dibuja la textura del lienzo dentro del pase de egui.
pub struct PintarLienzo(pub Dibujo);

impl egui_wgpu::CallbackTrait for PintarLienzo {
    fn prepare(
        &self,
        _device: &wgpu::Device,
        queue: &wgpu::Queue,
        _pantalla: &egui_wgpu::ScreenDescriptor,
        _encoder: &mut wgpu::CommandEncoder,
        recursos: &mut egui_wgpu::CallbackResources,
    ) -> Vec<wgpu::CommandBuffer> {
        if let Some(g) = recursos.get::<LienzoGpu>() {
            g.preparar(queue, &self.0);
        }
        Vec::new()
    }

    fn paint(
        &self,
        _info: egui::PaintCallbackInfo,
        pase: &mut wgpu::RenderPass<'static>,
        recursos: &egui_wgpu::CallbackResources,
    ) {
        if let Some(g) = recursos.get::<LienzoGpu>() {
            g.pintar(pase);
        }
    }
}
