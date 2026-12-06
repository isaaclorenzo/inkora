//! Onomatopeyas listas para usar: un estilo (fuente, colores, contorno y
//! relieve) y la palabra. Se insertan como texto editable en el centro de
//! la vista, con todo seleccionado para cambiarla escribiendo encima.

use inkora_core::{Color, Texto};

use crate::app::Activa;
use crate::iconos as ic;
use crate::lienzo::fuentes;
use crate::textos as t;

pub(crate) struct EstiloSfx {
    pub nombre: &'static str,
    familia: &'static str,
    color: [f32; 3],
    /// Contorno y relieve en fracciones del tamaño de la letra.
    contorno: f32,
    color_contorno: [f32; 3],
    relieve: f32,
    color_relieve: [f32; 3],
}

pub(crate) const ESTILOS: &[EstiloSfx] = &[
    EstiloSfx {
        nombre: "Explosión",
        familia: "Bangers",
        color: [1.0, 0.86, 0.1],
        contorno: 0.06,
        color_contorno: [0.86, 0.1, 0.05],
        relieve: 0.08,
        color_relieve: [0.1, 0.02, 0.02],
    },
    EstiloSfx {
        nombre: "Cómic clásico",
        familia: "Luckiest Guy",
        color: [0.95, 0.15, 0.12],
        contorno: 0.05,
        color_contorno: [1.0, 1.0, 1.0],
        relieve: 0.07,
        color_relieve: [0.0, 0.0, 0.0],
    },
    EstiloSfx {
        nombre: "Manga",
        familia: "Dela Gothic One",
        color: [0.0, 0.0, 0.0],
        contorno: 0.07,
        color_contorno: [1.0, 1.0, 1.0],
        relieve: 0.0,
        color_relieve: [0.0, 0.0, 0.0],
    },
    EstiloSfx {
        nombre: "Manga suave",
        familia: "Reggae One",
        color: [1.0, 1.0, 1.0],
        contorno: 0.06,
        color_contorno: [0.0, 0.0, 0.0],
        relieve: 0.0,
        color_relieve: [0.0, 0.0, 0.0],
    },
    EstiloSfx {
        nombre: "Webtoon",
        familia: "Titan One",
        color: [1.0, 1.0, 1.0],
        contorno: 0.06,
        color_contorno: [0.12, 0.1, 0.3],
        relieve: 0.06,
        color_relieve: [0.35, 0.3, 0.95],
    },
    EstiloSfx {
        nombre: "Terror",
        familia: "Creepster",
        color: [0.62, 0.0, 0.02],
        contorno: 0.03,
        color_contorno: [0.0, 0.0, 0.0],
        relieve: 0.0,
        color_relieve: [0.0, 0.0, 0.0],
    },
    EstiloSfx {
        nombre: "Tierno",
        familia: "Rubik Bubbles",
        color: [1.0, 0.55, 0.78],
        contorno: 0.04,
        color_contorno: [1.0, 1.0, 1.0],
        relieve: 0.05,
        color_relieve: [0.55, 0.2, 0.6],
    },
    EstiloSfx {
        nombre: "Rotulador",
        familia: "Permanent Marker",
        color: [0.05, 0.05, 0.05],
        contorno: 0.0,
        color_contorno: [1.0, 1.0, 1.0],
        relieve: 0.0,
        color_relieve: [0.0, 0.0, 0.0],
    },
];

/// Categorías con sus palabras y, en las de otros idiomas, qué significan.
pub(crate) const PALABRAS: &[(&str, &[(&str, &str)])] = &[
    (
        "Golpes",
        &[
            ("¡POW!", ""),
            ("¡BAM!", ""),
            ("¡PAF!", ""),
            ("¡ZAS!", ""),
            ("¡PUM!", ""),
            ("¡CRACK!", ""),
            ("¡WHAM!", ""),
            ("¡KAPOW!", ""),
            ("¡SMACK!", ""),
            ("¡THUD!", ""),
        ],
    ),
    (
        "Explosiones",
        &[
            ("¡BOOM!", ""),
            ("¡KABOOM!", ""),
            ("¡BANG!", ""),
            ("¡BLAM!", ""),
            ("¡CRASH!", ""),
            ("¡RATATATÁ!", ""),
        ],
    ),
    (
        "Movimiento",
        &[
            ("¡ZOOM!", ""),
            ("¡FIUUU!", ""),
            ("¡SWOOSH!", ""),
            ("¡ZIP!", ""),
            ("¡WHOOSH!", ""),
            ("¡ÑIIIC!", ""),
        ],
    ),
    (
        "Sonidos",
        &[
            ("¡RING!", ""),
            ("¡BIP!", ""),
            ("TOC TOC", ""),
            ("¡SPLASH!", ""),
            ("¡CLIC!", ""),
            ("¡GRRR!", ""),
            ("¡ÑAM!", ""),
            ("ZZZ…", ""),
            ("¡ACHÍS!", ""),
            ("¡GLUP!", ""),
            ("¡SNIF!", ""),
            ("¡JA JA!", ""),
        ],
    ),
    (
        "Manga (japonés)",
        &[
            ("ドドドド", "Presencia imponente (dododo)"),
            ("ゴゴゴゴ", "Tensión, amenaza (gogogo)"),
            ("ドン", "Golpe seco o aparición (don)"),
            ("バーン", "Portazo, disparo, entrada triunfal (baan)"),
            ("ドキドキ", "Latidos del corazón (dokidoki)"),
            ("ザワザワ", "Murmullo, inquietud (zawazawa)"),
            ("シーン", "Silencio absoluto (shiin)"),
            ("ゴロゴロ", "Trueno, algo que rueda (gorogoro)"),
            ("ガーン", "Impacto emocional, shock (gaan)"),
            ("キラキラ", "Brillo, destello (kirakira)"),
            ("ズドーン", "Golpe enorme (zudoon)"),
            ("パチパチ", "Aplausos, chispas (pachipachi)"),
        ],
    ),
    (
        "Webtoon (coreano)",
        &[
            ("쾅!", "Golpe, explosión (kwang)"),
            ("두근두근", "Latidos (dugeun dugeun)"),
            ("휙", "Movimiento rápido (hwik)"),
            ("털썩", "Caer sentado o desplomarse (teolsseok)"),
            ("짝!", "Bofetada, palmada (jjak)"),
            ("쿵", "Golpe sordo, paso pesado (kung)"),
        ],
    ),
];

fn color(c: [f32; 3]) -> Color {
    Color::rgb(c[0], c[1], c[2])
}

impl EstiloSfx {
    pub(crate) fn texto(&self, palabra: &str, tam: f32) -> Texto {
        Texto {
            contenido: palabra.to_string(),
            familia: self.familia.to_string(),
            tam,
            color: color(self.color),
            contorno: (self.contorno * tam).round(),
            color_contorno: color(self.color_contorno),
            relieve: (self.relieve * tam).round(),
            color_relieve: color(self.color_relieve),
            ..Default::default()
        }
    }
}

impl Activa {
    /// Menú de onomatopeyas de la barra de opciones del texto.
    pub(crate) fn menu_onomatopeyas(&mut self, ui: &mut egui::Ui) {
        crate::texto_ui::menu_fijo(ui, format!("{} Onomatopeyas", ic::MEGAPHONE), |ui| {
            ui.set_max_width(460.0);
            ui.label(egui::RichText::new("Estilo").strong());
            ui.horizontal_wrapped(|ui| {
                for (i, e) in ESTILOS.iter().enumerate() {
                    ui.selectable_value(&mut self.estilo_sfx, i, e.nombre);
                }
            });
            ui.separator();
            let mut elegida = None;
            egui::ScrollArea::vertical()
                .max_height(380.0)
                .show(ui, |ui| {
                    for (cat, palabras) in PALABRAS {
                        ui.label(egui::RichText::new(*cat).strong());
                        ui.horizontal_wrapped(|ui| {
                            for (p, significado) in *palabras {
                                let b = ui.button(*p);
                                let b = if significado.is_empty() {
                                    b
                                } else {
                                    b.on_hover_text(*significado)
                                };
                                if b.clicked() {
                                    elegida = Some(*p);
                                }
                            }
                        });
                        ui.add_space(4.0);
                    }
                });
            ui.weak("Se añade en el centro, lista para cambiar la palabra escribiendo.");
            if let Some(p) = elegida {
                self.insertar_onomatopeya(p);
                ui.close();
            }
        })
        .on_hover_text("Onomatopeyas de cómic, manga y webtoon");
    }

    pub(crate) fn insertar_onomatopeya(&mut self, palabra: &str) {
        if fuentes().is_none() {
            self.lienzo.avisar(t::AV_FUENTES_CARGANDO);
            return;
        }
        let estilo = &ESTILOS[self.estilo_sfx.min(ESTILOS.len() - 1)];
        let d = &self.lienzo.doc;
        let lado = d.width.min(d.height) as f32;
        let tam = (lado * 0.12).clamp(24.0, 800.0);
        let mut texto = estilo.texto(palabra, tam);
        // Centrado (más o menos) en lo que se ve.
        let c = self.lienzo.vista.centro;
        let ancho = palabra.chars().count() as f32 * tam * 0.6;
        texto.x = c.0 as f32 - ancho / 2.0;
        texto.y = c.1 as f32 - tam * 0.6;
        // Si ya hay una en ese sitio, la nueva se corre un poco.
        let ocupado = |x: f32, y: f32| {
            self.lienzo.doc.layers.iter().any(|l| {
                l.texto
                    .as_ref()
                    .is_some_and(|o| (o.x - x).abs() < 2.0 && (o.y - y).abs() < 2.0)
            })
        };
        for _ in 0..40 {
            if !ocupado(texto.x, texto.y) {
                break;
            }
            texto.x += tam * 0.4;
            texto.y += tam * 0.4;
        }
        // El color del texto es el principal (como en Photoshop).
        self.herramientas.poner_color(texto.color);
        if self.lienzo.editar_texto(None, texto)
            && let Some(e) = self.lienzo.texto.as_mut()
        {
            e.seleccionar_todo();
        }
    }
}
