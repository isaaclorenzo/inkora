//! Interfaz profesional: menús, caja de herramientas, barra de propiedades,
//! paneles de color y capas, lienzo y barra de estado.

use egui::{Color32, RichText};
use inkora_brush::BrushSettings;
use inkora_core::{Color, LayerProps};

use crate::app::{Activa, Captura, Gesto};
use crate::archivo::Accion;
use crate::herramientas::Herramienta;
use crate::lienzo::PintarLienzo;
use crate::{sistema, tema, textos as t};

fn a_color32(c: Color) -> Color32 {
    let c = c.to_u8();
    Color32::from_rgb(c[0], c[1], c[2])
}

fn de_color32(c: Color32) -> Color {
    Color::from_u8(c.r(), c.g(), c.b(), 255)
}

/// Preajustes del diálogo de nuevo documento.
const PREAJUSTES: &[(&str, u32, u32)] = &[
    ("1920 × 1080 (Full HD)", 1920, 1080),
    ("3840 × 2160 (4K)", 3840, 2160),
    ("A4 vertical a 300 ppp", 2480, 3508),
    ("A4 horizontal a 300 ppp", 3508, 2480),
    ("2000 × 2000 (cuadrado)", 2000, 2000),
];

pub struct DialogoNuevo {
    pub ancho: u32,
    pub alto: u32,
    pub transparente: bool,
}

impl Activa {
    pub(crate) fn interfaz(&mut self, ui: &mut egui::Ui) {
        self.menus(ui);
        if self.paneles {
            self.barra_propiedades(ui);
            self.barra_estado(ui);
            self.caja_herramientas(ui);
            self.panel_derecho(ui);
        }
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(tema::FONDO_TRABAJO))
            .show(ui, |ui| self.lienzo_ui(ui));

        let ctx = ui.ctx().clone();
        self.dialogos(&ctx);
        if let Some(accion) = self.actualizador.interfaz(&ctx) {
            self.pedir(accion);
        }
        #[cfg(windows)]
        let recibidas = self.lapiz.as_ref().map_or(0, |l| l.received());
        #[cfg(not(windows))]
        let recibidas = 0;
        self.stats.panel(&ctx, &mut self.ver_depuracion, recibidas);
    }

    // ----- Menús -------------------------------------------------------------

    fn menus(&mut self, ui: &mut egui::Ui) {
        egui::Panel::top("menus").show(ui, |ui| {
            egui::MenuBar::new().ui(ui, |ui| {
                ui.menu_button(t::M_ARCHIVO, |ui| {
                    let entradas = [
                        (t::M_NUEVO, "Ctrl+N", Some(Accion::Nuevo)),
                        (t::M_ABRIR, "Ctrl+O", Some(Accion::Abrir)),
                        ("", "", None),
                        (t::M_GUARDAR, "Ctrl+S", Some(Accion::Guardar)),
                        (t::M_GUARDAR_COMO, "Ctrl+Mayús+S", Some(Accion::GuardarComo)),
                        ("", "", None),
                        (t::M_IMPORTAR, "Ctrl+Mayús+I", Some(Accion::Importar)),
                        (t::M_EXPORTAR_PNG, "Ctrl+E", Some(Accion::ExportarPng)),
                        (t::M_EXPORTAR_JPG, "Ctrl+Mayús+E", Some(Accion::ExportarJpg)),
                        ("", "", None),
                        (t::M_SALIR, "Alt+F4", Some(Accion::Salir)),
                    ];
                    for (texto, atajo, accion) in entradas {
                        let Some(accion) = accion else {
                            ui.separator();
                            continue;
                        };
                        if ui
                            .add(egui::Button::new(texto).shortcut_text(atajo))
                            .clicked()
                        {
                            self.pedir(accion);
                            ui.close();
                        }
                    }
                });
                ui.menu_button(t::M_EDITAR, |ui| {
                    if ui
                        .add_enabled(
                            self.lienzo.historial.can_undo(),
                            egui::Button::new(t::M_DESHACER).shortcut_text("Ctrl+Z"),
                        )
                        .clicked()
                    {
                        self.lienzo.deshacer();
                    }
                    if ui
                        .add_enabled(
                            self.lienzo.historial.can_redo(),
                            egui::Button::new(t::M_REHACER).shortcut_text("Ctrl+Mayús+Z"),
                        )
                        .clicked()
                    {
                        self.lienzo.rehacer();
                    }
                });
                ui.menu_button(t::M_CAPA, |ui| {
                    self.botones_capa(ui, true);
                });
                ui.menu_button(t::M_VISTA, |ui| {
                    if ui
                        .add(egui::Button::new(t::M_AJUSTAR).shortcut_text("0"))
                        .clicked()
                    {
                        self.lienzo.ajustar_vista();
                    }
                    if ui
                        .add(egui::Button::new(t::M_TAMANO_REAL).shortcut_text("Ctrl+1"))
                        .clicked()
                    {
                        self.zoom_centro(None);
                    }
                    if ui
                        .add(egui::Button::new(t::M_ACERCAR).shortcut_text("+"))
                        .clicked()
                    {
                        self.zoom_centro(Some(1.25));
                    }
                    if ui
                        .add(egui::Button::new(t::M_ALEJAR).shortcut_text("−"))
                        .clicked()
                    {
                        self.zoom_centro(Some(0.8));
                    }
                    ui.separator();
                    let mut espejo = self.lienzo.vista.espejo;
                    if ui.checkbox(&mut espejo, t::M_ESPEJO).changed() {
                        self.alternar_espejo();
                    }
                    if ui
                        .add(egui::Button::new(t::M_ENDEREZAR).shortcut_text("Mayús+R"))
                        .clicked()
                    {
                        self.enderezar();
                    }
                    ui.separator();
                    ui.checkbox(&mut self.paneles, t::M_PANELES);
                    let mut completa = self.pantalla_completa;
                    if ui.checkbox(&mut completa, t::M_PANTALLA_COMPLETA).changed() {
                        self.alternar_pantalla_completa();
                    }
                    ui.checkbox(&mut self.ver_depuracion, t::M_DEPURACION);
                });
                ui.menu_button(t::M_AYUDA, |ui| {
                    if ui
                        .add(egui::Button::new(t::M_ATAJOS).shortcut_text("F1"))
                        .clicked()
                    {
                        self.ver_atajos = true;
                        ui.close();
                    }
                    if ui.button(t::M_ACTUALIZAR).clicked() {
                        self.actualizador.abierto = true;
                        ui.close();
                    }
                    if ui.button(t::M_ACERCA).clicked() {
                        self.ver_acerca = true;
                        ui.close();
                    }
                });
            });
        });
    }

    // ----- Barra de propiedades ---------------------------------------------

    fn barra_propiedades(&mut self, ui: &mut egui::Ui) {
        egui::Panel::top("propiedades").show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                let h = self.herramientas.activa;
                ui.label(RichText::new(h.nombre()).strong());
                ui.separator();
                ui.spacing_mut().slider_width = 82.0;
                match self.herramientas.ajustes_mut(h) {
                    Some(a) => {
                        ui.menu_button(t::P_PUNTAS, |ui| {
                            for (nombre, punta) in puntas(h) {
                                if ui.selectable_label(*a == punta, nombre).clicked() {
                                    *a = punta;
                                    ui.close();
                                }
                            }
                        });
                        ui.label(t::P_TAMANO).on_hover_text(t::P_GESTO);
                        ui.add(
                            egui::Slider::new(
                                &mut a.size,
                                inkora_brush::BrushSettings::SIZE_MIN
                                    ..=inkora_brush::BrushSettings::SIZE_MAX,
                            )
                            .logarithmic(true)
                            .max_decimals(1)
                            .suffix(" px"),
                        );
                        ui.label(t::P_OPACIDAD);
                        porcentaje(ui, &mut a.opacity);
                        ui.label(t::P_FLUJO);
                        porcentaje(ui, &mut a.flow);
                        if a.antialias() {
                            ui.label(t::P_DUREZA);
                            porcentaje(ui, &mut a.hardness);
                        }
                        ui.label(t::P_SUAVIZADO);
                        porcentaje(ui, &mut a.smoothing);
                        ui.separator();
                        ui.menu_button(t::P_DINAMICA, |ui| {
                            ui.label(t::P_ESPACIADO);
                            let mut valor = a.spacing * 100.0;
                            if ui
                                .add(egui::Slider::new(&mut valor, 1.0..=150.0).suffix(" %"))
                                .changed()
                            {
                                a.spacing = valor / 100.0;
                            }
                            ui.label(t::P_GRANO);
                            porcentaje(ui, &mut a.grain);
                            ui.separator();
                            ui.strong(t::P_PRESION);
                            ui.checkbox(&mut a.size_pressure, t::P_PRESION_TAMANO);
                            if a.size_pressure {
                                ui.label(t::P_TAMANO_MIN);
                                porcentaje(ui, &mut a.min_size);
                            }
                            ui.checkbox(&mut a.opacity_pressure, t::P_PRESION_OPACIDAD);
                            ui.checkbox(&mut a.flow_pressure, t::P_PRESION_FLUJO);
                        });
                        ui.checkbox(&mut self.lienzo.simetria, t::P_SIMETRIA)
                            .on_hover_text(t::P_SIMETRIA_AYUDA);
                    }
                    None => {
                        ui.label(match h {
                            Herramienta::Cuentagotas => t::P_AYUDA_CUENTAGOTAS,
                            Herramienta::Mano => t::P_AYUDA_MANO,
                            Herramienta::Lupa => t::P_AYUDA_LUPA,
                            _ => t::P_AYUDA_GIRAR,
                        });
                    }
                }
            });
        });
    }

    // ----- Caja de herramientas ---------------------------------------------

    fn caja_herramientas(&mut self, ui: &mut egui::Ui) {
        egui::Panel::left("caja")
            .resizable(false)
            .exact_size(118.0)
            .show(ui, |ui| {
                ui.add_space(4.0);
                for h in Herramienta::TODAS {
                    let b = egui::Button::selectable(self.herramientas.activa == h, h.nombre())
                        .min_size(egui::vec2(104.0, 26.0));
                    if ui.add(b).clicked() {
                        self.herramientas.activa = h;
                    }
                }
                ui.add_space(12.0);
                ui.separator();
                // Muestras de color principal y secundario.
                let (r, _) = ui.allocate_exact_size(egui::vec2(104.0, 56.0), egui::Sense::hover());
                let p = ui.painter();
                let sec = egui::Rect::from_min_size(
                    r.min + egui::vec2(36.0, 18.0),
                    egui::vec2(36.0, 36.0),
                );
                let pri = egui::Rect::from_min_size(
                    r.min + egui::vec2(16.0, 2.0),
                    egui::vec2(36.0, 36.0),
                );
                p.rect_filled(sec, 2.0, a_color32(self.herramientas.color_secundario));
                p.rect_stroke(sec, 2.0, (1.0, Color32::GRAY), egui::StrokeKind::Outside);
                p.rect_filled(pri, 2.0, a_color32(self.herramientas.color));
                p.rect_stroke(pri, 2.0, (1.0, Color32::WHITE), egui::StrokeKind::Outside);
                if ui
                    .small_button(t::COLOR_INTERCAMBIAR)
                    .on_hover_text(t::COLOR_INTERCAMBIAR_AYUDA)
                    .clicked()
                {
                    self.herramientas.intercambiar_colores();
                }
            });
    }

    // ----- Panel derecho: color y capas ---------------------------------------

    fn panel_derecho(&mut self, ui: &mut egui::Ui) {
        egui::Panel::right("paneles")
            .resizable(true)
            .default_size(280.0)
            .size_range(220.0..=480.0)
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        egui::CollapsingHeader::new(RichText::new(t::PANEL_COLOR).strong())
                            .default_open(true)
                            .show(ui, |ui| self.panel_color(ui));
                        egui::CollapsingHeader::new(RichText::new(t::PANEL_CAPAS).strong())
                            .default_open(true)
                            .show(ui, |ui| self.panel_capas(ui));
                        egui::CollapsingHeader::new(RichText::new(t::PANEL_HISTORIAL).strong())
                            .default_open(false)
                            .show(ui, |ui| self.panel_historial(ui));
                    });
            });
    }

    fn panel_color(&mut self, ui: &mut egui::Ui) {
        ui.spacing_mut().slider_width = ui.available_width().clamp(120.0, 230.0);
        let mut c = a_color32(self.herramientas.color);
        if egui::widgets::color_picker::color_picker_color32(
            ui,
            &mut c,
            egui::widgets::color_picker::Alpha::Opaque,
        ) {
            self.herramientas.color = de_color32(c);
        }
        ui.horizontal(|ui| {
            ui.label(t::COLOR_HEX);
            let r = ui.add(egui::TextEdit::singleline(&mut self.hex).desired_width(90.0));
            if r.changed()
                && let Some(c) = Color::from_hex(&self.hex)
            {
                self.herramientas.color = Color { a: 1.0, ..c };
            }
            if !r.has_focus() {
                self.hex = self.herramientas.color.to_hex();
            }
            if ui.small_button(t::COLOR_COPIAR).clicked() {
                ui.ctx()
                    .copy_text(format!("#{}", self.herramientas.color.to_hex()));
            }
        });
        if !self.herramientas.recientes.is_empty() {
            ui.label(t::COLOR_RECIENTES);
            let mut elegido = None;
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(3.0, 3.0);
                for c in &self.herramientas.recientes {
                    let (r, resp) =
                        ui.allocate_exact_size(egui::vec2(20.0, 20.0), egui::Sense::click());
                    ui.painter().rect_filled(r, 2.0, a_color32(*c));
                    if resp.clicked() {
                        elegido = Some(*c);
                    }
                }
            });
            if let Some(c) = elegido {
                self.herramientas.color = c;
            }
        }
    }

    fn botones_capa(&mut self, ui: &mut egui::Ui, menu: bool) {
        let varias = self.lienzo.doc.layers.len() > 1;
        let abajo = self.lienzo.doc.active > 0;
        let boton = |ui: &mut egui::Ui, activo: bool, texto: &str| {
            let mut b = egui::Button::new(texto);
            if menu {
                b = b.shortcut_text(match texto {
                    t::CAPA_NUEVA => "Ctrl+Mayús+N",
                    t::CAPA_DUPLICAR => "Ctrl+J",
                    _ => "",
                });
            }
            let r = ui.add_enabled(activo, b);
            if r.clicked() && menu {
                ui.close();
            }
            r.clicked()
        };
        if boton(ui, true, t::CAPA_NUEVA) {
            self.lienzo.nueva_capa();
        }
        if boton(ui, true, t::CAPA_DUPLICAR) {
            self.lienzo.duplicar_capa();
        }
        if boton(ui, varias, t::CAPA_BORRAR) {
            self.lienzo.borrar_capa();
        }
        if boton(ui, abajo, t::CAPA_FUSIONAR) {
            self.lienzo.fusionar_abajo();
        }
    }

    fn panel_capas(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| self.botones_capa(ui, false));
        ui.horizontal(|ui| {
            let n = self.lienzo.doc.layers.len();
            let i = self.lienzo.doc.active;
            if ui
                .add_enabled(i + 1 < n, egui::Button::new(t::CAPA_SUBIR))
                .on_hover_text(t::CAPA_SUBIR_AYUDA)
                .clicked()
            {
                self.lienzo.mover_capa(1);
            }
            if ui
                .add_enabled(i > 0, egui::Button::new(t::CAPA_BAJAR))
                .on_hover_text(t::CAPA_BAJAR_AYUDA)
                .clicked()
            {
                self.lienzo.mover_capa(-1);
            }
        });

        // Opacidad de la capa activa: vista previa en vivo y un solo paso de
        // historial al soltar el deslizador.
        let i = self.lienzo.doc.active;
        let mut props = LayerProps::of(&self.lienzo.doc.layers[i]);
        let antes = props.clone();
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
        ui.separator();

        // Lista de capas, de arriba abajo.
        let mut activar = None;
        let mut visibilidad = None;
        for (i, capa) in self.lienzo.doc.layers.iter().enumerate().rev() {
            ui.horizontal(|ui| {
                let mut v = capa.visible;
                if ui
                    .checkbox(&mut v, "")
                    .on_hover_text(t::CAPA_VISIBLE)
                    .changed()
                {
                    visibilidad = Some((i, v));
                }
                let texto = if capa.opacity < 0.999 {
                    format!("{}  ({:.0} %)", capa.name, capa.opacity * 100.0)
                } else {
                    capa.name.clone()
                };
                let b = egui::Button::selectable(i == self.lienzo.doc.active, texto)
                    .min_size(egui::vec2(ui.available_width(), 24.0));
                if ui.add(b).clicked() {
                    activar = Some(i);
                }
            });
        }
        if let Some(i) = activar {
            self.lienzo.activar_capa(i);
        }
        if let Some((i, v)) = visibilidad {
            let antes = LayerProps::of(&self.lienzo.doc.layers[i]);
            let mut p = antes.clone();
            p.visible = v;
            self.lienzo.props_en_vivo(i, &p);
            self.lienzo.registrar_props(i, antes);
        }
    }

    fn panel_historial(&mut self, ui: &mut egui::Ui) {
        let (hechos, deshechos) = self.lienzo.historial.names();
        if hechos.is_empty() && deshechos.is_empty() {
            ui.weak(t::HIS_VACIO);
            return;
        }
        for n in hechos.iter().rev().take(30) {
            ui.label(*n);
        }
        for n in deshechos.iter().take(30) {
            ui.weak(*n);
        }
    }

    // ----- Barra de estado ----------------------------------------------------

    fn barra_estado(&mut self, ui: &mut egui::Ui) {
        let (_, privada) = self.stats.memoria();
        egui::Panel::bottom("estado").show(ui, |ui| {
            ui.horizontal(|ui| {
                let v = &self.lienzo.vista;
                ui.label(format!("{} {:.1} %", t::E_ZOOM, v.zoom * 100.0));
                ui.separator();
                let mut giro = format!("{} {:.0}°", t::E_GIRO, v.grados());
                if v.espejo {
                    giro.push_str(&format!(" · {}", t::E_ESPEJO));
                }
                ui.label(giro);
                ui.separator();
                let d = &self.lienzo.doc;
                ui.label(format!("{} {} × {} px", t::E_DOCUMENTO, d.width, d.height));
                ui.separator();
                ui.label(format!(
                    "{} {:.0} MB · {} {:.0} MB",
                    t::E_MEMORIA,
                    sistema::mb(privada),
                    t::E_HISTORIAL,
                    self.lienzo.historial.bytes() as f64 / (1024.0 * 1024.0)
                ));
            });
        });
    }

    // ----- Lienzo ---------------------------------------------------------------

    fn lienzo_ui(&mut self, ui: &mut egui::Ui) {
        let (rect, resp) = ui.allocate_exact_size(ui.available_size(), egui::Sense::hover());
        let ppp = ui.ctx().pixels_per_point();
        self.lienzo_rect = rect;
        self.lienzo_capa = Some(ui.layer_id());
        let (x0, y0) = ((rect.min.x * ppp).round(), (rect.min.y * ppp).round());
        let (x1, y1) = ((rect.max.x * ppp).round(), (rect.max.y * ppp).round());
        self.origen = (x0 as f64, y0 as f64);
        self.lienzo
            .visor(((x1 - x0).max(1.0) as f64, (y1 - y0).max(1.0) as f64));
        ui.painter().add(egui_wgpu::Callback::new_paint_callback(
            rect,
            PintarLienzo(self.lienzo.dibujo(8.0 * ppp)),
        ));

        if self.lienzo.simetria {
            let (w, h) = self.lienzo.tam_f();
            let eje = [0.0, h].map(|y| {
                let (x, y) = self.lienzo.vista.doc_a_pantalla((w / 2.0, y));
                egui::pos2((x as f32 + x0) / ppp, (y as f32 + y0) / ppp)
            });
            ui.painter_at(rect)
                .line_segment(eje, (1.0, tema::ACENTO.gamma_multiply(0.7)));
        }

        // Cursor del pincel.
        let Some(c) = self.cursor else {
            return;
        };
        let ajuste = match self.gesto {
            Some(Gesto::Ajustar(g)) => Some(g),
            _ => None,
        };
        let pos = ajuste.map_or_else(
            || egui::pos2((c.0 / ppp as f64) as f32, (c.1 / ppp as f64) as f32),
            |g| g.origen,
        );
        let encima = resp.contains_pointer() || self.captura == Captura::Lienzo;
        if !encima || !rect.contains(pos) {
            return;
        }
        let h = match self.gesto {
            Some(Gesto::Pintar { borrar: true, .. }) => Herramienta::Borrador,
            _ => ajuste.map_or(self.herramientas.activa, |g| g.herramienta),
        };
        let gotero = matches!(self.gesto, Some(Gesto::Cuentagotas))
            || (self.gesto.is_none() && self.mods.alt_key() && !self.espacio);
        let pintura = self.herramientas.ajustes(h).filter(|_| {
            !gotero && !self.espacio && !matches!(self.gesto, Some(Gesto::Desplazar(_)))
        });
        let icono = match (&self.gesto, h) {
            _ if gotero => egui::CursorIcon::Crosshair,
            (Some(Gesto::Desplazar(_)), _) => egui::CursorIcon::Grabbing,
            _ if self.espacio => egui::CursorIcon::Grab,
            (_, Herramienta::Mano) => egui::CursorIcon::Grab,
            (_, Herramienta::Lupa) => egui::CursorIcon::ZoomIn,
            (_, Herramienta::GirarVista) => egui::CursorIcon::AllScroll,
            (_, Herramienta::Cuentagotas) => egui::CursorIcon::Crosshair,
            _ => egui::CursorIcon::None,
        };
        if resp.hovered() {
            ui.ctx().set_cursor_icon(icono);
        }
        if let Some(a) = pintura {
            let painter = ui.painter_at(rect);
            let r = (a.size as f64 * self.lienzo.vista.zoom / 2.0 / ppp as f64) as f32;
            if ajuste.is_some() {
                let rojo = Color32::from_rgba_unmultiplied(246, 65, 62, 18);
                let dureza = if a.antialias() { a.hardness } else { 1.0 };
                for i in 1..=10 {
                    let f = dureza + (1.0 - dureza) * i as f32 / 10.0;
                    painter.circle_filled(pos, r * f, rojo);
                }
                if a.antialias() && r * dureza > 3.0 && dureza < 0.97 {
                    painter.circle_stroke(pos, r * dureza, (1.0, Color32::WHITE));
                }
            }
            if r >= 3.0 {
                painter.circle_stroke(pos, r, (1.5, Color32::from_black_alpha(160)));
                painter.circle_stroke(pos, r, (0.75, Color32::from_white_alpha(220)));
            }
            if r < 8.0 {
                let l = 5.0;
                for (a, b) in [
                    (egui::vec2(-l, 0.0), egui::vec2(l, 0.0)),
                    (egui::vec2(0.0, -l), egui::vec2(0.0, l)),
                ] {
                    painter.line_segment([pos + a, pos + b], (2.0, Color32::from_black_alpha(160)));
                    painter.line_segment([pos + a, pos + b], (1.0, Color32::WHITE));
                }
            }
            if ajuste.is_some() {
                let mut texto = format!("{:.1} px", a.size);
                if a.antialias() {
                    texto.push_str(&format!(
                        "   ·   {} {:.0} %",
                        t::P_DUREZA,
                        a.hardness * 100.0
                    ));
                }
                let galeria =
                    painter.layout_no_wrap(texto, egui::FontId::proportional(14.0), Color32::WHITE);
                let tam = galeria.size() + egui::vec2(20.0, 12.0);
                let punto = pos + egui::vec2(18.0, 22.0);
                let origen = punto.min(rect.max - tam).max(rect.min);
                painter.rect_filled(
                    egui::Rect::from_min_size(origen, tam),
                    5.0,
                    tema::PANEL_OSCURO,
                );
                painter.galley(origen + egui::vec2(10.0, 6.0), galeria, Color32::WHITE);
            }
        }
    }

    // ----- Diálogos ---------------------------------------------------------------

    fn dialogos(&mut self, ctx: &egui::Context) {
        if let Some(mut n) = self.nuevo.take() {
            let mut abierto = true;
            let mut crear = false;
            let mut cancelar = false;
            egui::Window::new(t::N_TITULO)
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
                .open(&mut abierto)
                .show(ctx, |ui| {
                    ui.label(t::N_PREAJUSTES);
                    for &(nombre, w, h) in PREAJUSTES {
                        if ui
                            .selectable_label(n.ancho == w && n.alto == h, nombre)
                            .clicked()
                        {
                            n.ancho = w;
                            n.alto = h;
                        }
                    }
                    ui.separator();
                    let max = crate::gfx::TEXTURA_MAX;
                    egui::Grid::new("tam_nuevo").show(ui, |ui| {
                        ui.label(t::N_ANCHO);
                        ui.add(
                            egui::DragValue::new(&mut n.ancho)
                                .range(1..=max)
                                .suffix(t::N_PX),
                        );
                        ui.end_row();
                        ui.label(t::N_ALTO);
                        ui.add(
                            egui::DragValue::new(&mut n.alto)
                                .range(1..=max)
                                .suffix(t::N_PX),
                        );
                        ui.end_row();
                        ui.label(t::N_FONDO);
                        ui.horizontal(|ui| {
                            ui.radio_value(&mut n.transparente, false, t::N_BLANCO);
                            ui.radio_value(&mut n.transparente, true, t::N_TRANSPARENTE);
                        });
                        ui.end_row();
                    });
                    if self.lienzo.modificado {
                        ui.colored_label(Color32::from_rgb(230, 180, 90), t::N_AVISO_CAMBIOS);
                    }
                    ui.horizontal(|ui| {
                        crear = ui.button(t::N_CREAR).clicked();
                        cancelar = ui.button(t::N_CANCELAR).clicked();
                    });
                });
            if crear {
                self.pedir(Accion::Crear(n.ancho.max(1), n.alto.max(1), n.transparente));
            } else if abierto && !cancelar {
                self.nuevo = Some(n);
            }
        }

        if !self.recuperables.is_empty() {
            let mut recuperar = None;
            let mut descartar = None;
            let mut todo = false;
            egui::Window::new(t::R_TITULO)
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
                .show(ctx, |ui| {
                    ui.label(t::R_DESCRIPCION);
                    ui.add_space(6.0);
                    egui::Grid::new("recuperables")
                        .striped(true)
                        .show(ui, |ui| {
                            for (i, r) in self.recuperables.iter().enumerate() {
                                let hace = r
                                    .modificado
                                    .elapsed()
                                    .map(|d| d.as_secs() / 60)
                                    .unwrap_or(0);
                                ui.label(format!("{} × {} px · hace {hace} min", r.ancho, r.alto));
                                if ui.button(t::R_RECUPERAR).clicked() {
                                    recuperar = Some(i);
                                }
                                if ui.button(t::R_DESCARTAR).clicked() {
                                    descartar = Some(i);
                                }
                                ui.end_row();
                            }
                        });
                    ui.add_space(6.0);
                    todo = ui.button(t::R_DESCARTAR_TODO).clicked();
                });
            if let Some(i) = recuperar {
                self.pedir(Accion::Recuperar(i));
            } else if let Some(i) = descartar {
                let r = self.recuperables.remove(i);
                inkora_io::borrar_recuperacion(&r.ruta);
            } else if todo {
                for r in self.recuperables.drain(..) {
                    inkora_io::borrar_recuperacion(&r.ruta);
                }
            }
        }

        if self.ver_atajos {
            egui::Window::new(t::M_ATAJOS)
                .collapsible(false)
                .vscroll(true)
                .default_height(480.0)
                .open(&mut self.ver_atajos)
                .show(ctx, |ui| {
                    egui::Grid::new("atajos").striped(true).show(ui, |ui| {
                        for (k, d) in t::ATAJOS {
                            ui.label(RichText::new(*k).monospace());
                            ui.label(*d);
                            ui.end_row();
                        }
                    });
                });
        }

        if self.ver_acerca {
            egui::Window::new(t::M_ACERCA)
                .collapsible(false)
                .resizable(false)
                .open(&mut self.ver_acerca)
                .show(ctx, |ui| {
                    ui.heading(t::NOMBRE_APP);
                    ui.label(format!("{} {}", t::VERSION, env!("CARGO_PKG_VERSION")));
                    ui.label(t::LEMA);
                });
        }
    }

    pub(crate) fn abrir_nuevo(&mut self) {
        if self.nuevo.is_none() {
            self.nuevo = Some(DialogoNuevo {
                ancho: self.lienzo.doc.width,
                alto: self.lienzo.doc.height,
                transparente: self.lienzo.doc.background.a < 0.01,
            });
        }
    }
}

fn puntas(h: Herramienta) -> Vec<(&'static str, BrushSettings)> {
    match h {
        Herramienta::Lapiz => vec![
            (t::H_LAPIZ, BrushSettings::lapiz()),
            (
                t::P_PIXEL,
                BrushSettings {
                    size: 1.0,
                    smoothing: 0.0,
                    size_pressure: false,
                    opacity_pressure: false,
                    ..BrushSettings::lapiz()
                },
            ),
        ],
        Herramienta::Borrador => vec![
            (t::H_BORRADOR, BrushSettings::borrador()),
            (
                t::P_GOMA_DURA,
                BrushSettings {
                    hardness: 1.0,
                    ..BrushSettings::borrador()
                },
            ),
            (
                t::P_GOMA_SUAVE,
                BrushSettings {
                    hardness: 0.0,
                    size: 90.0,
                    flow: 0.25,
                    ..BrushSettings::borrador()
                },
            ),
        ],
        _ => vec![
            (t::P_REDONDO, BrushSettings::pincel()),
            (t::P_TINTA, BrushSettings::tinta()),
            (t::P_AEROGRAFO, BrushSettings::aerografo()),
            (t::P_CARBON, BrushSettings::carbon()),
        ],
    }
}

/// Deslizador 0..=1 mostrado como porcentaje.
fn porcentaje(ui: &mut egui::Ui, v: &mut f32) -> egui::Response {
    let mut p = *v * 100.0;
    let r = ui.add(
        egui::Slider::new(&mut p, 0.0..=100.0)
            .max_decimals(0)
            .suffix(" %"),
    );
    if r.changed() {
        *v = (p / 100.0).clamp(0.0, 1.0);
    }
    r
}
