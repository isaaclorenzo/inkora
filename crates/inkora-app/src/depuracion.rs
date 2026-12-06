//! Medición de rendimiento y panel de depuración (F12).

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use inkora_input::{PenSample, PointerKind};

use crate::{sistema, textos as t};

#[derive(Default)]
pub struct Estadisticas {
    /// Duración de los últimos fotogramas (para la media).
    fotogramas: VecDeque<(Instant, f32)>,
    /// Latencias de entrada → presentación del último segundo, en µs.
    latencias: VecDeque<(Instant, u64)>,
    pub latencia_ultima_us: u64,
    /// Muestras del lápiz recibidas en el último segundo (marca de tiempo).
    muestras: VecDeque<u64>,
    pub ultima_muestra: Option<PenSample>,
    pub arranque_ms: Option<f64>,
    pub gpu: String,
    memoria: (u64, u64),
    memoria_leida: Option<Instant>,
}

impl Estadisticas {
    pub fn fotograma(&mut self, duracion: Duration) {
        let ahora = Instant::now();
        self.fotogramas
            .push_back((ahora, duracion.as_secs_f32() * 1000.0));
        while self.fotogramas.len() > 120 {
            self.fotogramas.pop_front();
        }
    }

    pub fn latencia(&mut self, us: u64) {
        let ahora = Instant::now();
        self.latencia_ultima_us = us;
        self.latencias.push_back((ahora, us));
        while let Some(&(t0, _)) = self.latencias.front() {
            if ahora.duration_since(t0) > Duration::from_secs(1) {
                self.latencias.pop_front();
            } else {
                break;
            }
        }
    }

    pub fn muestra(&mut self, s: &PenSample) {
        if s.kind == PointerKind::Pen {
            self.muestras.push_back(s.time_us);
            let limite = s.time_us.saturating_sub(1_000_000);
            while self.muestras.front().is_some_and(|&t0| t0 < limite) {
                self.muestras.pop_front();
            }
        }
        self.ultima_muestra = Some(*s);
    }

    /// Memoria del proceso, leída como mucho dos veces por segundo.
    pub fn memoria(&mut self) -> (u64, u64) {
        let ahora = Instant::now();
        if self
            .memoria_leida
            .is_none_or(|t0| ahora.duration_since(t0) > Duration::from_millis(500))
        {
            self.memoria = sistema::memoria();
            self.memoria_leida = Some(ahora);
        }
        self.memoria
    }

    fn fotograma_medio_ms(&self) -> f32 {
        if self.fotogramas.is_empty() {
            return 0.0;
        }
        self.fotogramas.iter().map(|f| f.1).sum::<f32>() / self.fotogramas.len() as f32
    }

    fn latencia_media_ms(&self) -> f32 {
        if self.latencias.is_empty() {
            return 0.0;
        }
        self.latencias.iter().map(|l| l.1 as f32).sum::<f32>()
            / self.latencias.len() as f32
            / 1000.0
    }

    fn latencia_max_ms(&self) -> f32 {
        self.latencias.iter().map(|l| l.1).max().unwrap_or(0) as f32 / 1000.0
    }

    pub fn panel(&mut self, ctx: &egui::Context, abierto: &mut bool, lapiz_recibidas: u64) {
        let (trabajo, privada) = self.memoria();
        egui::Window::new(t::DEP_TITULO)
            .open(abierto)
            .default_pos([24.0, 96.0])
            .resizable(false)
            .show(ctx, |ui| {
                ui.strong(t::DEP_RENDIMIENTO);
                egui::Grid::new("dep_rend")
                    .num_columns(2)
                    .spacing([16.0, 4.0])
                    .show(ui, |ui| {
                        ui.label(t::DEP_FOTOGRAMA);
                        ui.monospace(format!("{:.2} ms", self.fotograma_medio_ms()));
                        ui.end_row();
                        ui.label(t::DEP_LATENCIA);
                        ui.monospace(format!(
                            "{:.1} ms ({} {:.1}, {} {:.1})",
                            self.latencia_ultima_us as f32 / 1000.0,
                            t::DEP_LATENCIA_MEDIA,
                            self.latencia_media_ms(),
                            t::DEP_LATENCIA_MAX,
                            self.latencia_max_ms()
                        ));
                        ui.end_row();
                        ui.label(t::DEP_ARRANQUE);
                        ui.monospace(
                            self.arranque_ms
                                .map_or("—".into(), |ms| format!("{ms:.0} ms")),
                        );
                        ui.end_row();
                        ui.label(t::DEP_MEMORIA);
                        ui.monospace(format!(
                            "{:.0} MB / {:.0} MB",
                            sistema::mb(trabajo),
                            sistema::mb(privada)
                        ));
                        ui.end_row();
                        ui.label(t::DEP_GPU);
                        ui.monospace(&self.gpu);
                        ui.end_row();
                    });
                ui.separator();
                ui.strong(t::DEP_LAPIZ);
                match self.ultima_muestra {
                    None => {
                        ui.label(t::DEP_SIN_LAPIZ);
                    }
                    Some(s) => {
                        egui::Grid::new("dep_lapiz")
                            .num_columns(2)
                            .spacing([16.0, 4.0])
                            .show(ui, |ui| {
                                ui.label(t::DEP_DISPOSITIVO);
                                ui.monospace(match s.kind {
                                    PointerKind::Pen => t::DEP_LAPIZ_TIPO,
                                    PointerKind::Mouse => t::DEP_RATON,
                                    PointerKind::Touch => t::DEP_TACTIL,
                                });
                                ui.end_row();
                                ui.label(t::DEP_PRESION);
                                ui.add(
                                    egui::ProgressBar::new(s.pressure)
                                        .text(format!("{:.3}", s.pressure)),
                                );
                                ui.end_row();
                                ui.label(t::DEP_INCLINACION);
                                ui.monospace(format!("{:+.0}° / {:+.0}°", s.tilt_x, s.tilt_y));
                                ui.end_row();
                                ui.label(t::DEP_ROTACION);
                                ui.monospace(format!("{:.0}°", s.rotation));
                                ui.end_row();
                                ui.label(t::DEP_BOTONES);
                                ui.monospace(format!(
                                    "{} / {}",
                                    if s.eraser { t::SI } else { t::NO },
                                    if s.barrel { t::SI } else { t::NO }
                                ));
                                ui.end_row();
                                ui.label(t::DEP_FRECUENCIA);
                                ui.monospace(format!("{} Hz", self.muestras.len()));
                                ui.end_row();
                                ui.label(t::DEP_MUESTRAS);
                                ui.monospace(lapiz_recibidas.to_string());
                                ui.end_row();
                            });
                    }
                }
            });
    }
}
