//! El documento abierto: píxeles, historial, vista y trazo en curso.
//!
//! La composición se hace en CPU solo en los tiles sucios y se sube a la
//! textura del lienzo antes de pintar cada fotograma.

use std::path::PathBuf;
use std::sync::Arc;

use inkora_brush::{
    BrushSettings, Dab, InputPoint, PressureCurve, StrokeBuffer, StrokeEngine, StrokeOverlay,
    commit_stroke,
};
use inkora_core::compose::{TileOverlay, compose_tiles, over_tile};
use inkora_core::{
    Color, Document, Edit, History, Layer, LayerProps, Tile, TileChange, TileCoord, Vista,
};
use inkora_io::Guardado;
use inkora_render::{Dibujo, LienzoGpu};
use rustc_hash::FxHashSet;

use crate::textos as t;

struct Trazo {
    simetria: bool,
    motor: StrokeEngine,
    color: [u8; 3],
    borrar: bool,
    capa: usize,
}

pub struct Lienzo {
    pub simetria: bool,
    pub doc: Document,
    pub historial: History,
    pub vista: Vista,
    vista_iniciada: bool,
    trazo: Option<Trazo>,
    buffer: StrokeBuffer,
    dabs: Vec<Dab>,
    /// Tiles que hay que recomponer y subir.
    sucios: FxHashSet<TileCoord>,
    /// Tiles con contenido en la GPU.
    subidos: FxHashSet<TileCoord>,
    /// Hay cambios sin guardar.
    pub modificado: bool,
    revision_guardada: Option<u64>,
    /// Aumenta con cada cambio (para el autoguardado).
    pub version: u64,
    /// Número de capa para el nombre de la siguiente.
    siguiente_capa: u32,
    /// La textura de la GPU tiene el documento anterior: hay que vaciarla.
    reiniciar_gpu: bool,
    /// Archivo `.inkora` del documento, si ya se guardó o se abrió.
    pub ruta: Option<PathBuf>,
    pub guardado: Guardado,
}

impl Lienzo {
    pub fn nuevo(ancho: u32, alto: u32, papel: Color) -> Self {
        let doc = Document::new(ancho, alto, papel, &format!("{} 1", t::CAPA));
        Self::desde(doc, None, Guardado::new())
    }

    /// Documento abierto de un archivo (o recuperado, con `ruta = None`).
    pub fn desde(doc: Document, ruta: Option<PathBuf>, guardado: Guardado) -> Self {
        let siguiente_capa = doc.layers.len() as u32 + 1;
        let sucios = doc.content_tiles();
        Self {
            simetria: false,
            doc,
            historial: History::default(),
            vista: Vista::default(),
            vista_iniciada: false,
            trazo: None,
            buffer: StrokeBuffer::new(),
            dabs: Vec::with_capacity(1024),
            sucios,
            subidos: FxHashSet::default(),
            modificado: false,
            revision_guardada: Some(0),
            version: 0,
            siguiente_capa,
            reiniciar_gpu: true,
            ruta,
            guardado,
        }
    }

    fn cambio(&mut self) {
        self.modificado = Some(self.historial.revision()) != self.revision_guardada;
        self.version += 1;
    }

    pub fn marcar_guardado(&mut self) {
        self.revision_guardada = Some(self.historial.revision());
        self.modificado = false;
    }

    pub fn marcar_recuperado(&mut self) {
        self.revision_guardada = None;
        self.cambio();
    }

    /// Nombre del documento para el título y los diálogos.
    pub fn nombre(&self) -> String {
        self.ruta
            .as_deref()
            .and_then(|r| r.file_stem())
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| t::SIN_TITULO.to_string())
    }

    /// Añade una capa nueva con píxeles importados encima de la activa.
    pub fn importar_capa(&mut self, nombre: String, grid: inkora_core::TileGrid) {
        self.terminar_trazo();
        let id = self.doc.new_layer_id();
        let mut capa = Layer::raster(id, nombre);
        *capa.grid_mut() = grid;
        let index = (self.doc.active + 1).min(self.doc.layers.len());
        self.doc.layers.insert(index, capa.clone());
        self.doc.active = index;
        self.marcar_capa(index);
        self.historial
            .push(t::HIS_IMPORTAR, Edit::AddLayer { index, layer: capa });
        self.cambio();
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

    // ----- Trazos ----------------------------------------------------------

    pub fn pintando(&self) -> bool {
        self.trazo.is_some()
    }

    pub fn empezar_trazo(
        &mut self,
        p: (f64, f64),
        presion: f32,
        ajustes: &BrushSettings,
        curva: &PressureCurve,
        color: Color,
    ) {
        self.terminar_trazo();
        let c = color.to_u8();
        let mut motor = StrokeEngine::new(ajustes.clone(), curva.clone());
        self.dabs.clear();
        motor.begin(punto(p, presion), &mut self.dabs);
        self.trazo = Some(Trazo {
            simetria: self.simetria,
            motor,
            color: [c[0], c[1], c[2]],
            borrar: ajustes.erases(),
            capa: self.doc.active,
        });
        self.rasterizar();
    }

    pub fn seguir_trazo(&mut self, p: (f64, f64), presion: f32) {
        let Some(tr) = self.trazo.as_mut() else {
            return;
        };
        self.dabs.clear();
        tr.motor.add(punto(p, presion), &mut self.dabs);
        self.rasterizar();
    }

    /// Fusiona el trazo con la capa y lo registra en el historial.
    pub fn terminar_trazo(&mut self) {
        let Some(mut tr) = self.trazo.take() else {
            return;
        };
        self.dabs.clear();
        tr.motor.end(&mut self.dabs);
        self.rasterizar_con(&tr);
        if self.buffer.is_empty() || tr.capa >= self.doc.layers.len() {
            self.buffer.clear();
            return;
        }
        let capa = &mut self.doc.layers[tr.capa];
        let id = capa.id;
        let cambios = commit_stroke(&self.buffer, capa.grid_mut(), tr.color, tr.borrar);
        // La capa ya contiene lo mismo que mostraba el trazo en vivo, pero el
        // tile se recompone por si el redondeo difiere.
        self.sucios.extend(self.buffer.coords());
        self.buffer.clear();
        if !cambios.is_empty() {
            let nombre = if tr.borrar {
                t::HIS_BORRAR
            } else {
                t::HIS_TRAZO
            };
            self.historial.push(
                nombre,
                Edit::Pixels {
                    layer: id,
                    changes: cambios,
                },
            );
            self.cambio();
        }
    }

    fn rasterizar(&mut self) {
        if let Some(tr) = self.trazo.take() {
            self.rasterizar_con(&tr);
            self.trazo = Some(tr);
        }
    }

    fn rasterizar_con(&mut self, tr: &Trazo) {
        if self.dabs.is_empty() {
            return;
        }
        if tr.simetria {
            let ancho = self.doc.width as f32;
            for i in 0..self.dabs.len() {
                let d = self.dabs[i];
                let x = ancho - d.x;
                if x != d.x {
                    self.dabs.push(Dab { x, ..d });
                }
            }
        }
        self.buffer
            .apply_dabs(&self.dabs, &tr.motor.settings, self.doc.bounds());
        self.sucios.extend(self.buffer.take_dirty());
    }

    /// Color visible en un punto del documento (cuentagotas).
    pub fn muestrear(&self, p: (f64, f64)) -> Option<Color> {
        let (x, y) = (p.0.floor() as i32, p.1.floor() as i32);
        if !self.doc.bounds().contains(x, y) {
            return None;
        }
        let c = self.doc.sample_merged(x, y);
        Some(Color { a: 1.0, ..c })
    }

    // ----- Historial -------------------------------------------------------

    pub fn deshacer(&mut self) {
        if self.pintando() {
            return;
        }
        if let Some(a) = self.historial.undo(&mut self.doc) {
            self.afectado(a);
        }
    }

    pub fn rehacer(&mut self) {
        if self.pintando() {
            return;
        }
        if let Some(a) = self.historial.redo(&mut self.doc) {
            self.afectado(a);
        }
    }

    fn afectado(&mut self, a: inkora_core::Affected) {
        match a {
            inkora_core::Affected::Tiles(t) => self.sucios.extend(t),
            inkora_core::Affected::All => self.marcar_todo(),
        }
        self.cambio();
    }

    /// Recompone todo el documento.
    pub fn marcar_todo(&mut self) {
        self.sucios.extend(self.doc.content_tiles());
        self.sucios.extend(self.subidos.iter().copied());
    }

    fn marcar_capa(&mut self, i: usize) {
        if let Some(l) = self.doc.layers.get(i) {
            self.sucios.extend(l.grid().coords());
        }
    }

    // ----- Capas -----------------------------------------------------------

    fn nombre_capa(&mut self) -> String {
        let n = self.siguiente_capa;
        self.siguiente_capa += 1;
        format!("{} {n}", t::CAPA)
    }

    pub fn nueva_capa(&mut self) {
        self.terminar_trazo();
        let id = self.doc.new_layer_id();
        let nombre = self.nombre_capa();
        let capa = Layer::raster(id, nombre);
        let index = (self.doc.active + 1).min(self.doc.layers.len());
        self.doc.layers.insert(index, capa.clone());
        self.doc.active = index;
        self.historial
            .push(t::HIS_NUEVA_CAPA, Edit::AddLayer { index, layer: capa });
        self.cambio();
    }

    pub fn duplicar_capa(&mut self) {
        self.terminar_trazo();
        let id = self.doc.new_layer_id();
        let mut capa = self.doc.active_layer().clone();
        capa.id = id;
        capa.name = format!("{} {}", capa.name, t::COPIA);
        let index = self.doc.active + 1;
        self.doc.layers.insert(index, capa.clone());
        self.doc.active = index;
        self.marcar_capa(index);
        self.historial
            .push(t::HIS_DUPLICAR_CAPA, Edit::AddLayer { index, layer: capa });
        self.cambio();
    }

    pub fn borrar_capa(&mut self) {
        self.terminar_trazo();
        if self.doc.layers.len() <= 1 {
            return;
        }
        let index = self.doc.active;
        self.marcar_capa(index);
        let capa = self.doc.layers.remove(index);
        self.doc.active = index.saturating_sub(1).min(self.doc.layers.len() - 1);
        self.historial
            .push(t::HIS_BORRAR_CAPA, Edit::RemoveLayer { index, layer: capa });
        self.cambio();
    }

    /// Mueve la capa activa una posición hacia arriba (+1) o hacia abajo (−1).
    pub fn mover_capa(&mut self, sentido: isize) {
        self.terminar_trazo();
        let from = self.doc.active;
        let to = from as isize + sentido;
        if to < 0 || to as usize >= self.doc.layers.len() {
            return;
        }
        let to = to as usize;
        let l = self.doc.layers.remove(from);
        self.doc.layers.insert(to, l);
        self.doc.active = to;
        self.marcar_todo();
        self.historial
            .push(t::HIS_MOVER_CAPA, Edit::MoveLayer { from, to });
        self.cambio();
    }

    pub fn fusionar_abajo(&mut self) {
        self.terminar_trazo();
        let upper_index = self.doc.active;
        if upper_index == 0 {
            return;
        }
        let upper = self.doc.layers[upper_index].clone();
        let op = (upper.opacity.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
        let lower = &mut self.doc.layers[upper_index - 1];
        let lower_id = lower.id;
        let mut changes = Vec::new();
        if upper.visible {
            let g = lower.grid_mut();
            for (c, t) in upper.grid().iter() {
                let before = g.get(*c).cloned();
                let mut nuevo = before.as_deref().cloned().unwrap_or_else(Tile::transparent);
                over_tile(&mut nuevo, t, op);
                let after = (!nuevo.is_empty()).then(|| Arc::new(nuevo));
                g.set(*c, after.clone());
                changes.push(TileChange {
                    coord: *c,
                    before,
                    after,
                });
            }
        }
        self.doc.layers.remove(upper_index);
        self.doc.active = upper_index - 1;
        self.sucios.extend(upper.grid().coords());
        self.historial.push(
            t::HIS_FUSIONAR,
            Edit::MergeDown {
                upper_index,
                upper,
                lower: lower_id,
                changes,
            },
        );
        self.cambio();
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
        l.name.clone_from(&p.name);
        l.visible = p.visible;
        l.opacity = p.opacity;
        l.blend = p.blend;
        if antes.visible != p.visible || antes.opacity != p.opacity {
            self.marcar_capa(i);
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
        } else {
            t::HIS_OPACIDAD
        };
        self.historial.push(
            nombre,
            Edit::Props {
                layer: l.id,
                before: antes,
                after: despues,
            },
        );
        self.cambio();
    }

    pub fn activar_capa(&mut self, i: usize) {
        if i < self.doc.layers.len() && !self.pintando() {
            self.doc.active = i;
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
            .filter(|c| {
                !inkora_core::IRect::of_tile(*c)
                    .intersect(&limites)
                    .is_empty()
            })
            .collect();
        let overlay = self.trazo.as_ref().map(|tr| StrokeOverlay {
            layer: tr.capa,
            buffer: &self.buffer,
            color: tr.color,
            erase: tr.borrar,
        });
        let compuestos = compose_tiles(
            &self.doc,
            &coords,
            overlay.as_ref().map(|o| o as &dyn TileOverlay),
        );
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
}

fn punto(p: (f64, f64), presion: f32) -> InputPoint {
    InputPoint {
        x: p.0 as f32,
        y: p.1 as f32,
        pressure: presion.clamp(0.0, 1.0),
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cambios_pendientes_respetan_el_punto_de_guardado() {
        let mut l = Lienzo::nuevo(64, 64, Color::WHITE);
        l.nueva_capa();
        l.deshacer();
        assert!(!l.modificado);
        l.rehacer();
        assert!(l.modificado);
        l.marcar_guardado();
        l.historial.max_steps = 1;
        l.nueva_capa();
        l.deshacer();
        assert!(!l.modificado);
        l.duplicar_capa();
        assert!(l.modificado);
        l.deshacer();
        l.marcar_recuperado();
        l.nueva_capa();
        l.deshacer();
        assert!(l.modificado);
    }

    #[test]
    fn simetria_en_un_solo_paso_de_historial() {
        let mut l = Lienzo::nuevo(128, 64, Color::TRANSPARENT);
        l.simetria = true;
        l.empezar_trazo(
            (12.5, 18.5),
            1.0,
            &BrushSettings::tinta(),
            &PressureCurve::linear(),
            Color::BLACK,
        );
        l.terminar_trazo();
        let alfa = |l: &Lienzo, x| l.doc.active_layer().grid().pixel(x, 18)[3];
        assert_eq!((alfa(&l, 12), alfa(&l, 115)), (255, 255));
        l.deshacer();
        assert_eq!((alfa(&l, 12), alfa(&l, 115)), (0, 0));
        l.rehacer();
        assert_eq!((alfa(&l, 12), alfa(&l, 115)), (255, 255));
    }
}
