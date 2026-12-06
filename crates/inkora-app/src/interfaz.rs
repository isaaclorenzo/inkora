//! Interfaz: menús, barra de herramientas con iconos, barra de opciones de
//! la herramienta, barra de estado y el lienzo con sus guías (selección,
//! transformación, lazo, degradado y cursor del pincel).

use std::time::Duration;

use egui::{Color32, Pos2, RichText, Stroke};
use inkora_core::{Color, LayerId, MaskOp};
use rustc_hash::FxHashMap;

use crate::app::{Activa, Captura, Gesto};
use crate::comandos::Comando;
use crate::herramientas::{
    self as hr, ColoresDegradado, FormaMarco, Herramienta, ModoLazo, Muestra,
};
use crate::iconos as ic;
use crate::lienzo::PintarLienzo;
use crate::preferencias::EstiloCursor;
use crate::{sistema, tema, textos as t};

/// Texturas de la interfaz que se reutilizan entre fotogramas.
#[derive(Default)]
pub struct Cache {
    /// Miniaturas de capa: id → (firma, textura).
    pub miniaturas: FxHashMap<LayerId, (u64, egui::TextureHandle)>,
    /// Vistas previas de pinceles: id → (ajustes serializados, textura).
    pub pinceles: FxHashMap<String, (u64, egui::TextureHandle)>,
    /// Imágenes de referencia: puntero de los datos → textura.
    pub referencias: FxHashMap<usize, egui::TextureHandle>,
}

pub fn a_color32(c: Color) -> Color32 {
    let c = c.to_u8();
    Color32::from_rgb(c[0], c[1], c[2])
}

pub fn de_color32(c: Color32) -> Color {
    Color::from_u8(c.r(), c.g(), c.b(), 255)
}

/// Cuadros grises del fondo transparente.
pub fn cuadricula(p: &egui::Painter, r: egui::Rect, lado: f32) {
    p.rect_filled(r, 0.0, Color32::from_gray(200));
    let n_x = (r.width() / lado).ceil() as i32;
    let n_y = (r.height() / lado).ceil() as i32;
    for y in 0..n_y {
        for x in 0..n_x {
            if (x + y) % 2 == 0 {
                continue;
            }
            let c = egui::Rect::from_min_size(
                r.min + egui::vec2(x as f32 * lado, y as f32 * lado),
                egui::vec2(lado, lado),
            )
            .intersect(r);
            p.rect_filled(c, 0.0, Color32::from_gray(150));
        }
    }
}

/// Botón de icono cuadrado.
pub fn boton_icono(ui: &mut egui::Ui, icono: &str, activo: bool, lado: f32) -> egui::Response {
    ui.add(
        egui::Button::selectable(activo, RichText::new(icono).size(lado * 0.55))
            .min_size(egui::vec2(lado, lado)),
    )
}

impl Activa {
    pub(crate) fn interfaz(&mut self, ui: &mut egui::Ui) {
        self.menus(ui);
        if self.pagina_inicio.abierta {
            self.pagina_inicio(ui);
        } else {
            if self.paneles {
                self.barra_opciones(ui);
                self.barra_estado(ui);
                self.barra_herramientas(ui);
                self.panel_izquierdo(ui);
                self.panel_derecho(ui);
            }
            egui::CentralPanel::default()
                .frame(egui::Frame::NONE.fill(tema::fondo_trabajo(&self.prefs)))
                .show(ui, |ui| self.lienzo_ui(ui));
        }

        self.seguir_color_texto();
        let ctx = ui.ctx().clone();
        self.dialogos(&ctx);
        self.editor_pincel(&ctx);
        self.ventana_referencias(&ctx);
        self.ventana_fuentes(&ctx);
        #[cfg(windows)]
        let recibidas = self.lapiz.as_ref().map_or(0, |l| l.received());
        #[cfg(not(windows))]
        let recibidas = 0;
        self.stats.panel(&ctx, &mut self.ver_depuracion, recibidas);
    }

    // ----- Menús -----------------------------------------------------------------

    /// Una entrada de menú de un comando, con su icono y atajo.
    fn item(&mut self, ui: &mut egui::Ui, c: Comando) {
        let b = egui::Button::new(format!("{}  {}", c.icono(), c.nombre()))
            .shortcut_text(self.atajos.texto(c));
        if ui.add_enabled(self.habilitado(c), b).clicked() {
            self.ejecutar(c);
            ui.close();
        }
    }

    /// Entrada con casilla (opciones que se activan y desactivan).
    fn item_casilla(&mut self, ui: &mut egui::Ui, c: Comando, marcado: bool) {
        let icono = if marcado { ic::CHECK } else { c.icono() };
        let b = egui::Button::selectable(marcado, format!("{icono}  {}", c.nombre()))
            .shortcut_text(self.atajos.texto(c));
        if ui.add_enabled(self.habilitado(c), b).clicked() {
            self.ejecutar(c);
            ui.close();
        }
    }

    fn items(&mut self, ui: &mut egui::Ui, lista: &[Option<Comando>]) {
        for c in lista {
            match c {
                Some(c) => self.item(ui, *c),
                None => {
                    ui.separator();
                }
            }
        }
    }

    fn menus(&mut self, ui: &mut egui::Ui) {
        use Comando::*;
        egui::Panel::top("menus").show(ui, |ui| {
            egui::MenuBar::new().ui(ui, |ui| {
                if ui
                    .add(
                        egui::Button::new(RichText::new(ic::HOUSE).color(tema::ACENTO).size(16.0))
                            .frame(false),
                    )
                    .on_hover_text("Inicio: tus trabajos")
                    .clicked()
                {
                    self.ejecutar(Inicio);
                }
                ui.menu_button("Archivo", |ui| {
                    self.items(ui, &[Some(Inicio), None, Some(Nuevo), Some(Abrir)]);
                    let recientes = self.prefs.recientes.clone();
                    ui.add_enabled_ui(!recientes.is_empty(), |ui| {
                        ui.menu_button(format!("{}  Abrir reciente", ic::HOURGLASS), |ui| {
                            for r in recientes {
                                let n = r
                                    .file_name()
                                    .map(|n| n.to_string_lossy().into_owned())
                                    .unwrap_or_default();
                                if ui
                                    .button(n)
                                    .on_hover_text(r.display().to_string())
                                    .clicked()
                                {
                                    ui.close();
                                    self.abrir_reciente = Some(r);
                                    self.window.request_redraw();
                                }
                            }
                            ui.separator();
                            if ui.button("Vaciar lista").clicked() {
                                self.prefs.recientes.clear();
                                ui.close();
                            }
                        });
                    });
                    self.items(
                        ui,
                        &[
                            None,
                            Some(Guardar),
                            Some(GuardarComo),
                            None,
                            Some(ImportarCapa),
                            Some(ImportarReferencia),
                            Some(ImportarPinceles),
                            Some(ImportarFuente),
                            None,
                            Some(ExportarPng),
                            Some(ExportarJpg),
                            None,
                            Some(Salir),
                        ],
                    );
                });
                ui.menu_button("Edición", |ui| {
                    self.items(
                        ui,
                        &[
                            Some(Deshacer),
                            Some(Rehacer),
                            None,
                            Some(Cortar),
                            Some(Copiar),
                            Some(CopiarCombinado),
                            Some(Pegar),
                            Some(PegarReferencia),
                            Some(Borrar),
                            None,
                            Some(RellenarPrincipal),
                            Some(RellenarSecundario),
                            None,
                            Some(Transformar),
                            Some(CapaVoltearH),
                            Some(CapaVoltearV),
                            None,
                            Some(EditarAtajos),
                            Some(Preferencias),
                        ],
                    );
                });
                ui.menu_button("Imagen", |ui| {
                    ui.menu_button(format!("{}  Ajustes", ic::SLIDERS), |ui| {
                        self.items(
                            ui,
                            &[
                                Some(Niveles),
                                Some(TonoSaturacion),
                                Some(BalanceColor),
                                Some(BrilloContraste),
                                None,
                                Some(Desaturar),
                                Some(Invertir),
                                Some(Posterizar),
                                Some(Umbral),
                                None,
                                Some(LuminosidadAOpacidad),
                                Some(Colorear),
                            ],
                        );
                    });
                    ui.separator();
                    self.items(
                        ui,
                        &[
                            Some(TamanoImagen),
                            Some(TamanoLienzo),
                            Some(RecortarSeleccion),
                            None,
                            Some(Girar90),
                            Some(Girar90Izq),
                            Some(Girar180),
                            Some(VoltearLienzoH),
                            Some(VoltearLienzoV),
                        ],
                    );
                    ui.separator();
                    ui.menu_button(format!("{}  Color del papel", ic::PALETTE), |ui| {
                        let mut c = a_color32(Color {
                            a: 1.0,
                            ..self.lienzo.doc.background
                        });
                        let transparente = self.lienzo.doc.background.a < 0.01;
                        if egui::color_picker::color_picker_color32(
                            ui,
                            &mut c,
                            egui::color_picker::Alpha::Opaque,
                        ) {
                            self.lienzo.cambiar_papel(de_color32(c));
                        }
                        let mut tr = transparente;
                        if ui.checkbox(&mut tr, t::N_TRANSPARENTE).changed() {
                            let mut b = self.lienzo.doc.background;
                            b.a = if tr { 0.0 } else { 1.0 };
                            self.lienzo.cambiar_papel(b);
                        }
                    });
                });
                ui.menu_button("Capa", |ui| {
                    self.items(
                        ui,
                        &[
                            Some(CapaNueva),
                            Some(CapaCarpeta),
                            Some(CapaDuplicar),
                            Some(CapaBorrar),
                            None,
                            Some(CapaAgrupar),
                            Some(CapaDesagrupar),
                            None,
                        ],
                    );
                    let c = self.lienzo.doc.active_layer();
                    let (clip, alfa, bloq, refe) = (c.clip, c.lock_alpha, c.locked, c.reference);
                    self.item_casilla(ui, CapaRecorte, clip);
                    self.item_casilla(ui, CapaBloqueoAlfa, alfa);
                    self.item_casilla(ui, CapaBloquear, bloq);
                    self.item_casilla(ui, CapaReferencia, refe);
                    self.items(
                        ui,
                        &[
                            None,
                            Some(CapaFusionarAbajo),
                            Some(CapaFusionarVisibles),
                            Some(CapaAcoplar),
                            None,
                        ],
                    );
                    ui.menu_button(format!("{}  Organizar", ic::SORT_ASCENDING), |ui| {
                        self.items(
                            ui,
                            &[
                                Some(CapaAlFrente),
                                Some(CapaSubir),
                                Some(CapaBajar),
                                Some(CapaAlFondo),
                            ],
                        );
                    });
                    self.items(ui, &[None, Some(RasterizarTexto), Some(CapaPropiedades)]);
                });
                ui.menu_button("Selección", |ui| {
                    self.items(
                        ui,
                        &[
                            Some(SelTodo),
                            Some(SelNada),
                            Some(SelReseleccionar),
                            Some(SelInvertir),
                            None,
                            Some(SelDeCapa),
                            None,
                            Some(SelExpandir),
                            Some(SelContraer),
                            Some(SelCalar),
                        ],
                    );
                });
                ui.menu_button("Filtro", |ui| {
                    let ultimo = self.ultimo_filtro.map(|(_, n)| n);
                    let b = egui::Button::new(format!(
                        "{}  {}",
                        ic::ARROWS_CLOCKWISE,
                        ultimo.map_or(RepetirFiltro.nombre().to_string(), |n| format!(
                            "Repetir: {}",
                            n.trim_end_matches('…')
                        ))
                    ))
                    .shortcut_text(self.atajos.texto(RepetirFiltro));
                    if ui.add_enabled(ultimo.is_some(), b).clicked() {
                        self.ejecutar(RepetirFiltro);
                        ui.close();
                    }
                    ui.separator();
                    self.items(
                        ui,
                        &[Some(Desenfoque), Some(Enfocar), Some(Ruido), Some(Mosaico)],
                    );
                });
                ui.menu_button("Cómic", |ui| {
                    self.items(
                        ui,
                        &[
                            Some(NuevaTrama),
                            Some(LineasConcentracion),
                            Some(LineasVelocidad),
                            Some(Vinetas),
                            None,
                        ],
                    );
                    let g = self.prefs.ver_guias;
                    self.item_casilla(ui, VerGuias, g);
                    self.items(ui, &[Some(QuitarGuias), None]);
                    let p = self.prefs.panel_comic;
                    self.item_casilla(ui, PanelComic, p);
                });
                ui.menu_button("Vista", |ui| {
                    self.items(
                        ui,
                        &[
                            Some(Acercar),
                            Some(Alejar),
                            Some(Ajustar),
                            Some(TamanoReal),
                            None,
                        ],
                    );
                    let espejo = self.lienzo.vista.espejo;
                    self.item_casilla(ui, Espejo, espejo);
                    self.items(
                        ui,
                        &[
                            Some(GirarVistaIzq),
                            Some(GirarVistaDer),
                            Some(Enderezar),
                            None,
                        ],
                    );
                    let (p, pc, r, d) = (
                        self.paneles,
                        self.pantalla_completa,
                        self.ver_referencias,
                        self.ver_depuracion,
                    );
                    self.item_casilla(ui, Paneles, p);
                    self.item_casilla(ui, PantallaCompleta, pc);
                    self.item_casilla(ui, VerReferencias, r);
                    let e = self.editor_pincel;
                    self.item_casilla(ui, EditorPincel, e);
                    self.item_casilla(ui, Depuracion, d);
                });
                ui.menu_button("Ayuda", |ui| {
                    self.items(
                        ui,
                        &[
                            Some(VerAtajos),
                            Some(EditarAtajos),
                            None,
                            Some(BuscarActualizaciones),
                            Some(Acerca),
                        ],
                    );
                });
                if self.actualizador.hay_novedad() {
                    let b = egui::Button::new(
                        RichText::new(format!("{}  Versión nueva", ic::ROCKET_LAUNCH))
                            .color(tema::ACENTO)
                            .small(),
                    )
                    .frame(false);
                    if ui
                        .add(b)
                        .on_hover_text("Hay una versión nueva de Inkora: clic para verla")
                        .clicked()
                    {
                        self.actualizador.abierto = true;
                    }
                }
            });
        });
    }

    // ----- Barra de herramientas ------------------------------------------------------

    fn barra_herramientas(&mut self, ui: &mut egui::Ui) {
        let lado = 36.0;
        egui::Panel::left("herramientas")
            .resizable(false)
            .exact_size(lado + 14.0)
            .show(ui, |ui| {
                ui.add_space(6.0);
                ui.spacing_mut().item_spacing.y = 3.0;
                ui.vertical_centered(|ui| {
                    for h in Herramienta::BARRA {
                        let Some(h) = h else {
                            ui.add_space(4.0);
                            ui.separator();
                            ui.add_space(2.0);
                            continue;
                        };
                        let activa = self.herramientas.activa == h;
                        let atajo = self.atajos.texto(h.comando());
                        let ayuda = if atajo.is_empty() {
                            h.nombre().to_string()
                        } else {
                            format!("{}  ({atajo})", h.nombre())
                        };
                        let r = boton_icono(ui, h.icono(&self.herramientas), activa, lado)
                            .on_hover_text(ayuda);
                        if r.clicked() {
                            self.elegir_herramienta(h, false);
                        }
                        // Variantes con clic derecho.
                        r.context_menu(|ui| match h {
                            Herramienta::Marco => {
                                let m = &mut self.herramientas.marco;
                                ui.selectable_value(
                                    m,
                                    FormaMarco::Rectangulo,
                                    format!("{}  Rectángulo", ic::RECTANGLE_DASHED),
                                );
                                ui.selectable_value(
                                    m,
                                    FormaMarco::Elipse,
                                    format!("{}  Elipse", ic::CIRCLE_DASHED),
                                );
                            }
                            Herramienta::Lazo => {
                                let m = &mut self.herramientas.lazo;
                                ui.selectable_value(
                                    m,
                                    ModoLazo::Libre,
                                    format!("{}  Lazo libre", ic::LASSO),
                                );
                                ui.selectable_value(
                                    m,
                                    ModoLazo::Poligonal,
                                    format!("{}  Lazo poligonal", ic::POLYGON),
                                );
                            }
                            _ => {
                                ui.label(h.nombre());
                            }
                        });
                    }
                    ui.add_space(8.0);
                    self.muestras_color(ui, lado);
                });
            });
    }

    /// Colores principal y secundario superpuestos, como en Photoshop.
    fn muestras_color(&mut self, ui: &mut egui::Ui, lado: f32) {
        let (r, resp) = ui.allocate_exact_size(egui::vec2(lado, lado + 10.0), egui::Sense::click());
        let p = ui.painter();
        let t = lado * 0.62;
        let sec = egui::Rect::from_min_size(r.max - egui::vec2(t, t + 6.0), egui::vec2(t, t));
        let pri = egui::Rect::from_min_size(r.min, egui::vec2(t, t));
        p.rect_filled(sec, 3.0, a_color32(self.herramientas.color_secundario));
        p.rect_stroke(
            sec,
            3.0,
            (1.0, Color32::from_gray(120)),
            egui::StrokeKind::Outside,
        );
        p.rect_filled(pri, 3.0, a_color32(self.herramientas.color));
        p.rect_stroke(pri, 3.0, (1.5, Color32::WHITE), egui::StrokeKind::Outside);
        if resp.clicked()
            && let Some(pos) = resp.interact_pointer_pos()
            && sec.contains(pos)
            && !pri.contains(pos)
        {
            self.herramientas.intercambiar_colores();
        }
        resp.on_hover_text(
            "Color principal y secundario (clic en el secundario o X para intercambiar)",
        );
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.spacing_mut().button_padding = egui::vec2(3.0, 1.0);
            ui.add_space(3.0);
            if ui
                .small_button(ic::ARROWS_LEFT_RIGHT)
                .on_hover_text(format!(
                    "Intercambiar ({})",
                    self.atajos.texto(Comando::IntercambiarColores)
                ))
                .clicked()
            {
                self.herramientas.intercambiar_colores();
            }
            if ui
                .small_button(ic::CIRCLE_HALF)
                .on_hover_text(format!(
                    "Negro y blanco ({})",
                    self.atajos.texto(Comando::ColoresDefecto)
                ))
                .clicked()
            {
                self.herramientas.colores_defecto();
            }
        });
    }

    // ----- Barra de opciones de la herramienta ------------------------------------------

    fn barra_opciones(&mut self, ui: &mut egui::Ui) {
        egui::Panel::top("opciones").show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.set_min_height(30.0);
                ui.spacing_mut().slider_width = 84.0;
                let h = self.herramientas.activa;
                ui.label(RichText::new(h.icono(&self.herramientas)).size(18.0).color(tema::ACENTO));
                ui.label(RichText::new(h.nombre()).strong());
                ui.separator();
                if self.lienzo.transformacion.is_some() {
                    self.opciones_transformacion(ui);
                    return;
                }
                match h {
                    Herramienta::Pincel | Herramienta::Borrador => self.opciones_pincel(ui, h),
                    Herramienta::Marco => {
                        let m = &mut self.herramientas.marco;
                        ui.selectable_value(m, FormaMarco::Rectangulo, ic::RECTANGLE_DASHED)
                            .on_hover_text("Rectángulo");
                        ui.selectable_value(m, FormaMarco::Elipse, ic::CIRCLE_DASHED)
                            .on_hover_text("Elipse");
                        ui.separator();
                        self.opciones_op(ui);
                        ui.checkbox(&mut self.herramientas.sel_suave, "Suavizar bordes");
                        ui.weak("Mayús: proporción fija");
                    }
                    Herramienta::Lazo => {
                        let m = &mut self.herramientas.lazo;
                        ui.selectable_value(m, ModoLazo::Libre, format!("{} Libre", ic::LASSO));
                        ui.selectable_value(m, ModoLazo::Poligonal, format!("{} Poligonal", ic::POLYGON));
                        ui.separator();
                        self.opciones_op(ui);
                        if self.herramientas.lazo == ModoLazo::Poligonal {
                            ui.weak("Clic: vértice · Intro o clic en el inicio: cerrar · Retroceso: deshacer vértice");
                        }
                    }
                    Herramienta::Varita => {
                        self.opciones_op(ui);
                        self.opciones_region(ui, false);
                        ui.checkbox(&mut self.herramientas.sel_suave, "Suavizar");
                    }
                    Herramienta::Relleno => {
                        self.opciones_region(ui, true);
                    }
                    Herramienta::Pluma => self.opciones_pluma(ui),
                    Herramienta::Texto => self.opciones_texto(ui),
                    Herramienta::Recortar => self.opciones_recorte(ui),
                    Herramienta::Mesa => self.opciones_mesa(ui),
                    Herramienta::Degradado => {
                        use inkora_core::fill::TipoDegradado as T;
                        let d = &mut self.herramientas.degradado;
                        for (tipo, nombre) in [
                            (T::Lineal, "Lineal"),
                            (T::Radial, "Radial"),
                            (T::Reflejado, "Reflejado"),
                            (T::Angular, "Angular"),
                            (T::Diamante, "Diamante"),
                        ] {
                            ui.selectable_value(d, tipo, nombre);
                        }
                        ui.separator();
                        let c = &mut self.herramientas.colores_degradado;
                        ui.selectable_value(c, ColoresDegradado::PrincipalSecundario, "Principal a secundario");
                        ui.selectable_value(c, ColoresDegradado::PrincipalTransparente, "Principal a transparente");
                        ui.weak("Mayús: ángulos de 45°");
                    }
                    Herramienta::Mover => {
                        ui.weak("Arrastra para mover la capa o la selección · Flechas: 1 px (Mayús: 10 px)");
                        ui.separator();
                        if ui
                            .button(format!("{} {}", ic::BOUNDING_BOX, Comando::Transformar.nombre()))
                            .on_hover_text(self.atajos.texto(Comando::Transformar))
                            .clicked()
                        {
                            self.ejecutar(Comando::Transformar);
                        }
                        for c in [Comando::CapaVoltearH, Comando::CapaVoltearV] {
                            if ui.button(c.icono()).on_hover_text(c.nombre()).clicked() {
                                self.ejecutar(c);
                            }
                        }
                    }
                    Herramienta::Cuentagotas => {
                        ui.weak(t::P_AYUDA_CUENTAGOTAS);
                    }
                    Herramienta::Mano | Herramienta::Lupa | Herramienta::GirarVista => {
                        ui.weak(match h {
                            Herramienta::Mano => t::P_AYUDA_MANO,
                            Herramienta::Lupa => t::P_AYUDA_LUPA,
                            _ => t::P_AYUDA_GIRAR,
                        });
                        ui.separator();
                        for c in [Comando::Ajustar, Comando::TamanoReal, Comando::Espejo, Comando::Enderezar] {
                            if ui.button(c.icono()).on_hover_text(c.nombre()).clicked() {
                                self.ejecutar(c);
                            }
                        }
                    }
                }
            });
        });
    }

    fn opciones_transformacion(&mut self, ui: &mut egui::Ui) {
        ui.weak("Arrastra las asas · Fuera de la caja: girar (Mayús: de 15° en 15°) · Alt: desde el centro");
        ui.separator();
        if ui
            .add(
                egui::Button::new(format!("{} Aplicar", ic::CHECK))
                    .fill(tema::ACENTO.gamma_multiply(0.5)),
            )
            .on_hover_text("Intro")
            .clicked()
        {
            self.lienzo.aplicar_transformacion();
        }
        if ui
            .button(format!("{} Cancelar", ic::X))
            .on_hover_text("Esc")
            .clicked()
        {
            self.lienzo.cancelar_transformacion();
        }
    }

    fn opciones_op(&mut self, ui: &mut egui::Ui) {
        for op in [
            MaskOp::Replace,
            MaskOp::Add,
            MaskOp::Subtract,
            MaskOp::Intersect,
        ] {
            ui.selectable_value(&mut self.herramientas.sel_op, op, hr::icono_op(op))
                .on_hover_text(hr::nombre_op(op));
        }
        ui.separator();
    }

    fn opciones_region(&mut self, ui: &mut egui::Ui, relleno: bool) {
        let h = &mut self.herramientas;
        ui.label("Tolerancia");
        let mut tol = h.tolerancia * 100.0;
        if ui
            .add(
                egui::Slider::new(&mut tol, 0.0..=100.0)
                    .max_decimals(0)
                    .suffix(" %"),
            )
            .changed()
        {
            h.tolerancia = tol / 100.0;
        }
        ui.checkbox(&mut h.contiguo, "Contiguo");
        egui::ComboBox::from_id_salt("muestra")
            .selected_text(h.muestra.nombre())
            .show_ui(ui, |ui| {
                for m in Muestra::TODAS {
                    ui.selectable_value(&mut h.muestra, m, m.nombre());
                }
            });
        if relleno {
            ui.label("Expandir");
            ui.add(
                egui::DragValue::new(&mut h.expandir)
                    .range(0..=20)
                    .suffix(" px"),
            )
            .on_hover_text("Agranda el relleno para que quede bajo la línea de tinta");
        }
    }

    fn opciones_pincel(&mut self, ui: &mut egui::Ui, h: Herramienta) {
        let id = self.herramientas.id_de(h).unwrap_or_default().to_string();
        let nombre = self
            .herramientas
            .biblioteca
            .buscar(&id)
            .map(|p| p.nombre.clone())
            .unwrap_or_default();
        let modificado = self.herramientas.modificado(&id);
        let r = ui.add(egui::Button::new(format!(
            "{} {nombre}{}",
            ic::PAINT_BRUSH,
            if modificado { " *" } else { "" }
        )));
        if r.clicked() {
            self.editor_pincel = !self.editor_pincel;
        }
        r.on_hover_text(format!(
            "Ajustes del pincel ({})",
            self.atajos.texto(Comando::EditorPincel)
        ));
        // En ventanas estrechas los nombres pasan a iconos (con su texto al
        // pasar el ratón) para que todo quepa en una fila.
        let compacto = ui.ctx().content_rect().width() < 1360.0;
        if compacto {
            ui.spacing_mut().slider_width = 64.0;
        }
        let etiqueta = |ui: &mut egui::Ui, icono: &str, texto: &str| {
            if compacto {
                ui.label(RichText::new(icono).color(tema::tenue(ui)))
                    .on_hover_text(texto);
            } else {
                ui.label(texto);
            }
        };
        let Some(a) = self.herramientas.ajustes_mut(h) else {
            return;
        };
        etiqueta(ui, ic::ARROWS_OUT, t::P_TAMANO);
        ui.add(
            egui::Slider::new(
                &mut a.size,
                inkora_brush::BrushSettings::SIZE_MIN..=inkora_brush::BrushSettings::SIZE_MAX,
            )
            .logarithmic(true)
            .max_decimals(1)
            .suffix(" px"),
        );
        etiqueta(ui, ic::DROP_HALF, t::P_OPACIDAD);
        porcentaje(ui, &mut a.opacity);
        etiqueta(ui, ic::WAVE_SINE, t::P_SUAVIZADO);
        porcentaje(ui, &mut a.smoothing);
        // Lo que se toca menos, plegado en un menú para que la barra respire.
        let presion = a.size_pressure || a.opacity_pressure;
        crate::texto_ui::menu_fijo(
            ui,
            format!(
                "{}{}",
                ic::DOTS_THREE,
                if presion {
                    format!(" {}", ic::PEN_NIB)
                } else {
                    String::new()
                }
            ),
            |ui| {
                egui::Grid::new("mas_pincel")
                    .num_columns(2)
                    .spacing([10.0, 6.0])
                    .show(ui, |ui| {
                        ui.label(t::P_FLUJO);
                        porcentaje(ui, &mut a.flow);
                        ui.end_row();
                        if a.punta.is_empty() {
                            ui.label(t::P_DUREZA);
                            porcentaje(ui, &mut a.hardness);
                            ui.end_row();
                        }
                        use inkora_brush::ModoEstabilizador as M;
                        ui.label("Estabilizador");
                        egui::ComboBox::from_id_salt("barra_estab")
                            .selected_text(match a.estabilizador {
                                M::Suavizado => "Suavizado",
                                M::Cuerda => "Cuerda (lazy)",
                                M::Promedio => "Promedio ponderado",
                            })
                            .show_ui(ui, |ui| {
                                ui.selectable_value(
                                    &mut a.estabilizador,
                                    M::Suavizado,
                                    "Suavizado",
                                );
                                ui.selectable_value(
                                    &mut a.estabilizador,
                                    M::Cuerda,
                                    "Cuerda (lazy)",
                                );
                                ui.selectable_value(
                                    &mut a.estabilizador,
                                    M::Promedio,
                                    "Promedio ponderado",
                                );
                            });
                        ui.end_row();
                        ui.label("Presión");
                        ui.horizontal(|ui| {
                            ui.toggle_value(
                                &mut a.size_pressure,
                                format!("{} {}", ic::PEN_NIB, t::P_PRESION_TAMANO),
                            )
                            .on_hover_text("La presión cambia el tamaño");
                            ui.toggle_value(&mut a.opacity_pressure, t::P_PRESION_OPACIDAD)
                                .on_hover_text("La presión cambia la opacidad");
                        });
                        ui.end_row();
                    });
                ui.weak("Todo lo demás, en el editor del pincel.");
            },
        )
        .on_hover_text("Flujo, dureza, estabilizador y presión");
        if modificado
            && ui
                .button(ic::ARROW_COUNTER_CLOCKWISE)
                .on_hover_text("Volver a los ajustes guardados del pincel")
                .clicked()
        {
            self.herramientas.restablecer(&id);
        }
    }

    // ----- Barra de estado ------------------------------------------------------------

    fn barra_estado(&mut self, ui: &mut egui::Ui) {
        let (_, privada) = self.stats.memoria();
        egui::Panel::bottom("estado").show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                let v = self.lienzo.vista;
                ui.label(format!("{} {:.1} %", ic::MAGNIFYING_GLASS, v.zoom * 100.0));
                if v.grados().abs() > 0.05 || v.espejo {
                    let mut giro = format!("{} {:.0}°", ic::COMPASS, v.grados());
                    if v.espejo {
                        giro.push_str(&format!(" · {}", t::E_ESPEJO));
                    }
                    ui.label(giro);
                }
                ui.separator();
                let d = &self.lienzo.doc;
                ui.label(format!("{} × {} px · {:.0} ppp", d.width, d.height, d.dpi));
                if let Some(c) = self.cursor {
                    let p = self
                        .lienzo
                        .vista
                        .pantalla_a_doc((c.0 - self.origen.0, c.1 - self.origen.1));
                    if p.0 >= 0.0 && p.1 >= 0.0 && p.0 < d.width as f64 && p.1 < d.height as f64 {
                        ui.separator();
                        ui.label(format!(
                            "{} {:.0}, {:.0}",
                            ic::CROSSHAIR,
                            p.0.floor(),
                            p.1.floor()
                        ));
                    }
                }
                if let Some(s) = &d.selection {
                    let b = s.bounds();
                    ui.separator();
                    ui.label(format!("{} {} × {}", ic::SELECTION, b.width(), b.height()));
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        RichText::new(format!(
                            "{} {:.0} MB · {} {:.0} MB",
                            t::E_MEMORIA,
                            sistema::mb(privada),
                            t::E_HISTORIAL,
                            self.lienzo.historial.bytes() as f64 / (1024.0 * 1024.0)
                        ))
                        .color(tema::tenue(ui)),
                    );
                });
            });
        });
    }

    // ----- Lienzo ------------------------------------------------------------------------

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

        let painter = ui.painter_at(rect);
        // Documento → puntos de egui.
        let origen = egui::pos2(x0 / ppp, y0 / ppp);
        let vista = self.lienzo.vista;
        let a_pant = move |p: (f64, f64)| {
            let v = vista.doc_a_pantalla(p);
            origen + egui::vec2((v.0 / ppp as f64) as f32, (v.1 / ppp as f64) as f32)
        };

        self.hormigas(&painter, &a_pant, ui.ctx());
        self.dibujar_extras(&painter, &a_pant);
        self.guias_gesto(&painter, &a_pant);
        self.guias_transformacion(&painter, &a_pant);
        self.dibujar_texto(&painter, &a_pant, ui.ctx());
        if self.herramientas.activa == Herramienta::Recortar && self.lienzo.transformacion.is_none()
        {
            self.dibujar_recorte(&painter, &a_pant);
        }
        self.aviso(&painter, rect, ui.ctx());
        self.cursor_pincel(ui, &painter, rect, &resp, ppp, &a_pant);
    }

    /// Borde de la selección: «hormigas» blancas y negras que avanzan.
    fn hormigas(
        &self,
        p: &egui::Painter,
        a_pant: &impl Fn((f64, f64)) -> Pos2,
        ctx: &egui::Context,
    ) {
        let segs = &self.lienzo.contorno;
        if segs.is_empty() {
            return;
        }
        let t = ctx.input(|i| i.time);
        let paso = 4.0f32;
        let fase = ((t * 8.0) as f32) % (paso * 2.0);
        let negro = Stroke::new(1.0, Color32::BLACK);
        let blanco = Stroke::new(1.0, Color32::WHITE);
        let visible = p.clip_rect().expand(2.0);
        for s in segs {
            let a = a_pant((s[0].0 as f64, s[0].1 as f64));
            let b = a_pant((s[1].0 as f64, s[1].1 as f64));
            if !visible.intersects(egui::Rect::from_two_pos(a, b)) {
                continue;
            }
            p.line_segment([a, b], negro);
            // Trozos blancos a lo largo del segmento, en fase con la posición.
            let d = b - a;
            let largo = d.length();
            if largo < 0.5 {
                continue;
            }
            let dir = d / largo;
            let base = (a.x + a.y + fase) % (paso * 2.0);
            let mut x = -base;
            while x < largo {
                let i0 = x.max(0.0);
                let i1 = (x + paso).min(largo);
                if i1 > i0 {
                    p.line_segment([a + dir * i0, a + dir * i1], blanco);
                }
                x += paso * 2.0;
            }
        }
        ctx.request_repaint_after(Duration::from_millis(120));
    }

    fn guias_gesto(&self, p: &egui::Painter, a_pant: &impl Fn((f64, f64)) -> Pos2) {
        let fina = |c| Stroke::new(1.0, c);
        let doble = |pts: Vec<Pos2>, cerrar: bool| {
            let mut v = pts;
            if cerrar && let Some(&f) = v.first() {
                v.push(f);
            }
            p.add(egui::Shape::line(v.clone(), fina(Color32::BLACK)));
            p.add(egui::Shape::dashed_line(&v, fina(Color32::WHITE), 4.0, 4.0));
        };
        match &self.gesto {
            Some(Gesto::Marco { inicio, fin, .. }) => {
                let (x0, y0, x1, y1) = crate::app::caja_marco(*inicio, *fin);
                let pts: Vec<Pos2> = match self.herramientas.marco {
                    FormaMarco::Rectangulo => [(x0, y0), (x1, y0), (x1, y1), (x0, y1)]
                        .into_iter()
                        .map(a_pant)
                        .collect(),
                    FormaMarco::Elipse => {
                        let (cx, cy, rx, ry) = (
                            (x0 + x1) / 2.0,
                            (y0 + y1) / 2.0,
                            (x1 - x0) / 2.0,
                            (y1 - y0) / 2.0,
                        );
                        (0..64)
                            .map(|k| {
                                let a = k as f64 / 64.0 * std::f64::consts::TAU;
                                a_pant((cx + rx * a.cos(), cy + ry * a.sin()))
                            })
                            .collect()
                    }
                };
                doble(pts, true);
            }
            Some(Gesto::Lazo { puntos, .. }) => {
                let pts: Vec<Pos2> = puntos
                    .iter()
                    .map(|q| a_pant((q.0 as f64, q.1 as f64)))
                    .collect();
                if pts.len() > 1 {
                    doble(pts, false);
                }
            }
            Some(Gesto::Degradado { inicio, fin }) => {
                let (a, b) = (a_pant(*inicio), a_pant(*fin));
                p.line_segment([a, b], Stroke::new(3.0, Color32::from_black_alpha(140)));
                p.line_segment([a, b], Stroke::new(1.0, Color32::WHITE));
                for q in [a, b] {
                    p.circle_filled(q, 4.0, Color32::WHITE);
                    p.circle_stroke(q, 4.0, fina(Color32::BLACK));
                }
            }
            _ => {}
        }
        if !self.poligono.is_empty() {
            let mut pts: Vec<Pos2> = self
                .poligono
                .iter()
                .map(|q| a_pant((q.0 as f64, q.1 as f64)))
                .collect();
            if let Some(c) = self.cursor {
                let ppp = p.ctx().pixels_per_point();
                pts.push(egui::pos2(
                    (c.0 / ppp as f64) as f32,
                    (c.1 / ppp as f64) as f32,
                ));
            }
            doble(pts, false);
            if let Some(&q) = self.poligono.first() {
                p.circle_stroke(a_pant((q.0 as f64, q.1 as f64)), 5.0, fina(tema::ACENTO));
            }
        }
    }

    fn guias_transformacion(&self, p: &egui::Painter, a_pant: &impl Fn((f64, f64)) -> Pos2) {
        let Some(tr) = &self.lienzo.transformacion else {
            return;
        };
        let o = tr.origen;
        let m = tr.m;
        let (x0, y0, x1, y1) = (o.x0 as f64, o.y0 as f64, o.x1 as f64, o.y1 as f64);
        let q = |x: f64, y: f64| a_pant(m.aplicar((x, y)));
        let esquinas = [q(x0, y0), q(x1, y0), q(x1, y1), q(x0, y1)];
        let mut caja = esquinas.to_vec();
        caja.push(esquinas[0]);
        p.add(egui::Shape::line(
            caja.clone(),
            Stroke::new(3.0, Color32::from_black_alpha(120)),
        ));
        p.add(egui::Shape::line(caja, Stroke::new(1.0, tema::ACENTO)));
        if tr.solo_mover {
            return;
        }
        let xm = (x0 + x1) / 2.0;
        let ym = (y0 + y1) / 2.0;
        for h in [
            q(x0, y0),
            q(xm, y0),
            q(x1, y0),
            q(x1, ym),
            q(x1, y1),
            q(xm, y1),
            q(x0, y1),
            q(x0, ym),
        ] {
            let r = egui::Rect::from_center_size(h, egui::vec2(8.0, 8.0));
            p.rect_filled(r, 1.0, Color32::WHITE);
            p.rect_stroke(r, 1.0, (1.0, Color32::BLACK), egui::StrokeKind::Inside);
        }
        let c = q(xm, ym);
        p.circle_stroke(c, 4.0, Stroke::new(1.0, tema::ACENTO));
    }

    /// Mensaje breve sobre el lienzo («capa bloqueada», «copiado»…).
    fn aviso(&mut self, p: &egui::Painter, rect: egui::Rect, ctx: &egui::Context) {
        let Some((texto, inicio)) = &self.lienzo.aviso else {
            return;
        };
        let dur = 2.6;
        let t = inicio.elapsed().as_secs_f32();
        if t > dur {
            self.lienzo.aviso = None;
            return;
        }
        let alfa = ((dur - t) / 0.4).clamp(0.0, 1.0);
        let galeria = p.layout_no_wrap(
            texto.clone(),
            egui::FontId::proportional(14.0),
            Color32::WHITE.gamma_multiply(alfa),
        );
        let tam = galeria.size() + egui::vec2(28.0, 16.0);
        let caja = egui::Rect::from_center_size(
            egui::pos2(rect.center().x, rect.max.y - 40.0 - tam.y / 2.0),
            tam,
        );
        p.rect_filled(caja, 8.0, Color32::from_black_alpha((200.0 * alfa) as u8));
        p.galley(caja.min + egui::vec2(14.0, 8.0), galeria, Color32::WHITE);
        ctx.request_repaint_after(Duration::from_millis(50));
    }

    fn cursor_pincel(
        &mut self,
        ui: &egui::Ui,
        painter: &egui::Painter,
        rect: egui::Rect,
        resp: &egui::Response,
        ppp: f32,
        a_pant: &impl Fn((f64, f64)) -> Pos2,
    ) {
        let _ = a_pant;
        let Some(c) = self.cursor else {
            return;
        };
        let pos = egui::pos2((c.0 / ppp as f64) as f32, (c.1 / ppp as f64) as f32);
        let encima = resp.contains_pointer() || self.captura == Captura::Lienzo;
        if !encima || !rect.contains(pos) {
            return;
        }
        let h = self.herramientas.activa;
        let alt = self.mods.alt_key();
        let pinta = h.pinta() && !self.espacio && !(alt && self.gesto.is_none());
        let icono = match (&self.gesto, h) {
            (Some(Gesto::Desplazar(_)), _) => egui::CursorIcon::Grabbing,
            _ if self.espacio => egui::CursorIcon::Grab,
            (_, Herramienta::Mano) => egui::CursorIcon::Grab,
            (_, Herramienta::Lupa) => egui::CursorIcon::ZoomIn,
            (_, Herramienta::GirarVista) => egui::CursorIcon::AllScroll,
            (_, Herramienta::Mover) => egui::CursorIcon::Move,
            (_, Herramienta::Texto) => egui::CursorIcon::Text,
            (_, Herramienta::Recortar) => {
                let v = (c.0 - self.origen.0, c.1 - self.origen.1);
                self.cursor_recorte(self.lienzo.vista.pantalla_a_doc(v))
            }
            (
                _,
                Herramienta::Marco
                | Herramienta::Lazo
                | Herramienta::Varita
                | Herramienta::Degradado,
            ) => egui::CursorIcon::Crosshair,
            (_, Herramienta::Cuentagotas | Herramienta::Relleno) => egui::CursorIcon::Crosshair,
            _ if alt => egui::CursorIcon::Crosshair,
            _ => egui::CursorIcon::None,
        };
        if resp.hovered() || self.captura == Captura::Lienzo {
            ui.ctx().set_cursor_icon(icono);
        }
        if !pinta {
            return;
        }
        let pintando = matches!(self.gesto, Some(Gesto::Pintar { .. }));
        let Some(a) = self.herramientas.ajustes(h) else {
            return;
        };
        let estilo = self.prefs.cursor;
        let contorno = matches!(estilo, EstiloCursor::Contorno | EstiloCursor::ContornoCruz)
            && (!pintando || self.prefs.cursor_al_pintar);
        let r = (a.size as f64 * self.lienzo.vista.zoom / 2.0 / ppp as f64) as f32;
        if contorno && r >= 2.0 {
            if a.redondez < 0.98 {
                // Punta aplanada: elipse girada.
                let ang = a.angulo.to_radians() + self.lienzo.vista.rotacion as f32;
                let pts: Vec<Pos2> = (0..48)
                    .map(|k| {
                        let t = k as f32 / 48.0 * std::f32::consts::TAU;
                        let (x, y) = (t.cos() * r, t.sin() * r * a.redondez);
                        pos + egui::vec2(
                            x * ang.cos() - y * ang.sin(),
                            x * ang.sin() + y * ang.cos(),
                        )
                    })
                    .collect();
                painter.add(egui::Shape::closed_line(
                    pts.clone(),
                    (1.5, Color32::from_black_alpha(160)),
                ));
                painter.add(egui::Shape::closed_line(
                    pts,
                    (0.75, Color32::from_white_alpha(220)),
                ));
            } else {
                painter.circle_stroke(pos, r, (1.5, Color32::from_black_alpha(160)));
                painter.circle_stroke(pos, r, (0.75, Color32::from_white_alpha(220)));
            }
        }
        let cruz = matches!(estilo, EstiloCursor::Cruz | EstiloCursor::ContornoCruz)
            || (contorno && r < 6.0);
        if cruz {
            let l = 6.0;
            for (a, b) in [
                (egui::vec2(-l, 0.0), egui::vec2(l, 0.0)),
                (egui::vec2(0.0, -l), egui::vec2(0.0, l)),
            ] {
                painter.line_segment([pos + a, pos + b], (2.5, Color32::from_black_alpha(160)));
                painter.line_segment([pos + a, pos + b], (1.0, Color32::WHITE));
            }
        }
        if estilo == EstiloCursor::Punto {
            painter.circle_filled(pos, 2.5, Color32::BLACK);
            painter.circle_filled(pos, 1.5, Color32::WHITE);
        }
    }
}

/// Deslizador 0..=1 mostrado como porcentaje.
pub fn porcentaje(ui: &mut egui::Ui, v: &mut f32) -> egui::Response {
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
