//! Autoprueba: con `INKORA_AUTOPRUEBA=1` la aplicación ejecuta uno tras otro
//! todos los comandos (salvo los que abren diálogos del sistema), deja que
//! cada diálogo se dibuje unos fotogramas y lo cierra como lo haría
//! «Cancelar»; después arrastra con cada herramienta sobre el lienzo y sale.
//! Sirve para buscar fallos de la interfaz real (egui y la GPU) sin manos.

use inkora_input::{PenPhase, PenSample};

use crate::app::Activa;
use crate::comandos::Comando;
use crate::dialogos::Dialogo;
use crate::herramientas::Herramienta;

pub(crate) struct Autoprueba {
    comando: usize,
    herramienta: usize,
    /// Fotogramas que faltan antes del siguiente paso.
    espera: u32,
    errores: usize,
}

impl Autoprueba {
    pub(crate) fn desde_entorno() -> Option<Self> {
        std::env::var_os("INKORA_AUTOPRUEBA").map(|_| Self {
            comando: 0,
            herramienta: 0,
            espera: 30,
            errores: 0,
        })
    }
}

/// Comandos que la autoprueba no ejecuta: abren diálogos del sistema o cierran.
fn omitir(c: Comando) -> bool {
    use Comando::*;
    matches!(
        c,
        Abrir
            | Guardar
            | GuardarComo
            | ImportarCapa
            | ImportarReferencia
            | ImportarPinceles
            | ImportarFuente
            | Inicio
            | ExportarPng
            | ExportarJpg
            | Salir
            | PantallaCompleta
            | BuscarActualizaciones
    )
}

impl Activa {
    /// Un paso de la autoprueba por fotograma (si está activa).
    pub(crate) fn autoprueba(&mut self) {
        let Some(mut a) = self.autoprueba.take() else {
            return;
        };
        self.window.request_redraw();
        if a.espera > 0 {
            a.espera -= 1;
            self.autoprueba = Some(a);
            return;
        }
        a.espera = 3;
        // Primero se cierra lo que haya abierto el paso anterior.
        if let Some(d) = self.dialogo.take() {
            match d {
                Dialogo::Generador(g) => {
                    self.lienzo.cancelar_previa();
                    if g.capa.is_some() {
                        self.lienzo.deshacer();
                        self.lienzo.historial.clear_redo();
                    }
                }
                Dialogo::Filtro { .. } => self.lienzo.cancelar_previa(),
                _ => {}
            }
            self.autoprueba = Some(a);
            return;
        }
        let todos = Comando::TODOS;
        if a.comando < todos.len() {
            let c = todos[a.comando];
            a.comando += 1;
            if !omitir(c) {
                log::info!("autoprueba: comando {}", c.id());
                self.ejecutar(c);
            }
            self.autoprueba = Some(a);
            return;
        }
        let barra: Vec<_> = Herramienta::BARRA.iter().flatten().copied().collect();
        if a.herramienta < barra.len() {
            let h = barra[a.herramienta];
            a.herramienta += 1;
            log::info!("autoprueba: herramienta {h:?}");
            self.elegir_herramienta(h, false);
            self.arrastrar_prueba();
            // Intro y Esc cierran lo que la herramienta deje a medias.
            if self.lienzo.transformacion.is_some() {
                self.lienzo.aplicar_transformacion();
            }
            self.poligono.clear();
            self.autoprueba = Some(a);
            return;
        }
        // Comprobaciones finales del documento.
        let d = &self.lienzo.doc;
        if d.layers.is_empty() || d.active >= d.layers.len() {
            log::error!("autoprueba: estructura de capas rota");
            a.errores += 1;
        }
        log::info!(
            "AUTOPRUEBA TERMINADA: {} comandos, {} herramientas, {} errores, {} pasos de historial",
            Comando::TODOS.len(),
            barra.len(),
            a.errores,
            self.lienzo.historial.names().0.len()
        );
        std::process::exit(if a.errores == 0 { 0 } else { 1 });
    }

    /// Arrastre en diagonal por el centro del lienzo, con presión variable.
    fn arrastrar_prueba(&mut self) {
        let ppp = self.ctx.pixels_per_point() as f64;
        let r = self.lienzo_rect;
        let (cx, cy) = (r.center().x as f64 * ppp, r.center().y as f64 * ppp);
        let paso = |x: f64, y: f64, fase: PenPhase, presion: f32, t: u64| {
            let mut s = PenSample::mouse(x, y, fase);
            s.pressure = presion;
            s.time_us = t;
            s
        };
        let n = 24;
        self.procesar(
            paso(cx - 120.0, cy - 80.0, PenPhase::Down, 0.2, 0),
            ppp as f32,
        );
        for k in 1..=n {
            let t = k as f64 / n as f64;
            self.procesar(
                paso(
                    cx - 120.0 + 240.0 * t,
                    cy - 80.0 + 160.0 * t + (t * 9.0).sin() * 20.0,
                    PenPhase::Move,
                    (0.2 + 0.8 * (t * std::f64::consts::PI).sin()) as f32,
                    k as u64 * 8000,
                ),
                ppp as f32,
            );
        }
        self.procesar(
            paso(
                cx + 120.0,
                cy + 80.0,
                PenPhase::Up,
                0.0,
                (n + 1) as u64 * 8000,
            ),
            ppp as f32,
        );
    }
}
