//! Tema visual: grises neutros (sin tinte de color) para no sesgar la
//! percepción del color al pintar.

use egui::{Color32, CornerRadius, Stroke, Visuals};

/// Fondo del área de trabajo alrededor del lienzo.
pub const FONDO_TRABAJO: Color32 = Color32::from_gray(58);
pub const PANEL: Color32 = Color32::from_gray(40);
pub const PANEL_OSCURO: Color32 = Color32::from_gray(32);
pub const ACENTO: Color32 = Color32::from_rgb(122, 140, 255);

pub fn aplicar(ctx: &egui::Context) {
    // El selector RGB de egui utiliza el símbolo de portapapeles.
    #[cfg(windows)]
    if let Some(windows) = std::env::var_os("SystemRoot")
        && let Ok(datos) =
            std::fs::read(std::path::PathBuf::from(windows).join("Fonts/seguisym.ttf"))
    {
        let mut fuentes = egui::FontDefinitions::default();
        let nombre = "Segoe UI Symbol".to_owned();
        fuentes
            .font_data
            .insert(nombre.clone(), egui::FontData::from_owned(datos).into());
        fuentes
            .families
            .entry(egui::FontFamily::Proportional)
            .or_default()
            .push(nombre);
        ctx.set_fonts(fuentes);
    }
    let mut v = Visuals::dark();
    v.panel_fill = PANEL;
    v.window_fill = PANEL;
    v.extreme_bg_color = PANEL_OSCURO;
    v.faint_bg_color = Color32::from_gray(46);
    v.window_stroke = Stroke::new(1.0, Color32::from_gray(24));
    v.window_corner_radius = CornerRadius::same(6);
    v.menu_corner_radius = CornerRadius::same(6);
    v.selection.bg_fill = ACENTO.gamma_multiply(0.55);
    v.selection.stroke = Stroke::new(1.0, ACENTO);
    v.hyperlink_color = ACENTO;
    v.widgets.noninteractive.bg_fill = PANEL;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, Color32::from_gray(26));
    v.widgets.inactive.bg_fill = Color32::from_gray(54);
    v.widgets.inactive.weak_bg_fill = Color32::from_gray(50);
    v.widgets.hovered.bg_fill = Color32::from_gray(66);
    v.widgets.hovered.weak_bg_fill = Color32::from_gray(62);
    v.widgets.active.bg_fill = Color32::from_gray(76);
    v.widgets.active.weak_bg_fill = Color32::from_gray(72);
    ctx.set_theme(egui::Theme::Dark);
    ctx.set_visuals_of(egui::Theme::Dark, v);
    ctx.style_mut_of(egui::Theme::Dark, |s| {
        s.spacing.item_spacing = egui::vec2(6.0, 5.0);
        s.spacing.button_padding = egui::vec2(7.0, 3.0);
        s.interaction.tooltip_delay = 0.35;
    });
}
