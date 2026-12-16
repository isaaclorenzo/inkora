//! Diálogos de la aplicación: nuevo documento (al estilo de Clip Studio),
//! tamaño de imagen y de lienzo, ajustes y filtros con vista previa,
//! modificar selección, propiedades de capa, preferencias y atajos.

use egui::{Color32, RichText};
use inkora_brush::PressureCurve;
use inkora_core::filters::{Ajuste, Filtro};
use inkora_core::{BlendMode, Color, Interpolacion, Layer, LayerProps};
use inkora_io::Guardado;

use crate::app::Activa;
use crate::comandos::{Atajo, Atajos, Categoria, Comando};
use crate::iconos as ic;
use crate::lienzo::Lienzo;
use crate::preferencias::{EstiloCursor, PreajusteDoc, Preferencias, Tema};
use crate::{gfx, tema, textos as t};

// ----- Nuevo documento -------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Unidad {
    Px,
    Mm,
    Cm,
    Pulgadas,
}

impl Unidad {
    const TODAS: [Unidad; 4] = [Unidad::Px, Unidad::Mm, Unidad::Cm, Unidad::Pulgadas];
    fn nombre(self) -> &'static str {
        match self {
            Unidad::Px => "px",
            Unidad::Mm => "mm",
            Unidad::Cm => "cm",
            Unidad::Pulgadas => "pulg.",
        }
    }
    /// Píxeles por unidad a la resolución dada.
    fn px_por(self, dpi: f32) -> f64 {
        let dpi = dpi.max(1.0) as f64;
        match self {
            Unidad::Px => 1.0,
            Unidad::Mm => dpi / 25.4,
            Unidad::Cm => dpi / 2.54,
            Unidad::Pulgadas => dpi,
        }
    }
}

/// Uso de la obra, como en Clip Studio: agrupa los preajustes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Uso {
    Ilustracion,
    Comic,
    Pantalla,
    Personalizado,
}

impl Uso {
    const TODOS: [Uso; 4] = [
        Uso::Ilustracion,
        Uso::Comic,
        Uso::Pantalla,
        Uso::Personalizado,
    ];
    fn nombre(self) -> &'static str {
        match self {
            Uso::Ilustracion => "Ilustración",
            Uso::Comic => "Cómic y manga",
            Uso::Pantalla => "Pantalla y redes",
            Uso::Personalizado => "Mis tamaños",
        }
    }
    fn icono(self) -> &'static str {
        match self {
            Uso::Ilustracion => ic::PAINT_BRUSH,
            Uso::Comic => ic::COLUMNS,
            Uso::Pantalla => ic::MONITOR,
            Uso::Personalizado => ic::BOOKMARK_SIMPLE,
        }
    }
}

/// (nombre, ancho, alto, ppp)
type Preajuste = (&'static str, u32, u32, f32);

fn preajustes(u: Uso) -> &'static [Preajuste] {
    match u {
        Uso::Ilustracion => &[
            ("A4 vertical", 2480, 3508, 300.0),
            ("A4 horizontal", 3508, 2480, 300.0),
            ("A5", 1748, 2480, 300.0),
            ("A3", 3508, 4961, 300.0),
            ("B5", 2508, 3541, 350.0),
            ("Carta (EE. UU.)", 2550, 3300, 300.0),
            ("Cuadrado 3000", 3000, 3000, 300.0),
            ("Postal 10 × 15 cm", 1181, 1772, 300.0),
        ],
        // Las páginas de cómic van aparte (llevan guías): ver `manga_ui`.
        Uso::Comic => &[],
        Uso::Pantalla => &[
            ("Full HD 1920 × 1080", 1920, 1080, 72.0),
            ("4K 3840 × 2160", 3840, 2160, 72.0),
            ("Publicación vertical 1080 × 1350", 1080, 1350, 72.0),
            ("Publicación cuadrada 1080", 1080, 1080, 72.0),
            ("Historia 1080 × 1920", 1080, 1920, 72.0),
            ("Miniatura de vídeo 1280 × 720", 1280, 720, 72.0),
            ("Cabecera 1500 × 500", 1500, 500, 72.0),
            ("Fondo de móvil 1440 × 3120", 1440, 3120, 72.0),
            ("Icono / emote 512", 512, 512, 72.0),
        ],
        Uso::Personalizado => &[],
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Estructura {
    UnaCapa,
    /// Boceto, línea y color: el punto de partida típico de un dibujante.
    BocetoLineaColor,
}

pub struct Nuevo {
    pub nombre: String,
    pub uso: Uso,
    pub ancho: u32,
    pub alto: u32,
    pub dpi: f32,
    pub unidad: Unidad,
    pub papel: Color32,
    pub transparente: bool,
    pub estructura: Estructura,
    pub nombre_preajuste: String,
    /// Página de cómic elegida (índice de `manga_ui::PAGINAS`): da las guías.
    pub pagina: Option<usize>,
}

// ----- Otros diálogos ----------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ModSeleccion {
    Expandir,
    Contraer,
    Calar,
}

pub struct TamImagen {
    pub ancho: u32,
    pub alto: u32,
    pub dpi: f32,
    pub proporcion: bool,
    pub interp: Interpolacion,
    pub w0: u32,
    pub h0: u32,
}

pub struct TamLienzo {
    pub ancho: u32,
    pub alto: u32,
    /// 0..=2 en cada eje.
    pub ancla: (u8, u8),
    pub w0: u32,
    pub h0: u32,
}

pub struct EditorAtajos {
    pub buscar: String,
    pub capturando: Option<Comando>,
    pub aviso: Option<String>,
}

pub enum Dialogo {
    Nuevo(Box<Nuevo>),
    TamanoImagen(TamImagen),
    TamanoLienzo(TamLienzo),
    Filtro {
        filtro: Filtro,
        /// Lo que se ve ahora en la vista previa.
        mostrado: Option<Filtro>,
        previa: bool,
    },
    Seleccion {
        modo: ModSeleccion,
        px: f32,
    },
    Preferencias(Box<Preferencias>),
    Atajos(EditorAtajos),
    Propiedades {
        i: usize,
        props: LayerProps,
        antes: LayerProps,
    },
    Generador(Box<crate::manga_ui::Generador>),
}

impl Dialogo {
    pub fn nuevo(p: &Preferencias, l: &Lienzo) -> Self {
        let _ = l;
        Dialogo::Nuevo(Box::new(Nuevo {
            nombre: t::SIN_TITULO.to_string(),
            uso: Uso::Ilustracion,
            ancho: p.ultimo_ancho,
            alto: p.ultimo_alto,
            dpi: p.ultimo_dpi,
            unidad: Unidad::Px,
            papel: Color32::WHITE,
            transparente: false,
            estructura: Estructura::UnaCapa,
            nombre_preajuste: String::new(),
            pagina: None,
        }))
    }

    pub fn tamano_imagen(l: &Lienzo) -> Self {
        Dialogo::TamanoImagen(TamImagen {
            ancho: l.doc.width,
            alto: l.doc.height,
            dpi: l.doc.dpi,
            proporcion: true,
            interp: Interpolacion::Bilineal,
            w0: l.doc.width,
            h0: l.doc.height,
        })
    }

    pub fn tamano_lienzo(l: &Lienzo) -> Self {
        Dialogo::TamanoLienzo(TamLienzo {
            ancho: l.doc.width,
            alto: l.doc.height,
            ancla: (1, 1),
            w0: l.doc.width,
            h0: l.doc.height,
        })
    }

    pub fn filtro(f: Filtro) -> Self {
        Dialogo::Filtro {
            filtro: f,
            mostrado: None,
            previa: true,
        }
    }

    pub fn atajos() -> Self {
        Dialogo::Atajos(EditorAtajos {
            buscar: String::new(),
            capturando: None,
            aviso: None,
        })
    }

    pub fn propiedades(l: &Lienzo) -> Self {
        let i = l.doc.active;
        let p = LayerProps::of(&l.doc.layers[i]);
        Dialogo::Propiedades {
            i,
            props: p.clone(),
            antes: p,
        }
    }

    /// Mientras se graba un atajo, las teclas no ejecutan comandos.
    pub fn captura_teclado(&self) -> bool {
        matches!(self, Dialogo::Atajos(e) if e.capturando.is_some())
    }
}

fn nombre_filtro(f: &Filtro) -> &'static str {
    match f {
        Filtro::Ajuste(a) => match a {
            Ajuste::Niveles { .. } => Comando::Niveles.nombre(),
            Ajuste::TonoSaturacion { .. } => Comando::TonoSaturacion.nombre(),
            Ajuste::BalanceColor { .. } => Comando::BalanceColor.nombre(),
            Ajuste::BrilloContraste { .. } => Comando::BrilloContraste.nombre(),
            Ajuste::Posterizar { .. } => Comando::Posterizar.nombre(),
            Ajuste::Umbral { .. } => Comando::Umbral.nombre(),
            Ajuste::Desaturar => Comando::Desaturar.nombre(),
            Ajuste::Invertir => Comando::Invertir.nombre(),
            Ajuste::LuminosidadAOpacidad => Comando::LuminosidadAOpacidad.nombre(),
            Ajuste::Colorear { .. } => Comando::Colorear.nombre(),
        },
        Filtro::Desenfoque { .. } => Comando::Desenfoque.nombre(),
        Filtro::Enfocar { .. } => Comando::Enfocar.nombre(),
        Filtro::Ruido { .. } => Comando::Ruido.nombre(),
        Filtro::Mosaico { .. } => Comando::Mosaico.nombre(),
    }
}

/// El nombre sin los puntos suspensivos del menú.
fn sin_puntos(s: &'static str) -> &'static str {
    s.trim_end_matches('…')
}

/// Deslizador de −1..1 mostrado de −100 a 100.
fn centesimas(ui: &mut egui::Ui, texto: &str, v: &mut f32) -> bool {
    let mut p = *v * 100.0;
    ui.label(texto);
    let c = ui
        .add(egui::Slider::new(&mut p, -100.0..=100.0).max_decimals(0))
        .changed();
    ui.end_row();
    if c {
        *v = p / 100.0;
    }
    c
}

fn porcentaje(ui: &mut egui::Ui, texto: &str, v: &mut f32) -> bool {
    let mut p = *v * 100.0;
    ui.label(texto);
    let c = ui
        .add(
            egui::Slider::new(&mut p, 0.0..=100.0)
                .max_decimals(0)
                .suffix(" %"),
        )
        .changed();
    ui.end_row();
    if c {
        *v = p / 100.0;
    }
    c
}

/// Controles de un filtro. Devuelve si cambió algo.
fn controles_filtro(ui: &mut egui::Ui, f: &mut Filtro) -> bool {
    let mut c = false;
    egui::Grid::new("filtro")
        .num_columns(2)
        .spacing([12.0, 8.0])
        .show(ui, |ui| match f {
            Filtro::Ajuste(a) => match a {
                Ajuste::Niveles {
                    negro,
                    blanco,
                    gamma,
                    salida_negro,
                    salida_blanco,
                } => {
                    c |= porcentaje(ui, "Entrada: negro", negro);
                    c |= porcentaje(ui, "Entrada: blanco", blanco);
                    ui.label("Gamma");
                    c |= ui
                        .add(
                            egui::Slider::new(gamma, 0.1..=4.0)
                                .logarithmic(true)
                                .max_decimals(2),
                        )
                        .changed();
                    ui.end_row();
                    c |= porcentaje(ui, "Salida: negro", salida_negro);
                    c |= porcentaje(ui, "Salida: blanco", salida_blanco);
                    if *blanco <= *negro + 0.01 {
                        *blanco = (*negro + 0.01).min(1.0);
                    }
                }
                Ajuste::TonoSaturacion {
                    tono,
                    saturacion,
                    luminosidad,
                    colorear,
                } => {
                    ui.label("Tono");
                    c |= ui
                        .add(
                            egui::Slider::new(tono, -180.0..=180.0)
                                .max_decimals(0)
                                .suffix("°"),
                        )
                        .changed();
                    ui.end_row();
                    c |= centesimas(ui, "Saturación", saturacion);
                    c |= centesimas(ui, "Luminosidad", luminosidad);
                    ui.label("");
                    c |= ui.checkbox(colorear, "Colorear").changed();
                    ui.end_row();
                }
                Ajuste::BalanceColor {
                    cian_rojo,
                    magenta_verde,
                    amarillo_azul,
                } => {
                    c |= centesimas(ui, "Cian · Rojo", cian_rojo);
                    c |= centesimas(ui, "Magenta · Verde", magenta_verde);
                    c |= centesimas(ui, "Amarillo · Azul", amarillo_azul);
                }
                Ajuste::BrilloContraste { brillo, contraste } => {
                    c |= centesimas(ui, "Brillo", brillo);
                    c |= centesimas(ui, "Contraste", contraste);
                }
                Ajuste::Posterizar { niveles } => {
                    ui.label("Niveles");
                    c |= ui.add(egui::Slider::new(niveles, 2..=32)).changed();
                    ui.end_row();
                }
                Ajuste::Umbral { valor } => {
                    c |= porcentaje(ui, "Umbral", valor);
                }
                _ => {
                    ui.label("Sin opciones.");
                    ui.end_row();
                }
            },
            Filtro::Desenfoque { radio } => {
                ui.label("Radio");
                c |= ui
                    .add(
                        egui::Slider::new(radio, 0.5..=100.0)
                            .logarithmic(true)
                            .max_decimals(1)
                            .suffix(" px"),
                    )
                    .changed();
                ui.end_row();
            }
            Filtro::Enfocar { cantidad, radio } => {
                c |= porcentaje(ui, "Cantidad", cantidad);
                ui.label("Radio");
                c |= ui
                    .add(
                        egui::Slider::new(radio, 0.5..=20.0)
                            .max_decimals(1)
                            .suffix(" px"),
                    )
                    .changed();
                ui.end_row();
            }
            Filtro::Ruido {
                cantidad,
                mono,
                semilla,
            } => {
                c |= porcentaje(ui, "Cantidad", cantidad);
                ui.label("");
                c |= ui.checkbox(mono, "Monocromático").changed();
                ui.end_row();
                ui.label("");
                if ui
                    .button(format!("{} Otra variación", ic::ARROWS_CLOCKWISE))
                    .clicked()
                {
                    *semilla = semilla.wrapping_mul(1_103_515_245).wrapping_add(12_345);
                    c = true;
                }
                ui.end_row();
            }
            Filtro::Mosaico { lado } => {
                ui.label("Tamaño de celda");
                c |= ui
                    .add(egui::Slider::new(lado, 2..=200).suffix(" px"))
                    .changed();
                ui.end_row();
            }
        });
    c
}

/// Esc pulsado en este fotograma (lo consume: nada más lo recibe).
pub(crate) fn esc_pulsado(ctx: &egui::Context) -> bool {
    ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
}

/// Botones Aceptar / Cancelar alineados a la derecha. Esc también cancela.
fn aceptar_cancelar(ui: &mut egui::Ui, texto_ok: &str) -> (bool, bool) {
    let mut ok = false;
    let mut cancelar = esc_pulsado(ui.ctx());
    ui.add_space(6.0);
    ui.allocate_ui_with_layout(
        egui::vec2(ui.available_width(), 26.0),
        egui::Layout::right_to_left(egui::Align::Center),
        |ui| {
            cancelar |= ui.button(t::B_CANCELAR).clicked();
            ok = ui
                .add(
                    egui::Button::new(RichText::new(texto_ok).strong())
                        .fill(tema::ACENTO.gamma_multiply(0.6)),
                )
                .clicked();
        },
    );
    let (intro, esc) = ui.input(|i| {
        (
            i.key_pressed(egui::Key::Enter),
            i.key_pressed(egui::Key::Escape),
        )
    });
    (
        ok || (intro && !ui.ctx().egui_wants_keyboard_input()),
        cancelar || esc,
    )
}

fn ventana(titulo: &str) -> egui::Window<'_> {
    egui::Window::new(titulo)
        .collapsible(false)
        .resizable(false)
        .pivot(egui::Align2::CENTER_CENTER)
        .default_pos(egui::pos2(0.0, 0.0))
}

fn centrar<'a>(ctx: &egui::Context, w: egui::Window<'a>) -> egui::Window<'a> {
    let c = ctx.content_rect().center();
    w.default_pos(c)
}

impl Activa {
    pub(crate) fn dialogos(&mut self, ctx: &egui::Context) {
        if let Some(mut d) = self.dialogo.take() {
            let seguir = match &mut d {
                Dialogo::Nuevo(n) => self.dlg_nuevo(ctx, n),
                Dialogo::TamanoImagen(ti) => self.dlg_tamano_imagen(ctx, ti),
                Dialogo::TamanoLienzo(tl) => self.dlg_tamano_lienzo(ctx, tl),
                Dialogo::Filtro {
                    filtro,
                    mostrado,
                    previa,
                } => self.dlg_filtro(ctx, filtro, mostrado, previa),
                Dialogo::Seleccion { modo, px } => self.dlg_seleccion(ctx, *modo, px),
                Dialogo::Preferencias(p) => self.dlg_preferencias(ctx, p),
                Dialogo::Atajos(e) => self.dlg_atajos(ctx, e),
                Dialogo::Propiedades { i, props, antes } => {
                    self.dlg_propiedades(ctx, *i, props, antes)
                }
                Dialogo::Generador(g) => self.dlg_generador(ctx, g),
            };
            if seguir && self.dialogo.is_none() {
                self.dialogo = Some(d);
            }
        }
        self.dlg_recuperar(ctx);
        self.dlg_lista_atajos(ctx);
        self.dlg_acerca(ctx);
        self.ventana_actualizar(ctx);
    }

    // ----- Nuevo documento ------------------------------------------------------

    fn dlg_nuevo(&mut self, ctx: &egui::Context, n: &mut Nuevo) -> bool {
        let mut seguir = true;
        let mut crear = false;
        centrar(ctx, ventana(t::N_TITULO)).show(ctx, |ui| {
            ui.allocate_ui(egui::vec2(760.0, 400.0), |ui| {
            ui.set_max_height(400.0);
            ui.horizontal_top(|ui| {
                // Columna izquierda: uso de la obra.
                ui.vertical(|ui| {
                    ui.set_width(150.0);
                    ui.label(RichText::new("Uso de la obra").small().color(tema::tenue(ui)));
                    for u in Uso::TODOS {
                        let b = egui::Button::selectable(n.uso == u, format!("{}  {}", u.icono(), u.nombre()))
                            .min_size(egui::vec2(150.0, 30.0));
                        if ui.add(b).clicked() {
                            n.uso = u;
                        }
                    }
                });
                ui.separator();
                // Lista de preajustes.
                ui.vertical(|ui| {
                    ui.set_width(250.0);
                    ui.label(RichText::new("Tamaños").small().color(tema::tenue(ui)));
                    egui::ScrollArea::vertical().id_salt("preajustes").max_height(300.0).show(ui, |ui| {
                        let mut borrar = None;
                        if n.uso == Uso::Personalizado {
                            if self.prefs.preajustes.is_empty() {
                                ui.weak("Aún no hay tamaños guardados. Configura uno y pulsa «Guardar tamaño».");
                            }
                            for (k, p) in self.prefs.preajustes.iter().enumerate() {
                                ui.horizontal(|ui| {
                                    let sel = n.ancho == p.ancho && n.alto == p.alto && (n.dpi - p.dpi).abs() < 0.5;
                                    let b = egui::Button::selectable(
                                        sel,
                                        format!("{}\n{} × {} px · {} ppp", p.nombre, p.ancho, p.alto, p.dpi),
                                    )
                                    .min_size(egui::vec2(210.0, 0.0));
                                    if ui.add(b).clicked() {
                                        n.ancho = p.ancho;
                                        n.alto = p.alto;
                                        n.dpi = p.dpi;
                                    }
                                    if ui.small_button(ic::TRASH).on_hover_text("Borrar este tamaño").clicked() {
                                        borrar = Some(k);
                                    }
                                });
                            }
                        }
                        if let Some(k) = borrar {
                            self.prefs.preajustes.remove(k);
                        }
                        if n.uso == Uso::Comic {
                            for (k, p) in crate::manga_ui::PAGINAS.iter().enumerate() {
                                let (w, h, dpi, _) = crate::manga_ui::pagina(k);
                                let sel = n.pagina == Some(k) && n.ancho == w && n.alto == h;
                                let b = egui::Button::selectable(
                                    sel,
                                    format!("{}\nacabado {} × {} mm · {dpi:.0} ppp", p.0, p.2[0], p.2[1]),
                                )
                                .min_size(egui::vec2(240.0, 0.0));
                                if ui.add(b).on_hover_text(format!("{w} × {h} px con sangrado, acabado y marco interior")).clicked() {
                                    n.ancho = w;
                                    n.alto = h;
                                    n.dpi = dpi;
                                    n.pagina = Some(k);
                                }
                            }
                            for &(nombre, w, h, dpi) in crate::manga_ui::DIGITALES {
                                let sel = n.pagina.is_none() && n.ancho == w && n.alto == h;
                                let b = egui::Button::selectable(sel, format!("{nombre}\n{w} × {h} px · {dpi:.0} ppp"))
                                    .min_size(egui::vec2(240.0, 0.0));
                                if ui.add(b).clicked() {
                                    n.ancho = w;
                                    n.alto = h;
                                    n.dpi = dpi;
                                    n.pagina = None;
                                }
                            }
                        }
                        for &(nombre, w, h, dpi) in preajustes(n.uso) {
                            let sel = n.ancho == w && n.alto == h && (n.dpi - dpi).abs() < 0.5;
                            let b = egui::Button::selectable(
                                sel,
                                format!("{nombre}\n{w} × {h} px · {dpi:.0} ppp"),
                            )
                            .min_size(egui::vec2(240.0, 0.0));
                            if ui.add(b).clicked() {
                                n.ancho = w;
                                n.alto = h;
                                n.dpi = dpi;
                                n.pagina = None;
                            }
                        }
                    });
                });
                ui.separator();
                // Ajustes.
                ui.vertical(|ui| {
                    ui.set_width(300.0);
                    egui::Grid::new("nuevo").num_columns(2).spacing([10.0, 8.0]).show(ui, |ui| {
                        ui.label("Nombre");
                        ui.text_edit_singleline(&mut n.nombre);
                        ui.end_row();

                        ui.label("Unidad");
                        egui::ComboBox::from_id_salt("unidad")
                            .selected_text(n.unidad.nombre())
                            .show_ui(ui, |ui| {
                                for u in Unidad::TODAS {
                                    ui.selectable_value(&mut n.unidad, u, u.nombre());
                                }
                            });
                        ui.end_row();

                        let max = gfx::TEXTURA_MAX;
                        let f = n.unidad.px_por(n.dpi);
                        let dec = if n.unidad == Unidad::Px { 0 } else { 2 };
                        for (texto, v) in [(t::N_ANCHO, &mut n.ancho), (t::N_ALTO, &mut n.alto)] {
                            ui.label(texto);
                            let mut x = *v as f64 / f;
                            if ui
                                .add(
                                    egui::DragValue::new(&mut x)
                                        .range(1.0 / f..=max as f64 / f)
                                        .max_decimals(dec)
                                        .speed(if dec == 0 { 1.0 } else { 0.1 })
                                        .suffix(format!(" {}", n.unidad.nombre())),
                                )
                                .changed()
                            {
                                *v = ((x * f).round() as u32).clamp(1, max);
                            }
                            ui.end_row();
                        }
                        ui.label("");
                        if ui
                            .button(format!("{} Girar orientación", ic::ARROWS_CLOCKWISE))
                            .clicked()
                        {
                            std::mem::swap(&mut n.ancho, &mut n.alto);
                        }
                        ui.end_row();

                        ui.label("Resolución");
                        ui.horizontal(|ui| {
                            let mut dpi = n.dpi;
                            ui.add(egui::DragValue::new(&mut dpi).range(10.0..=1200.0).max_decimals(0).suffix(" ppp"));
                            egui::ComboBox::from_id_salt("dpi").selected_text("").width(20.0).show_ui(ui, |ui| {
                                for v in [72.0, 150.0, 300.0, 350.0, 600.0] {
                                    ui.selectable_value(&mut dpi, v, format!("{v:.0} ppp"));
                                }
                            });
                            // En unidades físicas, cambiar la resolución mantiene el tamaño impreso.
                            if (dpi - n.dpi).abs() > f32::EPSILON {
                                if n.unidad != Unidad::Px {
                                    let k = dpi as f64 / n.dpi as f64;
                                    n.ancho = ((n.ancho as f64 * k).round() as u32).clamp(1, max);
                                    n.alto = ((n.alto as f64 * k).round() as u32).clamp(1, max);
                                }
                                n.dpi = dpi;
                            }
                        });
                        ui.end_row();

                        ui.label("Color del papel");
                        ui.horizontal(|ui| {
                            ui.add_enabled_ui(!n.transparente, |ui| {
                                egui::color_picker::color_edit_button_srgba(
                                    ui,
                                    &mut n.papel,
                                    egui::color_picker::Alpha::Opaque,
                                );
                            });
                            ui.checkbox(&mut n.transparente, t::N_TRANSPARENTE);
                        });
                        ui.end_row();

                        ui.label("Capas iniciales");
                        ui.vertical(|ui| {
                            ui.radio_value(&mut n.estructura, Estructura::UnaCapa, "Una capa");
                            ui.radio_value(
                                &mut n.estructura,
                                Estructura::BocetoLineaColor,
                                "Boceto, línea y color",
                            );
                        });
                        ui.end_row();
                    });
                    ui.add_space(6.0);
                    let mm = |px: u32| px as f64 / n.dpi.max(1.0) as f64 * 25.4;
                    let mpx = n.ancho as f64 * n.alto as f64 / 1e6;
                    ui.label(
                        RichText::new(format!(
                            "{} × {} px · {:.1} megapíxeles\nImpreso: {:.0} × {:.0} mm a {:.0} ppp",
                            n.ancho,
                            n.alto,
                            mpx,
                            mm(n.ancho),
                            mm(n.alto),
                            n.dpi
                        ))
                        .small()
                        .color(tema::tenue(ui)),
                    );
                    if mpx > 60.0 {
                        ui.colored_label(tema::AVISO, format!("{} Lienzo muy grande: puede ir lento.", ic::WARNING));
                    }
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut n.nombre_preajuste)
                                .hint_text("Nombre del tamaño")
                                .desired_width(160.0),
                        );
                        if ui
                            .add_enabled(!n.nombre_preajuste.trim().is_empty(), egui::Button::new(format!("{} Guardar tamaño", ic::BOOKMARK_SIMPLE)))
                            .clicked()
                        {
                            self.prefs.preajustes.push(PreajusteDoc {
                                nombre: n.nombre_preajuste.trim().to_string(),
                                ancho: n.ancho,
                                alto: n.alto,
                                dpi: n.dpi,
                            });
                            n.nombre_preajuste.clear();
                            n.uso = Uso::Personalizado;
                        }
                    });
                });
            });
            });
            ui.separator();
            if self.lienzo.modificado {
                ui.colored_label(tema::AVISO, t::N_AVISO_CAMBIOS);
            }
            let (ok, cancelar) = aceptar_cancelar(ui, t::N_CREAR);
            crear = ok;
            seguir = !cancelar;
        });
        if crear {
            if self.lienzo.modificado && !self.confirmar_cambios() {
                return true;
            }
            self.crear_documento(n);
            return false;
        }
        seguir
    }

    pub(crate) fn crear_documento(&mut self, n: &Nuevo) {
        let papel = if n.transparente {
            Color::TRANSPARENT
        } else {
            Color::from_u8(n.papel.r(), n.papel.g(), n.papel.b(), 255)
        };
        let base = Lienzo::nuevo(n.ancho.max(1), n.alto.max(1), papel, n.dpi);
        let mut doc = base.doc;
        if n.estructura == Estructura::BocetoLineaColor {
            doc.layers[0].name = "Color".into();
            let id = doc.new_layer_id();
            doc.layers.push(Layer::raster(id, "Línea"));
            let id = doc.new_layer_id();
            let mut boceto = Layer::raster(id, "Boceto");
            boceto.opacity = 0.5;
            doc.layers.push(boceto);
            doc.active = 2;
        }
        if let Some(k) = n.pagina {
            let (w, h, dpi, g) = crate::manga_ui::pagina(k);
            if (w, h) == (n.ancho, n.alto) && (dpi - n.dpi).abs() < 0.5 {
                doc.guias = Some(g);
            }
        }
        let mut l = Lienzo::desde(doc, None, Guardado::new());
        let nombre = n.nombre.trim();
        if !nombre.is_empty() {
            l.titulo = nombre.to_string();
        }
        self.poner_lienzo(l);
        self.prefs.ultimo_ancho = n.ancho;
        self.prefs.ultimo_alto = n.alto;
        self.prefs.ultimo_dpi = n.dpi;
        self.titulo();
    }

    // ----- Tamaño de imagen y de lienzo -------------------------------------------

    fn dlg_tamano_imagen(&mut self, ctx: &egui::Context, d: &mut TamImagen) -> bool {
        let mut seguir = true;
        centrar(ctx, ventana(sin_puntos(Comando::TamanoImagen.nombre()))).show(ctx, |ui| {
            ui.label(
                RichText::new(format!("Actual: {} × {} px", d.w0, d.h0))
                    .small()
                    .color(tema::tenue(ui)),
            );
            let max = gfx::TEXTURA_MAX;
            egui::Grid::new("tam_img")
                .num_columns(3)
                .spacing([10.0, 8.0])
                .show(ui, |ui| {
                    ui.label(t::N_ANCHO);
                    let mut w = d.ancho;
                    if ui
                        .add(egui::DragValue::new(&mut w).range(1..=max).suffix(" px"))
                        .changed()
                    {
                        d.ancho = w;
                        if d.proporcion {
                            d.alto = ((w as f64 * d.h0 as f64 / d.w0 as f64).round() as u32)
                                .clamp(1, max);
                        }
                    }
                    let mut pc = d.ancho as f64 / d.w0 as f64 * 100.0;
                    if ui
                        .add(
                            egui::DragValue::new(&mut pc)
                                .range(1.0..=1000.0)
                                .max_decimals(1)
                                .suffix(" %"),
                        )
                        .changed()
                    {
                        d.ancho = ((d.w0 as f64 * pc / 100.0).round() as u32).clamp(1, max);
                        if d.proporcion {
                            d.alto = ((d.h0 as f64 * pc / 100.0).round() as u32).clamp(1, max);
                        }
                    }
                    ui.end_row();
                    ui.label(t::N_ALTO);
                    let mut h = d.alto;
                    if ui
                        .add(egui::DragValue::new(&mut h).range(1..=max).suffix(" px"))
                        .changed()
                    {
                        d.alto = h;
                        if d.proporcion {
                            d.ancho = ((h as f64 * d.w0 as f64 / d.h0 as f64).round() as u32)
                                .clamp(1, max);
                        }
                    }
                    let mut pc = d.alto as f64 / d.h0 as f64 * 100.0;
                    if ui
                        .add(
                            egui::DragValue::new(&mut pc)
                                .range(1.0..=1000.0)
                                .max_decimals(1)
                                .suffix(" %"),
                        )
                        .changed()
                    {
                        d.alto = ((d.h0 as f64 * pc / 100.0).round() as u32).clamp(1, max);
                        if d.proporcion {
                            d.ancho = ((d.w0 as f64 * pc / 100.0).round() as u32).clamp(1, max);
                        }
                    }
                    ui.end_row();
                    ui.label("");
                    ui.checkbox(
                        &mut d.proporcion,
                        format!("{} Mantener proporción", ic::LINK),
                    );
                    ui.end_row();
                    ui.label("Resolución");
                    ui.add(
                        egui::DragValue::new(&mut d.dpi)
                            .range(10.0..=1200.0)
                            .max_decimals(0)
                            .suffix(" ppp"),
                    );
                    ui.end_row();
                    ui.label("Interpolación");
                    egui::ComboBox::from_id_salt("interp")
                        .selected_text(match d.interp {
                            Interpolacion::Bilineal => "Suave (bilineal)",
                            _ => "Píxeles nítidos (vecino)",
                        })
                        .show_ui(ui, |ui| {
                            ui.selectable_value(
                                &mut d.interp,
                                Interpolacion::Bilineal,
                                "Suave (bilineal)",
                            );
                            ui.selectable_value(
                                &mut d.interp,
                                Interpolacion::Cercano,
                                "Píxeles nítidos (vecino)",
                            );
                        });
                    ui.end_row();
                });
            let (ok, cancelar) = aceptar_cancelar(ui, "Aceptar");
            if ok {
                if (d.ancho, d.alto) != (d.w0, d.h0) {
                    self.lienzo.tamano_imagen(d.ancho, d.alto, d.dpi, d.interp);
                } else {
                    self.lienzo.doc.dpi = d.dpi;
                }
            }
            seguir = !(ok || cancelar);
        });
        seguir
    }

    fn dlg_tamano_lienzo(&mut self, ctx: &egui::Context, d: &mut TamLienzo) -> bool {
        let mut seguir = true;
        centrar(ctx, ventana(sin_puntos(Comando::TamanoLienzo.nombre()))).show(ctx, |ui| {
            ui.label(
                RichText::new(format!("Actual: {} × {} px", d.w0, d.h0))
                    .small()
                    .color(tema::tenue(ui)),
            );
            let max = gfx::TEXTURA_MAX;
            ui.horizontal_top(|ui| {
                egui::Grid::new("tam_lienzo")
                    .num_columns(2)
                    .spacing([10.0, 8.0])
                    .show(ui, |ui| {
                        ui.label(t::N_ANCHO);
                        ui.add(
                            egui::DragValue::new(&mut d.ancho)
                                .range(1..=max)
                                .suffix(" px"),
                        );
                        ui.end_row();
                        ui.label(t::N_ALTO);
                        ui.add(
                            egui::DragValue::new(&mut d.alto)
                                .range(1..=max)
                                .suffix(" px"),
                        );
                        ui.end_row();
                    });
                ui.add_space(12.0);
                ui.vertical(|ui| {
                    ui.label("Ancla");
                    egui::Grid::new("ancla").spacing([2.0, 2.0]).show(ui, |ui| {
                        for y in 0..3u8 {
                            for x in 0..3u8 {
                                let sel = d.ancla == (x, y);
                                // Como en Photoshop: flechas hacia donde crece el lienzo.
                                let dx = x as i8 - d.ancla.0 as i8;
                                let dy = y as i8 - d.ancla.1 as i8;
                                let flecha = match (dx, dy) {
                                    (0, 0) => ic::CIRCLE,
                                    (-1, -1) => ic::ARROW_UP_LEFT,
                                    (0, -1) => ic::ARROW_UP,
                                    (1, -1) => ic::ARROW_UP_RIGHT,
                                    (-1, 0) => ic::ARROW_LEFT,
                                    (1, 0) => ic::ARROW_RIGHT,
                                    (-1, 1) => ic::ARROW_DOWN_LEFT,
                                    (0, 1) => ic::ARROW_DOWN,
                                    (1, 1) => ic::ARROW_DOWN_RIGHT,
                                    _ => "",
                                };
                                if ui
                                    .add(
                                        egui::Button::new(flecha)
                                            .selected(sel)
                                            .min_size(egui::vec2(26.0, 26.0)),
                                    )
                                    .clicked()
                                {
                                    d.ancla = (x, y);
                                }
                            }
                            ui.end_row();
                        }
                    });
                });
            });
            let (ok, cancelar) = aceptar_cancelar(ui, "Aceptar");
            if ok && (d.ancho, d.alto) != (d.w0, d.h0) {
                let a = (d.ancla.0 as f64 / 2.0, d.ancla.1 as f64 / 2.0);
                self.lienzo.tamano_lienzo(d.ancho, d.alto, a);
            }
            seguir = !(ok || cancelar);
        });
        seguir
    }

    // ----- Filtros y ajustes --------------------------------------------------------

    fn dlg_filtro(
        &mut self,
        ctx: &egui::Context,
        filtro: &mut Filtro,
        mostrado: &mut Option<Filtro>,
        previa: &mut bool,
    ) -> bool {
        let nombre = nombre_filtro(filtro);
        let mut seguir = true;
        let mut resultado = None;
        egui::Window::new(sin_puntos(nombre))
            .collapsible(false)
            .resizable(false)
            .default_pos(
                ctx.content_rect().right_top() + egui::vec2(-self.prefs.ancho_panel - 380.0, 90.0),
            )
            .show(ctx, |ui| {
                ui.set_min_width(300.0);
                controles_filtro(ui, filtro);
                ui.checkbox(previa, "Vista previa");
                let (ok, cancelar) = aceptar_cancelar(ui, "Aplicar");
                if ok {
                    resultado = Some(true);
                } else if cancelar {
                    resultado = Some(false);
                }
            });
        match resultado {
            Some(true) => {
                if *mostrado != Some(*filtro) {
                    self.lienzo.previa_filtro(filtro);
                }
                self.lienzo.confirmar_previa(nombre);
                self.ultimo_filtro = Some((*filtro, nombre));
                seguir = false;
            }
            Some(false) => {
                self.lienzo.cancelar_previa();
                seguir = false;
            }
            None => {
                if *previa {
                    if *mostrado != Some(*filtro) {
                        // Si no se puede editar la capa, el diálogo no tiene sentido.
                        if !self.lienzo.previa_filtro(filtro) {
                            return false;
                        }
                        *mostrado = Some(*filtro);
                    }
                } else if mostrado.take().is_some() {
                    self.lienzo.cancelar_previa();
                }
            }
        }
        seguir
    }

    fn dlg_seleccion(&mut self, ctx: &egui::Context, modo: ModSeleccion, px: &mut f32) -> bool {
        let titulo = match modo {
            ModSeleccion::Expandir => Comando::SelExpandir.nombre(),
            ModSeleccion::Contraer => Comando::SelContraer.nombre(),
            ModSeleccion::Calar => Comando::SelCalar.nombre(),
        };
        let mut seguir = true;
        centrar(ctx, ventana(sin_puntos(titulo))).show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(if modo == ModSeleccion::Calar {
                    "Radio"
                } else {
                    "Píxeles"
                });
                ui.add(
                    egui::DragValue::new(px)
                        .range(1.0..=250.0)
                        .max_decimals(0)
                        .suffix(" px"),
                );
            });
            let (ok, cancelar) = aceptar_cancelar(ui, "Aceptar");
            if ok {
                let v = *px;
                self.lienzo.modificar_seleccion(|m, b| match modo {
                    ModSeleccion::Expandir => m.grow(v.round() as i32, b),
                    ModSeleccion::Contraer => m.grow(-(v.round() as i32), b),
                    ModSeleccion::Calar => m.feather(v, b),
                });
            }
            seguir = !(ok || cancelar);
        });
        seguir
    }

    fn dlg_propiedades(
        &mut self,
        ctx: &egui::Context,
        i: usize,
        props: &mut LayerProps,
        antes: &LayerProps,
    ) -> bool {
        if i >= self.lienzo.doc.layers.len() {
            return false;
        }
        let mut seguir = true;
        let mut cambio = false;
        centrar(ctx, ventana(sin_puntos(Comando::CapaPropiedades.nombre()))).show(ctx, |ui| {
            egui::Grid::new("props")
                .num_columns(2)
                .spacing([10.0, 8.0])
                .show(ui, |ui| {
                    ui.label("Nombre");
                    cambio |= ui.text_edit_singleline(&mut props.name).changed();
                    ui.end_row();
                    ui.label("Modo de fusión");
                    cambio |= combo_fusion(
                        ui,
                        "fusion_props",
                        &mut props.blend,
                        props.kind != inkora_core::LayerKind::Raster,
                    );
                    ui.end_row();
                    let mut o = props.opacity * 100.0;
                    ui.label("Opacidad");
                    if ui
                        .add(
                            egui::Slider::new(&mut o, 0.0..=100.0)
                                .max_decimals(0)
                                .suffix(" %"),
                        )
                        .changed()
                    {
                        props.opacity = o / 100.0;
                        cambio = true;
                    }
                    ui.end_row();
                    ui.label("Etiqueta");
                    ui.horizontal(|ui| {
                        for (k, c) in ETIQUETAS.iter().enumerate() {
                            let sel = props.label as usize == k;
                            let (r, resp) = ui
                                .allocate_exact_size(egui::vec2(18.0, 18.0), egui::Sense::click());
                            if k == 0 {
                                ui.painter().rect_stroke(
                                    r.shrink(2.0),
                                    3.0,
                                    (1.0, Color32::GRAY),
                                    egui::StrokeKind::Inside,
                                );
                            } else {
                                ui.painter().rect_filled(r.shrink(2.0), 3.0, *c);
                            }
                            if sel {
                                ui.painter().rect_stroke(
                                    r,
                                    3.0,
                                    (1.5, Color32::WHITE),
                                    egui::StrokeKind::Inside,
                                );
                            }
                            if resp.clicked() {
                                props.label = k as u8;
                                cambio = true;
                            }
                        }
                    });
                    ui.end_row();
                    ui.label("");
                    ui.vertical(|ui| {
                        cambio |= ui.checkbox(&mut props.clip, "Máscara de recorte").changed();
                        cambio |= ui
                            .checkbox(&mut props.lock_alpha, "Bloquear píxeles transparentes")
                            .changed();
                        cambio |= ui.checkbox(&mut props.locked, "Bloquear capa").changed();
                        cambio |= ui
                            .checkbox(&mut props.reference, "Capa de referencia")
                            .changed();
                    });
                    ui.end_row();
                });
            let (ok, cancelar) = aceptar_cancelar(ui, "Aceptar");
            if ok {
                self.lienzo.props_en_vivo(i, props);
                self.lienzo.registrar_props(i, antes.clone());
                seguir = false;
            } else if cancelar {
                self.lienzo.props_en_vivo(i, antes);
                seguir = false;
            }
        });
        if seguir && cambio {
            self.lienzo.props_en_vivo(i, props);
        }
        seguir
    }

    // ----- Preferencias -----------------------------------------------------------------

    fn dlg_preferencias(&mut self, ctx: &egui::Context, p: &mut Preferencias) -> bool {
        let mut seguir = true;
        let mut aplicar = false;
        centrar(ctx, ventana(sin_puntos(Comando::Preferencias.nombre()))).show(ctx, |ui| {
            ui.set_min_width(460.0);
            egui::CollapsingHeader::new(RichText::new(format!("{} Interfaz", ic::LAYOUT)).strong())
                .default_open(true)
                .show(ui, |ui| {
                    egui::Grid::new("pref_ui")
                        .num_columns(2)
                        .spacing([12.0, 8.0])
                        .show(ui, |ui| {
                            ui.label("Tema");
                            ui.horizontal(|ui| {
                                ui.selectable_value(
                                    &mut p.tema,
                                    Tema::Oscuro,
                                    format!("{} Oscuro", ic::MOON),
                                );
                                ui.selectable_value(
                                    &mut p.tema,
                                    Tema::Medio,
                                    format!("{} Medio", ic::CIRCLE_HALF),
                                );
                                ui.selectable_value(
                                    &mut p.tema,
                                    Tema::Claro,
                                    format!("{} Claro", ic::SUN),
                                );
                            });
                            ui.end_row();
                            ui.label("Tamaño de la interfaz");
                            let mut e = p.escala * 100.0;
                            if ui
                                .add(
                                    egui::Slider::new(&mut e, 75.0..=200.0)
                                        .step_by(5.0)
                                        .suffix(" %"),
                                )
                                .drag_stopped()
                                || ui.input(|i| i.pointer.any_released())
                                    && (e / 100.0 - p.escala).abs() > 1e-3
                            {
                                p.escala = e / 100.0;
                            }
                            ui.end_row();
                            ui.label("Fondo del área de trabajo");
                            ui.add(egui::Slider::new(&mut p.fondo_trabajo, 0..=230));
                            ui.end_row();
                            ui.label("Cursor del pincel");
                            egui::ComboBox::from_id_salt("cursor")
                                .selected_text(nombre_cursor(p.cursor))
                                .show_ui(ui, |ui| {
                                    for c in [
                                        EstiloCursor::Contorno,
                                        EstiloCursor::ContornoCruz,
                                        EstiloCursor::Cruz,
                                        EstiloCursor::Punto,
                                    ] {
                                        ui.selectable_value(&mut p.cursor, c, nombre_cursor(c));
                                    }
                                });
                            ui.end_row();
                            ui.label("");
                            ui.checkbox(
                                &mut p.cursor_al_pintar,
                                "Mostrar el contorno mientras pinto",
                            );
                            ui.end_row();
                        });
                });
            egui::CollapsingHeader::new(
                RichText::new(format!("{} Tableta: curva de presión", ic::PEN_NIB)).strong(),
            )
            .default_open(true)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    editor_curva(ui, &mut p.curva);
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new("Arrastra los puntos.\nDoble clic: añadir o quitar.")
                                .small()
                                .color(tema::tenue(ui)),
                        );
                        ui.add_space(6.0);
                        for (nombre, puntos) in [
                            ("Lineal", vec![(0.0, 0.0), (1.0, 1.0)]),
                            ("Suave", vec![(0.0, 0.0), (0.5, 0.25), (1.0, 1.0)]),
                            ("Firme", vec![(0.0, 0.0), (0.4, 0.65), (1.0, 1.0)]),
                            ("Muy firme", vec![(0.0, 0.0), (0.25, 0.7), (1.0, 1.0)]),
                        ] {
                            if ui.button(nombre).clicked() {
                                p.curva = puntos;
                            }
                        }
                    });
                });
                ui.add_space(4.0);
                ui.checkbox(
                    &mut p.presion_raton,
                    "Simular la presión con el ratón (trazos que entran y salen afilados)",
                )
                .on_hover_text(
                    "Con el ratón, o con un lápiz que no envía presión, el grosor sigue \
                     a la velocidad y los pinceles conservan su carácter.",
                );
            });
            egui::CollapsingHeader::new(
                RichText::new(format!("{} Actualizaciones", ic::ROCKET_LAUNCH)).strong(),
            )
            .show(ui, |ui| {
                ui.checkbox(
                    &mut p.buscar_actualizaciones,
                    "Buscar versiones nuevas al abrir Inkora (como mucho una vez al día)",
                );
                ui.label("Dirección de las versiones (vacía: la de fábrica)");
                ui.add(
                    egui::TextEdit::singleline(&mut p.fuente_actualizaciones)
                        .hint_text(crate::actualizar::FUENTE_POR_DEFECTO)
                        .desired_width(f32::INFINITY),
                )
                .on_hover_text(
                    "La última versión de GitHub Releases o un JSON propio con \
                     «version», «url» (del instalador) y «notas».",
                );
            });
            egui::CollapsingHeader::new(
                RichText::new(format!("{} Rendimiento", ic::LIGHTNING)).strong(),
            )
            .default_open(false)
            .show(ui, |ui| {
                egui::Grid::new("pref_rend")
                    .num_columns(2)
                    .spacing([12.0, 8.0])
                    .show(ui, |ui| {
                        ui.label("Memoria del historial");
                        ui.add(
                            egui::Slider::new(&mut p.historial_mb, 64..=16384)
                                .logarithmic(true)
                                .suffix(" MB"),
                        );
                        ui.end_row();
                        ui.label("Pasos para deshacer");
                        ui.add(egui::Slider::new(&mut p.historial_pasos, 10..=250))
                            .on_hover_text("Cuántas veces se puede pulsar Ctrl+Z (como mucho 250)");
                        ui.end_row();
                        ui.label("");
                        ui.checkbox(
                            &mut p.gpu_dedicada,
                            "Usar la tarjeta gráfica dedicada (al reiniciar)",
                        );
                        ui.end_row();
                    });
            });
            egui::CollapsingHeader::new(
                RichText::new(format!("{} Archivos", ic::FLOPPY_DISK)).strong(),
            )
            .default_open(false)
            .show(ui, |ui| {
                egui::Grid::new("pref_arch")
                    .num_columns(2)
                    .spacing([12.0, 8.0])
                    .show(ui, |ui| {
                        ui.label("Copia de seguridad cada");
                        ui.add(egui::Slider::new(&mut p.autoguardado_min, 0..=30).suffix(" min"));
                        ui.end_row();
                        ui.label("");
                        ui.label(
                            RichText::new("0 = desactivada")
                                .small()
                                .color(tema::tenue(ui)),
                        );
                        ui.end_row();
                        ui.label("Pinceles del usuario");
                        if ui
                            .button(format!("{} Abrir carpeta", ic::FOLDER_OPEN))
                            .clicked()
                        {
                            let d = inkora_io::pinceles::carpeta_usuario();
                            let _ = std::fs::create_dir_all(&d);
                            abrir_en_explorador(&d);
                        }
                        ui.end_row();
                        ui.label("Archivos recientes");
                        if ui.button(format!("{} Vaciar lista", ic::TRASH)).clicked() {
                            p.recientes.clear();
                        }
                        ui.end_row();
                    });
            });
            ui.horizontal(|ui| {
                if ui
                    .button(format!(
                        "{} Valores de fábrica",
                        ic::ARROW_COUNTER_CLOCKWISE
                    ))
                    .clicked()
                {
                    let conservar = (
                        p.recientes.clone(),
                        p.preajustes.clone(),
                        p.atajos.clone(),
                        p.ajustes_pinceles.clone(),
                    );
                    *p = Preferencias::default();
                    (p.recientes, p.preajustes, p.atajos, p.ajustes_pinceles) = conservar;
                }
            });
            let (ok, cancelar) = aceptar_cancelar(ui, "Aceptar");
            aplicar = ok;
            seguir = !(ok || cancelar);
        });
        if aplicar {
            self.aplicar_preferencias(p);
        }
        seguir
    }

    fn aplicar_preferencias(&mut self, p: &Preferencias) {
        let mut nueva = p.clone();
        // Lo que no se edita en el diálogo se conserva tal y como está ahora.
        nueva.ultimo_ancho = self.prefs.ultimo_ancho;
        nueva.ultimo_alto = self.prefs.ultimo_alto;
        nueva.ultimo_dpi = self.prefs.ultimo_dpi;
        nueva.carpeta = self.prefs.carpeta.clone();
        self.prefs = nueva;
        self.herramientas.curva = PressureCurve::new(self.prefs.curva.clone());
        tema::aplicar(&self.ctx, &self.prefs);
        self.aplicar_historial();
        self.auto.intervalo =
            std::time::Duration::from_secs(self.prefs.autoguardado_min.max(1) as u64 * 60);
        self.auto.activo = self.prefs.autoguardado_min > 0;
        self.guardar_prefs();
    }

    pub(crate) fn abrir_preferencias(&mut self) {
        let mut p = self.prefs.clone();
        p.curva = self.herramientas.curva.points().to_vec();
        self.dialogo = Some(Dialogo::Preferencias(Box::new(p)));
    }

    // ----- Atajos ----------------------------------------------------------------------------

    fn dlg_atajos(&mut self, ctx: &egui::Context, e: &mut EditorAtajos) -> bool {
        let mut abierto = true;
        // Grabando: la siguiente tecla (con sus modificadores) es el atajo.
        if let Some(c) = e.capturando {
            let pulsada = ctx.input(|i| {
                i.events.iter().find_map(|ev| match ev {
                    egui::Event::Key {
                        key,
                        pressed: true,
                        modifiers,
                        ..
                    } => Some((*key, *modifiers)),
                    _ => None,
                })
            });
            if let Some((k, m)) = pulsada {
                if k == egui::Key::Escape && !m.any() {
                    e.capturando = None;
                } else {
                    let a = Atajo::de_evento(k, m);
                    e.aviso = self
                        .atajos
                        .liberar(&a)
                        .filter(|o| *o != c)
                        .map(|o| format!("{} se quitó de «{}».", a.texto(), o.nombre()));
                    let mut lista = self.atajos.de(c).to_vec();
                    lista.push(a);
                    self.atajos.poner(c, lista);
                    e.capturando = None;
                }
            }
        }
        egui::Window::new(sin_puntos(Comando::EditarAtajos.nombre()))
            .collapsible(false)
            .default_size([560.0, 560.0])
            .open(&mut abierto)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(ic::MAGNIFYING_GLASS);
                    ui.add(
                        egui::TextEdit::singleline(&mut e.buscar)
                            .hint_text("Buscar comando o tecla")
                            .desired_width(260.0),
                    );
                    if ui
                        .button(format!("{} Restablecer todos", ic::ARROW_COUNTER_CLOCKWISE))
                        .clicked()
                    {
                        self.atajos = Atajos::new(&Default::default());
                        e.aviso = None;
                    }
                });
                if let Some(a) = &e.aviso {
                    ui.colored_label(tema::AVISO, a);
                }
                if e.capturando.is_some() {
                    ui.colored_label(
                        tema::ACENTO,
                        "Pulsa la combinación de teclas… (Esc para cancelar)",
                    );
                }
                ui.separator();
                let filtro = e.buscar.to_lowercase();
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        for cat in Categoria::TODAS {
                            let lista: Vec<Comando> = Comando::TODOS
                                .iter()
                                .copied()
                                .filter(|c| c.categoria() == cat)
                                .filter(|c| {
                                    filtro.is_empty()
                                        || c.nombre().to_lowercase().contains(&filtro)
                                        || self
                                            .atajos
                                            .de(*c)
                                            .iter()
                                            .any(|a| a.texto().to_lowercase().contains(&filtro))
                                })
                                .collect();
                            if lista.is_empty() {
                                continue;
                            }
                            ui.add_space(4.0);
                            ui.label(RichText::new(cat.nombre()).strong().color(tema::ACENTO));
                            egui::Grid::new(("atajos", cat as u8))
                                .num_columns(2)
                                .striped(true)
                                .min_col_width(240.0)
                                .show(ui, |ui| {
                                    for c in lista {
                                        ui.label(format!("{}  {}", c.icono(), c.nombre()));
                                        ui.horizontal(|ui| {
                                            let mut quitar = None;
                                            for (k, a) in self.atajos.de(c).iter().enumerate() {
                                                if ui
                                                    .button(RichText::new(a.texto()).monospace())
                                                    .on_hover_text("Clic para quitar este atajo")
                                                    .clicked()
                                                {
                                                    quitar = Some(k);
                                                }
                                            }
                                            if let Some(k) = quitar {
                                                let mut l = self.atajos.de(c).to_vec();
                                                l.remove(k);
                                                self.atajos.poner(c, l);
                                            }
                                            let grabando = e.capturando == Some(c);
                                            if ui
                                                .add(egui::Button::selectable(grabando, ic::PLUS))
                                                .on_hover_text("Añadir un atajo")
                                                .clicked()
                                            {
                                                e.capturando =
                                                    if grabando { None } else { Some(c) };
                                            }
                                            let fabrica: Vec<Atajo> = c
                                                .atajos_fabrica()
                                                .iter()
                                                .filter_map(|s| Atajo::leer(s))
                                                .collect();
                                            if self.atajos.de(c) != fabrica.as_slice()
                                                && ui
                                                    .small_button(ic::ARROW_COUNTER_CLOCKWISE)
                                                    .on_hover_text("Volver al de fábrica")
                                                    .clicked()
                                            {
                                                for a in &fabrica {
                                                    self.atajos.liberar(a);
                                                }
                                                self.atajos.poner(c, fabrica);
                                            }
                                        });
                                        ui.end_row();
                                    }
                                });
                        }
                    });
            });
        if !abierto {
            self.guardar_prefs();
        }
        abierto
    }

    // ----- Ventanas informativas ---------------------------------------------------------------

    fn dlg_recuperar(&mut self, ctx: &egui::Context) {
        if self.recuperables.is_empty() {
            return;
        }
        let mut recuperar = None;
        let mut descartar = None;
        let mut todo = false;
        centrar(ctx, ventana(t::R_TITULO)).show(ctx, |ui| {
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
            let r = self.recuperables.remove(i);
            self.abrir(&r.ruta, true);
        } else if let Some(i) = descartar {
            let r = self.recuperables.remove(i);
            inkora_io::borrar_recuperacion(&r.ruta);
        } else if todo {
            for r in self.recuperables.drain(..) {
                inkora_io::borrar_recuperacion(&r.ruta);
            }
        }
    }

    fn dlg_lista_atajos(&mut self, ctx: &egui::Context) {
        if !self.ver_atajos {
            return;
        }
        let mut editar = false;
        egui::Window::new(format!("{} {}", ic::KEYBOARD, Comando::VerAtajos.nombre()))
            .collapsible(false)
            .default_size([620.0, 560.0])
            .pivot(egui::Align2::CENTER_CENTER)
            .default_pos(ctx.content_rect().center())
            .open(&mut self.ver_atajos)
            .show(ctx, |ui| {
                if ui
                    .button(format!("{} Personalizar atajos…", ic::GEAR))
                    .clicked()
                {
                    editar = true;
                }
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.label(
                            RichText::new("Con el ratón y el lápiz")
                                .strong()
                                .color(tema::ACENTO),
                        );
                        egui::Grid::new("gestos")
                            .striped(true)
                            .num_columns(2)
                            .show(ui, |ui| {
                                for (k, d) in t::GESTOS {
                                    ui.label(RichText::new(*k).monospace());
                                    ui.label(*d);
                                    ui.end_row();
                                }
                            });
                        for cat in Categoria::TODAS {
                            ui.add_space(6.0);
                            ui.label(RichText::new(cat.nombre()).strong().color(tema::ACENTO));
                            egui::Grid::new(("lista", cat as u8))
                                .striped(true)
                                .num_columns(2)
                                .min_col_width(180.0)
                                .show(ui, |ui| {
                                    for &c in Comando::TODOS.iter().filter(|c| c.categoria() == cat)
                                    {
                                        let a = self.atajos.de(c);
                                        if a.is_empty() {
                                            continue;
                                        }
                                        let txt: Vec<String> = a.iter().map(Atajo::texto).collect();
                                        ui.label(RichText::new(txt.join("  ·  ")).monospace());
                                        ui.label(c.nombre());
                                        ui.end_row();
                                    }
                                });
                        }
                    });
            });
        if editar {
            self.ver_atajos = false;
            self.dialogo = Some(Dialogo::atajos());
        }
    }

    fn dlg_acerca(&mut self, ctx: &egui::Context) {
        if !self.ver_acerca {
            return;
        }
        centrar(ctx, ventana(t::M_ACERCA))
            .open(&mut self.ver_acerca)
            .show(ctx, |ui| {
                ui.vertical_centered(|ui| {
                    ui.heading(RichText::new(t::NOMBRE_APP).size(28.0).strong());
                    ui.label(format!("{} {}", t::VERSION, env!("CARGO_PKG_VERSION")));
                    ui.label(t::LEMA);
                    ui.add_space(8.0);
                    ui.label(RichText::new(t::CREDITOS).small().color(tema::tenue(ui)));
                });
            });
    }
}

/// Colores de las etiquetas de capa (0 = ninguna).
pub const ETIQUETAS: [Color32; 8] = [
    Color32::TRANSPARENT,
    Color32::from_rgb(220, 80, 80),
    Color32::from_rgb(235, 150, 60),
    Color32::from_rgb(225, 205, 70),
    Color32::from_rgb(100, 190, 100),
    Color32::from_rgb(80, 160, 230),
    Color32::from_rgb(150, 110, 220),
    Color32::from_rgb(150, 150, 150),
];

/// Lista de modos de fusión. Devuelve si cambió.
pub fn combo_fusion(ui: &mut egui::Ui, id: &str, m: &mut BlendMode, carpeta: bool) -> bool {
    use BlendMode::*;
    // Separados en grupos, como en Photoshop.
    const GRUPOS: &[&[BlendMode]] = &[
        &[Normal],
        &[Darken, Multiply, ColorBurn, LinearBurn, DarkerColor],
        &[Lighten, Screen, ColorDodge, LinearDodge, LighterColor],
        &[
            Overlay,
            SoftLight,
            HardLight,
            VividLight,
            LinearLight,
            PinLight,
            HardMix,
        ],
        &[Difference, Exclusion, Subtract, Divide],
        &[Hue, Saturation, Color, Luminosity],
    ];
    let antes = *m;
    egui::ComboBox::from_id_salt(id)
        .selected_text(m.nombre())
        .height(480.0)
        .show_ui(ui, |ui| {
            if carpeta {
                ui.selectable_value(m, PassThrough, PassThrough.nombre());
            }
            for (k, g) in GRUPOS.iter().enumerate() {
                if k > 0 {
                    ui.separator();
                }
                for &b in *g {
                    ui.selectable_value(m, b, b.nombre());
                }
            }
        });
    *m != antes
}

fn nombre_cursor(c: EstiloCursor) -> &'static str {
    match c {
        EstiloCursor::Contorno => "Contorno del pincel",
        EstiloCursor::ContornoCruz => "Contorno y cruz",
        EstiloCursor::Cruz => "Cruz de precisión",
        EstiloCursor::Punto => "Punto",
    }
}

/// Editor gráfico de la curva de presión.
fn editor_curva(ui: &mut egui::Ui, puntos: &mut Vec<(f32, f32)>) {
    let lado = 180.0;
    let (r, resp) = ui.allocate_exact_size(egui::vec2(lado, lado), egui::Sense::click_and_drag());
    let p = ui.painter_at(r.expand(4.0));
    p.rect_filled(r, 4.0, ui.visuals().extreme_bg_color);
    for k in 1..4 {
        let f = k as f32 / 4.0;
        let c = ui.visuals().weak_text_color().gamma_multiply(0.3);
        p.line_segment(
            [
                r.lerp_inside(egui::vec2(f, 0.0)),
                r.lerp_inside(egui::vec2(f, 1.0)),
            ],
            (1.0, c),
        );
        p.line_segment(
            [
                r.lerp_inside(egui::vec2(0.0, f)),
                r.lerp_inside(egui::vec2(1.0, f)),
            ],
            (1.0, c),
        );
    }
    let a_pant = |(x, y): (f32, f32)| r.lerp_inside(egui::vec2(x, 1.0 - y));
    let de_pant = |q: egui::Pos2| {
        (
            ((q.x - r.min.x) / r.width()).clamp(0.0, 1.0),
            (1.0 - (q.y - r.min.y) / r.height()).clamp(0.0, 1.0),
        )
    };
    let curva = PressureCurve::new(puntos.clone());
    let linea: Vec<egui::Pos2> = (0..=60)
        .map(|k| {
            let x = k as f32 / 60.0;
            a_pant((x, curva.eval(x)))
        })
        .collect();
    p.add(egui::Shape::line(linea, (2.0, tema::ACENTO)));
    let id = resp.id.with("arrastrando");
    let mut arrastrando: Option<usize> = ui.data(|d| d.get_temp(id));
    if let Some(pos) = resp.interact_pointer_pos() {
        if resp.drag_started() || resp.double_clicked() {
            arrastrando = puntos.iter().position(|q| a_pant(*q).distance(pos) < 10.0);
        }
        if resp.double_clicked() {
            match arrastrando {
                Some(k) if k > 0 && k + 1 < puntos.len() => {
                    puntos.remove(k);
                }
                None => {
                    puntos.push(de_pant(pos));
                    puntos.sort_by(|a, b| a.0.total_cmp(&b.0));
                }
                _ => {}
            }
            arrastrando = None;
        } else if let Some(k) = arrastrando
            && resp.dragged()
        {
            let (mut x, y) = de_pant(pos);
            // Los extremos solo se mueven en vertical; los demás, entre sus vecinos.
            if k == 0 {
                x = 0.0;
            } else if k + 1 == puntos.len() {
                x = 1.0;
            } else {
                x = x.clamp(puntos[k - 1].0 + 0.01, puntos[k + 1].0 - 0.01);
            }
            puntos[k] = (x, y);
        }
    }
    if resp.drag_stopped() {
        arrastrando = None;
    }
    ui.data_mut(|d| d.insert_temp(id, arrastrando));
    for q in puntos.iter() {
        p.circle_filled(a_pant(*q), 4.5, Color32::WHITE);
        p.circle_stroke(a_pant(*q), 4.5, (1.0, Color32::BLACK));
    }
}

/// Abre una carpeta en el explorador de archivos.
pub fn abrir_en_explorador(d: &std::path::Path) {
    #[cfg(windows)]
    let r = std::process::Command::new("explorer").arg(d).spawn();
    #[cfg(not(windows))]
    let r = std::process::Command::new("xdg-open").arg(d).spawn();
    if let Err(e) = r {
        log::warn!("No se pudo abrir {}: {e}", d.display());
    }
}
