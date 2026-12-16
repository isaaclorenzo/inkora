//! Página de inicio: tus trabajos con su miniatura, el último para seguir
//! con él y tamaños para empezar algo nuevo (como la de Photoshop).
//!
//! La lista sale de los archivos recientes y de los `.ink` de sus carpetas
//! y de `Documentos\Inkora`. Se lee en segundo plano: primero los nombres y
//! fechas; después, una a una, las miniaturas que guarda cada `.ink`.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::SystemTime;

use egui::{Color32, CornerRadius, Pos2, Rect, RichText, Sense, Stroke, Vec2};

use crate::app::Activa;
use crate::comandos::Comando;
use crate::dialogos::{Estructura, Nuevo, Unidad, Uso};
use crate::iconos as ic;
use crate::tema;
use crate::textos as t;

/// Como mucho se listan estos trabajos.
const MAX_TRABAJOS: usize = 500;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(crate) enum Orden {
    #[default]
    Fecha,
    Nombre,
}

pub(crate) struct Trabajo {
    pub ruta: PathBuf,
    pub nombre: String,
    pub carpeta: String,
    pub modificado: Option<SystemTime>,
    pub bytes: u64,
    pub existe: bool,
    /// Ancho, alto y capas, cuando ya se ha leído.
    pub info: Option<(u32, u32, usize)>,
    pub miniatura: Option<egui::TextureHandle>,
    /// No se pudo leer (dañado o de una versión más nueva).
    pub ilegible: bool,
}

enum Mensaje {
    Lista(Vec<Trabajo>),
    Vistazo(PathBuf, Option<inkora_io::Vistazo>),
}

#[derive(Default)]
pub(crate) struct Inicio {
    pub abierta: bool,
    buscar: String,
    orden: Orden,
    lista: bool,
    trabajos: Vec<Trabajo>,
    cargando: bool,
    rx: Option<mpsc::Receiver<Mensaje>>,
}

/// Carpeta donde Inkora propone guardar: `Documentos\Inkora`.
pub(crate) fn carpeta_trabajos() -> Option<PathBuf> {
    let casa = std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)?;
    // OneDrive puede haberse llevado la carpeta Documentos.
    let candidatas = [
        casa.join("Documents"),
        casa.join("Documentos"),
        casa.join("OneDrive").join("Documents"),
        casa.join("OneDrive").join("Documentos"),
    ];
    let docs = candidatas
        .iter()
        .find(|d| d.is_dir())
        .cloned()
        .unwrap_or_else(|| candidatas[0].clone());
    Some(docs.join("Inkora"))
}

fn es_ink(p: &Path) -> bool {
    p.extension().and_then(|e| e.to_str()).is_some_and(|e| {
        e.eq_ignore_ascii_case(crate::archivo::EXT)
            || e.eq_ignore_ascii_case(crate::archivo::EXT_ANTIGUA)
    })
}

fn trabajo(ruta: PathBuf) -> Trabajo {
    let meta = std::fs::metadata(&ruta).ok();
    let nombre = ruta
        .file_stem()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let carpeta = ruta
        .parent()
        .and_then(|p| p.file_name())
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    Trabajo {
        nombre,
        carpeta,
        modificado: meta.as_ref().and_then(|m| m.modified().ok()),
        bytes: meta.as_ref().map_or(0, |m| m.len()),
        existe: meta.as_ref().is_some_and(|m| m.is_file()),
        info: None,
        miniatura: None,
        ilegible: false,
        ruta,
    }
}

/// Busca los trabajos (en otro hilo) y luego lee sus miniaturas.
fn explorar(
    recientes: Vec<PathBuf>,
    carpetas: Vec<PathBuf>,
    ocultos: HashSet<PathBuf>,
    tx: mpsc::Sender<Mensaje>,
    ctx: egui::Context,
) {
    let mut vistos = HashSet::new();
    let mut rutas = Vec::new();
    let mut anadir = |r: PathBuf, rutas: &mut Vec<PathBuf>| {
        let clave = std::fs::canonicalize(&r).unwrap_or_else(|_| r.clone());
        if !ocultos.contains(&r) && vistos.insert(clave) {
            rutas.push(r);
        }
    };
    for r in recientes {
        anadir(r, &mut rutas);
    }
    let n_recientes = rutas.len();
    let mut pendientes: Vec<(PathBuf, u8)> = carpetas.into_iter().map(|c| (c, 0)).collect();
    while let Some((dir, nivel)) = pendientes.pop() {
        let Ok(it) = std::fs::read_dir(&dir) else {
            continue;
        };
        for e in it.flatten() {
            let p = e.path();
            if es_ink(&p) {
                anadir(p, &mut rutas);
            } else if nivel == 0 && e.file_type().is_ok_and(|t| t.is_dir()) {
                // Un nivel de subcarpetas (un proyecto por carpeta).
                pendientes.push((p, 1));
            }
            if rutas.len() >= MAX_TRABAJOS {
                break;
            }
        }
    }
    // Primero los recientes (en el orden en que se usaron: abrir un archivo
    // sin cambiarlo también cuenta); después el resto, del más nuevo al más
    // antiguo.
    let mut lista: Vec<(usize, Trabajo)> = rutas.into_iter().map(trabajo).enumerate().collect();
    lista.sort_by(|(i, a), (j, b)| {
        let ri = (*i < n_recientes).then_some(*i);
        let rj = (*j < n_recientes).then_some(*j);
        match (ri, rj) {
            (Some(x), Some(y)) => x.cmp(&y),
            (Some(_), None) => std::cmp::Ordering::Less,
            (None, Some(_)) => std::cmp::Ordering::Greater,
            (None, None) => b.modificado.cmp(&a.modificado),
        }
    });
    let lista: Vec<Trabajo> = lista.into_iter().map(|(_, t)| t).collect();
    let orden: Vec<PathBuf> = lista
        .iter()
        .filter(|t| t.existe)
        .map(|t| t.ruta.clone())
        .collect();
    if tx.send(Mensaje::Lista(lista)).is_err() {
        return;
    }
    ctx.request_repaint();
    for r in orden {
        let v = inkora_io::vistazo(&r).ok();
        if tx.send(Mensaje::Vistazo(r, v)).is_err() {
            return;
        }
        ctx.request_repaint();
    }
}

/// «hace 5 min», «ayer», «hace 3 días» o la fecha.
pub(crate) fn hace(t: SystemTime) -> String {
    let Ok(d) = SystemTime::now().duration_since(t) else {
        return "ahora".into();
    };
    let s = d.as_secs();
    match s {
        0..60 => "hace un momento".into(),
        60..3600 => format!("hace {} min", s / 60),
        3600..86400 => format!("hace {} h", s / 3600),
        86400..172800 => "ayer".into(),
        172800..2592000 => format!("hace {} días", s / 86400),
        _ => fecha(t),
    }
}

/// Fecha corta (día, mes y año) sin depender de la zona horaria.
fn fecha(t: SystemTime) -> String {
    let dias = t
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() / 86400) as i64;
    // Días desde 1970 → fecha civil (algoritmo de Howard Hinnant).
    let z = dias + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let dia = doy - (153 * mp + 2) / 5 + 1;
    let mes = if mp < 10 { mp + 3 } else { mp - 9 };
    let ano = yoe + era * 400 + i64::from(mes <= 2);
    const MESES: [&str; 12] = [
        "ene", "feb", "mar", "abr", "may", "jun", "jul", "ago", "sep", "oct", "nov", "dic",
    ];
    format!("{dia} {} {ano}", MESES[(mes - 1) as usize])
}

fn bytes(n: u64) -> String {
    match n {
        0..1024 => format!("{n} B"),
        1024..1_048_576 => format!("{:.0} KB", n as f64 / 1024.0),
        _ => format!("{:.1} MB", n as f64 / 1_048_576.0),
    }
}

/// Una línea de texto recortada con «…» si no cabe.
fn linea(
    ui: &egui::Ui,
    texto: &str,
    tam: f32,
    color: Color32,
    ancho: f32,
) -> std::sync::Arc<egui::Galley> {
    lineas(ui, texto, tam, color, ancho, 1)
}

/// Texto en `filas` líneas como mucho, recortado con «…».
fn lineas(
    ui: &egui::Ui,
    texto: &str,
    tam: f32,
    color: Color32,
    ancho: f32,
    filas: usize,
) -> std::sync::Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::single_section(
        texto.to_string(),
        egui::TextFormat {
            font_id: egui::FontId::proportional(tam),
            color,
            ..Default::default()
        },
    );
    job.wrap = egui::text::TextWrapping {
        max_width: ancho,
        max_rows: filas,
        break_anywhere: filas == 1,
        overflow_character: Some('…'),
    };
    ui.fonts_mut(|f| f.layout_job(job))
}

/// Pinta la miniatura ajustada dentro de `r` (o un icono si no la hay).
fn pintar_miniatura(ui: &egui::Ui, r: Rect, t: &Trabajo) {
    let p = ui.painter();
    p.rect_filled(r, CornerRadius::same(6), Color32::from_gray(30));
    if let Some(tex) = &t.miniatura {
        let [w, h] = tex.resolution();
        let k = ((r.width() - 12.0) / w as f32).min((r.height() - 12.0) / h as f32);
        let tam = Vec2::new(w as f32 * k, h as f32 * k);
        let dst = Rect::from_center_size(r.center(), tam);
        // Sombra suave bajo la hoja.
        p.rect_filled(
            dst.translate(Vec2::new(0.0, 2.0)).expand(1.0),
            2.0,
            Color32::from_black_alpha(90),
        );
        egui::Image::new(tex).paint_at(ui, dst);
    } else {
        let (icono, color) = if !t.existe {
            (ic::FILE_DASHED, Color32::from_gray(90))
        } else if t.ilegible {
            (ic::WARNING, tema::AVISO)
        } else {
            (ic::FILE_IMAGE, Color32::from_gray(80))
        };
        p.text(
            r.center(),
            egui::Align2::CENTER_CENTER,
            icono,
            egui::FontId::proportional(32.0),
            color,
        );
    }
}

/// Qué hacer tras pintar la página.
enum Accion {
    Abrir(PathBuf),
    Quitar(PathBuf),
    Carpeta(PathBuf),
    Nuevo(Box<Nuevo>),
    Comando(Comando),
    Cerrar,
}

/// Tamaños para empezar rápido.
const RAPIDOS: &[(&str, &str, u32, u32, f32)] = &[
    (ic::FILE, "A4 ilustración", 2480, 3508, 300.0),
    (ic::COLUMNS, "Página de manga B4", 0, 0, 0.0),
    (ic::ROWS, "Webtoon", 800, 1280, 72.0),
    (
        ic::IMAGE_SQUARE,
        "Publicación 1080 × 1350",
        1080,
        1350,
        72.0,
    ),
    (ic::MONITOR, "Pantalla 1920 × 1080", 1920, 1080, 72.0),
];

fn nuevo_rapido(i: usize) -> Nuevo {
    let (_, nombre, mut w, mut h, mut dpi) = RAPIDOS[i];
    let mut pagina = None;
    let mut uso = Uso::Ilustracion;
    if w == 0 {
        let (pw, ph, pd, _) = crate::manga_ui::pagina(0);
        (w, h, dpi) = (pw, ph, pd);
        pagina = Some(0);
        uso = Uso::Comic;
    }
    Nuevo {
        nombre: t::SIN_TITULO.to_string(),
        uso,
        ancho: w,
        alto: h,
        dpi,
        unidad: Unidad::Px,
        papel: Color32::WHITE,
        transparente: false,
        estructura: Estructura::UnaCapa,
        nombre_preajuste: nombre.to_string(),
        pagina,
    }
}

impl Activa {
    /// Muestra la página de inicio y empieza a buscar los trabajos.
    pub(crate) fn abrir_inicio(&mut self) {
        let i = &mut self.pagina_inicio;
        i.abierta = true;
        i.cargando = true;
        let (tx, rx) = mpsc::channel();
        i.rx = Some(rx);
        let recientes = self.prefs.recientes.clone();
        let mut carpetas: Vec<PathBuf> = Vec::new();
        if let Some(c) = carpeta_trabajos() {
            carpetas.push(c);
        }
        if let Some(c) = &self.prefs.carpeta {
            carpetas.push(c.clone());
        }
        for r in &recientes {
            if let Some(p) = r.parent() {
                carpetas.push(p.to_path_buf());
            }
        }
        carpetas.sort();
        carpetas.dedup();
        let ocultos: HashSet<PathBuf> = self.prefs.inicio_ocultos.iter().cloned().collect();
        let ctx = self.ctx.clone();
        std::thread::spawn(move || explorar(recientes, carpetas, ocultos, tx, ctx));
    }

    fn recibir_inicio(&mut self) {
        let Some(rx) = &self.pagina_inicio.rx else {
            return;
        };
        let mut fin = false;
        loop {
            match rx.try_recv() {
                Ok(Mensaje::Lista(l)) => {
                    // Las miniaturas ya leídas se conservan.
                    let viejas: Vec<Trabajo> = std::mem::take(&mut self.pagina_inicio.trabajos);
                    self.pagina_inicio.trabajos = l
                        .into_iter()
                        .map(|mut n| {
                            if let Some(v) = viejas
                                .iter()
                                .find(|v| v.ruta == n.ruta && v.modificado == n.modificado)
                            {
                                n.miniatura.clone_from(&v.miniatura);
                                n.info = v.info;
                            }
                            n
                        })
                        .collect();
                }
                Ok(Mensaje::Vistazo(ruta, v)) => {
                    let ctx = self.ctx.clone();
                    if let Some(tr) = self
                        .pagina_inicio
                        .trabajos
                        .iter_mut()
                        .find(|t| t.ruta == ruta)
                    {
                        match v {
                            Some(v) => {
                                tr.info = Some((v.ancho, v.alto, v.capas));
                                if let Some((w, h, px)) = v.miniatura {
                                    let img = egui::ColorImage::from_rgba_unmultiplied(
                                        [w as usize, h as usize],
                                        &px,
                                    );
                                    tr.miniatura = Some(ctx.load_texture(
                                        format!("inicio:{}", ruta.display()),
                                        img,
                                        egui::TextureOptions::LINEAR,
                                    ));
                                }
                            }
                            None => tr.ilegible = true,
                        }
                    }
                }
                Err(mpsc::TryRecvError::Empty) => break,
                Err(mpsc::TryRecvError::Disconnected) => {
                    fin = true;
                    break;
                }
            }
        }
        if fin {
            self.pagina_inicio.rx = None;
            self.pagina_inicio.cargando = false;
        }
    }

    pub(crate) fn cerrar_inicio(&mut self) {
        let i = &mut self.pagina_inicio;
        i.abierta = false;
        i.rx = None;
        // Las texturas se sueltan: la próxima vez se vuelven a leer.
        i.trabajos.clear();
    }

    /// La página entera (en lugar del lienzo y los paneles).
    pub(crate) fn pagina_inicio(&mut self, ui: &mut egui::Ui) {
        self.recibir_inicio();
        // El lienzo no está a la vista: que no reciba trazos.
        self.lienzo_rect = Rect::NOTHING;
        let mut accion: Option<Accion> = None;
        let fondo = tema::fondo_trabajo(&self.prefs);
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(fondo))
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        egui::Frame::NONE
                            .inner_margin(egui::Margin::symmetric(36, 28))
                            .show(ui, |ui| self.contenido_inicio(ui, &mut accion));
                    });
            });
        match accion {
            Some(Accion::Abrir(r)) => self.abrir_reciente = Some(r),
            Some(Accion::Quitar(r)) => {
                self.prefs.recientes.retain(|x| *x != r);
                if !self.prefs.inicio_ocultos.contains(&r) {
                    self.prefs.inicio_ocultos.push(r.clone());
                }
                self.pagina_inicio.trabajos.retain(|x| x.ruta != r);
            }
            Some(Accion::Carpeta(r)) => mostrar_en_carpeta(&r),
            Some(Accion::Nuevo(n)) => self.crear_documento(&n),
            Some(Accion::Comando(c)) => self.ejecutar(c),
            Some(Accion::Cerrar) => self.cerrar_inicio(),
            None => {}
        }
    }

    fn contenido_inicio(&mut self, ui: &mut egui::Ui, accion: &mut Option<Accion>) {
        let ancho = ui.available_width();
        // ----- Cabecera ---------------------------------------------------------
        ui.horizontal(|ui| {
            ui.label(RichText::new(ic::FEATHER).size(30.0).color(tema::ACENTO));
            ui.vertical(|ui| {
                ui.label(RichText::new("Inkora").size(26.0).strong());
                ui.label(RichText::new("¿Qué vas a crear hoy?").color(tema::tenue(ui)));
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .button(format!("{} Ir al lienzo", ic::ARROW_RIGHT))
                    .on_hover_text("Volver al documento abierto (Esc)")
                    .clicked()
                {
                    *accion = Some(Accion::Cerrar);
                }
                if ui
                    .button(format!("{} Abrir…", ic::FOLDER_OPEN))
                    .on_hover_text(self.atajos.texto(Comando::Abrir))
                    .clicked()
                {
                    *accion = Some(Accion::Comando(Comando::Abrir));
                }
                let nuevo = egui::Button::new(
                    RichText::new(format!("{} Nuevo archivo", ic::FILE_PLUS)).color(Color32::WHITE),
                )
                .fill(tema::ACENTO.gamma_multiply(0.8));
                if ui
                    .add(nuevo)
                    .on_hover_text(self.atajos.texto(Comando::Nuevo))
                    .clicked()
                {
                    *accion = Some(Accion::Comando(Comando::Nuevo));
                }
            });
        });
        ui.add_space(22.0);

        // ----- Continuar + empezar rápido ---------------------------------------
        let ultimo = self.pagina_inicio.trabajos.iter().position(|t| t.existe);
        ui.horizontal_top(|ui| {
            if let Some(i) = ultimo {
                self.tarjeta_continuar(ui, i, accion);
                ui.add_space(24.0);
            }
            ui.vertical(|ui| {
                ui.label(RichText::new("Empezar algo nuevo").size(16.0).strong());
                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::splat(10.0);
                    for k in 0..RAPIDOS.len() {
                        if tarjeta_rapida(ui, k).clicked() {
                            *accion = Some(Accion::Nuevo(Box::new(nuevo_rapido(k))));
                        }
                    }
                    let (r, resp) = ui.allocate_exact_size(Vec2::new(150.0, 110.0), Sense::click());
                    let hover = resp.hovered();
                    ui.painter().rect(
                        r,
                        CornerRadius::same(8),
                        if hover {
                            Color32::from_gray(58)
                        } else {
                            Color32::TRANSPARENT
                        },
                        Stroke::new(1.0, Color32::from_gray(80)),
                        egui::StrokeKind::Inside,
                    );
                    ui.painter().text(
                        r.center() - Vec2::new(0.0, 12.0),
                        egui::Align2::CENTER_CENTER,
                        ic::PLUS,
                        egui::FontId::proportional(26.0),
                        tema::ACENTO,
                    );
                    ui.painter().text(
                        r.center() + Vec2::new(0.0, 22.0),
                        egui::Align2::CENTER_CENTER,
                        "Otro tamaño…",
                        egui::FontId::proportional(13.0),
                        ui.visuals().text_color(),
                    );
                    if resp.clicked() {
                        *accion = Some(Accion::Comando(Comando::Nuevo));
                    }
                });
            });
        });
        ui.add_space(30.0);

        // ----- Tus trabajos -----------------------------------------------------
        let total = self.pagina_inicio.trabajos.len();
        ui.horizontal(|ui| {
            ui.label(RichText::new("Tus trabajos").size(18.0).strong());
            ui.label(RichText::new(format!("{total}")).color(tema::tenue(ui)));
            if self.pagina_inicio.cargando {
                ui.spinner();
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let i = &mut self.pagina_inicio;
                ui.selectable_value(&mut i.lista, true, ic::LIST)
                    .on_hover_text("Lista");
                ui.selectable_value(&mut i.lista, false, ic::SQUARES_FOUR)
                    .on_hover_text("Cuadrícula");
                ui.separator();
                egui::ComboBox::from_id_salt("orden_inicio")
                    .selected_text(match i.orden {
                        Orden::Fecha => "Más recientes",
                        Orden::Nombre => "Por nombre",
                    })
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut i.orden, Orden::Fecha, "Más recientes");
                        ui.selectable_value(&mut i.orden, Orden::Nombre, "Por nombre");
                    });
                ui.add(
                    egui::TextEdit::singleline(&mut i.buscar)
                        .hint_text(format!("{} Buscar", ic::MAGNIFYING_GLASS))
                        .desired_width(200.0),
                );
            });
        });
        ui.add_space(10.0);

        let buscar = self.pagina_inicio.buscar.to_lowercase();
        let mut indices: Vec<usize> = (0..total)
            .filter(|&k| {
                let t = &self.pagina_inicio.trabajos[k];
                buscar.is_empty()
                    || t.nombre.to_lowercase().contains(&buscar)
                    || t.carpeta.to_lowercase().contains(&buscar)
            })
            .collect();
        if self.pagina_inicio.orden == Orden::Nombre {
            indices.sort_by_key(|&k| self.pagina_inicio.trabajos[k].nombre.to_lowercase());
        }
        if indices.is_empty() {
            ui.add_space(30.0);
            ui.vertical_centered(|ui| {
                ui.label(
                    RichText::new(ic::IMAGES)
                        .size(40.0)
                        .color(Color32::from_gray(90)),
                );
                ui.add_space(6.0);
                let txt = if total == 0 && !self.pagina_inicio.cargando {
                    "Aquí aparecerán tus trabajos en cuanto guardes el primero."
                } else if total == 0 {
                    "Buscando tus trabajos…"
                } else {
                    "Ningún trabajo con ese nombre."
                };
                ui.label(RichText::new(txt).color(tema::tenue(ui)));
            });
            return;
        }
        if self.pagina_inicio.lista {
            for k in indices {
                self.fila_trabajo(ui, k, ancho, accion);
            }
        } else {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::splat(14.0);
                for k in indices {
                    self.tarjeta_trabajo(ui, k, accion);
                }
            });
        }
        ui.add_space(20.0);
        ui.horizontal(|ui| {
            let mut ver = self.prefs.inicio_al_arrancar;
            if ui
                .checkbox(&mut ver, "Mostrar esta página al abrir Inkora")
                .changed()
            {
                self.prefs.inicio_al_arrancar = ver;
            }
            if !self.prefs.inicio_ocultos.is_empty()
                && ui
                    .link(format!(
                        "Volver a mostrar los {} quitados",
                        self.prefs.inicio_ocultos.len()
                    ))
                    .clicked()
            {
                self.prefs.inicio_ocultos.clear();
                self.abrir_inicio();
            }
        });
    }

    fn tarjeta_continuar(&self, ui: &mut egui::Ui, i: usize, accion: &mut Option<Accion>) {
        let t = &self.pagina_inicio.trabajos[i];
        let tam = Vec2::new(420.0, 300.0);
        let (r, resp) = ui.allocate_exact_size(tam, Sense::click());
        let hover = resp.hovered();
        let p = ui.painter();
        p.rect_filled(
            r,
            CornerRadius::same(10),
            if hover {
                Color32::from_gray(52)
            } else {
                Color32::from_gray(42)
            },
        );
        let mini = Rect::from_min_size(r.min + Vec2::splat(12.0), Vec2::new(210.0, tam.y - 24.0));
        pintar_miniatura(ui, mini, t);
        let x = mini.right() + 16.0;
        let ancho = r.right() - x - 14.0;
        let mut y = r.top() + 18.0;
        let p = ui.painter();
        p.text(
            Pos2::new(x, y),
            egui::Align2::LEFT_TOP,
            "CONTINUAR",
            egui::FontId::proportional(11.0),
            tema::ACENTO,
        );
        y += 20.0;
        let g = lineas(
            ui,
            &t.nombre,
            20.0,
            ui.visuals().strong_text_color(),
            ancho,
            2,
        );
        let alto = g.size().y;
        ui.painter().galley(Pos2::new(x, y), g, Color32::WHITE);
        y += alto + 6.0;
        let mut datos = Vec::new();
        if let Some(m) = t.modificado {
            datos.push(format!("Editado {}", hace(m)));
        }
        if let Some((w, h, capas)) = t.info {
            datos.push(format!("{w} × {h} px"));
            datos.push(format!("{capas} capa{}", if capas == 1 { "" } else { "s" }));
        }
        datos.push(bytes(t.bytes));
        datos.push(format!("{} {}", ic::FOLDER_SIMPLE, t.carpeta));
        for d in datos {
            let g = linea(ui, &d, 13.0, tema::tenue(ui), ancho);
            let a = g.size().y;
            ui.painter().galley(Pos2::new(x, y), g, Color32::WHITE);
            y += a + 4.0;
        }
        let boton = Rect::from_min_size(
            Pos2::new(x, r.bottom() - 52.0),
            Vec2::new(ancho.min(170.0), 36.0),
        );
        ui.painter().rect_filled(
            boton,
            CornerRadius::same(6),
            if hover {
                tema::ACENTO
            } else {
                tema::ACENTO.gamma_multiply(0.8)
            },
        );
        ui.painter().text(
            boton.center(),
            egui::Align2::CENTER_CENTER,
            format!("{}  Continuar", ic::ARROW_RIGHT),
            egui::FontId::proportional(15.0),
            Color32::WHITE,
        );
        let resp = resp.on_hover_text(t.ruta.display().to_string());
        if resp.clicked() {
            *accion = Some(Accion::Abrir(t.ruta.clone()));
        }
        menu_trabajo(&resp, t, accion);
    }

    fn tarjeta_trabajo(&self, ui: &mut egui::Ui, k: usize, accion: &mut Option<Accion>) {
        let t = &self.pagina_inicio.trabajos[k];
        let tam = Vec2::new(188.0, 232.0);
        let (r, resp) = ui.allocate_exact_size(tam, Sense::click());
        let hover = resp.hovered();
        let p = ui.painter();
        if hover {
            p.rect_filled(r, CornerRadius::same(8), Color32::from_gray(52));
        }
        let mini = Rect::from_min_size(r.min + Vec2::splat(6.0), Vec2::new(tam.x - 12.0, 168.0));
        pintar_miniatura(ui, mini, t);
        if hover {
            ui.painter().rect_stroke(
                mini,
                CornerRadius::same(6),
                Stroke::new(2.0, tema::ACENTO),
                egui::StrokeKind::Inside,
            );
        }
        let ancho = tam.x - 16.0;
        let color = if t.existe {
            ui.visuals().strong_text_color()
        } else {
            Color32::from_gray(110)
        };
        let g = linea(ui, &t.nombre, 14.0, color, ancho);
        ui.painter().galley(
            Pos2::new(r.left() + 8.0, mini.bottom() + 8.0),
            g,
            Color32::WHITE,
        );
        let sub = if !t.existe {
            "No se encuentra el archivo".to_string()
        } else if t.ilegible {
            "No se puede leer".to_string()
        } else {
            let mut s = t.modificado.map(hace).unwrap_or_default();
            if let Some((w, h, _)) = t.info {
                s += &format!(" · {w}×{h}");
            }
            s
        };
        let g = linea(ui, &sub, 12.0, tema::tenue(ui), ancho);
        ui.painter().galley(
            Pos2::new(r.left() + 8.0, mini.bottom() + 30.0),
            g,
            Color32::WHITE,
        );
        let resp = resp.on_hover_text(t.ruta.display().to_string());
        if resp.clicked() && t.existe {
            *accion = Some(Accion::Abrir(t.ruta.clone()));
        }
        menu_trabajo(&resp, t, accion);
    }

    fn fila_trabajo(&self, ui: &mut egui::Ui, k: usize, ancho: f32, accion: &mut Option<Accion>) {
        let t = &self.pagina_inicio.trabajos[k];
        let (r, resp) = ui.allocate_exact_size(Vec2::new(ancho, 60.0), Sense::click());
        let hover = resp.hovered();
        if hover {
            ui.painter()
                .rect_filled(r, CornerRadius::same(6), Color32::from_gray(52));
        }
        let mini = Rect::from_min_size(r.min + Vec2::new(6.0, 4.0), Vec2::new(70.0, 52.0));
        pintar_miniatura(ui, mini, t);
        let x = mini.right() + 14.0;
        let col = (r.right() - x) / 4.0;
        let color = if t.existe {
            ui.visuals().strong_text_color()
        } else {
            Color32::from_gray(110)
        };
        let celdas = [
            (t.nombre.clone(), color, col * 1.6),
            (t.carpeta.clone(), tema::tenue(ui), col),
            (
                t.modificado.map(hace).unwrap_or_else(|| "—".into()),
                tema::tenue(ui),
                col * 0.8,
            ),
            (
                match (t.existe, t.info) {
                    (false, _) => "No se encuentra".into(),
                    (_, Some((w, h, _))) => format!("{w} × {h} · {}", bytes(t.bytes)),
                    _ => bytes(t.bytes),
                },
                tema::tenue(ui),
                col * 0.6,
            ),
        ];
        let mut cx = x;
        for (txt, c, w) in celdas {
            let g = linea(ui, &txt, 13.0, c, w - 10.0);
            let y = r.center().y - g.size().y / 2.0;
            ui.painter().galley(Pos2::new(cx, y), g, Color32::WHITE);
            cx += w;
        }
        let resp = resp.on_hover_text(t.ruta.display().to_string());
        if resp.clicked() && t.existe {
            *accion = Some(Accion::Abrir(t.ruta.clone()));
        }
        menu_trabajo(&resp, t, accion);
    }
}

fn tarjeta_rapida(ui: &mut egui::Ui, k: usize) -> egui::Response {
    let (icono, nombre, w, h, dpi) = RAPIDOS[k];
    let (w, h, dpi) = if w == 0 {
        let (a, b, c, _) = crate::manga_ui::pagina(0);
        (a, b, c)
    } else {
        (w, h, dpi)
    };
    let (r, resp) = ui.allocate_exact_size(Vec2::new(150.0, 110.0), Sense::click());
    let hover = resp.hovered();
    let p = ui.painter();
    p.rect_filled(
        r,
        CornerRadius::same(8),
        if hover {
            Color32::from_gray(58)
        } else {
            Color32::from_gray(42)
        },
    );
    // Hoja a escala con la proporción del tamaño.
    let k = (34.0 / w.max(h) as f32).min(1.0);
    let hoja = Rect::from_center_size(
        Pos2::new(r.left() + 30.0, r.top() + 34.0),
        Vec2::new((w as f32 * k).max(8.0), (h as f32 * k).max(8.0)),
    );
    p.rect_filled(
        hoja,
        2.0,
        if hover {
            Color32::WHITE
        } else {
            Color32::from_gray(225)
        },
    );
    p.text(
        hoja.center(),
        egui::Align2::CENTER_CENTER,
        icono,
        egui::FontId::proportional(13.0),
        Color32::from_gray(120),
    );
    let g = linea(
        ui,
        nombre,
        13.0,
        ui.visuals().strong_text_color(),
        r.width() - 20.0,
    );
    ui.painter().galley(
        Pos2::new(r.left() + 10.0, r.top() + 62.0),
        g,
        Color32::WHITE,
    );
    let g = linea(
        ui,
        &format!("{w} × {h} px · {dpi:.0} ppp"),
        11.0,
        tema::tenue(ui),
        r.width() - 20.0,
    );
    ui.painter().galley(
        Pos2::new(r.left() + 10.0, r.top() + 84.0),
        g,
        Color32::WHITE,
    );
    resp.on_hover_text(format!("Nuevo documento: {nombre}"))
}

fn menu_trabajo(resp: &egui::Response, t: &Trabajo, accion: &mut Option<Accion>) {
    resp.context_menu(|ui| {
        if t.existe && ui.button(format!("{}  Abrir", ic::FOLDER_OPEN)).clicked() {
            *accion = Some(Accion::Abrir(t.ruta.clone()));
            ui.close();
        }
        if t.existe
            && ui
                .button(format!("{}  Mostrar en la carpeta", ic::FOLDER_SIMPLE))
                .clicked()
        {
            *accion = Some(Accion::Carpeta(t.ruta.clone()));
            ui.close();
        }
        if ui
            .button(format!("{}  Quitar de la lista", ic::X))
            .on_hover_text("No borra el archivo")
            .clicked()
        {
            *accion = Some(Accion::Quitar(t.ruta.clone()));
            ui.close();
        }
    });
}

/// Abre el explorador con el archivo seleccionado.
fn mostrar_en_carpeta(r: &Path) {
    #[cfg(windows)]
    {
        let mut arg = std::ffi::OsString::from("/select,");
        arg.push(r);
        if let Err(e) = std::process::Command::new("explorer").arg(arg).spawn() {
            log::warn!("no se pudo abrir el explorador: {e}");
        }
    }
    #[cfg(not(windows))]
    if let Some(d) = r.parent() {
        crate::texto_ui::abrir_carpeta(d);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn fechas_relativas() {
        let ahora = SystemTime::now();
        assert_eq!(hace(ahora), "hace un momento");
        assert_eq!(hace(ahora - Duration::from_secs(5 * 60)), "hace 5 min");
        assert_eq!(hace(ahora - Duration::from_secs(3 * 3600)), "hace 3 h");
        assert_eq!(hace(ahora - Duration::from_secs(30 * 3600)), "ayer");
        assert_eq!(hace(ahora - Duration::from_secs(4 * 86400)), "hace 4 días");
        // 1 de marzo de 2024 (año bisiesto) = 19783 días desde 1970.
        let t = SystemTime::UNIX_EPOCH + Duration::from_secs(19783 * 86400);
        assert_eq!(fecha(t), "1 mar 2024");
        assert_eq!(fecha(SystemTime::UNIX_EPOCH), "1 ene 1970");
    }

    #[test]
    fn explora_carpetas_y_recientes() {
        let dir = std::env::temp_dir().join("inkora-prueba-inicio");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("proyecto")).unwrap();
        let d = inkora_core::Document::new(64, 32, inkora_core::Color::WHITE, "Fondo");
        for r in ["a.ink", "proyecto/b.ink"] {
            inkora_io::Guardado::new()
                .guardar(&d, &dir.join(r))
                .unwrap();
        }
        std::fs::write(dir.join("roto.ink"), b"no soy un documento").unwrap();
        std::fs::write(dir.join("nota.txt"), b"x").unwrap();
        let falta = dir.join("borrado.ink");
        let (tx, rx) = mpsc::channel();
        explorar(
            vec![falta.clone(), dir.join("a.ink")],
            vec![dir.clone()],
            HashSet::new(),
            tx,
            egui::Context::default(),
        );
        let mut lista = Vec::new();
        let mut vistazos = Vec::new();
        for m in rx.try_iter() {
            match m {
                Mensaje::Lista(l) => lista = l,
                Mensaje::Vistazo(r, v) => vistazos.push((r, v.is_some())),
            }
        }
        let nombres: HashSet<String> = lista.iter().map(|t| t.nombre.clone()).collect();
        assert_eq!(
            nombres,
            ["a", "b", "roto", "borrado"].map(String::from).into()
        );
        assert!(!lista.iter().find(|t| t.nombre == "borrado").unwrap().existe);
        // Sin repetir «a.ink» (reciente y en la carpeta).
        assert_eq!(lista.len(), 4);
        // Los recientes primero, en su orden.
        assert_eq!(lista[0].nombre, "borrado");
        assert_eq!(lista[1].nombre, "a");
        // Se leen los que existen; el roto da error.
        assert_eq!(vistazos.len(), 3);
        assert!(
            vistazos
                .iter()
                .any(|(r, ok)| r.ends_with("roto.ink") && !ok)
        );
        assert!(vistazos.iter().any(|(r, ok)| r.ends_with("b.ink") && *ok));
        // Los quitados no aparecen.
        let (tx, rx) = mpsc::channel();
        let ocultos: HashSet<PathBuf> = [dir.join("a.ink")].into();
        explorar(
            vec![],
            vec![dir.clone()],
            ocultos,
            tx,
            egui::Context::default(),
        );
        let Some(Mensaje::Lista(l)) = rx.try_iter().next() else {
            panic!("sin lista");
        };
        assert!(l.iter().all(|t| t.nombre != "a"));
    }
}
