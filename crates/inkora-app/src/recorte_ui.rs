//! Herramienta Recortar, como la de Photoshop: un marco sobre el lienzo que
//! se mueve, se estira por sus asas y se gira arrastrando por fuera. Puede
//! salirse del lienzo (lo agranda). Intro aplica, Esc vuelve a empezar.

use egui::{Color32, Pos2, RichText, Stroke};
use inkora_core::Afin;

use crate::app::{Activa, Gesto};
use crate::iconos as ic;
use crate::tema;

/// Marco de recorte: centro, tamaño y giro (en el documento).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Recorte {
    pub cx: f64,
    pub cy: f64,
    pub w: f64,
    pub h: f64,
    /// Radianes, en el sentido de las agujas del reloj.
    pub ang: f64,
}

/// Qué parte del marco se arrastra.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum AgarreRecorte {
    Mover,
    Girar,
    /// Lado o esquina: -1, 0 o 1 en cada eje.
    Asa(i8, i8),
    /// Marco nuevo dibujado desde cero.
    Nuevo,
}

/// Guía dibujada dentro del marco.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub(crate) enum Superposicion {
    Ninguna,
    #[default]
    Tercios,
    Cuadricula,
    Diagonales,
}

/// Proporciones del marco (ancho, alto). `None`: libre; `(0, 0)`: la del
/// documento.
pub(crate) const PROPORCIONES: &[(&str, Option<(f64, f64)>)] = &[
    ("Libre", None),
    ("Original", Some((0.0, 0.0))),
    ("1:1 (cuadrado)", Some((1.0, 1.0))),
    ("4:5 (Instagram)", Some((4.0, 5.0))),
    ("2:3", Some((2.0, 3.0))),
    ("3:4", Some((3.0, 4.0))),
    ("9:16 (historia, móvil)", Some((9.0, 16.0))),
    ("16:9 (pantalla)", Some((16.0, 9.0))),
    ("A4, A5… (1:√2)", Some((1.0, std::f64::consts::SQRT_2))),
    ("B4, B5 manga", Some((257.0, 364.0))),
    ("Cómic EE. UU. (6,625:10,25)", Some((6.625, 10.25))),
    ("Webtoon (800 × 1280)", Some((800.0, 1280.0))),
];

/// Opciones y estado de la herramienta.
#[derive(Clone, Debug, Default)]
pub(crate) struct OpcionesRecorte {
    pub marco: Option<Recorte>,
    /// Tamaño del documento para el que se hizo el marco.
    pub doc: (u32, u32),
    pub proporcion: usize,
    /// La proporción elegida, girada (vertical ↔ horizontal).
    pub girada: bool,
    pub guia: Superposicion,
}

impl Recorte {
    pub fn de_rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Self {
        Recorte {
            cx: (x0 + x1) / 2.0,
            cy: (y0 + y1) / 2.0,
            w: (x1 - x0).abs(),
            h: (y1 - y0).abs(),
            ang: 0.0,
        }
    }

    fn eje_x(&self) -> (f64, f64) {
        (self.ang.cos(), self.ang.sin())
    }

    /// Punto del documento → coordenadas del marco (centro en 0, sin girar).
    pub fn a_local(&self, p: (f64, f64)) -> (f64, f64) {
        let (c, s) = self.eje_x();
        let (dx, dy) = (p.0 - self.cx, p.1 - self.cy);
        (dx * c + dy * s, -dx * s + dy * c)
    }

    pub fn de_local(&self, q: (f64, f64)) -> (f64, f64) {
        let (c, s) = self.eje_x();
        (self.cx + q.0 * c - q.1 * s, self.cy + q.0 * s + q.1 * c)
    }

    /// Esquinas: arriba izquierda, arriba derecha, abajo derecha, abajo izquierda.
    pub fn esquinas(&self) -> [(f64, f64); 4] {
        let (a, b) = (self.w / 2.0, self.h / 2.0);
        [(-a, -b), (a, -b), (a, b), (-a, b)].map(|q| self.de_local(q))
    }

    fn recto(&self) -> bool {
        self.ang.abs() < 1e-9
    }

    /// Tamaño final en píxeles.
    pub fn tamano(&self) -> (u32, u32) {
        (
            self.w.round().clamp(1.0, 30000.0) as u32,
            self.h.round().clamp(1.0, 30000.0) as u32,
        )
    }

    /// Transformación del documento al lienzo recortado.
    pub fn matriz(&self) -> Afin {
        let (w, h) = self.tamano();
        if self.recto() {
            // Sin giro: traslación entera, así el texto sigue editable.
            let x0 = (self.cx - w as f64 / 2.0).round();
            let y0 = (self.cy - h as f64 / 2.0).round();
            return Afin::traslacion(-x0, -y0);
        }
        Afin::traslacion(w as f64 / 2.0, h as f64 / 2.0)
            .tras(&Afin::rotacion(-self.ang))
            .tras(&Afin::traslacion(-self.cx, -self.cy))
    }

    /// Ajusta el tamaño a la proporción `r` (ancho / alto) sin moverse del
    /// lado fijo. `por_ancho`: manda el ancho.
    fn con_proporcion(mut self, r: f64, por_ancho: bool) -> Self {
        if por_ancho {
            self.h = self.w / r;
        } else {
            self.w = self.h * r;
        }
        self
    }
}

impl OpcionesRecorte {
    /// Proporción efectiva (ancho / alto), si hay una fija.
    pub fn razon(&self, doc: (u32, u32), mayus: bool, actual: &Recorte) -> Option<f64> {
        let r = match PROPORCIONES.get(self.proporcion).and_then(|p| p.1) {
            Some((0.0, 0.0)) => Some(doc.0 as f64 / doc.1.max(1) as f64),
            Some((a, b)) => Some(a / b),
            // Libre: Mayús mantiene la del marco.
            None if mayus => Some(actual.w / actual.h.max(1.0)),
            None => None,
        }?;
        Some(if self.girada { 1.0 / r } else { r })
    }
}

/// Nuevo marco al estirar un asa de `r0` hasta `p`.
pub(crate) fn estirar(
    r0: &Recorte,
    (sx, sy): (i8, i8),
    p: (f64, f64),
    razon: Option<f64>,
) -> Recorte {
    let q = r0.a_local(p);
    let (sx, sy) = (sx as f64, sy as f64);
    let (mut w, mut h) = (r0.w, r0.h);
    // Lado fijo (el opuesto al asa).
    let fx = -sx * r0.w / 2.0;
    let fy = -sy * r0.h / 2.0;
    if sx != 0.0 {
        w = (sx * (q.0 - fx)).max(1.0);
    }
    if sy != 0.0 {
        h = (sy * (q.1 - fy)).max(1.0);
    }
    if let Some(r) = razon {
        if sx != 0.0 && sy != 0.0 {
            // Esquina: el lado que más ha crecido manda.
            if w / r >= h {
                h = w / r;
            } else {
                w = h * r;
            }
        } else if sx != 0.0 {
            h = w / r;
        } else {
            w = h * r;
        }
    }
    // Centro: el lado fijo no se mueve (en el eje sin asa, queda centrado).
    let lx = if sx != 0.0 { fx + sx * w / 2.0 } else { 0.0 };
    let ly = if sy != 0.0 { fy + sy * h / 2.0 } else { 0.0 };
    let (cx, cy) = r0.de_local((lx, ly));
    Recorte {
        cx,
        cy,
        w,
        h,
        ang: r0.ang,
    }
}

impl Activa {
    fn doc_tam(&self) -> (u32, u32) {
        (self.lienzo.doc.width, self.lienzo.doc.height)
    }

    /// El marco inicial: todo el lienzo (como en Photoshop).
    pub(crate) fn marco_recorte(&mut self) -> Recorte {
        let (w, h) = self.doc_tam();
        let o = &mut self.herramientas.recorte;
        // Si el documento cambió de tamaño (deshacer, otro archivo...), el
        // marco vuelve a cubrirlo entero.
        if o.doc != (w, h) {
            o.doc = (w, h);
            o.marco = None;
        }
        *o.marco
            .get_or_insert(Recorte::de_rect(0.0, 0.0, w as f64, h as f64))
    }

    pub(crate) fn reiniciar_recorte(&mut self) {
        self.herramientas.recorte.marco = None;
        let r = self.marco_recorte();
        // Con una proporción fija el marco inicial ya la respeta.
        if let Some(razon) = self.herramientas.recorte.razon(self.doc_tam(), false, &r) {
            let mut n = r.con_proporcion(razon, true);
            if n.h > r.h {
                n = r.con_proporcion(razon, false);
            }
            self.herramientas.recorte.marco = Some(n);
        }
    }

    pub(crate) fn aplicar_recorte(&mut self) {
        let Some(r) = self.herramientas.recorte.marco else {
            return;
        };
        let (w, h) = self.doc_tam();
        let igual = r.recto() && r.tamano() == (w, h) && r.matriz().es_identidad();
        if !igual {
            self.lienzo.recortar(r.matriz(), r.tamano(), !r.recto());
        }
        self.herramientas.recorte.marco = None;
        self.marco_recorte();
    }

    pub(crate) fn opciones_recorte(&mut self, ui: &mut egui::Ui) {
        let doc = self.doc_tam();
        let mut r = self.marco_recorte();
        let antes_prop = (
            self.herramientas.recorte.proporcion,
            self.herramientas.recorte.girada,
        );
        let o = &mut self.herramientas.recorte;
        egui::ComboBox::from_id_salt("proporcion_recorte")
            .selected_text(PROPORCIONES[o.proporcion.min(PROPORCIONES.len() - 1)].0)
            .width(170.0)
            .show_ui(ui, |ui| {
                for (i, (nombre, _)) in PROPORCIONES.iter().enumerate() {
                    ui.selectable_value(&mut o.proporcion, i, *nombre);
                }
            })
            .response
            .on_hover_text("Proporción del recorte");
        if ui
            .button(ic::ARROWS_LEFT_RIGHT)
            .on_hover_text("Intercambiar ancho y alto")
            .clicked()
        {
            o.girada = !o.girada;
            // Libre: se gira el propio marco.
            if PROPORCIONES[o.proporcion].1.is_none() {
                std::mem::swap(&mut r.w, &mut r.h);
            }
        }
        ui.separator();
        let razon = o.razon(doc, false, &r);
        let mut w = r.w.round();
        let mut h = r.h.round();
        ui.label("An.");
        let cw = ui
            .add(
                egui::DragValue::new(&mut w)
                    .range(1.0..=30000.0)
                    .speed(1.0)
                    .suffix(" px"),
            )
            .changed();
        ui.label("Al.");
        let ch = ui
            .add(
                egui::DragValue::new(&mut h)
                    .range(1.0..=30000.0)
                    .speed(1.0)
                    .suffix(" px"),
            )
            .changed();
        if cw {
            r.w = w;
            if let Some(k) = razon {
                r.h = w / k;
            }
        }
        if ch {
            r.h = h;
            if let Some(k) = razon {
                r.w = h * k;
            }
        }
        let mut grados = r.ang.to_degrees();
        ui.label(ic::ARROW_CLOCKWISE).on_hover_text("Giro");
        if ui
            .add(
                egui::DragValue::new(&mut grados)
                    .range(-180.0..=180.0)
                    .speed(0.2)
                    .max_decimals(1)
                    .suffix("°"),
            )
            .on_hover_text("Endereza la imagen: arrastra por fuera del marco para girarlo")
            .changed()
        {
            r.ang = grados.to_radians();
        }
        ui.separator();
        egui::ComboBox::from_id_salt("guia_recorte")
            .selected_text(match o.guia {
                Superposicion::Ninguna => "Sin guía",
                Superposicion::Tercios => "Regla de tercios",
                Superposicion::Cuadricula => "Cuadrícula",
                Superposicion::Diagonales => "Diagonales",
            })
            .width(130.0)
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut o.guia, Superposicion::Ninguna, "Sin guía");
                ui.selectable_value(&mut o.guia, Superposicion::Tercios, "Regla de tercios");
                ui.selectable_value(&mut o.guia, Superposicion::Cuadricula, "Cuadrícula");
                ui.selectable_value(&mut o.guia, Superposicion::Diagonales, "Diagonales");
            });
        o.marco = Some(r);
        if (o.proporcion, o.girada) != antes_prop && o.razon(doc, false, &r).is_some() {
            // Proporción nueva: el marco se adapta sin crecer.
            let razon = o.razon(doc, false, &r).unwrap_or(1.0);
            let mut n = r.con_proporcion(razon, true);
            if n.h > r.h {
                n = r.con_proporcion(razon, false);
            }
            o.marco = Some(n);
        }
        ui.separator();
        if ui
            .button(RichText::new(format!("{} Recortar", ic::CHECK)).color(tema::ACENTO))
            .on_hover_text("Intro")
            .clicked()
        {
            self.aplicar_recorte();
        }
        if ui
            .button(format!("{} Restablecer", ic::ARROW_COUNTER_CLOCKWISE))
            .on_hover_text("Esc")
            .clicked()
        {
            self.reiniciar_recorte();
        }
        ui.weak("Asas: tamaño · Dentro: mover · Fuera: girar · Mayús: proporción");
    }

    /// Qué hay bajo el puntero (en el documento), con márgenes de pantalla.
    fn agarre_recorte(&self, r: &Recorte, p: (f64, f64)) -> AgarreRecorte {
        let zoom = self.lienzo.vista.zoom.max(1e-6);
        let margen = 9.0 / zoom;
        let q = r.a_local(p);
        let (a, b) = (r.w / 2.0, r.h / 2.0);
        let cerca = |v: f64, borde: f64| (v - borde).abs() <= margen;
        let lado = |v: f64, mitad: f64| -> Option<i8> {
            if cerca(v, -mitad) {
                Some(-1)
            } else if cerca(v, mitad) {
                Some(1)
            } else {
                None
            }
        };
        let dentro_x = q.0.abs() <= a + margen;
        let dentro_y = q.1.abs() <= b + margen;
        match (lado(q.0, a), lado(q.1, b)) {
            (Some(sx), Some(sy)) => return AgarreRecorte::Asa(sx, sy),
            (Some(sx), None) if dentro_y => return AgarreRecorte::Asa(sx, 0),
            (None, Some(sy)) if dentro_x => return AgarreRecorte::Asa(0, sy),
            _ => {}
        }
        if q.0.abs() < a && q.1.abs() < b {
            return AgarreRecorte::Mover;
        }
        // Cerca del marco por fuera: girar; lejos: marco nuevo.
        let dx = (q.0.abs() - a).max(0.0);
        let dy = (q.1.abs() - b).max(0.0);
        if (dx * dx + dy * dy).sqrt() * zoom < 60.0 {
            AgarreRecorte::Girar
        } else {
            AgarreRecorte::Nuevo
        }
    }

    pub(crate) fn recorte_presionar(&mut self, doc: (f64, f64)) -> Gesto {
        let r0 = self.marco_recorte();
        let agarre = self.agarre_recorte(&r0, doc);
        Gesto::Recorte {
            agarre,
            inicio: doc,
            r0,
        }
    }

    pub(crate) fn recorte_mover(&mut self, doc: (f64, f64)) {
        let Some(Gesto::Recorte { agarre, inicio, r0 }) = self.gesto.clone() else {
            return;
        };
        let mayus = self.mods.shift_key();
        let razon = self.herramientas.recorte.razon(self.doc_tam(), mayus, &r0);
        let n = match agarre {
            AgarreRecorte::Mover => Recorte {
                cx: r0.cx + doc.0 - inicio.0,
                cy: r0.cy + doc.1 - inicio.1,
                ..r0
            },
            AgarreRecorte::Girar => {
                let a0 = (inicio.1 - r0.cy).atan2(inicio.0 - r0.cx);
                let a1 = (doc.1 - r0.cy).atan2(doc.0 - r0.cx);
                let mut ang = r0.ang + (a1 - a0);
                ang = (ang + std::f64::consts::PI).rem_euclid(std::f64::consts::TAU)
                    - std::f64::consts::PI;
                if mayus {
                    let paso = 15f64.to_radians();
                    ang = (ang / paso).round() * paso;
                }
                Recorte { ang, ..r0 }
            }
            AgarreRecorte::Asa(sx, sy) => {
                // Mayús solo fija la proporción en las esquinas.
                let razon = if sx != 0 && sy != 0 {
                    razon
                } else {
                    self.herramientas.recorte.razon(self.doc_tam(), false, &r0)
                };
                estirar(&r0, (sx, sy), doc, razon)
            }
            AgarreRecorte::Nuevo => {
                let (mut x1, mut y1) = doc;
                if let Some(k) = razon {
                    let (dx, dy) = (x1 - inicio.0, y1 - inicio.1);
                    let w = dx.abs().max(dy.abs() * k);
                    x1 = inicio.0 + w * dx.signum();
                    y1 = inicio.1 + w / k * if dy == 0.0 { 1.0 } else { dy.signum() };
                }
                let r = Recorte::de_rect(inicio.0, inicio.1, x1, y1);
                if r.w < 2.0 || r.h < 2.0 {
                    return;
                }
                r
            }
        };
        self.herramientas.recorte.marco = Some(n);
    }

    /// Intro y Esc con la herramienta Recortar.
    pub(crate) fn recorte_tecla(&mut self, key: egui::Key) -> bool {
        match key {
            egui::Key::Enter => {
                self.aplicar_recorte();
                true
            }
            egui::Key::Escape => {
                self.reiniciar_recorte();
                true
            }
            _ => false,
        }
    }

    /// Oscurece lo que se quita y dibuja el marco, sus asas y la guía.
    pub(crate) fn dibujar_recorte(
        &mut self,
        p: &egui::Painter,
        a_pant: &impl Fn((f64, f64)) -> Pos2,
    ) {
        let r = self.marco_recorte();
        let esq = r.esquinas().map(a_pant);
        // Velo: un anillo entre un rectángulo enorme y el marco.
        let lejos = 1.0e5;
        let fuera = [
            Pos2::new(-lejos, -lejos),
            Pos2::new(lejos, -lejos),
            Pos2::new(lejos, lejos),
            Pos2::new(-lejos, lejos),
        ];
        // Esquina del marco que corresponde a cada esquina de fuera.
        let desfase = (0..4)
            .min_by(|&a, &b| {
                let d = |k: usize| {
                    (0..4)
                        .map(|i| fuera[i].distance(esq[(i + k) % 4]))
                        .sum::<f32>()
                };
                d(a).total_cmp(&d(b))
            })
            .unwrap_or(0);
        let velo = Color32::from_black_alpha(150);
        let mut malla = egui::Mesh::default();
        for q in fuera {
            malla.colored_vertex(q, velo);
        }
        for i in 0..4 {
            malla.colored_vertex(esq[(i + desfase) % 4], velo);
        }
        for i in 0..4u32 {
            let j = (i + 1) % 4;
            malla.add_triangle(i, j, 4 + i);
            malla.add_triangle(4 + i, j, 4 + j);
        }
        p.add(egui::Shape::mesh(malla));

        // Cada línea va sobre una sombra oscura: se ve sobre blanco y negro.
        let linea = Stroke::new(1.0, Color32::from_white_alpha(230));
        let sombra = Stroke::new(3.0, Color32::from_black_alpha(110));
        let fina = Stroke::new(1.0, Color32::from_white_alpha(150));
        let fina_sombra = Stroke::new(2.0, Color32::from_black_alpha(70));
        let guia = |a: Pos2, b: Pos2| {
            p.line_segment([a, b], fina_sombra);
            p.line_segment([a, b], fina);
        };
        let punto = |u: f64, v: f64| a_pant(r.de_local(((u - 0.5) * r.w, (v - 0.5) * r.h)));
        match self.herramientas.recorte.guia {
            Superposicion::Ninguna => {}
            Superposicion::Tercios | Superposicion::Cuadricula => {
                let n = if self.herramientas.recorte.guia == Superposicion::Tercios {
                    3
                } else {
                    6
                };
                for k in 1..n {
                    let t = k as f64 / n as f64;
                    guia(punto(t, 0.0), punto(t, 1.0));
                    guia(punto(0.0, t), punto(1.0, t));
                }
            }
            Superposicion::Diagonales => {
                guia(punto(0.0, 0.0), punto(1.0, 1.0));
                guia(punto(1.0, 0.0), punto(0.0, 1.0));
            }
        }
        p.add(egui::Shape::closed_line(esq.to_vec(), sombra));
        p.add(egui::Shape::closed_line(esq.to_vec(), linea));
        // Asas: esquinas en L y marcas a mitad de lado.
        let largo = 14.0;
        let mut asas = Vec::new();
        for i in 0..4 {
            let c = esq[i];
            for vecino in [esq[(i + 1) % 4], esq[(i + 3) % 4]] {
                let d = (vecino - c).normalized() * largo;
                asas.push([c, c + d]);
            }
            let m = c + (esq[(i + 1) % 4] - c) * 0.5;
            let d = (esq[(i + 1) % 4] - c).normalized() * (largo / 2.0);
            asas.push([m - d, m + d]);
        }
        for s in &asas {
            p.line_segment(*s, Stroke::new(5.0, Color32::from_black_alpha(140)));
        }
        for s in &asas {
            p.line_segment(*s, Stroke::new(3.0, Color32::WHITE));
        }
        // Tamaño final.
        let (w, h) = r.tamano();
        let mut txt = format!("{w} × {h} px");
        if !r.recto() {
            txt += &format!("  ·  {:.1}°", r.ang.to_degrees());
        }
        let abajo = esq.iter().map(|q| q.y).fold(f32::MIN, f32::max);
        let centro_x = esq.iter().map(|q| q.x).sum::<f32>() / 4.0;
        let pos = Pos2::new(centro_x, abajo + 16.0);
        let galeria = p.layout_no_wrap(txt, egui::FontId::proportional(12.0), Color32::WHITE);
        let caja = egui::Rect::from_center_size(pos, galeria.size() + egui::vec2(12.0, 6.0));
        p.rect_filled(caja, 4.0, Color32::from_black_alpha(180));
        p.galley(
            caja.center() - galeria.size() / 2.0,
            galeria,
            Color32::WHITE,
        );
    }

    /// Cursor sugerido sobre el marco.
    pub(crate) fn cursor_recorte(&self, doc: (f64, f64)) -> egui::CursorIcon {
        let Some(r) = self.herramientas.recorte.marco else {
            return egui::CursorIcon::Crosshair;
        };
        match self.agarre_recorte(&r, doc) {
            AgarreRecorte::Mover => egui::CursorIcon::Move,
            AgarreRecorte::Girar => egui::CursorIcon::Alias,
            AgarreRecorte::Nuevo => egui::CursorIcon::Crosshair,
            AgarreRecorte::Asa(sx, sy) => {
                // Según hacia dónde mira el asa en pantalla (con el giro del
                // marco y de la vista).
                let a = (sy as f64).atan2(sx as f64) + r.ang + self.lienzo.vista.rotacion;
                let oct = ((a.to_degrees().rem_euclid(180.0) + 22.5) / 45.0).floor() as i32 % 4;
                match oct {
                    0 => egui::CursorIcon::ResizeHorizontal,
                    1 => egui::CursorIcon::ResizeNwSe,
                    2 => egui::CursorIcon::ResizeVertical,
                    _ => egui::CursorIcon::ResizeNeSw,
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cerca(a: (f64, f64), b: (f64, f64)) -> bool {
        (a.0 - b.0).abs() < 1e-6 && (a.1 - b.1).abs() < 1e-6
    }

    #[test]
    fn sin_giro_es_traslacion_entera() {
        let r = Recorte::de_rect(10.4, 20.0, 110.4, 70.0);
        assert_eq!(r.tamano(), (100, 50));
        let m = r.matriz();
        let p = m.aplicar((10.0, 20.0));
        assert!(cerca(p, (0.0, 0.0)), "{p:?}");
        assert_eq!(m.tx.fract(), 0.0);
    }

    #[test]
    fn con_giro_las_esquinas_van_a_las_del_lienzo() {
        let mut r = Recorte::de_rect(0.0, 0.0, 200.0, 100.0);
        r.cx = 300.0;
        r.ang = 30f64.to_radians();
        let m = r.matriz();
        let e = r.esquinas();
        assert!(cerca(m.aplicar(e[0]), (0.0, 0.0)));
        assert!(cerca(m.aplicar(e[1]), (200.0, 0.0)));
        assert!(cerca(m.aplicar(e[2]), (200.0, 100.0)));
        assert!(cerca(m.aplicar(e[3]), (0.0, 100.0)));
        // Local ↔ documento.
        let q = (12.0, -7.0);
        assert!(cerca(r.a_local(r.de_local(q)), q));
    }

    #[test]
    fn estirar_deja_fijo_el_lado_opuesto() {
        let r = Recorte::de_rect(0.0, 0.0, 100.0, 100.0);
        // Asa derecha hasta x = 150.
        let n = estirar(&r, (1, 0), (150.0, 50.0), None);
        assert!((n.w - 150.0).abs() < 1e-9 && (n.h - 100.0).abs() < 1e-9);
        assert!(cerca(n.esquinas()[0], (0.0, 0.0)));
        // Esquina superior izquierda con proporción 2:1.
        let n = estirar(&r, (-1, -1), (-100.0, -10.0), Some(2.0));
        assert!((n.w / n.h - 2.0).abs() < 1e-9);
        assert!(cerca(n.esquinas()[2], (100.0, 100.0)));
        // No se da la vuelta: mínimo 1 px.
        let n = estirar(&r, (1, 0), (-500.0, 0.0), None);
        assert!(n.w >= 1.0);
        // Con el marco girado, el lado fijo sigue en su sitio.
        let mut g = r;
        g.ang = 0.7;
        let fijo = g.esquinas()[0];
        let n = estirar(&g, (1, 1), g.de_local((90.0, 80.0)), None);
        assert!(cerca(n.esquinas()[0], fijo));
    }

    #[test]
    fn proporciones() {
        let o = OpcionesRecorte {
            proporcion: 1,
            ..Default::default()
        };
        let r = Recorte::de_rect(0.0, 0.0, 10.0, 10.0);
        assert_eq!(o.razon((300, 200), false, &r), Some(1.5));
        let o = OpcionesRecorte {
            proporcion: 0,
            ..Default::default()
        };
        assert_eq!(o.razon((300, 200), false, &r), None);
        assert_eq!(o.razon((300, 200), true, &r), Some(1.0));
        let o = OpcionesRecorte {
            proporcion: 3,
            girada: true,
            ..Default::default()
        };
        assert_eq!(o.razon((1, 1), false, &r), Some(5.0 / 4.0));
    }
}
