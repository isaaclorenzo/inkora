//! Herramientas Pluma (trazados Bézier) y Mesa de trabajo, como en
//! Photoshop, y el dibujo de guías de página, mesas y trazados sobre el
//! lienzo.

use egui::{Color32, Pos2, Stroke};
use inkora_brush::InputPoint;
use inkora_core::trazado::{Nodo, Trazado};
use inkora_core::{IRect, Mesa};

use crate::app::{Activa, Gesto};
use crate::iconos as ic;
use crate::tema;

/// Qué se arrastra con la Pluma.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum AgarrePluma {
    /// Nodo recién puesto: arrastrar saca las manecillas (nodo suave).
    Nuevo,
    Punto,
    Salida,
    Entrada,
}

/// Qué se arrastra con la Mesa de trabajo.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum AgarreMesa {
    Crear,
    Mover,
    /// Bordes que se mueven: (izquierdo, arriba, derecho, abajo).
    Borde(bool, bool, bool, bool),
}

/// Tamaños de mesa habituales: (nombre, ancho, alto).
pub const TAMANOS_MESA: &[(&str, i32, i32)] = &[
    ("Publicación cuadrada 1080", 1080, 1080),
    ("Publicación vertical 1080 × 1350", 1080, 1350),
    ("Historia 1080 × 1920", 1080, 1920),
    ("Webtoon 800 × 1280", 800, 1280),
    ("Miniatura 1280 × 720", 1280, 720),
    ("Full HD 1920 × 1080", 1920, 1080),
    ("Pegatina / emote 512", 512, 512),
    ("Postal A6 a 300 ppp", 1240, 1748),
    ("A5 a 300 ppp", 1748, 2480),
    ("A4 a 300 ppp", 2480, 3508),
];

/// «Base N» con el primer N que no usa ningún nombre de `usados`.
fn nombre_libre<'a>(base: &str, usados: impl Iterator<Item = &'a str> + Clone) -> String {
    (1..)
        .map(|n| format!("{base} {n}"))
        .find(|c| usados.clone().all(|u| u != c))
        .unwrap_or_else(|| base.to_string())
}

fn dist(a: (f32, f32), b: (f32, f32)) -> f32 {
    ((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)).sqrt()
}

impl Activa {
    /// Radio de agarre en píxeles del documento (9 px de pantalla).
    fn radio_agarre(&self) -> f32 {
        let ppp = self.ctx.pixels_per_point() as f64;
        (9.0 * ppp / self.lienzo.vista.zoom.max(1e-3)) as f32
    }

    fn trazado_activo(&self) -> Option<usize> {
        self.lienzo
            .trazado_activo
            .filter(|&i| i < self.lienzo.doc.trazados.len())
    }

    // ----- Pluma ----------------------------------------------------------------

    pub(crate) fn pluma_presionar(&mut self, doc: (f64, f64)) -> Option<Gesto> {
        let p = (doc.0 as f32, doc.1 as f32);
        let r = self.radio_agarre();
        let ctrl = self.mods.control_key();
        let alt = self.mods.alt_key();
        if let Some(i) = self.trazado_activo() {
            let t = &mut self.lienzo.doc.trazados[i];
            if let Some((n, salida)) = t.manecilla_en(p, r) {
                return Some(Gesto::Pluma {
                    trazado: i,
                    nodo: n,
                    que: if salida {
                        AgarrePluma::Salida
                    } else {
                        AgarrePluma::Entrada
                    },
                    ultimo: p,
                });
            }
            if let Some(n) = t.nodo_en(p, r) {
                let abierto = self.lienzo.trazado_abierto && !t.cerrado;
                if abierto && n == 0 && t.nodos.len() >= 2 && !ctrl {
                    // Clic en el primer punto: se cierra el trazado.
                    t.cerrado = true;
                    self.lienzo.trazado_abierto = false;
                    self.lienzo.marcar_modificado();
                    return Some(Gesto::Pluma {
                        trazado: i,
                        nodo: 0,
                        que: AgarrePluma::Nuevo,
                        ultimo: p,
                    });
                }
                if alt {
                    // Alt + clic: el nodo pasa a ser una esquina.
                    let nodo = &mut t.nodos[n];
                    nodo.entrada = nodo.p;
                    nodo.salida = nodo.p;
                    return None;
                }
                return Some(Gesto::Pluma {
                    trazado: i,
                    nodo: n,
                    que: AgarrePluma::Punto,
                    ultimo: p,
                });
            }
        }
        // Ctrl: elegir otro trazado tocando uno de sus puntos.
        if ctrl {
            for (j, t) in self.lienzo.doc.trazados.iter().enumerate() {
                if let Some(n) = t.nodo_en(p, r) {
                    self.lienzo.trazado_activo = Some(j);
                    self.lienzo.trazado_abierto = false;
                    return Some(Gesto::Pluma {
                        trazado: j,
                        nodo: n,
                        que: AgarrePluma::Punto,
                        ultimo: p,
                    });
                }
            }
            return None;
        }
        // Punto nuevo (y trazado nuevo si hace falta).
        let i = match self.trazado_activo() {
            Some(i) if self.lienzo.trazado_abierto && !self.lienzo.doc.trazados[i].cerrado => i,
            _ => {
                let nombre = nombre_libre(
                    "Trazado",
                    self.lienzo.doc.trazados.iter().map(|t| t.nombre.as_str()),
                );
                self.lienzo.doc.trazados.push(Trazado::nuevo(nombre));
                let i = self.lienzo.doc.trazados.len() - 1;
                self.lienzo.trazado_activo = Some(i);
                self.lienzo.trazado_abierto = true;
                i
            }
        };
        let t = &mut self.lienzo.doc.trazados[i];
        t.nodos.push(Nodo::esquina(p));
        let nodo = t.nodos.len() - 1;
        self.lienzo.marcar_modificado();
        Some(Gesto::Pluma {
            trazado: i,
            nodo,
            que: AgarrePluma::Nuevo,
            ultimo: p,
        })
    }

    pub(crate) fn pluma_arrastrar(
        &mut self,
        trazado: usize,
        nodo: usize,
        que: AgarrePluma,
        ultimo: (f32, f32),
        doc: (f64, f64),
    ) -> (f32, f32) {
        let p = (doc.0 as f32, doc.1 as f32);
        let alt = self.mods.alt_key();
        let r = self.radio_agarre() * 0.4;
        let Some(t) = self.lienzo.doc.trazados.get_mut(trazado) else {
            return p;
        };
        let Some(n) = t.nodos.get_mut(nodo) else {
            return p;
        };
        let espejo = |n: &Nodo, q: (f32, f32), largo: Option<f32>| {
            let (dx, dy) = (q.0 - n.p.0, q.1 - n.p.1);
            let l = (dx * dx + dy * dy).sqrt().max(1e-4);
            let k = largo.unwrap_or(l) / l;
            (n.p.0 - dx * k, n.p.1 - dy * k)
        };
        match que {
            AgarrePluma::Nuevo => {
                if dist(p, n.p) < r {
                    n.entrada = n.p;
                    n.salida = n.p;
                } else {
                    n.salida = p;
                    if !alt {
                        n.entrada = espejo(n, p, None);
                    }
                }
            }
            AgarrePluma::Punto => n.desplazar(p.0 - ultimo.0, p.1 - ultimo.1),
            AgarrePluma::Salida | AgarrePluma::Entrada => {
                let salida = que == AgarrePluma::Salida;
                let otra = if salida { n.entrada } else { n.salida };
                // Alt rompe la simetría (convertir punto, como en Photoshop).
                let acoplada = !alt && otra != n.p;
                let largo = dist(otra, n.p);
                let nueva_otra = espejo(n, p, Some(largo));
                if salida {
                    n.salida = p;
                    if acoplada {
                        n.entrada = nueva_otra;
                    }
                } else {
                    n.entrada = p;
                    if acoplada {
                        n.salida = nueva_otra;
                    }
                }
            }
        }
        self.lienzo.marcar_modificado();
        p
    }

    /// Teclas de la Pluma: Intro termina (Ctrl+Intro: selección), Retroceso
    /// quita el último punto, Esc termina.
    pub(crate) fn pluma_tecla(&mut self, key: egui::Key) -> bool {
        use egui::Key as K;
        let Some(i) = self.trazado_activo() else {
            return false;
        };
        match key {
            K::Enter if self.mods.control_key() => {
                self.trazado_a_seleccion();
                true
            }
            K::Enter | K::Escape if self.lienzo.trazado_abierto => {
                self.lienzo.trazado_abierto = false;
                true
            }
            K::Backspace if self.lienzo.trazado_abierto => {
                self.lienzo.abrir_extras();
                let t = &mut self.lienzo.doc.trazados[i];
                t.nodos.pop();
                if t.nodos.is_empty() {
                    self.lienzo.doc.trazados.remove(i);
                    self.lienzo.trazado_activo = None;
                    self.lienzo.trazado_abierto = false;
                }
                self.lienzo.cerrar_extras(crate::textos::HIS_PLUMA);
                true
            }
            _ => false,
        }
    }

    /// Máscara del trazado activo, o un aviso si no encierra nada.
    fn mascara_trazado(&mut self) -> Option<inkora_core::Mask> {
        let i = self.trazado_activo()?;
        let m = self.lienzo.doc.trazados[i].mascara(self.lienzo.bounds());
        if m.is_empty() {
            self.lienzo
                .avisar("El trazado no encierra ninguna zona del lienzo (hacen falta 3 puntos)");
            return None;
        }
        Some(m)
    }

    pub(crate) fn trazado_a_seleccion(&mut self) {
        let Some(m) = self.mascara_trazado() else {
            return;
        };
        let op = match (self.mods.shift_key(), self.mods.alt_key()) {
            (true, true) => inkora_core::MaskOp::Intersect,
            (true, false) => inkora_core::MaskOp::Add,
            (false, true) => inkora_core::MaskOp::Subtract,
            _ => inkora_core::MaskOp::Replace,
        };
        self.lienzo.seleccionar(m, op);
        self.lienzo.trazado_abierto = false;
    }

    fn rellenar_trazado(&mut self) {
        let Some(m) = self.mascara_trazado() else {
            return;
        };
        let c = self.herramientas.color;
        self.lienzo.rellenar_mascara(&m, c, "Rellenar trazado");
    }

    /// Contornea el trazado con el pincel actual (como «Contornear trazado»
    /// de Photoshop). Con «simular presión» entra y sale afilado.
    fn contornear_trazado(&mut self) {
        let Some(i) = self.trazado_activo() else {
            return;
        };
        let Some(mut pincel) = self
            .herramientas
            .resuelto(crate::herramientas::Herramienta::Pincel)
        else {
            return;
        };
        // El trazado ya es suave: sin estabilizador ni corrección.
        pincel.ajustes.smoothing = 0.0;
        pincel.ajustes.correccion = 0.0;
        let t = &self.lienzo.doc.trazados[i];
        let mut pts = t.puntos(1.0);
        if t.cerrado
            && let Some(&f) = pts.first()
        {
            pts.push(f);
        }
        if pts.len() < 2 {
            return;
        }
        let simular = self.herramientas.simular_presion;
        let n = pts.len();
        let curva = self.herramientas.curva.clone();
        let color = self.herramientas.color;
        let presion = |k: usize| {
            if simular {
                let f = k as f32 / (n - 1) as f32;
                (f * std::f32::consts::PI).sin().powf(0.6).max(0.08)
            } else {
                1.0
            }
        };
        let ip = |k: usize, q: (f32, f32)| {
            let mut p = InputPoint::new(q.0, q.1, presion(k));
            p.time = k as f64 * 0.002;
            p
        };
        if !self
            .lienzo
            .empezar_trazo(ip(0, pts[0]), pincel, &curva, color, false)
        {
            return;
        }
        for (k, q) in pts.iter().enumerate().skip(1) {
            self.lienzo.seguir_trazo(ip(k, *q));
        }
        self.lienzo.terminar_trazo();
    }

    pub(crate) fn opciones_pluma(&mut self, ui: &mut egui::Ui) {
        let nombres: Vec<String> = self
            .lienzo
            .doc
            .trazados
            .iter()
            .map(|t| t.nombre.clone())
            .collect();
        let activo = self.trazado_activo();
        egui::ComboBox::from_id_salt("trazados")
            .selected_text(activo.map_or("Sin trazado".to_string(), |i| nombres[i].clone()))
            .width(130.0)
            .show_ui(ui, |ui| {
                for (i, n) in nombres.iter().enumerate() {
                    if ui.selectable_label(activo == Some(i), n).clicked() {
                        self.lienzo.trazado_activo = Some(i);
                        self.lienzo.trazado_abierto = false;
                    }
                }
            });
        if ui
            .button(ic::PLUS)
            .on_hover_text("Trazado nuevo: el próximo clic empieza otro")
            .clicked()
        {
            self.lienzo.trazado_abierto = false;
            self.lienzo.trazado_activo = None;
        }
        let hay = activo.is_some();
        ui.separator();
        if ui
            .add_enabled(
                hay,
                egui::Button::new(format!("{} Selección", ic::SELECTION)),
            )
            .on_hover_text("Hacer selección con el trazado (Ctrl+Intro)")
            .clicked()
        {
            self.trazado_a_seleccion();
        }
        if ui
            .add_enabled(
                hay,
                egui::Button::new(format!("{} Rellenar", ic::PAINT_BUCKET)),
            )
            .on_hover_text("Rellenar el trazado con el color principal")
            .clicked()
        {
            self.rellenar_trazado();
        }
        if ui
            .add_enabled(
                hay,
                egui::Button::new(format!("{} Contornear", ic::PAINT_BRUSH)),
            )
            .on_hover_text("Pintar a lo largo del trazado con el pincel actual")
            .clicked()
        {
            self.contornear_trazado();
        }
        ui.checkbox(&mut self.herramientas.simular_presion, "Simular presión");
        ui.separator();
        if let Some(i) = activo {
            let cerrado = self.lienzo.doc.trazados[i].cerrado;
            if !cerrado
                && self.lienzo.doc.trazados[i].nodos.len() >= 3
                && ui
                    .button("Cerrar")
                    .on_hover_text("Unir el último punto con el primero")
                    .clicked()
            {
                self.lienzo.abrir_extras();
                self.lienzo.doc.trazados[i].cerrado = true;
                self.lienzo.trazado_abierto = false;
                self.lienzo.cerrar_extras(crate::textos::HIS_PLUMA);
            }
            if ui
                .button(ic::TRASH)
                .on_hover_text("Eliminar este trazado")
                .clicked()
            {
                self.lienzo.abrir_extras();
                self.lienzo.doc.trazados.remove(i);
                self.lienzo.trazado_activo = None;
                self.lienzo.trazado_abierto = false;
                self.lienzo.cerrar_extras("Eliminar trazado");
            }
        }
        ui.weak("Clic: esquina · Arrastrar: curva · Alt: romper manecilla · Ctrl: mover puntos · Intro: terminar");
    }

    // ----- Mesa de trabajo -----------------------------------------------------------

    fn mesa_activa(&self) -> Option<usize> {
        self.lienzo
            .mesa_activa
            .filter(|&i| i < self.lienzo.doc.mesas.len())
    }

    pub(crate) fn mesa_presionar(&mut self, doc: (f64, f64)) -> Option<Gesto> {
        let p = (doc.0 as f32, doc.1 as f32);
        let r = self.radio_agarre();
        // Bordes de la mesa activa.
        if let Some(i) = self.mesa_activa() {
            let m = self.lienzo.doc.mesas[i].rect;
            let cerca = |a: i32, v: f32| (a as f32 - v).abs() <= r;
            let dentro_x = p.0 >= m.x0 as f32 - r && p.0 <= m.x1 as f32 + r;
            let dentro_y = p.1 >= m.y0 as f32 - r && p.1 <= m.y1 as f32 + r;
            let (iz, ar, de, ab) = (
                cerca(m.x0, p.0) && dentro_y,
                cerca(m.y0, p.1) && dentro_x,
                cerca(m.x1, p.0) && dentro_y,
                cerca(m.y1, p.1) && dentro_x,
            );
            if iz || ar || de || ab {
                return Some(Gesto::Mesa {
                    mesa: i,
                    que: AgarreMesa::Borde(iz, ar, de, ab),
                    inicio: doc,
                    r0: m,
                });
            }
        }
        // Dentro de una mesa: se elige y se mueve.
        let hit = self
            .lienzo
            .doc
            .mesas
            .iter()
            .rposition(|m| m.rect.contains(p.0.floor() as i32, p.1.floor() as i32));
        if let Some(i) = hit {
            self.lienzo.mesa_activa = Some(i);
            return Some(Gesto::Mesa {
                mesa: i,
                que: AgarreMesa::Mover,
                inicio: doc,
                r0: self.lienzo.doc.mesas[i].rect,
            });
        }
        // Fuera: se dibuja una mesa nueva.
        let nombre = nombre_libre(
            "Mesa de trabajo",
            self.lienzo.doc.mesas.iter().map(|m| m.nombre.as_str()),
        );
        let (x, y) = (p.0.round() as i32, p.1.round() as i32);
        self.lienzo.doc.mesas.push(Mesa {
            nombre,
            rect: IRect::new(x, y, x, y),
        });
        let i = self.lienzo.doc.mesas.len() - 1;
        self.lienzo.mesa_activa = Some(i);
        Some(Gesto::Mesa {
            mesa: i,
            que: AgarreMesa::Crear,
            inicio: doc,
            r0: IRect::new(x, y, x, y),
        })
    }

    pub(crate) fn mesa_arrastrar(
        &mut self,
        mesa: usize,
        que: AgarreMesa,
        inicio: (f64, f64),
        r0: IRect,
        doc: (f64, f64),
    ) {
        let (dx, dy) = (
            (doc.0 - inicio.0).round() as i32,
            (doc.1 - inicio.1).round() as i32,
        );
        let Some(m) = self.lienzo.doc.mesas.get_mut(mesa) else {
            return;
        };
        m.rect = match que {
            AgarreMesa::Crear => IRect::new(
                r0.x0.min(r0.x0 + dx),
                r0.y0.min(r0.y0 + dy),
                r0.x0.max(r0.x0 + dx),
                r0.y0.max(r0.y0 + dy),
            ),
            AgarreMesa::Mover => IRect::new(r0.x0 + dx, r0.y0 + dy, r0.x1 + dx, r0.y1 + dy),
            AgarreMesa::Borde(iz, ar, de, ab) => {
                let mut r = r0;
                if iz {
                    r.x0 = (r0.x0 + dx).min(r0.x1 - 1);
                }
                if ar {
                    r.y0 = (r0.y0 + dy).min(r0.y1 - 1);
                }
                if de {
                    r.x1 = (r0.x1 + dx).max(r0.x0 + 1);
                }
                if ab {
                    r.y1 = (r0.y1 + dy).max(r0.y0 + 1);
                }
                r
            }
        };
        self.lienzo.marcar_modificado();
    }

    pub(crate) fn mesa_soltar(&mut self, mesa: usize, que: AgarreMesa) {
        // Un clic sin arrastrar no deja mesas vacías.
        if que == AgarreMesa::Crear
            && let Some(m) = self.lienzo.doc.mesas.get(mesa)
            && (m.rect.width() < 4 || m.rect.height() < 4)
        {
            self.lienzo.doc.mesas.remove(mesa);
            self.lienzo.mesa_activa = None;
        }
    }

    /// Añade una mesa del tamaño dado a la derecha de las demás, ampliando
    /// el lienzo si no cabe.
    fn anadir_mesa(&mut self, nombre: &str, w: i32, h: i32) {
        let d = &self.lienzo.doc;
        let separacion = 100;
        let x0 = d
            .mesas
            .iter()
            .map(|m| m.rect.x1 + separacion)
            .max()
            .unwrap_or(0);
        let r = IRect::new(x0, 0, x0 + w, h);
        let (ancho, alto) = (
            (d.width as i32).max(r.x1) as u32,
            (d.height as i32).max(r.y1) as u32,
        );
        if (ancho, alto) != (d.width, d.height) {
            self.lienzo.tamano_lienzo(ancho, alto, (0.0, 0.0));
        }
        self.lienzo.abrir_extras();
        self.lienzo.doc.mesas.push(Mesa {
            nombre: nombre.to_string(),
            rect: r,
        });
        self.lienzo.mesa_activa = Some(self.lienzo.doc.mesas.len() - 1);
        self.lienzo.cerrar_extras(crate::textos::HIS_MESA);
        self.lienzo.ajustar_vista();
    }

    fn exportar_mesas(&mut self) {
        let Some(carpeta) = self.dialogo_archivo().pick_folder() else {
            return;
        };
        self.lienzo.asentar();
        let base = self.lienzo.nombre();
        // Nombres de archivo válidos en Windows y sin repetir.
        let mut usados = std::collections::HashSet::new();
        let zonas: Vec<(IRect, std::path::PathBuf)> = self
            .lienzo
            .doc
            .mesas
            .iter()
            .map(|m| {
                let limpio: String = m
                    .nombre
                    .trim()
                    .chars()
                    .map(|c| {
                        if "\\/:*?\"<>|".contains(c) || c.is_control() {
                            '_'
                        } else {
                            c
                        }
                    })
                    .collect();
                let mut archivo = format!("{base} - {limpio}");
                let mut k = 2;
                while !usados.insert(archivo.to_lowercase()) {
                    archivo = format!("{base} - {limpio} ({k})");
                    k += 1;
                }
                (m.rect, carpeta.join(format!("{archivo}.png")))
            })
            .collect();
        let doc = self.lienzo.doc.clone();
        let total = zonas.len();
        match inkora_io::exportar_regiones(&doc, &zonas) {
            Ok(n) if n < total => self.lienzo.avisar(format!(
                "{n} de {total} mesas exportadas (las demás están fuera del lienzo)"
            )),
            Ok(n) => self.lienzo.avisar(format!("{n} mesas exportadas")),
            Err(e) => {
                log::error!("exportar mesas: {e:#}");
                self.lienzo.avisar("No se pudieron exportar las mesas");
            }
        }
    }

    pub(crate) fn opciones_mesa(&mut self, ui: &mut egui::Ui) {
        let activa = self.mesa_activa();
        egui::ComboBox::from_id_salt("tam_mesa")
            .selected_text(format!("{} Tamaño", ic::FRAME_CORNERS))
            .width(110.0)
            .show_ui(ui, |ui| {
                for &(n, w, h) in TAMANOS_MESA {
                    if ui.selectable_label(false, n).clicked() {
                        match activa {
                            Some(i) => {
                                self.lienzo.abrir_extras();
                                let r = &mut self.lienzo.doc.mesas[i].rect;
                                *r = IRect::new(r.x0, r.y0, r.x0 + w, r.y0 + h);
                                self.lienzo.cerrar_extras(crate::textos::HIS_MESA);
                            }
                            None => self.anadir_mesa(n, w, h),
                        }
                    }
                }
            });
        if ui
            .button(format!("{} Añadir", ic::PLUS))
            .on_hover_text("Nueva mesa a la derecha, del tamaño de la activa (o del lienzo)")
            .clicked()
        {
            let (w, h) = match activa {
                Some(i) => {
                    let r = self.lienzo.doc.mesas[i].rect;
                    (r.width(), r.height())
                }
                None => (self.lienzo.doc.width as i32, self.lienzo.doc.height as i32),
            };
            let nombre = nombre_libre(
                "Mesa de trabajo",
                self.lienzo.doc.mesas.iter().map(|m| m.nombre.as_str()),
            );
            self.anadir_mesa(&nombre, w, h);
        }
        if let Some(i) = activa {
            ui.separator();
            let m = &mut self.lienzo.doc.mesas[i];
            let (ancho, alto) = (m.rect.width(), m.rect.height());
            let mut nombre = m.nombre.clone();
            let r = ui.add(egui::TextEdit::singleline(&mut nombre).desired_width(140.0));
            ui.weak(format!("{ancho} × {alto} px"));
            if r.changed() {
                self.lienzo.abrir_extras();
                self.lienzo.doc.mesas[i].nombre = nombre;
                self.lienzo.marcar_modificado();
            }
            if r.lost_focus() {
                self.lienzo.cerrar_extras("Renombrar mesa");
            }
            if ui
                .button(ic::TRASH)
                .on_hover_text("Eliminar la mesa (el dibujo se queda)")
                .clicked()
            {
                self.lienzo.abrir_extras();
                self.lienzo.doc.mesas.remove(i);
                self.lienzo.mesa_activa = None;
                self.lienzo.cerrar_extras("Eliminar mesa");
            }
        }
        ui.separator();
        let hay = !self.lienzo.doc.mesas.is_empty();
        if ui
            .add_enabled(
                hay,
                egui::Button::new(format!("{} Exportar mesas…", ic::EXPORT)),
            )
            .on_hover_text("Un PNG por mesa de trabajo")
            .clicked()
        {
            self.exportar_mesas();
        }
        ui.weak("Arrastra fuera para crear · dentro para mover · bordes para cambiar el tamaño");
    }

    // ----- Dibujo sobre el lienzo -----------------------------------------------------

    pub(crate) fn dibujar_extras(&self, p: &egui::Painter, a_pant: &impl Fn((f64, f64)) -> Pos2) {
        let d = &self.lienzo.doc;
        let rect_pant = |r: IRect| {
            [
                a_pant((r.x0 as f64, r.y0 as f64)),
                a_pant((r.x1 as f64, r.y0 as f64)),
                a_pant((r.x1 as f64, r.y1 as f64)),
                a_pant((r.x0 as f64, r.y1 as f64)),
            ]
        };
        let cerrar = |v: [Pos2; 4]| {
            let mut l = v.to_vec();
            l.push(v[0]);
            l
        };
        // Guías de página: acabado en rojo, marco interior en azul.
        if self.prefs.ver_guias
            && let Some(g) = d.guias
        {
            p.add(egui::Shape::dashed_line(
                &cerrar(rect_pant(g.acabado)),
                Stroke::new(1.0, Color32::from_rgb(230, 70, 70)),
                6.0,
                4.0,
            ));
            p.add(egui::Shape::line(
                cerrar(rect_pant(g.marco)),
                Stroke::new(1.0, Color32::from_rgb(70, 130, 240)),
            ));
            // Marcas de corte en las esquinas del acabado.
            for q in rect_pant(g.acabado) {
                p.circle_stroke(q, 3.0, Stroke::new(1.0, Color32::from_rgb(230, 70, 70)));
            }
        }
        // Mesas de trabajo.
        let activa = self.mesa_activa();
        let mostrar_mesas = !d.mesas.is_empty();
        if mostrar_mesas {
            for (i, m) in d.mesas.iter().enumerate() {
                let esq = rect_pant(m.rect);
                let sel = activa == Some(i)
                    && self.herramientas.activa == crate::herramientas::Herramienta::Mesa;
                let color = if sel {
                    tema::ACENTO
                } else {
                    Color32::from_gray(200)
                };
                p.add(egui::Shape::line(
                    cerrar(esq),
                    Stroke::new(if sel { 2.0 } else { 1.0 }, color),
                ));
                let arriba = esq.iter().fold(esq[0], |a, b| {
                    if b.y < a.y || (b.y == a.y && b.x < a.x) {
                        *b
                    } else {
                        a
                    }
                });
                p.text(
                    arriba + egui::vec2(0.0, -4.0),
                    egui::Align2::LEFT_BOTTOM,
                    &m.nombre,
                    egui::FontId::proportional(12.0),
                    color,
                );
                if sel {
                    for q in esq {
                        p.rect_filled(
                            egui::Rect::from_center_size(q, egui::vec2(7.0, 7.0)),
                            0.0,
                            Color32::WHITE,
                        );
                        p.rect_stroke(
                            egui::Rect::from_center_size(q, egui::vec2(7.0, 7.0)),
                            0.0,
                            Stroke::new(1.0, Color32::BLACK),
                            egui::StrokeKind::Middle,
                        );
                    }
                }
            }
        }
        // Trazados: todos finos; el activo con sus puntos y manecillas.
        let pluma = self.herramientas.activa == crate::herramientas::Herramienta::Pluma;
        let activo = self.trazado_activo();
        for (i, t) in d.trazados.iter().enumerate() {
            let es_activo = activo == Some(i);
            if !pluma && !es_activo {
                continue;
            }
            let mut pts: Vec<Pos2> = t
                .puntos(2.0 / self.lienzo.vista.zoom.max(0.01) as f32)
                .into_iter()
                .map(|q| a_pant((q.0 as f64, q.1 as f64)))
                .collect();
            if t.cerrado
                && let Some(&f) = pts.first()
            {
                pts.push(f);
            }
            let color = if es_activo {
                Color32::from_rgb(60, 140, 255)
            } else {
                Color32::from_rgb(150, 170, 210)
            };
            if pts.len() > 1 {
                p.add(egui::Shape::line(
                    pts.clone(),
                    Stroke::new(3.0, Color32::from_black_alpha(90)),
                ));
                p.add(egui::Shape::line(pts, Stroke::new(1.3, color)));
            }
            if !(pluma && es_activo) {
                continue;
            }
            for n in &t.nodos {
                let c = a_pant((n.p.0 as f64, n.p.1 as f64));
                for h in [n.entrada, n.salida] {
                    if h != n.p {
                        let q = a_pant((h.0 as f64, h.1 as f64));
                        p.line_segment([c, q], Stroke::new(1.0, color));
                        p.circle_filled(q, 3.5, Color32::WHITE);
                        p.circle_stroke(q, 3.5, Stroke::new(1.0, color));
                    }
                }
                let caja = egui::Rect::from_center_size(c, egui::vec2(7.0, 7.0));
                p.rect_filled(
                    caja,
                    0.0,
                    if n.es_esquina() {
                        Color32::WHITE
                    } else {
                        color
                    },
                );
                p.rect_stroke(
                    caja,
                    0.0,
                    Stroke::new(1.0, Color32::BLACK),
                    egui::StrokeKind::Middle,
                );
            }
            // Vista previa del tramo siguiente hasta el cursor.
            if self.lienzo.trazado_abierto
                && !t.cerrado
                && self.gesto.is_none()
                && let (Some(u), Some(c)) = (t.nodos.last(), self.cursor)
            {
                let ppp = p.ctx().pixels_per_point() as f64;
                let cur = egui::pos2((c.0 / ppp) as f32, (c.1 / ppp) as f32);
                let a = a_pant((u.p.0 as f64, u.p.1 as f64));
                p.add(egui::Shape::dashed_line(
                    &[a, cur],
                    Stroke::new(1.0, color),
                    4.0,
                    4.0,
                ));
            }
        }
    }
}
