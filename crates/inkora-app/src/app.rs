//! Bucle principal: ventana, entrada (lápiz, ratón, teclado), interfaz y presentación.

use std::num::NonZeroU32;
use std::sync::Arc;
use std::time::{Duration, Instant};

use egui::ViewportId;
use inkora_input::{PenPhase, PenSample, PointerKind};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use winit::application::ApplicationHandler;
use winit::event::{ElementState, MouseButton, StartCause, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow};
use winit::keyboard::{Key, NamedKey};
use winit::window::{Window, WindowId};

use crate::depuracion::Estadisticas;
use crate::{gfx, sistema, textos as t};

pub struct App {
    inicio: Instant,
    activa: Option<Activa>,
}

impl App {
    pub fn new(inicio: Instant) -> Self {
        Self {
            inicio,
            activa: None,
        }
    }
}

/// Quién recibe el trazo en curso.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Captura {
    Ninguna,
    Lienzo,
    Interfaz,
}

struct Activa {
    window: Arc<Window>,
    painter: egui_wgpu::winit::Painter,
    ctx: egui::Context,
    egui: egui_winit::State,
    #[cfg(windows)]
    lapiz: Option<inkora_input::PenInput>,
    muestras: Vec<PenSample>,
    stats: Estadisticas,
    ver_depuracion: bool,
    visible: bool,
    captura: Captura,
    lienzo_rect: egui::Rect,
    lienzo_capa: Option<egui::LayerId>,
    // Prototipo M1: trazos como polilíneas con grosor por presión.
    trazos: Vec<Vec<(egui::Pos2, f32)>>,
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.activa.is_some() {
            return;
        }
        match Activa::crear(event_loop, self.inicio) {
            Ok(a) => self.activa = Some(a),
            Err(e) => {
                log::error!("No se pudo iniciar: {e:#}");
                sistema::mensaje_error(&format!("{}\n\n{e:#}", t::ERROR_GPU));
                event_loop.exit();
            }
        }
    }

    fn new_events(&mut self, _event_loop: &ActiveEventLoop, cause: StartCause) {
        if let (StartCause::ResumeTimeReached { .. }, Some(a)) = (cause, &self.activa) {
            a.window.request_redraw();
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        let Some(a) = self.activa.as_mut() else {
            return;
        };
        match &event {
            WindowEvent::CloseRequested => {
                event_loop.exit();
                return;
            }
            WindowEvent::RedrawRequested => {
                a.dibujar(event_loop, self.inicio);
                return;
            }
            WindowEvent::Resized(size) => {
                if let (Some(w), Some(h)) =
                    (NonZeroU32::new(size.width), NonZeroU32::new(size.height))
                {
                    a.painter.on_window_resized(ViewportId::ROOT, w, h);
                }
            }
            _ => {}
        }

        let respuesta = a.egui.on_window_event(&a.window, &event);
        if respuesta.repaint {
            a.window.request_redraw();
        }

        match event {
            WindowEvent::KeyboardInput { event: k, .. }
                if k.state == ElementState::Pressed && !k.repeat =>
            {
                if k.logical_key == Key::Named(NamedKey::F12) {
                    a.ver_depuracion = !a.ver_depuracion;
                    a.window.request_redraw();
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                if a.captura == Captura::Lienzo {
                    a.muestras
                        .push(PenSample::mouse(position.x, position.y, PenPhase::Move));
                    a.window.request_redraw();
                }
            }
            WindowEvent::MouseInput {
                state,
                button: MouseButton::Left,
                ..
            } => {
                let Some(pos) = a
                    .egui
                    .egui_input_mut()
                    .events
                    .iter()
                    .rev()
                    .find_map(|e| match e {
                        egui::Event::PointerButton { pos, .. } => Some(*pos),
                        _ => None,
                    })
                else {
                    return;
                };
                let ppp = egui_winit::pixels_per_point(&a.ctx, &a.window);
                let (x, y) = (pos.x as f64 * ppp as f64, pos.y as f64 * ppp as f64);
                match state {
                    ElementState::Pressed if a.en_lienzo(pos) => {
                        a.muestras.push(PenSample::mouse(x, y, PenPhase::Down));
                        a.window.request_redraw();
                    }
                    ElementState::Released if a.captura == Captura::Lienzo => {
                        a.muestras.push(PenSample::mouse(x, y, PenPhase::Up));
                        a.window.request_redraw();
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, _event_loop: &ActiveEventLoop) {
        #[cfg(windows)]
        if let Some(a) = &self.activa {
            if a.lapiz.as_ref().is_some_and(|l| l.has_pending()) {
                a.window.request_redraw();
            }
        }
    }

    fn exiting(&mut self, _event_loop: &ActiveEventLoop) {
        if let Some(mut a) = self.activa.take() {
            #[cfg(windows)]
            drop(a.lapiz.take());
            a.painter.destroy();
        }
        log::info!("Inkora se cierra");
        log::logger().flush();
    }
}

impl Activa {
    fn crear(event_loop: &ActiveEventLoop, inicio: Instant) -> anyhow::Result<Self> {
        let mut attrs = Window::default_attributes()
            .with_title(t::NOMBRE_APP)
            .with_inner_size(winit::dpi::LogicalSize::new(1440.0, 900.0))
            .with_min_inner_size(winit::dpi::LogicalSize::new(640.0, 400.0))
            .with_maximized(true)
            .with_visible(false)
            .with_theme(Some(winit::window::Theme::Dark));
        #[cfg(windows)]
        {
            use winit::platform::windows::IconExtWindows;
            if let Ok(icono) = winit::window::Icon::from_resource(1, None) {
                attrs = attrs.with_window_icon(Some(icono));
            }
        }
        let window = Arc::new(event_loop.create_window(attrs)?);
        log::info!(
            "Ventana creada en {:.0} ms",
            inicio.elapsed().as_secs_f64() * 1000.0
        );

        let ctx = egui::Context::default();
        crate::tema::aplicar(&ctx);

        let config = gfx::configuracion(gfx::PreferenciaGpu::Integrada, false);
        let opciones = egui_wgpu::RendererOptions {
            msaa_samples: 1,
            depth_stencil_format: None,
            dithering: false,
            predictable_texture_filtering: false,
        };
        let mut painter = pollster::block_on(egui_wgpu::winit::Painter::new(
            ctx.clone(),
            config,
            false,
            opciones,
        ));
        pollster::block_on(painter.set_window(ViewportId::ROOT, Some(window.clone())))?;
        let estado_gpu = painter
            .render_state()
            .ok_or_else(|| anyhow::anyhow!("sin estado de GPU"))?;
        let gpu = gfx::describir(&estado_gpu.adapter);
        log::info!(
            "GPU: {gpu} en {:.0} ms",
            inicio.elapsed().as_secs_f64() * 1000.0
        );

        let egui = egui_winit::State::new(
            ctx.clone(),
            ViewportId::ROOT,
            &*window,
            Some(window.scale_factor() as f32),
            None,
            painter.max_texture_side(),
        );

        #[cfg(windows)]
        let lapiz = {
            let hwnd = match window.window_handle()?.as_raw() {
                RawWindowHandle::Win32(h) => h.hwnd.get(),
                _ => anyhow::bail!("ventana sin HWND"),
            };
            // SAFETY: HWND de la ventana recién creada en este hilo; `PenInput`
            // se suelta en `exiting`, antes que la ventana.
            let lapiz = unsafe { inkora_input::PenInput::install(hwnd) };
            if let Some(l) = &lapiz {
                let w = window.clone();
                l.set_wake(move || w.request_redraw());
            }
            lapiz
        };

        let mut stats = Estadisticas::default();
        stats.gpu = gpu;

        let mut activa = Self {
            window,
            painter,
            ctx,
            egui,
            #[cfg(windows)]
            lapiz,
            muestras: Vec::with_capacity(256),
            stats,
            ver_depuracion: cfg!(debug_assertions),
            visible: false,
            captura: Captura::Ninguna,
            lienzo_rect: egui::Rect::NOTHING,
            lienzo_capa: None,
            trazos: Vec::new(),
        };
        // Una ventana oculta no recibe WM_PAINT: el primer fotograma se dibuja a mano.
        activa.dibujar(event_loop, inicio);
        Ok(activa)
    }

    fn en_lienzo(&self, pos: egui::Pos2) -> bool {
        self.lienzo_rect.contains(pos) && self.ctx.layer_id_at(pos) == self.lienzo_capa
    }

    fn procesar(&mut self, s: PenSample, ppp: f32) {
        let pos = egui::pos2((s.x / ppp as f64) as f32, (s.y / ppp as f64) as f32);
        let lapiz = s.kind == PointerKind::Pen;
        let modifiers = self.egui.egui_input_mut().modifiers;
        let boton = if s.barrel {
            egui::PointerButton::Secondary
        } else {
            egui::PointerButton::Primary
        };
        let mut eventos = Vec::new();
        match s.phase {
            PenPhase::Hover => {
                if lapiz && self.captura != Captura::Lienzo {
                    eventos.push(egui::Event::PointerMoved(pos));
                }
            }
            PenPhase::Down => {
                if self.en_lienzo(pos) {
                    self.captura = Captura::Lienzo;
                    self.trazos.push(vec![(pos, s.pressure)]);
                } else if lapiz {
                    self.captura = Captura::Interfaz;
                    eventos.push(egui::Event::PointerMoved(pos));
                    eventos.push(egui::Event::PointerButton {
                        pos,
                        button: boton,
                        pressed: true,
                        modifiers,
                    });
                }
            }
            PenPhase::Move => match self.captura {
                Captura::Lienzo => {
                    if let Some(tr) = self.trazos.last_mut() {
                        tr.push((pos, s.pressure));
                    }
                }
                Captura::Interfaz if lapiz => eventos.push(egui::Event::PointerMoved(pos)),
                _ => {}
            },
            PenPhase::Up | PenPhase::Cancel => {
                if self.captura == Captura::Interfaz && lapiz {
                    eventos.push(egui::Event::PointerButton {
                        pos,
                        button: boton,
                        pressed: false,
                        modifiers,
                    });
                }
                self.captura = Captura::Ninguna;
            }
            PenPhase::Leave => {
                if lapiz && self.captura != Captura::Lienzo {
                    eventos.push(egui::Event::PointerGone);
                }
            }
        }
        self.egui.egui_input_mut().events.extend(eventos);
    }

    fn dibujar(&mut self, event_loop: &ActiveEventLoop, inicio: Instant) {
        let t0 = Instant::now();

        #[cfg(windows)]
        if let Some(l) = &self.lapiz {
            l.drain(&mut self.muestras);
        }
        let ppp = egui_winit::pixels_per_point(&self.ctx, &self.window);
        let mut ultima_ts = None;
        for s in std::mem::take(&mut self.muestras) {
            self.stats.muestra(&s);
            ultima_ts = Some(s.time_us);
            self.procesar(s, ppp);
        }

        let entrada = self.egui.take_egui_input(&self.window);
        let ctx = self.ctx.clone();
        let mut salida = ctx.run_ui(entrada, |ui| self.interfaz(ui));
        self.egui
            .handle_platform_output(&self.window, std::mem::take(&mut salida.platform_output));
        let primitivas =
            ctx.tessellate(std::mem::take(&mut salida.shapes), salida.pixels_per_point);
        self.painter.paint_and_update_textures(
            ViewportId::ROOT,
            salida.pixels_per_point,
            [0.0, 0.0, 0.0, 1.0],
            &primitivas,
            &mut salida.textures_delta,
            Vec::new(),
            &self.window,
        );

        if let Some(ts) = ultima_ts {
            self.stats
                .latencia(inkora_input::now_us().saturating_sub(ts));
        }
        self.stats.fotograma(t0.elapsed());

        if !self.visible {
            self.visible = true;
            self.window.set_visible(true);
            let ms = inicio.elapsed().as_secs_f64() * 1000.0;
            self.stats.arranque_ms = Some(ms);
            log::info!("Primer fotograma en {ms:.0} ms");
        }

        if let Some(vo) = salida.viewport_output.get(&ViewportId::ROOT) {
            if vo.repaint_delay.is_zero() {
                self.window.request_redraw();
            } else if vo.repaint_delay < Duration::from_secs(3600) {
                event_loop
                    .set_control_flow(ControlFlow::WaitUntil(Instant::now() + vo.repaint_delay));
            } else {
                event_loop.set_control_flow(ControlFlow::Wait);
            }
        }
    }

    fn interfaz(&mut self, ui: &mut egui::Ui) {
        egui::Panel::top("barra_superior").show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.strong(t::NOMBRE_APP);
                ui.label("v0.1 · prototipo de lápiz · F12: depuración");
            });
        });

        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(crate::tema::FONDO_TRABAJO))
            .show(ui, |ui| self.lienzo_prueba(ui));

        #[cfg(windows)]
        let recibidas = self.lapiz.as_ref().map_or(0, |l| l.received());
        #[cfg(not(windows))]
        let recibidas = 0;
        let ctx = ui.ctx().clone();
        self.stats.panel(&ctx, &mut self.ver_depuracion, recibidas);
    }

    fn lienzo_prueba(&mut self, ui: &mut egui::Ui) {
        let (rect, resp) = ui.allocate_exact_size(ui.available_size(), egui::Sense::hover());
        self.lienzo_rect = rect;
        self.lienzo_capa = Some(ui.layer_id());
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect.shrink(24.0), 0.0, egui::Color32::WHITE);
        let tinta = egui::Color32::from_rgb(24, 24, 28);
        for trazo in &self.trazos {
            for par in trazo.windows(2) {
                let (a, b) = (par[0], par[1]);
                let ancho = 0.5 + b.1 * 10.0;
                painter.line_segment([a.0, b.0], egui::Stroke::new(ancho, tinta));
                painter.circle_filled(b.0, ancho * 0.5, tinta);
            }
        }
        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
        }
    }
}
