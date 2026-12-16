//! Herramienta Texto: opciones, gestos, teclado, cursor y selector de fuentes.
//!
//! Clic en el lienzo: texto de punto (una línea que crece). Arrastrar: caja
//! de texto (las líneas se parten al llegar al borde). Clic sobre una capa
//! de texto: se edita. Mientras se escribe, `Ctrl` + arrastrar mueve el
//! texto; `Esc`, `Ctrl+Intro` o un clic fuera lo confirman.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::Instant;

use egui::{Color32, Pos2, RichText, Stroke};
use inkora_core::{Alineacion, FormaGlobo, Globo, Texto};

use crate::app::{Activa, Gesto};
use crate::comandos::Comando;
use crate::iconos as ic;
use crate::interfaz::{a_color32, de_color32};
use crate::lienzo::fuentes;
use crate::tema;
use crate::textos as t;

/// Carpeta de las fuentes que trae Inkora.
pub(crate) fn carpeta_incluidas() -> Option<PathBuf> {
    let junto = std::env::current_exe()
        .ok()
        .and_then(|e| e.parent().map(|p| p.join("fuentes")));
    if let Some(d) = junto.filter(|d| d.is_dir()) {
        return Some(d);
    }
    // Al compilar desde el código fuente: las del repositorio.
    let dev = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets/fuentes");
    dev.is_dir().then_some(dev)
}

/// Carpeta de las fuentes propias del usuario (`%APPDATA%\Inkora\fuentes`).
pub(crate) fn carpeta_propias() -> PathBuf {
    crate::registro::carpeta_config().join("fuentes")
}

/// Carga las fuentes en segundo plano (tarda un poco con las del sistema).
pub(crate) fn cargar_en_segundo_plano() {
    std::thread::spawn(|| {
        let t0 = Instant::now();
        let f =
            inkora_text::Fuentes::cargar(carpeta_incluidas().as_deref(), &carpeta_propias(), true);
        log::info!(
            "{} familias tipográficas cargadas en {:.0} ms",
            f.familias().len(),
            t0.elapsed().as_secs_f64() * 1000.0
        );
        crate::lienzo::poner_fuentes(f);
    });
}

const FAVORITAS: &str = "Favoritas";

type ResultadoDescarga = (String, Result<Vec<PathBuf>, String>);

/// Estado del selector de fuentes.
pub(crate) struct SelectorFuentes {
    pub abierto: bool,
    buscar: String,
    categoria: Option<String>,
    google: bool,
    enfocar: bool,
    /// Muestras de cada familia dibujadas con ella misma.
    muestras: HashMap<String, Option<egui::TextureHandle>>,
    bajando: HashMap<String, Option<String>>,
    /// Usar la familia en cuanto termine de bajar.
    usar_al_bajar: Option<String>,
    enviar: mpsc::Sender<ResultadoDescarga>,
    recibir: mpsc::Receiver<ResultadoDescarga>,
}

impl Default for SelectorFuentes {
    fn default() -> Self {
        let (enviar, recibir) = mpsc::channel();
        Self {
            abierto: false,
            buscar: String::new(),
            categoria: None,
            google: false,
            enfocar: false,
            muestras: HashMap::new(),
            bajando: HashMap::new(),
            usar_al_bajar: None,
            enviar,
            recibir,
        }
    }
}

/// Copia el estilo (todo menos el contenido, la posición y la caja).
fn copiar_estilo(dst: &mut Texto, src: &Texto) {
    dst.familia.clone_from(&src.familia);
    dst.tam = src.tam;
    dst.color = src.color;
    dst.negrita = src.negrita;
    dst.cursiva = src.cursiva;
    dst.alineacion = src.alineacion;
    dst.interlineado = src.interlineado;
    dst.espaciado = src.espaciado;
    dst.vertical = src.vertical;
    dst.contorno = src.contorno;
    dst.color_contorno = src.color_contorno;
    dst.relieve = src.relieve;
    dst.color_relieve = src.color_relieve;
    // El globo se copia, pero la cola de un globo que ya existe se queda
    // donde estaba (salvo que se quite o se ponga).
    let cola = match (&dst.globo, &src.globo) {
        (Some(d), Some(s)) if d.cola.is_some() == s.cola.is_some() => d.cola,
        (_, Some(s)) => s.cola,
        _ => None,
    };
    dst.globo = src.globo.clone().map(|mut g| {
        g.cola = cola;
        g
    });
}

/// Punta de la cola de un globo nuevo, relativa a la posición del texto.
pub(crate) fn cola_por_defecto(tam: f32) -> (f32, f32) {
    (-0.3 * tam, 4.5 * tam)
}

fn texto_muestra(categoria: &str, familia: &str) -> String {
    if categoria.starts_with("Japonesa") {
        format!("ドドド あいう 漢字  {familia}")
    } else if categoria.starts_with("Coreana") {
        format!("쾅! 웹툰 한글  {familia}")
    } else {
        familia.to_string()
    }
}

impl Activa {
    /// El texto cuyas opciones se muestran: el que se edita o el próximo.
    fn texto_actual(&self) -> Texto {
        match &self.lienzo.texto {
            Some(e) => e.texto.clone(),
            None => Texto {
                color: self.herramientas.color,
                ..self.herramientas.texto.clone()
            },
        }
    }

    /// Aplica un estilo nuevo al texto en edición y a los próximos.
    fn aplicar_estilo(&mut self, nuevo: &Texto) {
        copiar_estilo(&mut self.herramientas.texto, nuevo);
        if self.herramientas.color != nuevo.color {
            self.herramientas.poner_color(nuevo.color);
        }
        if let Some(e) = self.lienzo.texto.as_mut() {
            copiar_estilo(&mut e.texto, nuevo);
            self.lienzo.actualizar_texto();
        }
    }

    pub(crate) fn usar_familia(&mut self, familia: &str) {
        let mut t = self.texto_actual();
        t.familia = familia.to_string();
        self.aplicar_estilo(&t);
        let r = &mut self.prefs.fuentes_recientes;
        r.retain(|f| f != familia);
        r.insert(0, familia.to_string());
        r.truncate(12);
    }

    /// El color principal es el del texto: si cambia, cambia el texto.
    pub(crate) fn seguir_color_texto(&mut self) {
        let c = self.herramientas.color;
        if let Some(e) = self.lienzo.texto.as_mut()
            && e.texto.color != c
        {
            e.texto.color = c;
            self.lienzo.actualizar_texto();
        }
    }

    pub(crate) fn opciones_texto(&mut self, ui: &mut egui::Ui) {
        let antes = self.texto_actual();
        let mut t = antes.clone();
        let cargadas = fuentes().is_some();
        let fam = if cargadas {
            t.familia.clone()
        } else {
            t::AV_FUENTES_CARGANDO.to_string()
        };
        if ui
            .button(format!("{}  {fam}  {}", ic::TEXT_AA, ic::CARET_DOWN))
            .on_hover_text("Elegir fuente (más de 2000 para elegir)")
            .clicked()
        {
            self.fuentes_ui.abierto = !self.fuentes_ui.abierto;
            self.fuentes_ui.enfocar = true;
        }
        ui.add(
            egui::DragValue::new(&mut t.tam)
                .range(1.0..=4000.0)
                .speed(0.5)
                .max_decimals(1)
                .suffix(" px"),
        )
        .on_hover_text("Tamaño");
        ui.toggle_value(&mut t.negrita, RichText::new("B").strong())
            .on_hover_text("Negrita");
        ui.toggle_value(&mut t.cursiva, RichText::new("I").italics())
            .on_hover_text("Cursiva");
        ui.separator();
        for (a, icono, nombre) in [
            (
                Alineacion::Izquierda,
                ic::TEXT_ALIGN_LEFT,
                "Alinear a la izquierda",
            ),
            (Alineacion::Centro, ic::TEXT_ALIGN_CENTER, "Centrar"),
            (
                Alineacion::Derecha,
                ic::TEXT_ALIGN_RIGHT,
                "Alinear a la derecha",
            ),
        ] {
            ui.selectable_value(&mut t.alineacion, a, icono)
                .on_hover_text(nombre);
        }
        ui.toggle_value(&mut t.vertical, format!("{} Vertical", ic::ARROW_DOWN))
            .on_hover_text("Escritura vertical, en columnas de derecha a izquierda (manga)");
        ui.separator();
        menu_fijo(ui, format!("{} Párrafo", ic::TEXTBOX), |ui| {
            egui::Grid::new("parrafo").num_columns(2).show(ui, |ui| {
                ui.label("Interlineado");
                ui.add(
                    egui::DragValue::new(&mut t.interlineado)
                        .range(0.5..=4.0)
                        .speed(0.01)
                        .max_decimals(2),
                );
                ui.end_row();
                ui.label("Espaciado");
                ui.add(
                    egui::DragValue::new(&mut t.espaciado)
                        .range(-0.5..=2.0)
                        .speed(0.005)
                        .max_decimals(3),
                );
                ui.end_row();
            });
        })
        .on_hover_text("Interlineado y espacio entre letras");
        menu_fijo(ui, format!("{} Efectos", ic::SPARKLE), |ui| {
            egui::Grid::new("efectos").num_columns(3).show(ui, |ui| {
                ui.label("Contorno");
                ui.add(
                    egui::DragValue::new(&mut t.contorno)
                        .range(0.0..=200.0)
                        .speed(0.2)
                        .max_decimals(1)
                        .suffix(" px"),
                )
                .on_hover_text("Borde alrededor de las letras");
                boton_color(ui, &mut t.color_contorno);
                ui.end_row();
                ui.label("Relieve");
                ui.add(
                    egui::DragValue::new(&mut t.relieve)
                        .range(0.0..=200.0)
                        .speed(0.2)
                        .max_decimals(0)
                        .suffix(" px"),
                )
                .on_hover_text("Letras en 3D: sombra sólida hacia abajo a la derecha");
                boton_color(ui, &mut t.color_relieve);
                ui.end_row();
            });
        })
        .on_hover_text("Contorno y relieve de las letras");
        menu_globo(ui, &mut t);
        if t != antes {
            self.aplicar_estilo(&t);
        }
        self.menu_onomatopeyas(ui);
        if self.lienzo.texto.is_some() {
            ui.separator();
            if ui
                .button(format!("{} Confirmar", ic::CHECK))
                .on_hover_text("Esc o Ctrl+Intro")
                .clicked()
            {
                self.lienzo.confirmar_texto();
            }
            if ui.button(format!("{} Cancelar", ic::X)).clicked() {
                self.lienzo.cancelar_texto();
            }
        } else {
            ui.weak("Clic: texto · Arrastrar: caja · Clic en un texto: editarlo")
                .on_hover_text(
                    "Con un globo, arrastra el punto de la cola para orientarla \
                     y arrastra el globo para moverlo.",
                );
        }
    }

    /// Clic con la herramienta Texto.
    pub(crate) fn texto_presionar(&mut self, doc: (f64, f64)) -> Option<Gesto> {
        let p = (doc.0 as f32, doc.1 as f32);
        let margen = (10.0 / self.lienzo.vista.zoom) as f32;
        let ctrl = self.mods.control_key();
        let mayus = self.mods.shift_key();
        if let Some(e) = self.lienzo.texto.as_mut() {
            if ctrl {
                return Some(Gesto::TextoMover { ultimo: doc });
            }
            let globo = e.maqueta.globo.as_ref();
            if let Some(q) = globo.and_then(|g| g.punta)
                && (q.0 - p.0).hypot(q.1 - p.1) <= margen * 1.4
            {
                return Some(Gesto::TextoCola);
            }
            let [x0, y0, x1, y1] = e.maqueta.caja;
            let dentro = p.0 >= x0 - margen
                && p.0 <= x1 + margen
                && p.1 >= y0 - margen
                && p.1 <= y1 + margen;
            if dentro {
                let b = e.maqueta.indice_en(p);
                e.ir(b, mayus);
                return Some(Gesto::TextoSeleccion);
            }
            if globo.is_some_and(|g| g.contiene(p)) {
                return Some(Gesto::TextoMover { ultimo: doc });
            }
            // Clic fuera: se confirma (como en Photoshop).
            self.lienzo.confirmar_texto();
            return None;
        }
        if let Some(i) = self.lienzo.texto_en(doc) {
            if self.lienzo.editar_texto(Some(i), Texto::default()) {
                if let Some(e) = self.lienzo.texto.as_mut() {
                    let b = e.maqueta.indice_en(p);
                    e.ir(b, false);
                    let c = e.texto.color;
                    let estilo = e.texto.clone();
                    copiar_estilo(&mut self.herramientas.texto, &estilo);
                    self.herramientas.poner_color(c);
                }
                return Some(Gesto::TextoSeleccion);
            }
            return None;
        }
        if fuentes().is_none() {
            self.lienzo.avisar(t::AV_FUENTES_CARGANDO);
            return None;
        }
        Some(Gesto::TextoNuevo {
            inicio: doc,
            fin: doc,
        })
    }

    pub(crate) fn texto_mover(&mut self, doc: (f64, f64)) {
        let p = (doc.0 as f32, doc.1 as f32);
        match self.gesto.as_mut() {
            Some(Gesto::TextoNuevo { fin, .. }) => *fin = doc,
            Some(Gesto::TextoSeleccion) => {
                if let Some(e) = self.lienzo.texto.as_mut() {
                    let b = e.maqueta.indice_en(p);
                    e.ir(b, true);
                }
            }
            Some(Gesto::TextoCola) => {
                if let Some(e) = self.lienzo.texto.as_mut()
                    && let Some(g) = e.texto.globo.as_mut()
                {
                    g.cola = Some((p.0 - e.texto.x, p.1 - e.texto.y));
                    self.lienzo.actualizar_texto();
                }
            }
            Some(Gesto::TextoMover { ultimo }) => {
                let (dx, dy) = ((doc.0 - ultimo.0) as f32, (doc.1 - ultimo.1) as f32);
                *ultimo = doc;
                if let Some(e) = self.lienzo.texto.as_mut() {
                    e.texto.x += dx;
                    e.texto.y += dy;
                    self.lienzo.actualizar_texto();
                }
            }
            _ => {}
        }
    }

    /// Suelta un arrastre de la herramienta Texto: crea el texto nuevo.
    pub(crate) fn texto_soltar(&mut self, inicio: (f64, f64), fin: (f64, f64)) {
        let mut t = Texto {
            color: self.herramientas.color,
            ..self.herramientas.texto.clone()
        };
        t.contenido.clear();
        let minimo = 8.0 / self.lienzo.vista.zoom;
        let (x0, x1) = (inicio.0.min(fin.0) as f32, inicio.0.max(fin.0) as f32);
        let (y0, y1) = (inicio.1.min(fin.1) as f32, inicio.1.max(fin.1) as f32);
        let caja = (fin.0 - inicio.0).abs() > minimo && (fin.1 - inicio.1).abs() > minimo;
        let alto_linea = t.tam * t.interlineado;
        if t.vertical {
            if caja {
                t.x = x1;
                t.y = y0;
                t.caja = Some(y1 - y0);
            } else {
                // La primera columna, centrada en el clic.
                t.x = inicio.0 as f32 + alto_linea / 2.0;
                t.y = inicio.1 as f32;
                t.caja = None;
            }
        } else if caja {
            t.x = x0;
            t.y = y0;
            t.caja = Some(x1 - x0);
        } else {
            // El clic marca la línea base, como en Photoshop.
            t.x = inicio.0 as f32;
            t.y = inicio.1 as f32 - ((alto_linea - t.tam) / 2.0 + 0.8 * t.tam);
            t.caja = None;
        }
        if let Some(g) = t.globo.as_mut()
            && g.cola.is_some()
        {
            g.cola = Some(cola_por_defecto(t.tam));
        }
        self.lienzo.editar_texto(None, t);
    }

    /// Teclado mientras se escribe. Devuelve si se ocupó de las teclas.
    pub(crate) fn teclado_texto(&mut self, ctx: &egui::Context) -> bool {
        if self.lienzo.texto.is_none() {
            return false;
        }
        use egui::Key as K;
        let eventos: Vec<egui::Event> = ctx.input(|i| i.events.clone());
        let mut cambiado = false;
        let mut otros = Vec::new();
        for ev in eventos {
            let Some(e) = self.lienzo.texto.as_mut() else {
                break;
            };
            let vertical = e.texto.vertical;
            match ev {
                egui::Event::Text(s) | egui::Event::Paste(s) => {
                    e.insertar(&s);
                    cambiado = true;
                }
                egui::Event::Ime(egui::ImeEvent::Commit(s)) => {
                    e.insertar(&s);
                    cambiado = true;
                }
                egui::Event::Copy => {
                    if e.hay_seleccion() {
                        ctx.copy_text(e.seleccionado().to_string());
                    }
                }
                egui::Event::Cut => {
                    if e.hay_seleccion() {
                        ctx.copy_text(e.seleccionado().to_string());
                        e.borrar(true, false);
                        cambiado = true;
                    }
                }
                egui::Event::Key {
                    key,
                    pressed: true,
                    modifiers: m,
                    ..
                } => {
                    let palabra = m.command || m.ctrl || m.alt;
                    let ext = m.shift;
                    let ir = |e: &mut crate::lienzo::EdicionTexto, b: usize| e.ir(b, ext);
                    match key {
                        K::Escape => {
                            self.lienzo.confirmar_texto();
                            return true;
                        }
                        K::Enter if m.command || m.ctrl => {
                            self.lienzo.confirmar_texto();
                            return true;
                        }
                        K::Enter => {
                            e.insertar("\n");
                            cambiado = true;
                        }
                        K::Tab => {
                            e.insertar("\t");
                            cambiado = true;
                        }
                        K::Backspace => {
                            e.borrar(true, palabra);
                            cambiado = true;
                        }
                        K::Delete => {
                            e.borrar(false, palabra);
                            cambiado = true;
                        }
                        K::A if m.command || m.ctrl => e.seleccionar_todo(),
                        K::ArrowLeft if !vertical => {
                            let b = e.izquierda(palabra);
                            ir(e, b);
                        }
                        K::ArrowRight if !vertical => {
                            let b = e.derecha(palabra);
                            ir(e, b);
                        }
                        K::ArrowUp if !vertical => {
                            let b = e.maqueta.mover_linea(e.cursor, -1);
                            ir(e, b);
                        }
                        K::ArrowDown if !vertical => {
                            let b = e.maqueta.mover_linea(e.cursor, 1);
                            ir(e, b);
                        }
                        // En vertical: arriba y abajo recorren la columna;
                        // izquierda pasa a la columna siguiente.
                        K::ArrowUp => {
                            let b = e.izquierda(palabra);
                            ir(e, b);
                        }
                        K::ArrowDown => {
                            let b = e.derecha(palabra);
                            ir(e, b);
                        }
                        K::ArrowLeft => {
                            let b = e.maqueta.mover_linea(e.cursor, 1);
                            ir(e, b);
                        }
                        K::ArrowRight => {
                            let b = e.maqueta.mover_linea(e.cursor, -1);
                            ir(e, b);
                        }
                        K::Home => {
                            let b = if m.command || m.ctrl {
                                0
                            } else {
                                e.maqueta.extremos_linea(e.cursor).0
                            };
                            ir(e, b);
                        }
                        K::End => {
                            let b = if m.command || m.ctrl {
                                e.texto.contenido.len()
                            } else {
                                e.maqueta.extremos_linea(e.cursor).1
                            };
                            ir(e, b);
                        }
                        // Los atajos con Ctrl siguen funcionando (guardar, deshacer...).
                        _ if m.command || m.ctrl => otros.push((key, m)),
                        _ => {}
                    }
                }
                _ => {}
            }
        }
        if cambiado {
            self.lienzo.actualizar_texto();
        }
        for (key, m) in otros {
            if let Some(c) = self
                .atajos
                .buscar(&crate::comandos::Atajo::de_evento(key, m))
            {
                self.ejecutar(c);
            }
        }
        true
    }

    /// Caja, selección y cursor del texto en edición; marco del arrastre.
    pub(crate) fn dibujar_texto(
        &self,
        p: &egui::Painter,
        a_pant: &impl Fn((f64, f64)) -> Pos2,
        ctx: &egui::Context,
    ) {
        let acento = tema::ACENTO;
        if let Some(Gesto::TextoNuevo { inicio, fin }) = &self.gesto {
            let esquinas = [
                (inicio.0, inicio.1),
                (fin.0, inicio.1),
                (fin.0, fin.1),
                (inicio.0, fin.1),
            ];
            let pts: Vec<Pos2> = esquinas.iter().map(|&q| a_pant(q)).collect();
            p.add(egui::Shape::closed_line(pts, Stroke::new(1.0, acento)));
        }
        let Some(e) = &self.lienzo.texto else {
            // Sin editar: se marca el texto bajo el cursor.
            if self.herramientas.activa == crate::herramientas::Herramienta::Texto
                && self.gesto.is_none()
                && let Some((x, y)) = self.cursor
            {
                let v = (x - self.origen.0, y - self.origen.1);
                let doc = self.lienzo.vista.pantalla_a_doc(v);
                if let Some(i) = self.lienzo.texto_en(doc) {
                    let b = self.lienzo.doc.layers[i].grid().bounds_contenido();
                    let r = [b.x0 as f32, b.y0 as f32, b.x1 as f32, b.y1 as f32];
                    caja(p, a_pant, r, Stroke::new(1.0, acento.gamma_multiply(0.6)));
                }
            }
            return;
        };
        let m = &e.maqueta;
        caja(p, a_pant, m.caja, Stroke::new(1.0, acento));
        if let Some(q) = m.globo.as_ref().and_then(|g| g.punta) {
            let c = a_pant((q.0 as f64, q.1 as f64));
            p.circle(c, 6.0, Color32::WHITE, Stroke::new(2.0, acento));
        }
        let relleno = acento.gamma_multiply(0.35);
        for r in m.seleccion(e.cursor, e.ancla) {
            let pts = vec![
                a_pant((r[0] as f64, r[1] as f64)),
                a_pant((r[2] as f64, r[1] as f64)),
                a_pant((r[2] as f64, r[3] as f64)),
                a_pant((r[0] as f64, r[3] as f64)),
            ];
            p.add(egui::Shape::convex_polygon(pts, relleno, Stroke::NONE));
        }
        let ahora = ctx.input(|i| i.time);
        let quieto = e.tocado.elapsed().as_secs_f64();
        let visible = quieto < 0.6 || (ahora * 1.8).fract() < 0.6;
        if visible {
            let (a, b) = m.cursor(e.cursor);
            let (a, b) = (
                a_pant((a.0 as f64, a.1 as f64)),
                a_pant((b.0 as f64, b.1 as f64)),
            );
            p.line_segment([a, b], Stroke::new(3.0, Color32::WHITE));
            p.line_segment([a, b], Stroke::new(1.5, Color32::BLACK));
        }
        ctx.request_repaint_after(std::time::Duration::from_millis(250));
        // El cuadro del IME (japonés, coreano...) junto al cursor.
        let (a, b) = m.cursor(e.cursor);
        let (a, b) = (
            a_pant((a.0 as f64, a.1 as f64)),
            a_pant((b.0 as f64, b.1 as f64)),
        );
        let r = egui::Rect::from_two_pos(a, b).expand(1.0);
        ctx.output_mut(|o| {
            o.ime = Some(egui::output::IMEOutput {
                purpose: egui::IMEPurpose::Normal,
                rect: self.lienzo_rect,
                cursor_rect: r,
                should_interrupt_composition: false,
            });
        });
    }

    /// Ventana del selector de fuentes.
    pub(crate) fn ventana_fuentes(&mut self, ctx: &egui::Context) {
        // Descargas terminadas.
        while let Ok((familia, r)) = self.fuentes_ui.recibir.try_recv() {
            match r {
                Ok(archivos) => {
                    if let Some(f) = fuentes().as_mut() {
                        f.cargar_archivos(&archivos);
                    }
                    self.fuentes_ui.bajando.remove(&familia);
                    self.fuentes_ui.muestras.remove(&familia);
                    self.lienzo.avisar(format!("Fuente «{familia}» instalada."));
                    if self.fuentes_ui.usar_al_bajar.as_deref() == Some(familia.as_str()) {
                        self.fuentes_ui.usar_al_bajar = None;
                        self.usar_familia(&familia);
                    }
                }
                Err(e) => {
                    self.fuentes_ui.bajando.insert(familia, Some(e));
                }
            }
        }
        if !self.fuentes_ui.abierto {
            return;
        }
        let mut abierto = true;
        let mut elegida: Option<String> = None;
        let mut bajar: Option<String> = None;
        let mut importar = false;
        let actual = self.texto_actual().familia;
        let ppp = ctx.pixels_per_point();
        egui::Window::new(format!("{}  Fuentes", ic::TEXT_AA))
            .open(&mut abierto)
            .default_size([460.0, 600.0])
            .min_width(380.0)
            .show(ctx, |ui| {
                let guard = fuentes();
                let Some(f) = guard.as_ref() else {
                    ui.spinner();
                    ui.label(t::AV_FUENTES_CARGANDO);
                    return;
                };
                let n_inst = f.familias().len();
                let n_google = inkora_text::google::catalogo().len();
                drop(guard);
                let s = &mut self.fuentes_ui;
                ui.horizontal(|ui| {
                    ui.selectable_value(&mut s.google, false, format!("Instaladas ({n_inst})"));
                    ui.selectable_value(&mut s.google, true, format!("{} Google Fonts ({n_google})", ic::DOWNLOAD_SIMPLE));
                });
                ui.horizontal(|ui| {
                    let r = ui.add(
                        egui::TextEdit::singleline(&mut s.buscar)
                            .hint_text(format!("{} Buscar fuente…", ic::MAGNIFYING_GLASS))
                            .desired_width(200.0),
                    );
                    if s.enfocar {
                        r.request_focus();
                        s.enfocar = false;
                    }
                    egui::ComboBox::from_id_salt("cat_fuentes")
                        .selected_text(s.categoria.clone().unwrap_or_else(|| "Todas las categorías".into()))
                        .width(170.0)
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut s.categoria, None, "Todas las categorías");
                            ui.selectable_value(&mut s.categoria, Some(FAVORITAS.into()), FAVORITAS);
                            for c in inkora_text::CATEGORIAS {
                                ui.selectable_value(&mut s.categoria, Some(c.to_string()), *c);
                            }
                        });
                });
                ui.separator();
                if s.google {
                    self.lista_google(ui, &mut bajar, &mut elegida);
                } else {
                    self.lista_instaladas(ui, ppp, &actual, &mut elegida);
                }
                ui.separator();
                ui.horizontal_wrapped(|ui| {
                    if ui.button(format!("{} Añadir archivo de fuente…", ic::PLUS)).clicked() {
                        importar = true;
                    }
                    if ui.button(format!("{} Mis fuentes", ic::FOLDER_OPEN)).on_hover_text("Abrir la carpeta de fuentes propias").clicked() {
                        let d = carpeta_propias();
                        let _ = std::fs::create_dir_all(&d);
                        abrir_carpeta(&d);
                    }
                });
                ui.weak("¿Fuentes de DaFont o 1001 Fonts? Descárgalas y arrastra el .ttf o .otf a la ventana de Inkora.");
            });
        if !abierto {
            self.fuentes_ui.abierto = false;
        }
        if let Some(fam) = elegida {
            self.usar_familia(&fam);
        }
        if let Some(fam) = bajar {
            self.bajar_familia(&fam, true);
        }
        if importar {
            self.accion = Some(Comando::ImportarFuente);
        }
    }

    fn lista_instaladas(
        &mut self,
        ui: &mut egui::Ui,
        ppp: f32,
        actual: &str,
        elegida: &mut Option<String>,
    ) {
        let buscar = self.fuentes_ui.buscar.to_lowercase();
        let cat = self.fuentes_ui.categoria.clone();
        let favoritas = self.prefs.fuentes_favoritas.clone();
        let lista: Vec<(String, String, inkora_text::Origen)> = {
            let g = fuentes();
            let Some(f) = g.as_ref() else {
                return;
            };
            let mut v: Vec<_> = f
                .familias()
                .iter()
                .filter(|x| buscar.is_empty() || x.nombre.to_lowercase().contains(&buscar))
                .filter(|x| match cat.as_deref() {
                    None => true,
                    Some(FAVORITAS) => favoritas.contains(&x.nombre),
                    Some(c) => x.categoria == c,
                })
                .map(|x| (x.nombre.clone(), x.categoria.clone(), x.origen))
                .collect();
            // Sin buscar: las recientes primero.
            if buscar.is_empty() && cat.is_none() {
                let rec = &self.prefs.fuentes_recientes;
                v.sort_by_key(|x| rec.iter().position(|r| *r == x.0).unwrap_or(usize::MAX));
            }
            v
        };
        if lista.is_empty() {
            ui.weak("No hay fuentes con ese nombre. Prueba en la pestaña Google Fonts.");
            return;
        }
        let alto = 36.0;
        let mut nuevas = 0;
        let mut fav_cambio: Option<String> = None;
        egui::ScrollArea::vertical()
            .id_salt("lista_fuentes")
            .auto_shrink([false, false])
            .max_height(440.0)
            .show_rows(ui, alto, lista.len(), |ui, filas| {
                for (nombre, categoria, origen) in &lista[filas] {
                    ui.horizontal(|ui| {
                        ui.set_height(alto - 4.0);
                        let fav = favoritas.contains(nombre);
                        let estrella = if fav {
                            RichText::new(ic::STAR).color(tema::AVISO)
                        } else {
                            RichText::new(ic::STAR).color(tema::tenue(ui))
                        };
                        if ui
                            .add(egui::Button::new(estrella).frame(false))
                            .on_hover_text(if fav {
                                "Quitar de favoritas"
                            } else {
                                "Añadir a favoritas"
                            })
                            .clicked()
                        {
                            fav_cambio = Some(nombre.clone());
                        }
                        let tex = match self.fuentes_ui.muestras.get(nombre) {
                            Some(t) => t.clone(),
                            None if nuevas < 8 => {
                                nuevas += 1;
                                let t = crear_muestra(ui.ctx(), nombre, categoria, 22.0 * ppp);
                                self.fuentes_ui.muestras.insert(nombre.clone(), t.clone());
                                t
                            }
                            None => {
                                ui.ctx().request_repaint();
                                None
                            }
                        };
                        let sel = nombre == actual;
                        let color = if sel {
                            tema::ACENTO
                        } else {
                            ui.visuals().text_color()
                        };
                        let r = match tex {
                            Some(tex) => {
                                let [w, h] = tex.resolution();
                                let k = 1.0 / ppp;
                                let ancho = (ui.available_width() - 120.0).max(60.0);
                                let tam = egui::vec2((w as f32 * k).min(ancho), h as f32 * k);
                                ui.add(
                                    egui::Image::new((
                                        tex.id(),
                                        egui::vec2(w as f32 * k, h as f32 * k),
                                    ))
                                    .fit_to_exact_size(tam)
                                    .uv(egui::Rect::from_min_max(
                                        egui::pos2(0.0, 0.0),
                                        egui::pos2(tam.x / (w as f32 * k), 1.0),
                                    ))
                                    .tint(color)
                                    .sense(egui::Sense::click()),
                                )
                            }
                            None => ui.add(
                                egui::Label::new(RichText::new(nombre).color(color))
                                    .sense(egui::Sense::click()),
                            ),
                        };
                        let origen_txt = match origen {
                            inkora_text::Origen::Incluida => "",
                            inkora_text::Origen::Propia => " · propia",
                            inkora_text::Origen::Sistema => " · sistema",
                        };
                        let r = r.on_hover_text(format!("{nombre}\n{categoria}{origen_txt}"));
                        if r.clicked() {
                            *elegida = Some(nombre.clone());
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.weak(match origen {
                                inkora_text::Origen::Incluida => categoria.as_str(),
                                inkora_text::Origen::Propia => "Mis fuentes",
                                inkora_text::Origen::Sistema => "Sistema",
                            });
                        });
                    });
                }
            });
        if let Some(n) = fav_cambio {
            let f = &mut self.prefs.fuentes_favoritas;
            if let Some(i) = f.iter().position(|x| *x == n) {
                f.remove(i);
            } else {
                f.push(n);
            }
        }
    }

    fn lista_google(
        &mut self,
        ui: &mut egui::Ui,
        bajar: &mut Option<String>,
        elegida: &mut Option<String>,
    ) {
        let buscar = self.fuentes_ui.buscar.to_lowercase();
        let cat = self.fuentes_ui.categoria.clone();
        let lista: Vec<&inkora_text::google::FamiliaGoogle> = inkora_text::google::catalogo()
            .iter()
            .filter(|x| buscar.is_empty() || x.nombre.to_lowercase().contains(&buscar))
            .filter(|x| cat.as_deref().is_none_or(|c| x.categoria == c))
            .collect();
        ui.weak("Fuentes libres de Google Fonts, de la más usada a la menos. Se descargan al pulsar y quedan instaladas.");
        if lista.is_empty() {
            ui.weak("No hay ninguna con ese nombre.");
            return;
        }
        let instaladas: std::collections::HashSet<String> = fuentes()
            .as_ref()
            .map(|f| {
                f.familias()
                    .iter()
                    .map(|x| x.nombre.to_lowercase())
                    .collect()
            })
            .unwrap_or_default();
        egui::ScrollArea::vertical()
            .id_salt("lista_google")
            .auto_shrink([false, false])
            .max_height(440.0)
            .show_rows(ui, 30.0, lista.len(), |ui, filas| {
                for g in &lista[filas] {
                    ui.horizontal(|ui| {
                        ui.set_height(26.0);
                        ui.label(RichText::new(&g.nombre).strong());
                        ui.weak(g.categoria);
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if instaladas.contains(&g.nombre.to_lowercase()) {
                                if ui.button(format!("{} Usar", ic::CHECK)).clicked() {
                                    *elegida = Some(g.nombre.clone());
                                }
                            } else {
                                match self.fuentes_ui.bajando.get(&g.nombre) {
                                    Some(None) => {
                                        ui.spinner();
                                    }
                                    Some(Some(err)) => {
                                        if ui
                                            .button(format!("{} Reintentar", ic::WARNING))
                                            .on_hover_text(err)
                                            .clicked()
                                        {
                                            *bajar = Some(g.nombre.clone());
                                        }
                                    }
                                    None => {
                                        if ui
                                            .button(format!("{} Descargar", ic::DOWNLOAD_SIMPLE))
                                            .clicked()
                                        {
                                            *bajar = Some(g.nombre.clone());
                                        }
                                    }
                                }
                            }
                        });
                    });
                }
            });
    }

    /// Descarga una familia de Google Fonts en segundo plano.
    pub(crate) fn bajar_familia(&mut self, familia: &str, usar: bool) {
        if matches!(self.fuentes_ui.bajando.get(familia), Some(None)) {
            return;
        }
        self.fuentes_ui.bajando.insert(familia.to_string(), None);
        if usar {
            self.fuentes_ui.usar_al_bajar = Some(familia.to_string());
        }
        let enviar = self.fuentes_ui.enviar.clone();
        let fam = familia.to_string();
        let ctx = self.ctx.clone();
        std::thread::spawn(move || {
            let r = inkora_text::google::descargar(&fam, &carpeta_propias())
                .map_err(|e| format!("{e:#}"));
            if let Err(e) = &r {
                log::warn!("no se pudo descargar «{fam}»: {e}");
            }
            let _ = enviar.send((fam, r));
            ctx.request_repaint();
        });
    }

    /// Instala archivos de fuente del usuario (arrastrados o elegidos).
    pub(crate) fn instalar_fuentes(&mut self, archivos: &[PathBuf]) {
        let mut g = fuentes();
        let Some(f) = g.as_mut() else {
            drop(g);
            self.lienzo.avisar(t::AV_FUENTES_CARGANDO);
            return;
        };
        let mut nombres = Vec::new();
        let mut errores = Vec::new();
        for a in archivos {
            match f.instalar(a) {
                Ok(v) => nombres.extend(v),
                Err(e) => errores.push(format!("{e:#}")),
            }
        }
        drop(g);
        if let Some(n) = nombres.first().cloned() {
            self.fuentes_ui.muestras.retain(|k, _| !nombres.contains(k));
            self.lienzo
                .avisar(format!("Fuente instalada: {}", nombres.join(", ")));
            self.usar_familia(&n);
        } else if let Some(e) = errores.first() {
            self.lienzo.avisar(e.clone());
        }
    }
}

/// Muestra de una familia (blanca, para teñirla con el color del tema).
fn crear_muestra(
    ctx: &egui::Context,
    familia: &str,
    categoria: &str,
    alto: f32,
) -> Option<egui::TextureHandle> {
    let l = {
        let mut g = fuentes();
        let f = g.as_mut()?;
        inkora_text::muestra(f, familia, &texto_muestra(categoria, familia), alto)
    };
    if l.w == 0 || l.h == 0 {
        return None;
    }
    // Se recorta a lo ancho para no gastar textura en nombres muy largos.
    let w = l.w.min(1400);
    let mut rgba = Vec::with_capacity(w * l.h * 4);
    for y in 0..l.h {
        for x in 0..w {
            rgba.extend_from_slice(&[255, 255, 255, l.alfa[y * l.w + x]]);
        }
    }
    let img = egui::ColorImage::from_rgba_unmultiplied([w, l.h], &rgba);
    Some(ctx.load_texture(
        format!("fuente:{familia}"),
        img,
        egui::TextureOptions::LINEAR,
    ))
}

/// Marco de una caja del documento (que puede verse girada).
/// Menú desplegable que no se cierra al tocar lo de dentro (solo con un
/// clic fuera o Esc): para ajustar varias cosas seguidas.
pub(crate) fn menu_fijo(
    ui: &mut egui::Ui,
    etiqueta: impl Into<String>,
    contenido: impl FnOnce(&mut egui::Ui),
) -> egui::Response {
    use egui::containers::menu::{MenuButton, MenuConfig};
    let config = MenuConfig::new().close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside);
    MenuButton::new(etiqueta.into())
        .config(config)
        .ui(ui, contenido)
        .0
}

fn boton_color(ui: &mut egui::Ui, c: &mut inkora_core::Color) {
    let mut v = a_color32(*c);
    if egui::color_picker::color_edit_button_srgba(ui, &mut v, egui::color_picker::Alpha::Opaque)
        .changed()
    {
        *c = de_color32(v);
    }
}

fn boton_color_alfa(ui: &mut egui::Ui, c: &mut inkora_core::Color) {
    let mut v = a_color32(*c);
    if egui::color_picker::color_edit_button_srgba(ui, &mut v, egui::color_picker::Alpha::OnlyBlend)
        .changed()
    {
        *c = de_color32(v);
    }
}

/// Menú del globo de diálogo del texto.
fn menu_globo(ui: &mut egui::Ui, t: &mut Texto) {
    let nombre = t.globo.as_ref().map_or("Sin globo", |g| g.forma.nombre());
    menu_fijo(ui, format!("{} {nombre}", ic::CHAT_CIRCLE), |ui| {
        ui.set_min_width(230.0);
        if ui
            .selectable_label(t.globo.is_none(), "Sin globo")
            .clicked()
        {
            t.globo = None;
        }
        ui.separator();
        for forma in FormaGlobo::TODAS {
            let elegida = t.globo.as_ref().is_some_and(|g| g.forma == forma);
            if ui.selectable_label(elegida, forma.nombre()).clicked() {
                match t.globo.as_mut() {
                    Some(g) => g.forma = forma,
                    None => {
                        t.globo = Some(Globo {
                            forma,
                            cola: forma.con_cola().then(|| cola_por_defecto(t.tam)),
                            ..Default::default()
                        });
                        t.alineacion = Alineacion::Centro;
                    }
                }
            }
        }
        let Some(g) = t.globo.as_mut() else {
            return;
        };
        ui.separator();
        egui::Grid::new("globo").num_columns(2).show(ui, |ui| {
            ui.label("Borde");
            ui.horizontal(|ui| {
                ui.add(
                    egui::DragValue::new(&mut g.grosor)
                        .range(0.0..=60.0)
                        .speed(0.1)
                        .max_decimals(1)
                        .suffix(" px"),
                );
                boton_color(ui, &mut g.borde);
            });
            ui.end_row();
            ui.label("Relleno");
            boton_color_alfa(ui, &mut g.relleno);
            ui.end_row();
            ui.label("Margen");
            ui.add(egui::Slider::new(&mut g.holgura, 0.0..=3.0).max_decimals(2));
            ui.end_row();
        });
        let mut cola = g.cola.is_some();
        if ui.checkbox(&mut cola, "Cola").changed() {
            g.cola = cola.then(|| cola_por_defecto(t.tam));
        }
    })
    .on_hover_text("Globo de diálogo alrededor del texto");
}

fn caja(p: &egui::Painter, a_pant: &impl Fn((f64, f64)) -> Pos2, r: [f32; 4], s: Stroke) {
    let [x0, y0, x1, y1] = r.map(|v| v as f64);
    let a = a_pant((x0, y0));
    p.add(egui::Shape::dashed_line(
        &[a, a_pant((x1, y0)), a_pant((x1, y1)), a_pant((x0, y1)), a],
        s,
        5.0,
        3.0,
    ));
}

/// Abre una carpeta en el explorador de archivos.
pub(crate) fn abrir_carpeta(d: &Path) {
    #[cfg(windows)]
    let r = std::process::Command::new("explorer").arg(d).spawn();
    #[cfg(not(windows))]
    let r = std::process::Command::new("xdg-open").arg(d).spawn();
    if let Err(e) = r {
        log::warn!("no se pudo abrir {}: {e}", d.display());
    }
}

/// ¿Es un archivo de fuente?
pub(crate) fn es_fuente(p: &Path) -> bool {
    p.extension().and_then(|e| e.to_str()).is_some_and(|e| {
        matches!(
            e.to_ascii_lowercase().as_str(),
            "ttf" | "otf" | "ttc" | "otc"
        )
    })
}
