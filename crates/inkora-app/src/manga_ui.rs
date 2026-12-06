//! Cómic y manga en la interfaz: el diálogo de los generadores (tramas,
//! líneas de efecto y viñetas) y el panel desplegable de preajustes.

use egui::{Color32, RichText};
use inkora_core::filters::Resultado;
use inkora_core::manga::{self, Concentracion, TRAMAS, TipoTrama, Trama, Velocidad, Vinetas};
use inkora_core::{Color, Guias, IRect};

use crate::app::Activa;
use crate::comandos::Comando;
use crate::dialogos::{Dialogo, Uso};
use crate::iconos as ic;
use crate::lienzo::Lienzo;
use crate::tema;

/// Páginas de cómic y manga con guías de impresión (medidas en mm):
/// (nombre, lienzo con sangrado, acabado, marco interior, ppp).
/// (nombre, lienzo, acabado, marco, ppp)
pub type Pagina = (&'static str, [f32; 2], [f32; 2], [f32; 2], f32);

pub const PAGINAS: &[Pagina] = &[
    (
        "Manga comercial B4",
        [257.0, 364.0],
        [220.0, 310.0],
        [180.0, 270.0],
        600.0,
    ),
    (
        "Manga comercial A4 (acabado B5)",
        [210.0, 297.0],
        [182.0, 257.0],
        [150.0, 220.0],
        600.0,
    ),
    (
        "Doujinshi B5 (sangrado 3 mm)",
        [188.0, 263.0],
        [182.0, 257.0],
        [150.0, 220.0],
        600.0,
    ),
    (
        "Doujinshi A5 (sangrado 3 mm)",
        [154.0, 216.0],
        [148.0, 210.0],
        [120.0, 180.0],
        600.0,
    ),
    (
        "Tankōbon B6",
        [134.0, 188.0],
        [128.0, 182.0],
        [105.0, 155.0],
        600.0,
    ),
    (
        "Cómic americano",
        [174.6, 265.1],
        [168.3, 258.8],
        [152.4, 241.3],
        400.0,
    ),
    (
        "Novela gráfica 6 × 9 in",
        [158.8, 235.0],
        [152.4, 228.6],
        [139.7, 209.6],
        400.0,
    ),
    (
        "Álbum europeo A4",
        [216.0, 303.0],
        [210.0, 297.0],
        [190.0, 270.0],
        400.0,
    ),
    (
        "Cómic de bolsillo A6",
        [111.0, 154.0],
        [105.0, 148.0],
        [90.0, 130.0],
        600.0,
    ),
    (
        "Yonkoma B5",
        [188.0, 263.0],
        [182.0, 257.0],
        [140.0, 220.0],
        600.0,
    ),
];

/// Formatos digitales sin guías: (nombre, ancho, alto, ppp).
pub const DIGITALES: &[(&str, u32, u32, f32)] = &[
    ("Webtoon (tramo 800 × 1280)", 800, 1280, 72.0),
    ("Webtoon largo (800 × 12800)", 800, 12800, 72.0),
    ("Tapas (940 × 4000)", 940, 4000, 72.0),
    ("Tira cómica horizontal", 3000, 1000, 300.0),
    ("Storyboard 16:9", 1920, 1080, 72.0),
    ("Viñeta para redes 1080 × 1350", 1080, 1350, 150.0),
    ("Carrusel cuadrado 1080 × 1080", 1080, 1080, 150.0),
    ("Historia vertical 1080 × 1920", 1080, 1920, 150.0),
];

fn mm(v: f32, dpi: f32) -> f32 {
    v / 25.4 * dpi
}

/// Lienzo en píxeles y guías centradas para una página de [`PAGINAS`].
pub fn pagina(i: usize) -> (u32, u32, f32, Guias) {
    let (_, lienzo, acabado, marco, dpi) = PAGINAS[i];
    let w = mm(lienzo[0], dpi).round() as u32;
    let h = mm(lienzo[1], dpi).round() as u32;
    (w, h, dpi, guias_centradas(w, h, dpi, acabado, marco))
}

pub fn guias_centradas(w: u32, h: u32, dpi: f32, acabado: [f32; 2], marco: [f32; 2]) -> Guias {
    let caja = |m: [f32; 2]| {
        let (bw, bh) = (mm(m[0], dpi).round() as i32, mm(m[1], dpi).round() as i32);
        let x0 = (w as i32 - bw) / 2;
        let y0 = (h as i32 - bh) / 2;
        IRect::new(x0, y0, x0 + bw, y0 + bh)
    };
    Guias {
        acabado: caja(acabado),
        marco: caja(marco),
    }
}

/// Las líneas de efecto preparadas: (nombre, generador).
fn efectos(l: &Lienzo) -> Vec<(&'static str, Gen)> {
    let mut v = Vec::new();
    let base = Gen::concentracion(l);
    if let Gen::Concentracion(c) = base {
        v.push(("Concentración suave", Gen::Concentracion(c)));
        v.push((
            "Concentración intensa",
            Gen::Concentracion(Concentracion {
                cantidad: c.cantidad * 2,
                grosor: c.grosor * 1.6,
                irregular: 0.8,
                ..c
            }),
        ));
        v.push((
            "Sorpresa (centro amplio)",
            Gen::Concentracion(Concentracion {
                radio: (c.radio.0 * 1.6, c.radio.1 * 1.6),
                cantidad: c.cantidad / 2,
                grosor: c.grosor * 0.8,
                irregular: 0.2,
                ..c
            }),
        ));
        v.push((
            "Destello blanco",
            Gen::Concentracion(Concentracion {
                color: Color::WHITE,
                grosor: c.grosor * 1.3,
                ..c
            }),
        ));
    }
    if let Gen::Velocidad(s) = Gen::velocidad() {
        v.push(("Velocidad horizontal", Gen::Velocidad(s)));
        v.push((
            "Velocidad diagonal",
            Gen::Velocidad(Velocidad { angulo: -30.0, ..s }),
        ));
        v.push((
            "Caída (vertical)",
            Gen::Velocidad(Velocidad { angulo: 90.0, ..s }),
        ));
        v.push((
            "Velocidad densa",
            Gen::Velocidad(Velocidad {
                cantidad: s.cantidad * 3,
                grosor: s.grosor * 0.6,
                ..s
            }),
        ));
        v.push((
            "Estela de un lado",
            Gen::Velocidad(Velocidad {
                dos_puntas: false,
                largo: 0.35,
                ..s
            }),
        ));
    }
    v
}

#[derive(Clone, Debug, PartialEq)]
pub struct VinetasUi {
    pub distribucion: usize,
    pub v: Vinetas,
    /// Inclinación en fracción del ancho del marco.
    pub inclinacion: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Gen {
    Trama(Trama),
    Concentracion(Concentracion),
    Velocidad(Velocidad),
    Vinetas(VinetasUi),
}

impl Gen {
    pub fn trama_por_defecto() -> Self {
        Gen::Trama(Trama {
            tipo: TipoTrama::Puntos,
            lpi: 60.0,
            angulo: 45.0,
            densidad: 0.3,
            color: Color::BLACK,
        })
    }

    pub fn trama_preajuste(i: usize) -> Self {
        let (_, tipo, lpi, densidad, angulo) = TRAMAS[i];
        Gen::Trama(Trama {
            tipo,
            lpi,
            angulo,
            densidad,
            color: Color::BLACK,
        })
    }

    /// Centrada en la selección (si hay) o en el lienzo.
    pub fn concentracion(l: &Lienzo) -> Self {
        let b = l.doc.bounds();
        let base = b.width().min(b.height()) as f32;
        let (centro, radio) = match l.doc.selection.as_ref().map(|m| m.bounds()) {
            Some(r) if r.width() > 4 && r.height() > 4 => (
                ((r.x0 + r.x1) as f32 * 0.5, (r.y0 + r.y1) as f32 * 0.5),
                (r.width() as f32 * 0.5, r.height() as f32 * 0.5),
            ),
            _ => (
                (b.width() as f32 * 0.5, b.height() as f32 * 0.5),
                (base * 0.22, base * 0.16),
            ),
        };
        Gen::Concentracion(Concentracion {
            centro,
            radio,
            cantidad: 160,
            grosor: (base * 0.012).max(2.0),
            irregular: 0.5,
            semilla: 1,
            color: Color::BLACK,
        })
    }

    pub fn velocidad() -> Self {
        Gen::Velocidad(Velocidad {
            angulo: 0.0,
            cantidad: 140,
            grosor: 6.0,
            largo: 0.45,
            dos_puntas: true,
            semilla: 1,
            color: Color::BLACK,
        })
    }

    /// Viñetas con la distribución `i` de [`manga::distribuciones`].
    pub fn vinetas(l: &Lienzo, i: usize) -> Self {
        let d = &l.doc;
        let dpi = d.dpi.max(1.0);
        let lista = manga::distribuciones();
        let i = i.min(lista.len() - 1);
        let marco = d.guias.map(|g| g.marco).unwrap_or_else(|| {
            let m = (d.width.min(d.height) as f32 * 0.06) as i32;
            IRect::new(m, m, d.width as i32 - m, d.height as i32 - m)
        });
        let pl = lista[i].clone();
        let incl = pl.inclinacion;
        Gen::Vinetas(VinetasUi {
            distribucion: i,
            inclinacion: incl,
            v: Vinetas {
                marco,
                filas: pl.filas,
                insertos: pl.insertos,
                hueco_filas: mm(4.0, dpi).max(6.0),
                hueco_columnas: mm(2.0, dpi).max(4.0),
                grosor: mm(0.5, dpi).max(2.0),
                inclinacion: incl * marco.width() as f32,
                rellenar_fuera: true,
                color: Color::BLACK,
            },
        })
    }

    pub fn nombre(&self) -> &'static str {
        match self {
            Gen::Trama(_) => "Trama",
            Gen::Concentracion(_) => "Líneas de concentración",
            Gen::Velocidad(_) => "Líneas de velocidad",
            Gen::Vinetas(_) => "Viñetas",
        }
    }

    fn resultado(&self, l: &Lienzo) -> Resultado {
        let b = l.doc.bounds();
        let sel = l.doc.selection.as_ref();
        match self {
            Gen::Trama(t) => manga::trama(t, l.doc.dpi, b, sel),
            Gen::Concentracion(c) => manga::concentracion(c, b, None),
            Gen::Velocidad(v) => manga::velocidad(v, b, sel),
            Gen::Vinetas(v) => manga::vinetas(&v.v, b, None),
        }
    }
}

pub struct Generador {
    pub generador: Gen,
    /// Capa nueva donde se ve la vista previa.
    pub(crate) capa: Option<usize>,
    mostrado: Option<Gen>,
}

impl Generador {
    pub fn new(generador: Gen) -> Self {
        Self {
            generador,
            capa: None,
            mostrado: None,
        }
    }
}

fn color_edit(ui: &mut egui::Ui, c: &mut Color) -> bool {
    let [r, g, b, _] = c.to_u8();
    let mut c32 = Color32::from_rgb(r, g, b);
    let r = ui.color_edit_button_srgba(&mut c32).changed();
    if r {
        *c = Color::from_u8(c32.r(), c32.g(), c32.b(), 255);
    }
    r
}

fn deslizador(
    ui: &mut egui::Ui,
    texto: &str,
    v: &mut f32,
    rango: std::ops::RangeInclusive<f32>,
    sufijo: &str,
) {
    ui.label(texto);
    ui.add(egui::Slider::new(v, rango).max_decimals(1).suffix(sufijo));
    ui.end_row();
}

fn porcentaje(ui: &mut egui::Ui, texto: &str, v: &mut f32) {
    let mut p = *v * 100.0;
    ui.label(texto);
    if ui
        .add(
            egui::Slider::new(&mut p, 0.0..=100.0)
                .max_decimals(0)
                .suffix(" %"),
        )
        .changed()
    {
        *v = p / 100.0;
    }
    ui.end_row();
}

fn controles(ui: &mut egui::Ui, g: &mut Gen, lienzo_w: f32, lienzo_h: f32) {
    egui::Grid::new("generador")
        .num_columns(2)
        .spacing([12.0, 8.0])
        .show(ui, |ui| match g {
            Gen::Trama(t) => {
                ui.label("Preajuste");
                egui::ComboBox::from_id_salt("tramas")
                    .selected_text("Elegir…")
                    .height(360.0)
                    .show_ui(ui, |ui| {
                        for (k, p) in TRAMAS.iter().enumerate() {
                            if ui.selectable_label(false, p.0).clicked()
                                && let Gen::Trama(n) = Gen::trama_preajuste(k)
                            {
                                *t = Trama {
                                    color: t.color,
                                    ..n
                                };
                            }
                        }
                    });
                ui.end_row();
                ui.label("Tipo");
                ui.horizontal(|ui| {
                    for tipo in TipoTrama::TODOS {
                        ui.selectable_value(&mut t.tipo, tipo, tipo.nombre());
                    }
                });
                ui.end_row();
                porcentaje(ui, "Densidad", &mut t.densidad);
                deslizador(ui, "Lineatura", &mut t.lpi, 5.0..=150.0, " lpi");
                deslizador(ui, "Ángulo", &mut t.angulo, -90.0..=90.0, "°");
                ui.label("Color");
                color_edit(ui, &mut t.color);
                ui.end_row();
            }
            Gen::Concentracion(c) => {
                let max = lienzo_w.max(lienzo_h);
                ui.label("Cantidad");
                ui.add(egui::Slider::new(&mut c.cantidad, 12..=1200).logarithmic(true));
                ui.end_row();
                deslizador(ui, "Grosor", &mut c.grosor, 0.5..=max * 0.08, " px");
                porcentaje(ui, "Irregularidad", &mut c.irregular);
                deslizador(
                    ui,
                    "Radio horizontal",
                    &mut c.radio.0,
                    2.0..=max * 0.8,
                    " px",
                );
                deslizador(ui, "Radio vertical", &mut c.radio.1, 2.0..=max * 0.8, " px");
                deslizador(ui, "Centro X", &mut c.centro.0, 0.0..=lienzo_w, " px");
                deslizador(ui, "Centro Y", &mut c.centro.1, 0.0..=lienzo_h, " px");
                ui.label("Variación");
                if ui
                    .button(format!("{} Otra", ic::ARROWS_CLOCKWISE))
                    .clicked()
                {
                    c.semilla = c.semilla.wrapping_add(1);
                }
                ui.end_row();
                ui.label("Color");
                color_edit(ui, &mut c.color);
                ui.end_row();
            }
            Gen::Velocidad(v) => {
                deslizador(ui, "Ángulo", &mut v.angulo, -90.0..=90.0, "°");
                ui.label("Cantidad");
                ui.add(egui::Slider::new(&mut v.cantidad, 5..=3000).logarithmic(true));
                ui.end_row();
                deslizador(
                    ui,
                    "Grosor",
                    &mut v.grosor,
                    0.5..=lienzo_w.max(lienzo_h) * 0.05,
                    " px",
                );
                porcentaje(ui, "Largo", &mut v.largo);
                ui.label("");
                ui.checkbox(&mut v.dos_puntas, "Afilar los dos extremos");
                ui.end_row();
                ui.label("Variación");
                if ui
                    .button(format!("{} Otra", ic::ARROWS_CLOCKWISE))
                    .clicked()
                {
                    v.semilla = v.semilla.wrapping_add(1);
                }
                ui.end_row();
                ui.label("Color");
                color_edit(ui, &mut v.color);
                ui.end_row();
            }
            Gen::Vinetas(u) => {
                let lista = manga::distribuciones();
                ui.label("Distribución");
                egui::ComboBox::from_id_salt("distribucion")
                    .selected_text(lista[u.distribucion.min(lista.len() - 1)].nombre)
                    .height(420.0)
                    .show_ui(ui, |ui| {
                        for grupo in manga::GRUPOS_PLANTILLAS {
                            ui.label(RichText::new(*grupo).small().color(tema::tenue(ui)));
                            for (k, pl) in
                                lista.iter().enumerate().filter(|(_, p)| p.grupo == *grupo)
                            {
                                if ui
                                    .selectable_label(k == u.distribucion, pl.nombre)
                                    .clicked()
                                {
                                    u.distribucion = k;
                                    u.v.filas = pl.filas.clone();
                                    u.v.insertos = pl.insertos.clone();
                                    u.inclinacion = pl.inclinacion;
                                }
                            }
                        }
                    });
                ui.end_row();
                let max = lienzo_w.min(lienzo_h) * 0.1;
                deslizador(
                    ui,
                    "Calle entre filas",
                    &mut u.v.hueco_filas,
                    0.0..=max,
                    " px",
                );
                deslizador(
                    ui,
                    "Calle entre columnas",
                    &mut u.v.hueco_columnas,
                    0.0..=max,
                    " px",
                );
                deslizador(
                    ui,
                    "Grosor del borde",
                    &mut u.v.grosor,
                    0.5..=max * 0.5,
                    " px",
                );
                ui.label("Inclinación");
                ui.add(
                    egui::Slider::new(&mut u.inclinacion, -0.3..=0.3)
                        .max_decimals(2)
                        .custom_formatter(|v, _| format!("{:.0} %", v * 100.0)),
                );
                ui.end_row();
                u.v.inclinacion = u.inclinacion * u.v.marco.width() as f32;
                ui.label("");
                ui.checkbox(&mut u.v.rellenar_fuera, "Calles y margen en blanco");
                ui.end_row();
                ui.label("Color del borde");
                color_edit(ui, &mut u.v.color);
                ui.end_row();
            }
        });
}

impl Activa {
    pub(crate) fn abrir_generador(&mut self, g: Gen) {
        if let Some(Dialogo::Generador(viejo)) = &mut self.dialogo {
            // Cambiar de preajuste con el diálogo abierto reutiliza la capa.
            viejo.generador = g;
            return;
        }
        if self.dialogo.is_some() {
            return;
        }
        self.dialogo = Some(Dialogo::Generador(Box::new(Generador::new(g))));
    }

    pub(crate) fn dlg_generador(&mut self, ctx: &egui::Context, g: &mut Generador) -> bool {
        let nombre = g.generador.nombre();
        let mut resultado = None;
        let (w, h) = (self.lienzo.doc.width as f32, self.lienzo.doc.height as f32);
        egui::Window::new(nombre)
            .id(egui::Id::unique("generador_manga"))
            .collapsible(false)
            .resizable(false)
            .default_pos(
                ctx.content_rect().right_top() + egui::vec2(-self.prefs.ancho_panel - 420.0, 90.0),
            )
            .show(ctx, |ui| {
                ui.set_min_width(340.0);
                controles(ui, &mut g.generador, w, h);
                ui.add_space(4.0);
                ui.label(
                    RichText::new("Se crea en una capa nueva.")
                        .small()
                        .color(tema::tenue(ui)),
                );
                ui.separator();
                ui.horizontal(|ui| {
                    if ui.button("Aceptar").clicked() {
                        resultado = Some(true);
                    }
                    if ui.button("Cancelar").clicked() || crate::dialogos::esc_pulsado(ui.ctx()) {
                        resultado = Some(false);
                    }
                });
            });
        let arrastrando = ctx.input(|i| i.pointer.any_down());
        match resultado {
            Some(true) => {
                self.previa_generador(g);
                self.lienzo.confirmar_previa(nombre);
                false
            }
            Some(false) => {
                self.lienzo.cancelar_previa();
                if g.capa.is_some() {
                    // Se quita la capa que creó el generador, sin dejar
                    // rastro en el historial.
                    self.lienzo.deshacer();
                    self.lienzo.historial.clear_redo();
                }
                false
            }
            None => {
                // Mientras se arrastra un deslizador no se recalcula: las
                // páginas a 600 ppp tienen decenas de millones de píxeles.
                if !arrastrando && g.mostrado.as_ref() != Some(&g.generador) {
                    self.previa_generador(g);
                }
                true
            }
        }
    }

    fn previa_generador(&mut self, g: &mut Generador) {
        if g.mostrado.as_ref() == Some(&g.generador) && g.capa.is_some() {
            return;
        }
        let capa = match g.capa {
            Some(c) if c < self.lienzo.doc.layers.len() => c,
            _ => {
                let c = self.lienzo.capa_generada(g.generador.nombre());
                g.capa = Some(c);
                c
            }
        };
        let r = g.generador.resultado(&self.lienzo);
        self.lienzo.poner_previa(capa, r);
        g.mostrado = Some(g.generador.clone());
    }

    // ----- Panel desplegable -------------------------------------------------------

    pub(crate) fn panel_comic(&mut self, ui: &mut egui::Ui) {
        let abierto = self.prefs.panel_comic;
        let r = ui.add(
            egui::Button::new(
                RichText::new(format!(
                    "{}  {}  Manga y cómic",
                    if abierto {
                        ic::CARET_DOWN
                    } else {
                        ic::CARET_RIGHT
                    },
                    ic::LAYOUT
                ))
                .strong(),
            )
            .frame(false),
        );
        if r.on_hover_text("Preajustes de páginas, viñetas, tramas y líneas de efecto")
            .clicked()
        {
            self.prefs.panel_comic = !abierto;
        }
        if !abierto {
            return;
        }
        egui::ScrollArea::vertical()
            .id_salt("panel_comic")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                self.comic_paginas(ui);
                self.comic_vinetas(ui);
                self.comic_tramas(ui);
                self.comic_efectos(ui);
                self.comic_pinceles(ui);
                self.comic_guias(ui);
            });
    }

    fn comic_paginas(&mut self, ui: &mut egui::Ui) {
        egui::CollapsingHeader::new(format!("{}  Páginas", ic::FILE_PLUS))
            .default_open(false)
            .show(ui, |ui| {
                ui.label(
                    RichText::new("Documento nuevo con sangrado, acabado y marco interior.")
                        .small()
                        .color(tema::tenue(ui)),
                );
                for (k, p) in PAGINAS.iter().enumerate() {
                    let (w, h, dpi, _) = pagina(k);
                    let b = egui::Button::new(format!(
                        "{}\n{} × {} mm · {dpi:.0} ppp",
                        p.0, p.2[0], p.2[1]
                    ))
                    .min_size(egui::vec2(ui.available_width(), 0.0));
                    if ui.add(b).on_hover_text(format!("{w} × {h} px")).clicked() {
                        self.nueva_pagina(Some(k), p.0, w, h, dpi);
                    }
                }
                ui.separator();
                for &(n, w, h, dpi) in DIGITALES {
                    let b = egui::Button::new(format!("{n}\n{w} × {h} px"))
                        .min_size(egui::vec2(ui.available_width(), 0.0));
                    if ui.add(b).clicked() {
                        self.nueva_pagina(None, n, w, h, dpi);
                    }
                }
            });
    }

    fn nueva_pagina(&mut self, pagina: Option<usize>, nombre: &str, w: u32, h: u32, dpi: f32) {
        let mut d = Dialogo::nuevo(&self.prefs, &self.lienzo);
        if let Dialogo::Nuevo(n) = &mut d {
            n.uso = Uso::Comic;
            n.ancho = w;
            n.alto = h;
            n.dpi = dpi;
            n.pagina = pagina;
            n.nombre_preajuste = nombre.to_string();
        }
        self.dialogo = Some(d);
    }

    fn comic_vinetas(&mut self, ui: &mut egui::Ui) {
        egui::CollapsingHeader::new(format!("{}  Viñetas", ic::LAYOUT))
            .default_open(true)
            .show(ui, |ui| {
                let lista = manga::distribuciones();
                let lado = egui::vec2(46.0, 64.0);
                for grupo in manga::GRUPOS_PLANTILLAS {
                    let n = lista.iter().filter(|p| p.grupo == *grupo).count();
                    egui::CollapsingHeader::new(format!("{grupo}  ·  {n}"))
                        .id_salt(("grupo_plantillas", *grupo))
                        .default_open(*grupo == "Básicas")
                        .show(ui, |ui| {
                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
                                for (k, pl) in
                                    lista.iter().enumerate().filter(|(_, p)| p.grupo == *grupo)
                                {
                                    let (r, p) = ui.allocate_painter(lado, egui::Sense::click());
                                    let fondo = if r.hovered() {
                                        ui.visuals().selection.bg_fill
                                    } else {
                                        ui.visuals().widgets.inactive.bg_fill
                                    };
                                    p.rect_filled(r.rect, 3.0, fondo);
                                    dibujar_distribucion(&p, r.rect.shrink(5.0), pl, fondo);
                                    if r.on_hover_text(pl.nombre).clicked() {
                                        let g = Gen::vinetas(&self.lienzo, k);
                                        self.abrir_generador(g);
                                    }
                                }
                            });
                        });
                }
            });
    }

    fn comic_tramas(&mut self, ui: &mut egui::Ui) {
        egui::CollapsingHeader::new(format!("{}  Tramas", ic::GRID_FOUR))
            .default_open(true)
            .show(ui, |ui| {
                ui.label(
                    RichText::new("Rellenan la selección (o todo) en una capa nueva.")
                        .small()
                        .color(tema::tenue(ui)),
                );
                let lado = egui::vec2(40.0, 40.0);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
                    for (k, t) in TRAMAS.iter().enumerate() {
                        let (r, p) = ui.allocate_painter(lado, egui::Sense::click());
                        dibujar_trama(&p, r.rect, t.1, t.2, t.3, t.4, r.hovered());
                        if r.on_hover_text(t.0).clicked() {
                            self.abrir_generador(Gen::trama_preajuste(k));
                        }
                    }
                });
            });
    }

    fn comic_efectos(&mut self, ui: &mut egui::Ui) {
        egui::CollapsingHeader::new(format!("{}  Líneas de efecto", ic::SUN))
            .default_open(true)
            .show(ui, |ui| {
                let lista = efectos(&self.lienzo);
                for (n, g) in lista {
                    let icono = match g {
                        Gen::Concentracion(_) => ic::SUN,
                        _ => ic::ROWS,
                    };
                    let b = egui::Button::new(format!("{icono}  {n}"))
                        .min_size(egui::vec2(ui.available_width(), 0.0));
                    if ui.add(b).clicked() {
                        self.abrir_generador(g);
                    }
                }
            });
    }

    fn comic_pinceles(&mut self, ui: &mut egui::Ui) {
        egui::CollapsingHeader::new(format!("{}  Pinceles de manga", ic::PEN_NIB))
            .default_open(false)
            .show(ui, |ui| {
                let lista: Vec<(String, String)> = self
                    .herramientas
                    .biblioteca
                    .pinceles
                    .iter()
                    .filter(|p| p.categoria == "Manga")
                    .map(|p| (p.id.clone(), p.nombre.clone()))
                    .collect();
                ui.horizontal_wrapped(|ui| {
                    for (id, n) in lista {
                        let activo = self.herramientas.pincel == id;
                        if ui.selectable_label(activo, n).clicked() {
                            self.herramientas.elegir_pincel(&id);
                            self.elegir_herramienta(
                                crate::herramientas::Herramienta::Pincel,
                                false,
                            );
                        }
                    }
                });
            });
    }

    fn comic_guias(&mut self, ui: &mut egui::Ui) {
        egui::CollapsingHeader::new(format!("{}  Guías de página", ic::FRAME_CORNERS))
            .default_open(false)
            .show(ui, |ui| {
                let mut ver = self.prefs.ver_guias;
                if ui.checkbox(&mut ver, "Mostrar guías").changed() {
                    self.prefs.ver_guias = ver;
                }
                let d = &self.lienzo.doc;
                let (w, h, dpi) = (d.width, d.height, d.dpi);
                ui.label(
                    RichText::new("Añadir al documento actual:")
                        .small()
                        .color(tema::tenue(ui)),
                );
                for p in PAGINAS {
                    // Solo las que caben en el lienzo.
                    if mm(p.2[0], dpi) > w as f32 || mm(p.2[1], dpi) > h as f32 {
                        continue;
                    }
                    if ui.small_button(p.0).clicked() {
                        let g = guias_centradas(w, h, dpi, p.2, p.3);
                        self.lienzo.poner_guias(Some(g));
                        self.prefs.ver_guias = true;
                    }
                }
                if self.lienzo.doc.guias.is_some()
                    && ui
                        .button(format!("{}  {}", ic::X, Comando::QuitarGuias.nombre()))
                        .clicked()
                {
                    self.lienzo.poner_guias(None);
                }
            });
    }
}

/// Miniatura de una distribución de viñetas.
fn dibujar_distribucion(p: &egui::Painter, r: egui::Rect, pl: &manga::Plantilla, fondo: Color32) {
    let v = Vinetas {
        marco: IRect::new(0, 0, 100, 140),
        filas: pl.filas.clone(),
        insertos: pl.insertos.clone(),
        hueco_filas: 6.0,
        hueco_columnas: 5.0,
        grosor: 1.0,
        inclinacion: pl.inclinacion * 100.0,
        rellenar_fuera: false,
        color: Color::BLACK,
    };
    let esc = egui::vec2(r.width() / 100.0, r.height() / 140.0);
    for q in v.poligonos() {
        let pts: Vec<egui::Pos2> = q
            .iter()
            .map(|(x, y)| r.min + egui::vec2(x * esc.x, y * esc.y))
            .collect();
        p.add(egui::Shape::convex_polygon(
            pts,
            Color32::from_gray(245),
            egui::Stroke::new(1.0, Color32::from_gray(20)),
        ));
    }
    // Las insertadas, encima y con su calle.
    for q in v.poligonos_insertos() {
        let a = r.min + egui::vec2(q[0].0 * esc.x, q[0].1 * esc.y);
        let b = r.min + egui::vec2(q[2].0 * esc.x, q[2].1 * esc.y);
        let caja = egui::Rect::from_two_pos(a, b);
        p.rect_filled(caja.expand(2.5), 0.0, fondo);
        p.rect(
            caja,
            0.0,
            Color32::from_gray(245),
            egui::Stroke::new(1.0, Color32::from_gray(20)),
            egui::StrokeKind::Middle,
        );
    }
}

/// Muestra de una trama.
fn dibujar_trama(
    p: &egui::Painter,
    r: egui::Rect,
    tipo: TipoTrama,
    lpi: f32,
    densidad: f32,
    angulo: f32,
    resaltar: bool,
) {
    p.rect_filled(r, 3.0, Color32::from_gray(245));
    if resaltar {
        p.rect_stroke(
            r,
            3.0,
            egui::Stroke::new(2.0, Color32::from_rgb(120, 140, 255)),
            egui::StrokeKind::Inside,
        );
    }
    let t = Trama {
        tipo,
        lpi,
        angulo,
        densidad,
        color: Color::BLACK,
    };
    // Una muestra por celda de 2 px. El periodo se mide en celdas y se
    // acota para que la trama se lea a este tamaño sin crear moiré.
    let celda = 2.0;
    let periodo = (300.0 / lpi.max(1.0)).clamp(3.5, 10.0);
    let n = (r.width() / celda) as i32;
    let mut mesh = egui::Mesh::default();
    for j in 0..n {
        for i in 0..n {
            let k = t.cobertura(i as f32 + 0.5, j as f32 + 0.5, periodo);
            if k <= 0.02 {
                continue;
            }
            let g = (245.0 * (1.0 - k)) as u8;
            let q = egui::Rect::from_min_size(
                r.min + egui::vec2(i as f32 * celda, j as f32 * celda),
                egui::vec2(celda, celda),
            );
            mesh.add_colored_rect(q, Color32::from_gray(g));
        }
    }
    p.add(egui::Shape::mesh(mesh));
}
