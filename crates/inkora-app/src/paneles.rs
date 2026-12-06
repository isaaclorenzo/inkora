//! Paneles laterales: color, pinceles, capas e historial; el editor de
//! pinceles y la ventana de imágenes de referencia.

use std::hash::{Hash, Hasher};

use egui::{Color32, RichText, Sense};
use inkora_brush::{
    BrushSettings, ModoAngulo, ModoEstabilizador, ModoPincel, ModoTextura, Pincel, Resuelto,
};
use inkora_core::{BlendMode, Color, LayerKind, LayerProps};

use crate::app::Activa;
use crate::comandos::Comando;
use crate::dialogos::{ETIQUETAS, combo_fusion};
use crate::herramientas::Herramienta;
use crate::iconos as ic;
use crate::interfaz::{a_color32, boton_icono, cuadricula, porcentaje};
use crate::lienzo::Soltar;
use crate::{tema, textos as t};

const MINIATURA: f32 = 38.0;

/// Muestras de la paleta fija (tonos de piel, grises y básicos).
const PALETA: [[u8; 3]; 24] = [
    [0, 0, 0],
    [64, 64, 64],
    [128, 128, 128],
    [192, 192, 192],
    [255, 255, 255],
    [255, 236, 220],
    [241, 194, 160],
    [198, 134, 96],
    [141, 85, 54],
    [80, 50, 35],
    [220, 40, 40],
    [240, 120, 30],
    [250, 210, 40],
    [120, 200, 60],
    [30, 150, 80],
    [40, 190, 200],
    [40, 110, 220],
    [30, 50, 140],
    [130, 70, 200],
    [220, 80, 170],
    [250, 180, 200],
    [170, 230, 250],
    [250, 245, 190],
    [120, 90, 60],
];

fn huella(a: &BrushSettings) -> u64 {
    let mut h = rustc_hash::FxHasher::default();
    serde_json::to_string(a).unwrap_or_default().hash(&mut h);
    h.finish()
}

impl Activa {
    /// Columna izquierda (como en Clip Studio): color arriba y pinceles debajo.
    pub(crate) fn panel_izquierdo(&mut self, ui: &mut egui::Ui) {
        egui::Panel::left("pinceles")
            .resizable(true)
            .default_size(250.0)
            .size_range(210.0..=420.0)
            .show(ui, |ui| {
                ui.add_space(4.0);
                if desplegable(ui, &mut self.prefs.ver_color, ic::PALETTE, t::PANEL_COLOR) {
                    self.panel_color(ui);
                } else {
                    // Plegado: solo los colores principal y secundario.
                    self.muestra_colores(ui);
                }
                ui.add_space(4.0);
                ui.separator();
                if desplegable(
                    ui,
                    &mut self.prefs.ver_pinceles,
                    ic::PAINT_BRUSH,
                    "Pinceles",
                ) {
                    self.panel_pinceles(ui);
                }
            });
    }

    /// Los colores principal y secundario en una fila (panel de color plegado).
    fn muestra_colores(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            for (c, nombre) in [
                (self.herramientas.color, "Color principal"),
                (self.herramientas.color_secundario, "Color secundario"),
            ] {
                let (r, resp) = ui.allocate_exact_size(egui::vec2(26.0, 18.0), Sense::click());
                ui.painter().rect_filled(r, 4.0, a_color32(c));
                ui.painter().rect_stroke(
                    r,
                    4.0,
                    (1.0, ui.visuals().widgets.noninteractive.bg_stroke.color),
                    egui::StrokeKind::Outside,
                );
                if resp
                    .on_hover_text(format!("{nombre}: {}", c.to_hex()))
                    .clicked()
                {
                    self.prefs.ver_color = true;
                }
            }
            ui.weak(self.herramientas.color.to_hex());
        });
    }

    /// Columna derecha: capas e historial.
    pub(crate) fn panel_derecho(&mut self, ui: &mut egui::Ui) {
        let ancho = self.prefs.ancho_panel;
        let r = egui::Panel::right("paneles")
            .resizable(true)
            .default_size(ancho)
            .size_range(220.0..=600.0)
            .show(ui, |ui| {
                let ver = self.prefs.ver_historial;
                let mut h = egui::Panel::bottom("historial").resizable(ver);
                h = if ver {
                    h.default_size(150.0).size_range(60.0..=500.0)
                } else {
                    h.exact_size(30.0)
                };
                h.show(ui, |ui| {
                    ui.add_space(4.0);
                    if desplegable(
                        ui,
                        &mut self.prefs.ver_historial,
                        ic::HOURGLASS,
                        t::PANEL_HISTORIAL,
                    ) {
                        let libre = self.dialogo.is_none();
                        ui.add_enabled_ui(libre, |ui| self.panel_historial(ui));
                    }
                });
                // Manga y cómic: desplegable, encima del historial.
                let abierto = self.prefs.panel_comic;
                let mut p = egui::Panel::bottom("comic").resizable(abierto);
                p = if abierto {
                    p.default_size(260.0).size_range(120.0..=700.0)
                } else {
                    p.exact_size(30.0)
                };
                // Con un diálogo abierto, capas, historial y generadores
                // quedan en solo lectura (ver `permitido_con_dialogo`).
                let libre = self.dialogo.is_none();
                p.show(ui, |ui| {
                    ui.add_enabled_ui(libre, |ui| {
                        ui.add_space(4.0);
                        self.panel_comic(ui);
                    });
                });
                ui.add_space(4.0);
                titulo(ui, ic::STACK, t::PANEL_CAPAS);
                ui.add_enabled_ui(libre, |ui| self.panel_capas(ui));
            });
        self.prefs.ancho_panel = r.response.rect.width().round();
    }

    // ----- Color -----------------------------------------------------------------

    fn panel_color(&mut self, ui: &mut egui::Ui) {
        let id = ui.scope_id().with("hsv");
        // El tono se recuerda aparte: con saturación o brillo 0 el color no lo guarda.
        let (h0, s0, v0) = self.herramientas.color.to_hsv();
        let mut hsv: (f32, f32, f32, [u8; 4]) =
            ui.data(|d| d.get_temp(id)).unwrap_or((h0, s0, v0, [0; 4]));
        if hsv.3 != self.herramientas.color.to_u8() {
            hsv = (
                if s0 > 0.0 && v0 > 0.0 { h0 } else { hsv.0 },
                s0,
                v0,
                [0; 4],
            );
        }
        let (mut h, mut s, mut v) = (hsv.0, hsv.1, hsv.2);
        let ancho = ui.available_width().min(320.0);
        let lado = (ancho - 30.0).max(100.0);
        let mut cambio = false;
        ui.horizontal(|ui| {
            // Cuadro de saturación (x) y brillo (y).
            let (r, resp) =
                ui.allocate_exact_size(egui::vec2(lado, lado * 0.75), Sense::click_and_drag());
            let p = ui.painter_at(r);
            let puro = Color::from_hsv(h, 1.0, 1.0, 1.0);
            let mut malla = egui::Mesh::default();
            let n = 12;
            for j in 0..=n {
                for i in 0..=n {
                    let (fx, fy) = (i as f32 / n as f32, j as f32 / n as f32);
                    let c = Color::from_hsv(h, fx, 1.0 - fy, 1.0);
                    malla.colored_vertex(r.lerp_inside(egui::vec2(fx, fy)), a_color32(c));
                }
            }
            for j in 0..n {
                for i in 0..n {
                    let a = (j * (n + 1) + i) as u32;
                    let b = a + 1;
                    let c = a + (n + 1) as u32;
                    let d = c + 1;
                    malla.add_triangle(a, b, c);
                    malla.add_triangle(b, d, c);
                }
            }
            let _ = puro;
            p.add(malla);
            if let Some(q) = resp.interact_pointer_pos()
                && (resp.dragged() || resp.clicked())
            {
                s = ((q.x - r.min.x) / r.width()).clamp(0.0, 1.0);
                v = 1.0 - ((q.y - r.min.y) / r.height()).clamp(0.0, 1.0);
                cambio = true;
            }
            let m = r.lerp_inside(egui::vec2(s, 1.0 - v));
            p.circle_stroke(m, 6.0, (2.0, Color32::BLACK));
            p.circle_stroke(m, 5.0, (1.5, Color32::WHITE));

            // Barra de tono.
            let (r, resp) =
                ui.allocate_exact_size(egui::vec2(18.0, lado * 0.75), Sense::click_and_drag());
            let p = ui.painter_at(r);
            let mut malla = egui::Mesh::default();
            let n = 24;
            for k in 0..=n {
                let f = k as f32 / n as f32;
                let c = a_color32(Color::from_hsv(f * 360.0, 1.0, 1.0, 1.0));
                malla.colored_vertex(egui::pos2(r.min.x, r.min.y + f * r.height()), c);
                malla.colored_vertex(egui::pos2(r.max.x, r.min.y + f * r.height()), c);
            }
            for k in 0..n as u32 {
                let a = k * 2;
                malla.add_triangle(a, a + 1, a + 2);
                malla.add_triangle(a + 1, a + 3, a + 2);
            }
            p.add(malla);
            if let Some(q) = resp.interact_pointer_pos()
                && (resp.dragged() || resp.clicked())
            {
                h = ((q.y - r.min.y) / r.height()).clamp(0.0, 0.9999) * 360.0;
                cambio = true;
            }
            let y = r.min.y + h / 360.0 * r.height();
            p.rect_stroke(
                egui::Rect::from_min_max(
                    egui::pos2(r.min.x - 1.0, y - 3.0),
                    egui::pos2(r.max.x + 1.0, y + 3.0),
                ),
                2.0,
                (1.5, Color32::WHITE),
                egui::StrokeKind::Outside,
            );
        });
        if cambio {
            self.herramientas.color = Color::from_hsv(h, s, v, 1.0);
        }
        ui.data_mut(|d| d.insert_temp(id, (h, s, v, self.herramientas.color.to_u8())));

        ui.horizontal(|ui| {
            // Principal y secundario.
            let (r, resp) = ui.allocate_exact_size(egui::vec2(46.0, 22.0), Sense::click());
            let (a, b) = r.split_left_right_at_fraction(0.5);
            ui.painter()
                .rect_filled(a, 3.0, a_color32(self.herramientas.color));
            ui.painter()
                .rect_filled(b, 3.0, a_color32(self.herramientas.color_secundario));
            ui.painter().rect_stroke(
                r,
                3.0,
                (1.0, Color32::from_gray(110)),
                egui::StrokeKind::Outside,
            );
            if resp
                .on_hover_text("Principal | secundario (clic: intercambiar)")
                .clicked()
            {
                self.herramientas.intercambiar_colores();
            }
            ui.label("#");
            let resp = ui.add(
                egui::TextEdit::singleline(&mut self.hex)
                    .desired_width(70.0)
                    .font(egui::TextStyle::Monospace),
            );
            if resp.changed()
                && let Some(c) = Color::from_hex(self.hex.trim().trim_start_matches('#'))
            {
                self.herramientas.color = Color { a: 1.0, ..c };
            }
            if !resp.has_focus() {
                self.hex = self
                    .herramientas
                    .color
                    .to_hex()
                    .trim_start_matches('#')
                    .to_string();
            }
            let mut c = a_color32(self.herramientas.color);
            if egui::color_picker::color_edit_button_srgba(
                ui,
                &mut c,
                egui::color_picker::Alpha::Opaque,
            )
            .changed()
            {
                self.herramientas.color = crate::interfaz::de_color32(c);
            }
        });

        let mut elegido = None;
        let muestras = |ui: &mut egui::Ui,
                        lista: &mut dyn Iterator<Item = Color>,
                        elegido: &mut Option<Color>| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(3.0, 3.0);
                for c in lista {
                    let (r, resp) = ui.allocate_exact_size(egui::vec2(18.0, 18.0), Sense::click());
                    ui.painter().rect_filled(r, 3.0, a_color32(c));
                    if resp.hovered() {
                        ui.painter().rect_stroke(
                            r,
                            3.0,
                            (1.0, Color32::WHITE),
                            egui::StrokeKind::Outside,
                        );
                    }
                    if resp.on_hover_text(c.to_hex()).clicked() {
                        *elegido = Some(c);
                    }
                }
            });
        };
        if !self.herramientas.recientes.is_empty() {
            ui.label(
                RichText::new(t::COLOR_RECIENTES)
                    .small()
                    .color(tema::tenue(ui)),
            );
            let r = self.herramientas.recientes.clone();
            muestras(ui, &mut r.into_iter(), &mut elegido);
        }
        let flecha = if self.prefs.ver_paleta {
            ic::CARET_DOWN
        } else {
            ic::CARET_RIGHT
        };
        if ui
            .add(
                egui::Button::new(
                    RichText::new(format!("{flecha} Paleta"))
                        .small()
                        .color(tema::tenue(ui)),
                )
                .frame(false),
            )
            .clicked()
        {
            self.prefs.ver_paleta = !self.prefs.ver_paleta;
        }
        if self.prefs.ver_paleta {
            muestras(
                ui,
                &mut PALETA.iter().map(|c| Color::from_u8(c[0], c[1], c[2], 255)),
                &mut elegido,
            );
        }
        if let Some(c) = elegido {
            self.herramientas.color = c;
        }
    }

    // ----- Pinceles ----------------------------------------------------------------

    fn textura_pincel(
        &mut self,
        ctx: &egui::Context,
        id: &str,
        ajustes: &BrushSettings,
    ) -> Option<egui::TextureHandle> {
        let f = huella(ajustes);
        if let Some((h, t)) = self.cache.pinceles.get(id)
            && *h == f
        {
            return Some(t.clone());
        }
        let (w, h) = (176u32, 40u32);
        let r = Resuelto::new(ajustes.clone(), &self.herramientas.biblioteca.recursos);
        let tinta = if self.prefs.tema == crate::preferencias::Tema::Claro {
            Color::rgb(0.1, 0.1, 0.12)
        } else {
            Color::rgb(0.9, 0.9, 0.92)
        };
        let rgba = inkora_brush::vista_previa(&r, w, h, tinta);
        let img = egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &rgba);
        let t = ctx.load_texture(format!("pincel-{id}"), img, egui::TextureOptions::LINEAR);
        self.cache.pinceles.insert(id.to_string(), (f, t.clone()));
        Some(t)
    }

    fn panel_pinceles(&mut self, ui: &mut egui::Ui) {
        let cats = self.herramientas.biblioteca.categorias();
        if !cats.contains(&self.categoria)
            && let Some(c) = cats.first()
        {
            self.categoria = c.clone();
        }
        ui.horizontal(|ui| {
            let ancho = (ui.available_width() - 64.0).max(80.0);
            egui::ComboBox::from_id_salt("categoria_pinceles")
                .selected_text(self.categoria.as_str())
                .width(ancho)
                .height(420.0)
                .show_ui(ui, |ui| {
                    for c in &cats {
                        let n = self
                            .herramientas
                            .biblioteca
                            .pinceles
                            .iter()
                            .filter(|p| p.categoria == *c)
                            .count();
                        if ui
                            .selectable_label(self.categoria == *c, format!("{c}  ·  {n}"))
                            .clicked()
                        {
                            self.categoria = c.clone();
                        }
                    }
                })
                .response
                .on_hover_text("Categoría de pinceles");
            if ui
                .button(ic::DOWNLOAD_SIMPLE)
                .on_hover_text("Importar pinceles: ABR (Photoshop), KPP y bundle (Krita), SUT (Clip Studio), GBR/GIH (GIMP) o una imagen como punta")
                .clicked()
            {
                self.pedir(Comando::ImportarPinceles);
            }
            if ui
                .button(ic::SLIDERS)
                .on_hover_text(Comando::EditorPincel.nombre())
                .clicked()
            {
                self.editor_pincel = !self.editor_pincel;
            }
        });
        ui.add_space(2.0);
        let ids: Vec<(String, String, bool)> = self
            .herramientas
            .biblioteca
            .pinceles
            .iter()
            .filter(|p| p.categoria == self.categoria)
            .map(|p| (p.id.clone(), p.nombre.clone(), p.de_usuario))
            .collect();
        let activo_p = self.herramientas.pincel.clone();
        let activo_b = self.herramientas.borrador.clone();
        let fila = MINIATURA + 6.0;
        let mut elegir = None;
        let mut borrar = None;
        let mut duplicar = None;
        let mut restablecer = None;
        egui::ScrollArea::vertical()
            .id_salt("lista_pinceles")
            .max_height(ui.available_height().max(120.0))
            .auto_shrink([false, false])
            .show_rows(ui, fila, ids.len(), |ui, rango| {
                for (id, nombre, usuario) in &ids[rango] {
                    let sel = *id == activo_p && self.herramientas.activa != Herramienta::Borrador
                        || *id == activo_b && self.herramientas.activa == Herramienta::Borrador;
                    let ajustes = self
                        .herramientas
                        .ajustes_de(id)
                        .cloned()
                        .unwrap_or_default();
                    let tex = self.textura_pincel(ui.ctx(), id, &ajustes);
                    let (r, resp) = ui.allocate_exact_size(
                        egui::vec2(ui.available_width(), fila - 2.0),
                        Sense::click(),
                    );
                    let p = ui.painter();
                    if sel {
                        p.rect_filled(r, 4.0, ui.visuals().selection.bg_fill);
                    } else if resp.hovered() {
                        p.rect_filled(r, 4.0, ui.visuals().widgets.hovered.weak_bg_fill);
                    }
                    if let Some(t) = tex {
                        let ri = egui::Rect::from_min_size(
                            r.min + egui::vec2(4.0, 2.0),
                            egui::vec2(r.width() * 0.52, r.height() - 4.0),
                        );
                        p.image(
                            t.id(),
                            ri,
                            egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                            Color32::WHITE,
                        );
                    }
                    let texto = if self.herramientas.modificado(id) {
                        format!("{nombre} *")
                    } else {
                        nombre.clone()
                    };
                    // Nombres largos: hasta dos líneas y «…» si aún no caben.
                    let x_texto = r.min.x + r.width() * 0.56;
                    let mut job = egui::text::LayoutJob::single_section(
                        texto,
                        egui::TextFormat::simple(
                            egui::FontId::proportional(12.5),
                            if sel {
                                ui.visuals().strong_text_color()
                            } else {
                                ui.visuals().text_color()
                            },
                        ),
                    );
                    job.wrap = egui::text::TextWrapping {
                        max_width: (r.max.x - x_texto - 12.0).max(20.0),
                        max_rows: 2,
                        break_anywhere: false,
                        overflow_character: Some('…'),
                    };
                    let galeria = p.layout_job(job);
                    let pos = egui::pos2(x_texto, r.center().y - galeria.size().y / 2.0);
                    p.galley(pos, galeria, Color32::WHITE);
                    if *usuario {
                        p.text(
                            r.right_top() + egui::vec2(-4.0, 3.0),
                            egui::Align2::RIGHT_TOP,
                            ic::STAR,
                            egui::FontId::proportional(10.0),
                            tema::tenue(ui),
                        );
                    }
                    if resp.clicked() {
                        elegir = Some(id.clone());
                    }
                    resp.context_menu(|ui| {
                        if ui
                            .button(format!("{} Guardar como pincel nuevo", ic::COPY))
                            .clicked()
                        {
                            duplicar = Some(id.clone());
                            ui.close();
                        }
                        if ui
                            .add_enabled(
                                self.herramientas.modificado(id),
                                egui::Button::new(format!(
                                    "{} Restablecer ajustes",
                                    ic::ARROW_COUNTER_CLOCKWISE
                                )),
                            )
                            .clicked()
                        {
                            restablecer = Some(id.clone());
                            ui.close();
                        }
                        if ui
                            .add_enabled(
                                *usuario,
                                egui::Button::new(format!("{} Eliminar", ic::TRASH)),
                            )
                            .clicked()
                        {
                            borrar = Some(id.clone());
                            ui.close();
                        }
                    });
                }
            });
        if let Some(id) = elegir {
            self.herramientas.elegir_pincel(&id);
        }
        if let Some(id) = restablecer {
            self.herramientas.restablecer(&id);
        }
        if let Some(id) = duplicar {
            self.guardar_pincel_como(&id, None);
        }
        if let Some(id) = borrar {
            self.borrar_pincel(&id);
        }
    }

    /// Crea un pincel del usuario con los ajustes actuales de `id`.
    fn guardar_pincel_como(&mut self, id: &str, nombre: Option<String>) {
        let h = &mut self.herramientas;
        let Some(base) = h.biblioteca.buscar(id).cloned() else {
            return;
        };
        let ajustes = h.ajustes_de(id).cloned().unwrap_or(base.ajustes.clone());
        let nombre = nombre.unwrap_or_else(|| format!("{} (copia)", base.nombre));
        let nuevo = Pincel {
            id: h.biblioteca.id_libre(&nombre),
            nombre,
            categoria: base.categoria.clone(),
            ajustes,
            de_usuario: true,
        };
        let dir = inkora_io::pinceles::carpeta_usuario();
        if let Err(e) = inkora_io::pinceles::guardar_pincel(&dir, &nuevo) {
            self.error(t::E_PINCELES, &e);
            return;
        }
        let nid = nuevo.id.clone();
        // El original vuelve a sus ajustes: los cambios pasan al pincel nuevo.
        h.restablecer(id);
        h.biblioteca.poner(nuevo);
        h.elegir_pincel(&nid);
        self.lienzo.avisar(t::AV_PINCEL_GUARDADO);
    }

    /// Sobrescribe un pincel del usuario con sus ajustes actuales.
    fn guardar_pincel(&mut self, id: &str) {
        let h = &mut self.herramientas;
        let (Some(p), Some(a)) = (h.biblioteca.buscar(id).cloned(), h.ajustes_de(id).cloned())
        else {
            return;
        };
        let p = Pincel { ajustes: a, ..p };
        let dir = inkora_io::pinceles::carpeta_usuario();
        if let Err(e) = inkora_io::pinceles::guardar_pincel(&dir, &p) {
            self.error(t::E_PINCELES, &e);
            return;
        }
        h.biblioteca.poner(p);
        h.restablecer(id);
        self.lienzo.avisar(t::AV_PINCEL_GUARDADO);
    }

    fn borrar_pincel(&mut self, id: &str) {
        let dir = inkora_io::pinceles::carpeta_usuario();
        if let Err(e) = inkora_io::pinceles::borrar_pincel(&dir, id) {
            self.error(t::E_PINCELES, &e);
            return;
        }
        let h = &mut self.herramientas;
        h.biblioteca.pinceles.retain(|p| p.id != id);
        h.cambios.remove(id);
        self.cache.pinceles.remove(id);
        if h.pincel == id {
            h.pincel = "pluma-g".into();
        }
        if h.borrador == id {
            h.borrador = "borrador".into();
        }
    }

    // ----- Editor de pinceles --------------------------------------------------------

    pub(crate) fn editor_pincel(&mut self, ctx: &egui::Context) {
        if !self.editor_pincel {
            return;
        }
        let h = if self.herramientas.activa.pinta() {
            self.herramientas.activa
        } else {
            Herramienta::Pincel
        };
        let Some(id) = self.herramientas.id_de(h).map(str::to_string) else {
            return;
        };
        let Some(p) = self.herramientas.biblioteca.buscar(&id).cloned() else {
            return;
        };
        let mut abierto = true;
        let mut guardar_como = false;
        let mut guardar = false;
        let mut restablecer = false;
        let mut puntas: Vec<(String, String)> = self
            .herramientas
            .biblioteca
            .recursos
            .puntas
            .iter()
            .map(|(k, v)| (k.clone(), v.nombre.clone()))
            .collect();
        puntas.sort_by_key(|a| a.1.to_lowercase());
        let mut texturas: Vec<(String, String)> = self
            .herramientas
            .biblioteca
            .recursos
            .texturas
            .iter()
            .map(|(k, v)| (k.clone(), v.nombre.clone()))
            .collect();
        texturas.sort_by(|a, b| a.1.cmp(&b.1));
        let nombre_id = egui::Id::unique("nombre_pincel_nuevo");
        let mut nombre_nuevo: String = ctx.data(|d| d.get_temp(nombre_id)).unwrap_or_default();
        let ajustes = self
            .herramientas
            .ajustes_de(&id)
            .cloned()
            .unwrap_or_default();
        let tex = self.textura_pincel(ctx, &id, &ajustes);
        egui::Window::new(format!("{}  {}", ic::SLIDERS, p.nombre))
            .id(egui::Id::unique("editor_pincel"))
            .open(&mut abierto)
            .default_pos(ctx.content_rect().right_top() + egui::vec2(-640.0, 80.0))
            .default_size([340.0, 560.0])
            .max_height(ctx.content_rect().height() - 120.0)
            .resizable(true)
            .show(ctx, |ui| {
                if let Some(t) = tex {
                    let (r, _) = ui.allocate_exact_size(
                        egui::vec2(ui.available_width(), 64.0),
                        Sense::hover(),
                    );
                    ui.painter()
                        .rect_filled(r, 4.0, ui.visuals().extreme_bg_color);
                    ui.painter().image(
                        t.id(),
                        r.shrink(4.0),
                        egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                        Color32::WHITE,
                    );
                }
                let Some(a) = self.herramientas.ajustes_mut(h) else {
                    return;
                };
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        seccion(ui, "General", true, |ui| {
                            fila(ui, "Tipo", |ui| {
                                ui.selectable_value(&mut a.modo, ModoPincel::Pintar, "Pintar");
                                ui.selectable_value(&mut a.modo, ModoPincel::Borrar, "Borrar");
                                ui.selectable_value(
                                    &mut a.modo,
                                    ModoPincel::Difuminar,
                                    "Difuminar",
                                );
                            });
                            fila(ui, t::P_TAMANO, |ui| {
                                ui.add(
                                    egui::Slider::new(
                                        &mut a.size,
                                        BrushSettings::SIZE_MIN..=BrushSettings::SIZE_MAX,
                                    )
                                    .logarithmic(true)
                                    .max_decimals(1)
                                    .suffix(" px"),
                                );
                            });
                            fila(ui, t::P_OPACIDAD, |ui| {
                                porcentaje(ui, &mut a.opacity);
                            });
                            fila(ui, t::P_FLUJO, |ui| {
                                porcentaje(ui, &mut a.flow);
                            });
                            fila(ui, t::P_DUREZA, |ui| {
                                porcentaje(ui, &mut a.hardness);
                            });
                            fila(ui, t::P_ESPACIADO, |ui| {
                                let mut e = a.spacing * 100.0;
                                if ui
                                    .add(
                                        egui::Slider::new(&mut e, 1.0..=300.0)
                                            .logarithmic(true)
                                            .max_decimals(0)
                                            .suffix(" %"),
                                    )
                                    .changed()
                                {
                                    a.spacing = e / 100.0;
                                }
                            });
                            fila(ui, "", |ui| {
                                ui.checkbox(&mut a.antialias, "Bordes suaves (antialias)");
                            });
                        });
                        seccion(ui, "Estabilización", true, |ui| {
                            fila(ui, "Tipo", |ui| {
                                egui::ComboBox::from_id_salt("estab_modo")
                                    .selected_text(nombre_estabilizador(a.estabilizador))
                                    .show_ui(ui, |ui| {
                                        for m in [
                                            ModoEstabilizador::Suavizado,
                                            ModoEstabilizador::Cuerda,
                                            ModoEstabilizador::Promedio,
                                        ] {
                                            ui.selectable_value(
                                                &mut a.estabilizador,
                                                m,
                                                nombre_estabilizador(m),
                                            )
                                            .on_hover_text(ayuda_estabilizador(m));
                                        }
                                    });
                            });
                            fila(ui, t::P_SUAVIZADO, |ui| {
                                porcentaje(ui, &mut a.smoothing);
                            });
                            fila(ui, "", |ui| {
                                ui.checkbox(&mut a.estab_velocidad, "Ajustar por velocidad")
                                    .on_hover_text(
                                        "Los trazos rápidos se estabilizan menos y no se quedan atrás; los lentos salen limpios.",
                                    );
                            });
                            fila(ui, "Corrección posterior", |ui| {
                                porcentaje(ui, &mut a.correccion).on_hover_text(
                                    "Al soltar, el trazo se rehace suavizando todo su recorrido.",
                                );
                            });
                            fila(ui, "Salida afilada", |ui| {
                                ui.add(
                                    egui::Slider::new(&mut a.salida, 0.0..=400.0)
                                        .max_decimals(0)
                                        .suffix(" px"),
                                );
                            });
                        });
                        seccion(ui, "Punta", true, |ui| {
                            fila(ui, "Forma", |ui| {
                                let actual = puntas
                                    .iter()
                                    .find(|(k, _)| *k == a.punta)
                                    .map_or("Redonda".to_string(), |(_, n)| n.clone());
                                egui::ComboBox::from_id_salt("punta")
                                    .selected_text(actual)
                                    .height(360.0)
                                    .show_ui(ui, |ui| {
                                        ui.selectable_value(&mut a.punta, String::new(), "Redonda");
                                        for (k, n) in &puntas {
                                            ui.selectable_value(
                                                &mut a.punta,
                                                k.clone(),
                                                n.as_str(),
                                            );
                                        }
                                    });
                            });
                            fila(ui, "Redondez", |ui| {
                                porcentaje(ui, &mut a.redondez);
                            });
                            fila(ui, "Ángulo", |ui| {
                                ui.add(
                                    egui::Slider::new(&mut a.angulo, -180.0..=180.0)
                                        .max_decimals(0)
                                        .suffix("°"),
                                );
                            });
                            fila(ui, "Orientación", |ui| {
                                egui::ComboBox::from_id_salt("ang_modo")
                                    .selected_text(nombre_angulo(a.angulo_modo))
                                    .show_ui(ui, |ui| {
                                        for m in [
                                            ModoAngulo::Fijo,
                                            ModoAngulo::Direccion,
                                            ModoAngulo::Inclinacion,
                                            ModoAngulo::GiroLapiz,
                                            ModoAngulo::Aleatorio,
                                        ] {
                                            ui.selectable_value(
                                                &mut a.angulo_modo,
                                                m,
                                                nombre_angulo(m),
                                            );
                                        }
                                    });
                            });
                        });
                        seccion(ui, "Presión y velocidad", true, |ui| {
                            fila(ui, "Con presión", |ui| {
                                ui.toggle_value(&mut a.size_pressure, "tamaño");
                                ui.toggle_value(&mut a.opacity_pressure, "opacidad");
                                ui.toggle_value(&mut a.flow_pressure, "flujo");
                                ui.toggle_value(&mut a.hardness_pressure, "dureza");
                            });
                            if a.size_pressure {
                                fila(ui, t::P_TAMANO_MIN, |ui| {
                                    porcentaje(ui, &mut a.min_size);
                                });
                            }
                            fila(ui, "Grosor según velocidad", |ui| {
                                let mut v = a.velocidad_tamano * 100.0;
                                if ui
                                    .add(egui::Slider::new(&mut v, -100.0..=100.0).max_decimals(0))
                                    .changed()
                                {
                                    a.velocidad_tamano = v / 100.0;
                                }
                            });
                            fila(ui, "Entrada afilada", |ui| {
                                ui.add(
                                    egui::Slider::new(&mut a.entrada, 0.0..=400.0)
                                        .max_decimals(0)
                                        .suffix(" px"),
                                );
                            });
                        });
                        seccion(ui, "Dispersión", false, |ui| {
                            fila(ui, "Variar tamaño", |ui| {
                                porcentaje(ui, &mut a.jitter_tamano);
                            });
                            fila(ui, "Variar ángulo", |ui| {
                                porcentaje(ui, &mut a.jitter_angulo);
                            });
                            fila(ui, "Variar opacidad", |ui| {
                                porcentaje(ui, &mut a.jitter_opacidad);
                            });
                            fila(ui, "Dispersión", |ui| {
                                ui.add(
                                    egui::Slider::new(&mut a.dispersion, 0.0..=5.0).max_decimals(2),
                                );
                            });
                            fila(ui, "Cantidad", |ui| {
                                ui.add(egui::Slider::new(&mut a.cantidad, 1..=16));
                            });
                        });
                        seccion(ui, "Variación de color", false, |ui| {
                            fila(ui, "Tono", |ui| {
                                porcentaje(ui, &mut a.jitter_tono);
                            });
                            fila(ui, "Saturación", |ui| {
                                porcentaje(ui, &mut a.jitter_saturacion);
                            });
                            fila(ui, "Brillo", |ui| {
                                porcentaje(ui, &mut a.jitter_valor);
                            });
                        });
                        seccion(ui, "Textura del papel", false, |ui| {
                            fila(ui, "Textura", |ui| {
                                let actual = texturas
                                    .iter()
                                    .find(|(k, _)| *k == a.textura)
                                    .map_or("Ninguna".to_string(), |(_, n)| n.clone());
                                egui::ComboBox::from_id_salt("textura")
                                    .selected_text(actual)
                                    .show_ui(ui, |ui| {
                                        ui.selectable_value(
                                            &mut a.textura,
                                            String::new(),
                                            "Ninguna",
                                        );
                                        for (k, n) in &texturas {
                                            ui.selectable_value(
                                                &mut a.textura,
                                                k.clone(),
                                                n.as_str(),
                                            );
                                        }
                                    });
                            });
                            if !a.textura.is_empty() {
                                fila(ui, "Intensidad", |ui| {
                                    porcentaje(ui, &mut a.textura_fuerza);
                                });
                                fila(ui, "Escala", |ui| {
                                    ui.add(
                                        egui::Slider::new(&mut a.textura_escala, 0.1..=8.0)
                                            .logarithmic(true)
                                            .max_decimals(2),
                                    );
                                });
                                fila(ui, "Modo", |ui| {
                                    ui.selectable_value(
                                        &mut a.textura_modo,
                                        ModoTextura::Multiplicar,
                                        "Multiplicar",
                                    );
                                    ui.selectable_value(
                                        &mut a.textura_modo,
                                        ModoTextura::Restar,
                                        "Restar",
                                    );
                                    ui.selectable_value(
                                        &mut a.textura_modo,
                                        ModoTextura::Umbral,
                                        "Trama",
                                    )
                                    .on_hover_text(
                                        "Como una trama de imprenta: la fuerza es la densidad y un pincel suave hace degradados de puntos.",
                                    );
                                });
                                fila(ui, "", |ui| {
                                    ui.checkbox(&mut a.textura_invertir, "Invertir");
                                });
                            }
                        });
                        seccion(ui, "Mezcla y pintura", false, |ui| {
                            fila(ui, "", |ui| {
                                ui.checkbox(&mut a.acumular, "Acumular (las pasadas se suman)");
                            });
                            fila(ui, "Mezclar con el lienzo", |ui| {
                                porcentaje(ui, &mut a.mezcla);
                            });
                            if a.modo == ModoPincel::Difuminar {
                                fila(ui, "Largo del difuminado", |ui| {
                                    porcentaje(ui, &mut a.largo_difuminado);
                                });
                            }
                            fila(ui, "Bordes húmedos", |ui| {
                                porcentaje(ui, &mut a.bordes_humedos);
                            });
                            fila(ui, "Carga (se gasta)", |ui| {
                                porcentaje(ui, &mut a.agotamiento).on_hover_text(
                                    "La pintura se acaba a lo largo del trazo y el final sale seco",
                                );
                            });
                            fila(ui, "Borde irregular", |ui| {
                                porcentaje(ui, &mut a.rugosidad).on_hover_text(
                                    "El grosor ondula a lo largo del trazo, como tinta en papel con fibra",
                                );
                            });
                            fila(ui, "Modo de fusión", |ui| {
                                let mut m = BlendMode::de_clave(&a.fusion);
                                if combo_fusion(ui, "fusion_pincel", &mut m, false) {
                                    a.fusion = m.clave().to_string();
                                }
                            });
                        });
                    });
                ui.separator();
                ui.horizontal(|ui| {
                    if ui
                        .add_enabled(
                            self.herramientas.modificado(&id),
                            egui::Button::new(format!(
                                "{} Restablecer",
                                ic::ARROW_COUNTER_CLOCKWISE
                            )),
                        )
                        .clicked()
                    {
                        restablecer = true;
                    }
                    if p.de_usuario
                        && ui
                            .add_enabled(
                                self.herramientas.modificado(&id),
                                egui::Button::new(format!("{} Guardar", ic::FLOPPY_DISK)),
                            )
                            .clicked()
                    {
                        guardar = true;
                    }
                });
                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut nombre_nuevo)
                            .hint_text("Nombre del pincel nuevo")
                            .desired_width(180.0),
                    );
                    if ui
                        .add_enabled(
                            !nombre_nuevo.trim().is_empty(),
                            egui::Button::new(format!("{} Guardar como nuevo", ic::PLUS)),
                        )
                        .clicked()
                    {
                        guardar_como = true;
                    }
                });
            });
        if restablecer {
            self.herramientas.restablecer(&id);
        }
        if guardar {
            self.guardar_pincel(&id);
        }
        if guardar_como {
            self.guardar_pincel_como(&id, Some(nombre_nuevo.trim().to_string()));
            nombre_nuevo.clear();
        }
        ctx.data_mut(|d| d.insert_temp(nombre_id, nombre_nuevo));
        if !abierto {
            self.editor_pincel = false;
        }
    }

    // ----- Capas --------------------------------------------------------------------

    fn miniatura(&mut self, ctx: &egui::Context, i: usize) -> egui::TextureHandle {
        let l = &self.lienzo.doc.layers[i];
        let id = l.id;
        let firma = self.lienzo.firma(i)
            ^ (self.lienzo.doc.width as u64) << 40
            ^ (self.lienzo.doc.height as u64) << 20;
        if let Some((f, t)) = self.cache.miniaturas.get(&id)
            && *f == firma
        {
            return t.clone();
        }
        let (w, h, rgba) = self.lienzo.miniatura(i, 64);
        let img = egui::ColorImage::from_rgba_unmultiplied([w, h], &rgba);
        let t = ctx.load_texture(format!("capa-{}", id.0), img, egui::TextureOptions::LINEAR);
        self.cache.miniaturas.insert(id, (firma, t.clone()));
        t
    }

    fn panel_capas(&mut self, ui: &mut egui::Ui) {
        let i = self.lienzo.doc.active;
        let capa = &self.lienzo.doc.layers[i];
        let mut props = LayerProps::of(capa);
        let antes = props.clone();
        let carpeta = capa.is_group();

        // Modo de fusión y opacidad de la capa activa: vista previa en vivo y
        // un solo paso de historial al soltar.
        ui.horizontal(|ui| {
            if combo_fusion(ui, "fusion_capa", &mut props.blend, carpeta) {
                self.lienzo.props_en_vivo(i, &props);
                self.lienzo.registrar_props(i, antes.clone());
            }
        });
        ui.horizontal(|ui| {
            ui.label(t::CAPA_OPACIDAD);
            let r = porcentaje(ui, &mut props.opacity);
            if r.changed() {
                if self.props_pendientes.is_none() {
                    self.props_pendientes = Some((i, antes.clone()));
                }
                self.lienzo.props_en_vivo(i, &props);
            }
            if !r.dragged()
                && !r.has_focus()
                && let Some((j, a)) = self.props_pendientes.take()
            {
                self.lienzo.registrar_props(j, a);
            }
        });
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            for (c, valor) in [
                (Comando::CapaBloqueoAlfa, props.lock_alpha),
                (Comando::CapaRecorte, props.clip),
                (Comando::CapaBloquear, props.locked),
                (Comando::CapaReferencia, props.reference),
            ] {
                let icono = match c {
                    Comando::CapaBloqueoAlfa => ic::GRID_FOUR,
                    _ => c.icono(),
                };
                if boton_icono(ui, icono, valor, 26.0)
                    .on_hover_text(format!("{} {}", c.nombre(), self.atajos.texto(c)))
                    .clicked()
                {
                    self.ejecutar(c);
                }
            }
        });
        ui.separator();

        // Lista de capas, de arriba abajo.
        let n = self.lienzo.doc.layers.len();
        let mut activar = None;
        let mut visibilidad = None;
        let mut plegar = None;
        let mut soltar: Option<(usize, usize, Soltar)> = None;
        let mut renombrar_fin = None;
        let mut menu: Option<(usize, Comando)> = None;
        // Los botones se ejecutan al final: borrar o crear capas a mitad del
        // dibujo dejaría la lista recorriendo índices que ya no existen.
        let mut boton = None;
        egui::Panel::bottom("botones_capas").show(ui, |ui| {
            ui.add_space(3.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                for c in [
                    Comando::CapaNueva,
                    Comando::CapaCarpeta,
                    Comando::CapaDuplicar,
                    Comando::CapaFusionarAbajo,
                    Comando::CapaSubir,
                    Comando::CapaBajar,
                    Comando::CapaPropiedades,
                    Comando::CapaBorrar,
                ] {
                    let r = ui.add_enabled(
                        self.habilitado(c),
                        egui::Button::new(RichText::new(c.icono()).size(15.0))
                            .min_size(egui::vec2(28.0, 26.0)),
                    );
                    let atajo = self.atajos.texto(c);
                    if r.on_hover_text(if atajo.is_empty() {
                        c.nombre().to_string()
                    } else {
                        format!("{} ({atajo})", c.nombre())
                    })
                    .clicked()
                    {
                        boton = Some(c);
                    }
                }
            });
        });
        egui::ScrollArea::vertical()
            .id_salt("capas")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let ancho = ui.available_width();
                for i in (0..n).rev() {
                    if self.lienzo.doc.hidden_in_panel(i) {
                        continue;
                    }
                    let tex = self.miniatura(ui.ctx(), i);
                    let doc = &self.lienzo.doc;
                    let l = &doc.layers[i];
                    let prof = doc.depth(i) as f32;
                    let activa = i == doc.active;
                    let fila_h = MINIATURA + 8.0;
                    let (r, resp) =
                        ui.allocate_exact_size(egui::vec2(ancho, fila_h), Sense::click_and_drag());
                    let p = ui.painter_at(r);
                    let vis = ui.visuals();
                    if activa {
                        p.rect_filled(r, 4.0, vis.selection.bg_fill);
                    } else if resp.hovered() {
                        p.rect_filled(r, 4.0, vis.widgets.hovered.weak_bg_fill);
                    }
                    if l.label > 0 {
                        let e = egui::Rect::from_min_size(r.min, egui::vec2(4.0, r.height()));
                        p.rect_filled(e, 2.0, ETIQUETAS[l.label as usize % ETIQUETAS.len()]);
                    }
                    let mut x = r.min.x + 6.0;
                    // Ojo.
                    let ojo = egui::Rect::from_min_size(
                        egui::pos2(x, r.center().y - 11.0),
                        egui::vec2(22.0, 22.0),
                    );
                    let ojo_r =
                        ui.interact(ojo, ui.scope_id().with(("ojo", l.id.0)), Sense::click());
                    p.text(
                        ojo.center(),
                        egui::Align2::CENTER_CENTER,
                        if l.visible { ic::EYE } else { ic::EYE_SLASH },
                        egui::FontId::proportional(15.0),
                        if l.visible {
                            vis.text_color()
                        } else {
                            tema::tenue(ui)
                        },
                    );
                    if ojo_r.clicked() {
                        visibilidad = Some((i, !l.visible));
                    }
                    x += 26.0 + prof * 14.0;
                    if l.clip {
                        p.text(
                            egui::pos2(x + 2.0, r.center().y),
                            egui::Align2::LEFT_CENTER,
                            ic::ARROW_ELBOW_DOWN_RIGHT,
                            egui::FontId::proportional(13.0),
                            tema::ACENTO,
                        );
                        x += 16.0;
                    }
                    if let LayerKind::Group { abierta } = l.kind {
                        let caret = egui::Rect::from_min_size(
                            egui::pos2(x, r.center().y - 10.0),
                            egui::vec2(16.0, 20.0),
                        );
                        let cr = ui.interact(
                            caret,
                            ui.scope_id().with(("caret", l.id.0)),
                            Sense::click(),
                        );
                        p.text(
                            caret.center(),
                            egui::Align2::CENTER_CENTER,
                            if abierta {
                                ic::CARET_DOWN
                            } else {
                                ic::CARET_RIGHT
                            },
                            egui::FontId::proportional(13.0),
                            vis.text_color(),
                        );
                        if cr.clicked() {
                            plegar = Some(i);
                        }
                        x += 18.0;
                    }
                    // Miniatura sobre cuadros.
                    let mini = egui::Rect::from_min_size(
                        egui::pos2(x, r.min.y + 4.0),
                        egui::vec2(MINIATURA, MINIATURA),
                    );
                    let [tw, th] = tex.resolution();
                    let k = (MINIATURA / tw.max(th) as f32).min(MINIATURA);
                    let img = egui::Rect::from_center_size(
                        mini.center(),
                        egui::vec2(tw as f32 * k, th as f32 * k),
                    );
                    cuadricula(&p, img, 5.0);
                    p.image(
                        tex.id(),
                        img,
                        egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                        Color32::WHITE,
                    );
                    p.rect_stroke(
                        img,
                        0.0,
                        (1.0, Color32::from_gray(90)),
                        egui::StrokeKind::Outside,
                    );
                    if l.texto.is_some() {
                        // Capa de texto: una «T» en una placa, como en Photoshop.
                        let placa = egui::Rect::from_min_size(
                            mini.right_bottom() - egui::vec2(17.0, 17.0),
                            egui::vec2(16.0, 16.0),
                        );
                        p.rect_filled(placa, 3.0, Color32::from_rgb(70, 72, 90));
                        p.text(
                            placa.center(),
                            egui::Align2::CENTER_CENTER,
                            ic::TEXT_T,
                            egui::FontId::proportional(12.0),
                            Color32::WHITE,
                        );
                    }
                    if l.is_group() {
                        p.text(
                            mini.right_bottom() + egui::vec2(-2.0, -2.0),
                            egui::Align2::RIGHT_BOTTOM,
                            ic::FOLDER,
                            egui::FontId::proportional(14.0),
                            tema::ACENTO,
                        );
                    }
                    x += MINIATURA + 8.0;
                    // Nombre y detalles.
                    let texto_r = egui::Rect::from_min_max(
                        egui::pos2(x, r.min.y + 2.0),
                        egui::pos2(r.max.x - 4.0, r.max.y - 2.0),
                    );
                    let renombrando = self.renombrando.as_ref().is_some_and(|(j, _)| *j == i);
                    if renombrando {
                        if let Some((_, nombre)) = self.renombrando.as_mut() {
                            let mut hijo = ui.new_child(
                                egui::UiBuilder::new()
                                    .max_rect(texto_r.shrink2(egui::vec2(0.0, 8.0))),
                            );
                            let te = hijo.add(
                                egui::TextEdit::singleline(nombre).desired_width(texto_r.width()),
                            );
                            if !te.has_focus() && !te.lost_focus() {
                                te.request_focus();
                            }
                            if te.lost_focus() {
                                let ok = !hijo.input(|inp| inp.key_pressed(egui::Key::Escape));
                                renombrar_fin = Some(ok);
                            }
                        }
                    } else {
                        p.text(
                            egui::pos2(texto_r.min.x, r.center().y - 7.0),
                            egui::Align2::LEFT_CENTER,
                            &l.name,
                            egui::FontId::proportional(13.0),
                            if doc.effectively_visible(i) {
                                vis.strong_text_color()
                            } else {
                                tema::tenue(ui)
                            },
                        );
                        let mut det = Vec::new();
                        if l.blend != BlendMode::Normal
                            && !(l.is_group() && l.blend == BlendMode::PassThrough)
                        {
                            det.push(l.blend.nombre().to_string());
                        }
                        if l.opacity < 0.999 {
                            det.push(format!("{:.0} %", l.opacity * 100.0));
                        }
                        let mut iconos = String::new();
                        if l.locked {
                            iconos.push_str(ic::LOCK);
                        }
                        if l.lock_alpha {
                            iconos.push_str(ic::GRID_FOUR);
                        }
                        if l.reference {
                            iconos.push_str(ic::PUSH_PIN);
                        }
                        if !iconos.is_empty() {
                            det.push(iconos);
                        }
                        if !det.is_empty() {
                            p.text(
                                egui::pos2(texto_r.min.x, r.center().y + 9.0),
                                egui::Align2::LEFT_CENTER,
                                det.join(" · "),
                                egui::FontId::proportional(11.0),
                                tema::tenue(ui),
                            );
                        }
                    }
                    if resp.clicked() && !ojo_r.hovered() {
                        activar = Some(i);
                    }
                    if resp.double_clicked() && !renombrando {
                        self.renombrando = Some((i, l.name.clone()));
                    }
                    // Arrastrar y soltar.
                    if resp.drag_started() {
                        egui::DragAndDrop::set_payload(ui.ctx(), i);
                    }
                    if let Some(desde) = egui::DragAndDrop::payload::<usize>(ui.ctx()).map(|p| *p)
                        && let Some(pos) = ui.ctx().pointer_hover_pos()
                        && r.contains(pos)
                        && desde != i
                    {
                        let f = (pos.y - r.min.y) / r.height();
                        let donde = if l.is_group() && (0.3..0.7).contains(&f) {
                            Soltar::Dentro
                        } else if f < 0.5 {
                            Soltar::Encima
                        } else {
                            Soltar::Debajo
                        };
                        let c = tema::ACENTO;
                        match donde {
                            Soltar::Dentro => p.rect_stroke(
                                r.shrink(1.0),
                                4.0,
                                (2.0, c),
                                egui::StrokeKind::Inside,
                            ),
                            Soltar::Encima => {
                                p.line_segment([r.left_top(), r.right_top()], (3.0, c))
                            }
                            Soltar::Debajo => {
                                p.line_segment([r.left_bottom(), r.right_bottom()], (3.0, c))
                            }
                        };
                        if ui.input(|inp| inp.pointer.any_released()) {
                            soltar = Some((desde, i, donde));
                            egui::DragAndDrop::clear_payload(ui.ctx());
                        }
                    }
                    // Clic derecho: la capa queda activa, como en Photoshop.
                    if resp.secondary_clicked() {
                        activar = Some(i);
                    }
                    resp.context_menu(|ui| {
                        for c in [
                            Comando::CapaDuplicar,
                            Comando::CapaFusionarAbajo,
                            Comando::CapaAgrupar,
                            Comando::SelDeCapa,
                            Comando::RasterizarTexto,
                            Comando::CapaPropiedades,
                            Comando::CapaBorrar,
                        ] {
                            if c == Comando::RasterizarTexto
                                && self
                                    .lienzo
                                    .doc
                                    .layers
                                    .get(i)
                                    .is_none_or(|l| l.texto.is_none())
                            {
                                continue;
                            }
                            if ui
                                .button(format!("{}  {}", c.icono(), c.nombre()))
                                .clicked()
                            {
                                menu = Some((i, c));
                                ui.close();
                            }
                        }
                        if ui
                            .button(format!("{}  Cambiar nombre", ic::TEXT_T))
                            .clicked()
                        {
                            self.renombrando = Some((i, self.lienzo.doc.layers[i].name.clone()));
                            ui.close();
                        }
                    });
                }
            });
        if ui.input(|inp| inp.pointer.any_released()) {
            egui::DragAndDrop::clear_payload(ui.ctx());
        }
        if let Some(ok) = renombrar_fin
            && let Some((j, nombre)) = self.renombrando.take()
        {
            let nombre = nombre.trim().to_string();
            if ok && !nombre.is_empty() && j < self.lienzo.doc.layers.len() {
                self.lienzo.cambiar_props(j, |p| p.name = nombre);
            }
        }
        if let Some(i) = activar {
            self.lienzo.activar_capa(i);
        }
        if let Some((i, v)) = visibilidad {
            self.lienzo.cambiar_props(i, |p| p.visible = v);
        }
        if let Some(i) = plegar {
            self.lienzo.alternar_carpeta(i);
        }
        if let Some((desde, sobre, donde)) = soltar {
            self.lienzo.soltar_capa(desde, sobre, donde);
        }
        if let Some((i, c)) = menu {
            self.lienzo.activar_capa(i);
            self.ejecutar(c);
        }
        if let Some(c) = boton {
            self.ejecutar(c);
        }
    }

    // ----- Historial ------------------------------------------------------------------

    fn panel_historial(&mut self, ui: &mut egui::Ui) {
        let (hechos, deshechos) = self.lienzo.historial.names();
        if hechos.is_empty() && deshechos.is_empty() {
            ui.weak(t::HIS_VACIO);
            ui.allocate_space(ui.available_size());
            return;
        }
        let hechos: Vec<String> = hechos.iter().map(|s| s.to_string()).collect();
        let deshechos: Vec<String> = deshechos.iter().map(|s| s.to_string()).collect();
        let mut deshacer = 0;
        let mut rehacer = 0;
        egui::ScrollArea::vertical()
            .id_salt("historial")
            // Ocupa todo el panel: si se encoge al contenido, el panel
            // también lo hace y apenas se ven dos o tres pasos.
            .auto_shrink([false, false])
            .stick_to_bottom(true)
            .show(ui, |ui| {
                let n = hechos.len();
                for (k, nombre) in hechos.iter().enumerate() {
                    let ultimo = k + 1 == n;
                    if ui
                        .add(
                            egui::Button::selectable(ultimo, format!("{}  {nombre}", ic::CHECK))
                                .min_size(egui::vec2(ui.available_width(), 0.0)),
                        )
                        .clicked()
                    {
                        deshacer = n - 1 - k;
                    }
                }
                for (k, nombre) in deshechos.iter().enumerate() {
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new(format!("{}  {nombre}", ic::ARROW_CLOCKWISE))
                                    .color(tema::tenue(ui)),
                            )
                            .frame(false),
                        )
                        .clicked()
                    {
                        rehacer = k + 1;
                    }
                }
            });
        for _ in 0..deshacer {
            self.lienzo.deshacer();
        }
        for _ in 0..rehacer {
            self.lienzo.rehacer();
        }
    }

    // ----- Referencias ---------------------------------------------------------------

    pub(crate) fn ventana_referencias(&mut self, ctx: &egui::Context) {
        if !self.ver_referencias {
            return;
        }
        let mut abierto = true;
        let id_sel = egui::Id::unique("ref_sel");
        let mut sel: usize = ctx.data(|d| d.get_temp(id_sel)).unwrap_or(0);
        let refs = self.lienzo.doc.references.clone();
        if sel >= refs.len() {
            sel = refs.len().saturating_sub(1);
        }
        let mut quitar = None;
        let mut color = None;
        egui::Window::new(format!("{}  Referencias", ic::IMAGES))
            .id(egui::Id::unique("ventana_referencias"))
            .open(&mut abierto)
            .default_size([340.0, 380.0])
            // Junto al panel de capas, sin tapar el color ni los pinceles.
            .default_pos(ctx.content_rect().right_top() + egui::vec2(-self.prefs.ancho_panel - 360.0, 90.0))
            .resizable(true)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if ui.button(format!("{} Añadir…", ic::PLUS)).clicked() {
                        self.pedir(Comando::ImportarReferencia);
                    }
                    if ui.button(format!("{} Pegar", ic::CLIPBOARD)).on_hover_text(self.atajos.texto(Comando::PegarReferencia)).clicked() {
                        self.ejecutar(Comando::PegarReferencia);
                    }
                    if ui.add_enabled(!refs.is_empty(), egui::Button::new(ic::TRASH)).on_hover_text("Quitar del documento").clicked() {
                        quitar = Some(sel);
                    }
                });
                if refs.is_empty() {
                    ui.add_space(20.0);
                    ui.vertical_centered(|ui| {
                        ui.label(RichText::new(ic::IMAGE_SQUARE).size(40.0).color(tema::tenue(ui)));
                        ui.weak("Añade imágenes para tenerlas a la vista mientras dibujas.\nSe guardan dentro del .ink.\nTambién puedes arrastrarlas con Alt sobre la ventana.");
                    });
                    return;
                }
                if refs.len() == 1 {
                    ui.weak(&refs[0].name);
                } else {
                    ui.horizontal_wrapped(|ui| {
                        for (k, r) in refs.iter().enumerate() {
                            if ui.selectable_label(k == sel, &r.name).clicked() {
                                sel = k;
                            }
                        }
                    });
                }
                let r = &refs[sel];
                let clave = std::sync::Arc::as_ptr(&r.rgba) as usize;
                let tex = self.cache.referencias.entry(clave).or_insert_with(|| {
                    let img = egui::ColorImage::from_rgba_unmultiplied([r.width as usize, r.height as usize], &r.rgba);
                    ctx.load_texture(format!("ref-{clave}"), img, egui::TextureOptions::LINEAR)
                });
                let disp = ui.available_size();
                let k = (disp.x / r.width as f32).min(disp.y / r.height as f32).max(0.01);
                let (area, resp) = ui.allocate_exact_size(egui::vec2(r.width as f32 * k, r.height as f32 * k), Sense::click_and_drag());
                ui.painter().image(tex.id(), area, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), Color32::WHITE);
                let resp = resp.on_hover_text("Clic: tomar el color");
                if resp.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
                }
                if (resp.clicked() || resp.dragged())
                    && let Some(pos) = resp.interact_pointer_pos()
                {
                    let x = (((pos.x - area.min.x) / k) as u32).min(r.width - 1);
                    let y = (((pos.y - area.min.y) / k) as u32).min(r.height - 1);
                    let o = ((y * r.width + x) * 4) as usize;
                    if r.rgba[o + 3] > 0 {
                        color = Some(Color::from_u8(r.rgba[o], r.rgba[o + 1], r.rgba[o + 2], 255));
                    }
                }
            });
        if let Some(c) = color {
            self.herramientas.color = c;
        }
        if let Some(k) = quitar {
            self.lienzo.quitar_referencia(k);
            sel = sel.saturating_sub(1);
        }
        ctx.data_mut(|d| d.insert_temp(id_sel, sel));
        if !abierto {
            self.ver_referencias = false;
        }
    }
}

/// Cabecera plegable de una sección: devuelve si está desplegada.
pub(crate) fn desplegable(ui: &mut egui::Ui, abierto: &mut bool, icono: &str, texto: &str) -> bool {
    let flecha = if *abierto {
        ic::CARET_DOWN
    } else {
        ic::CARET_RIGHT
    };
    let r = ui.add(
        egui::Button::new(RichText::new(format!("{flecha}  {icono}  {texto}")).strong())
            .frame(false),
    );
    if r.on_hover_text(if *abierto { "Plegar" } else { "Desplegar" })
        .clicked()
    {
        *abierto = !*abierto;
    }
    ui.add_space(2.0);
    *abierto
}

fn titulo(ui: &mut egui::Ui, icono: &str, texto: &str) {
    ui.label(RichText::new(format!("{icono}  {texto}")).strong());
    ui.add_space(2.0);
}

fn seccion(ui: &mut egui::Ui, titulo: &str, abierta: bool, f: impl FnOnce(&mut egui::Ui)) {
    egui::CollapsingHeader::new(RichText::new(titulo).strong())
        .default_open(abierta)
        .show(ui, |ui| {
            egui::Grid::new(titulo)
                .num_columns(2)
                .spacing([10.0, 6.0])
                .show(ui, f);
        });
}

fn fila(ui: &mut egui::Ui, texto: &str, f: impl FnOnce(&mut egui::Ui)) {
    ui.label(texto);
    ui.horizontal(f);
    ui.end_row();
}

fn nombre_estabilizador(m: ModoEstabilizador) -> &'static str {
    match m {
        ModoEstabilizador::Suavizado => "Suavizado",
        ModoEstabilizador::Cuerda => "Cuerda (lazy)",
        ModoEstabilizador::Promedio => "Promedio ponderado",
    }
}

fn ayuda_estabilizador(m: ModoEstabilizador) -> &'static str {
    match m {
        ModoEstabilizador::Suavizado => {
            "El trazo persigue al lápiz con algo de retraso, como en Clip Studio."
        }
        ModoEstabilizador::Cuerda => {
            "El trazo solo avanza cuando el lápiz tira de él, como una cuerda: curvas largas muy limpias."
        }
        ModoEstabilizador::Promedio => {
            "Media de las últimas muestras, como en Krita: quita el temblor sin cambiar el carácter del trazo."
        }
    }
}

fn nombre_angulo(m: ModoAngulo) -> &'static str {
    match m {
        ModoAngulo::Fijo => "Fijo",
        ModoAngulo::Direccion => "Sigue el trazo",
        ModoAngulo::Inclinacion => "Inclinación del lápiz",
        ModoAngulo::GiroLapiz => "Giro del lápiz",
        ModoAngulo::Aleatorio => "Aleatorio",
    }
}
