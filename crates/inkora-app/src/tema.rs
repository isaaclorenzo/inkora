//! Tema visual: grises neutros (sin tinte de color) para no sesgar la
//! percepción del color al pintar, en tres tonos a elegir.

use std::sync::Arc;

use egui::{Color32, CornerRadius, FontData, FontDefinitions, FontFamily, Stroke, Visuals};

use crate::preferencias::{Preferencias, Tema};

pub const ACENTO: Color32 = Color32::from_rgb(122, 140, 255);
pub const AVISO: Color32 = Color32::from_rgb(235, 185, 90);

/// Añade la fuente de iconos (Phosphor) como respaldo de las de texto, para
/// poder mezclar iconos y texto en cualquier etiqueta.
pub fn fuentes(ctx: &egui::Context) {
    ctx.set_fonts(definiciones(Vec::new()));
    // Japonés, coreano y chino (nombres de capas, de fuentes...): con las
    // fuentes del sistema, que se cargan aparte para no retrasar el arranque.
    let ctx = ctx.clone();
    std::thread::spawn(move || {
        let extra = fuentes_cjk();
        if !extra.is_empty() {
            log::info!("respaldo CJK de la interfaz: {}", extra.len());
            ctx.set_fonts(definiciones(extra));
            ctx.request_repaint();
        }
    });
}

fn definiciones(extra: Vec<(String, FontData)>) -> FontDefinitions {
    let mut f = FontDefinitions::default();
    f.font_data.insert(
        "iconos".into(),
        Arc::new(FontData::from_static(crate::iconos::FUENTE)),
    );
    let nombres: Vec<String> = extra.iter().map(|(n, _)| n.clone()).collect();
    for (n, d) in extra {
        f.font_data.insert(n, Arc::new(d));
    }
    for familia in [FontFamily::Proportional, FontFamily::Monospace] {
        let lista = f.families.entry(familia).or_default();
        lista.push("iconos".into());
        lista.extend(nombres.iter().cloned());
    }
    f
}

/// Fuentes del sistema con letras japonesas, coreanas y chinas (la primera
/// que exista de cada grupo). Se proyectan en memoria, sin copiarlas.
fn fuentes_cjk() -> Vec<(String, FontData)> {
    let grupos: &[&[&str]] = if cfg!(windows) {
        &[
            &["meiryo.ttc", "YuGothR.ttc", "msgothic.ttc"],
            &["malgun.ttf", "gulim.ttc"],
            &["msyh.ttc", "simsun.ttc"],
        ]
    } else {
        &[
            &[
                "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
                "/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc",
                "/usr/share/fonts/opentype/ipafont-gothic/ipag.ttf",
            ],
            &["/usr/share/fonts/truetype/nanum/NanumGothic.ttf"],
        ]
    };
    let dir_windows = std::env::var_os("WINDIR")
        .map(|w| std::path::PathBuf::from(w).join("Fonts"))
        .unwrap_or_else(|| "C:\\Windows\\Fonts".into());
    let mut v = Vec::new();
    for (i, grupo) in grupos.iter().enumerate() {
        for nombre in *grupo {
            let ruta = if cfg!(windows) {
                dir_windows.join(nombre)
            } else {
                std::path::PathBuf::from(nombre)
            };
            let Ok(archivo) = std::fs::File::open(&ruta) else {
                continue;
            };
            // SAFETY: fuente del sistema, de solo lectura; no cambia mientras
            // la aplicación está abierta.
            let Ok(mapa) = (unsafe { memmap2::Mmap::map(&archivo) }) else {
                continue;
            };
            let datos = FontData::from_blob(Arc::new(mapa), 0);
            v.push((format!("cjk{i}"), datos));
            break;
        }
    }
    v
}

/// Grises del tema: (panel, panel oscuro, widget, borde, texto).
fn grises(t: Tema) -> (u8, u8, u8, u8) {
    match t {
        Tema::Oscuro => (40, 30, 54, 24),
        Tema::Medio => (72, 58, 88, 50),
        Tema::Claro => (222, 238, 204, 180),
    }
}

pub fn aplicar(ctx: &egui::Context, p: &Preferencias) {
    let claro = p.tema == Tema::Claro;
    let (panel, oscuro, widget, borde) = grises(p.tema);
    let g = Color32::from_gray;
    let paso = |base: u8, d: i16| -> Color32 {
        let d = if claro { -d } else { d };
        g((base as i16 + d).clamp(0, 255) as u8)
    };
    let mut v = if claro {
        Visuals::light()
    } else {
        Visuals::dark()
    };
    v.panel_fill = g(panel);
    v.window_fill = g(panel);
    v.extreme_bg_color = g(oscuro);
    v.faint_bg_color = paso(panel, 6);
    v.window_stroke = Stroke::new(1.0, g(borde));
    v.window_corner_radius = CornerRadius::same(8);
    v.menu_corner_radius = CornerRadius::same(6);
    v.selection.bg_fill = ACENTO.gamma_multiply(if claro { 0.45 } else { 0.55 });
    // El texto de lo seleccionado va sobre el acento: necesita contraste.
    v.selection.stroke = Stroke::new(
        1.0,
        if claro {
            Color32::from_rgb(20, 30, 110)
        } else {
            Color32::WHITE
        },
    );
    v.hyperlink_color = ACENTO;
    v.warn_fg_color = AVISO;
    v.widgets.noninteractive.bg_fill = g(panel);
    v.widgets.noninteractive.weak_bg_fill = g(panel);
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, g(borde));
    v.widgets.inactive.bg_fill = g(widget);
    v.widgets.inactive.weak_bg_fill = paso(widget, -4);
    v.widgets.hovered.bg_fill = paso(widget, 12);
    v.widgets.hovered.weak_bg_fill = paso(widget, 8);
    v.widgets.active.bg_fill = paso(widget, 22);
    v.widgets.active.weak_bg_fill = paso(widget, 18);
    for w in [
        &mut v.widgets.inactive,
        &mut v.widgets.hovered,
        &mut v.widgets.active,
    ] {
        w.corner_radius = CornerRadius::same(4);
    }
    let tema = if claro {
        egui::Theme::Light
    } else {
        egui::Theme::Dark
    };
    ctx.set_theme(tema);
    ctx.set_visuals_of(tema, v);
    ctx.style_mut_of(tema, |s| {
        s.spacing.item_spacing = egui::vec2(6.0, 5.0);
        s.spacing.button_padding = egui::vec2(7.0, 3.0);
        s.spacing.slider_width = 120.0;
        s.interaction.tooltip_delay = 0.35;
        s.interaction.selectable_labels = false;
    });
    ctx.set_zoom_factor(p.escala);
}

/// Color del área de trabajo alrededor del lienzo.
pub fn fondo_trabajo(p: &Preferencias) -> Color32 {
    Color32::from_gray(p.fondo_trabajo)
}

/// Gris de los textos secundarios.
pub fn tenue(ui: &egui::Ui) -> Color32 {
    ui.visuals().weak_text_color()
}
