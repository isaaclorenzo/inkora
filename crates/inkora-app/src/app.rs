//! Bucle principal: ventana, entrada (lápiz, ratón, teclado), interfaz y presentación.

use std::num::NonZeroU32;
use std::sync::Arc;
use std::time::{Duration, Instant};

use egui::ViewportId;
use inkora_core::{Color, LayerProps};
use inkora_input::{PenPhase, PenSample, PointerKind};
use inkora_render::LienzoGpu;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use winit::application::ApplicationHandler;
use winit::event::{ElementState, MouseButton, MouseScrollDelta, StartCause, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow};
use winit::keyboard::{Key, KeyCode, ModifiersState, NamedKey, PhysicalKey};
use winit::window::{Fullscreen, Window, WindowId};

use crate::archivo::{Accion, Autoguardado};
use crate::depuracion::Estadisticas;
use crate::herramientas::{AjustePunta, Herramienta, Herramientas};
use crate::interfaz::DialogoNuevo;
use crate::lienzo::Lienzo;
use crate::{gfx, sistema, textos as t};

/// Documento con el que arranca la aplicación.
const DOC_INICIAL: (u32, u32) = (2480, 3508);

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
pub(crate) enum Captura {
    Ninguna,
    Lienzo,
    Interfaz,
}

/// Qué hace el arrastre en curso sobre el lienzo. Las posiciones están en
/// píxeles físicos relativos al visor.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Gesto {
    Ajustar(AjustePunta),
    Pintar { color: Color, borrar: bool },
    Desplazar((f64, f64)),
    Zoom { ancla: (f64, f64), y: f64 },
    Rotar(f64),
    Cuentagotas,
}

pub(crate) struct Activa {
    pub(crate) window: Arc<Window>,
    pub(crate) painter: egui_wgpu::winit::Painter,
    pub(crate) ctx: egui::Context,
    pub(crate) egui: egui_winit::State,
    #[cfg(windows)]
    pub(crate) lapiz: Option<inkora_input::PenInput>,
    pub(crate) muestras: Vec<PenSample>,
    pub(crate) stats: Estadisticas,
    pub(crate) ver_depuracion: bool,
    pub(crate) visible: bool,
    pub(crate) captura: Captura,
    pub(crate) boton_raton: Option<MouseButton>,
    ultima_muestra: Option<u64>,
    pub(crate) lienzo_rect: egui::Rect,
    pub(crate) lienzo_capa: Option<egui::LayerId>,
    /// Esquina del visor en píxeles físicos del área cliente.
    pub(crate) origen: (f64, f64),

    pub(crate) lienzo: Lienzo,
    pub(crate) herramientas: Herramientas,
    pub(crate) gesto: Option<Gesto>,
    /// Última posición conocida del puntero (píxeles físicos del área cliente).
    pub(crate) cursor: Option<(f64, f64)>,
    pub(crate) espacio: bool,
    pub(crate) mods: ModifiersState,

    pub(crate) paneles: bool,
    pub(crate) pantalla_completa: bool,
    pub(crate) nuevo: Option<DialogoNuevo>,
    pub(crate) ver_atajos: bool,
    pub(crate) ver_acerca: bool,
    pub(crate) props_pendientes: Option<(usize, LayerProps)>,
    pub(crate) hex: String,
    pub(crate) salir: bool,

    pub(crate) accion: Option<Accion>,
    pub(crate) actualizador: crate::actualizar::Actualizador,
    pub(crate) exportaciones: Vec<std::thread::JoinHandle<()>>,
    pub(crate) auto: Autoguardado,
    pub(crate) recuperables: Vec<inkora_io::Recuperable>,
    pub(crate) titulo_actual: String,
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
                a.pedir(Accion::Salir);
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
            WindowEvent::Focused(false) => {
                // Al perder el foco no llegan las teclas soltadas.
                a.procesar_lapiz();
                a.interrumpir();
                a.espacio = false;
                a.mods = ModifiersState::empty();
            }
            _ => {}
        }

        let respuesta = a.egui.on_window_event(&a.window, &event);
        if respuesta.repaint {
            a.window.request_redraw();
        }

        match event {
            WindowEvent::ModifiersChanged(m) => {
                a.procesar_lapiz();
                a.mods = m.state();
                a.window.request_redraw();
            }
            WindowEvent::KeyboardInput { event: k, .. } => {
                a.procesar_lapiz();
                a.tecla(&k);
            }
            WindowEvent::CursorMoved { position, .. } => {
                a.cursor = Some((position.x, position.y));
                if a.boton_raton.is_some() {
                    a.raton(PenPhase::Move);
                }
            }
            WindowEvent::CursorLeft { .. } => {
                if a.captura != Captura::Lienzo {
                    a.cursor = None;
                }
            }
            WindowEvent::MouseWheel { delta, .. } => a.rueda(delta),
            WindowEvent::MouseInput { state, button, .. } => {
                a.procesar_lapiz();
                let Some((x, y)) = a.cursor else {
                    return;
                };
                let ppp = egui_winit::pixels_per_point(&a.ctx, &a.window) as f64;
                let pos = egui::pos2((x / ppp) as f32, (y / ppp) as f32);
                let permitido = matches!(button, MouseButton::Left | MouseButton::Middle)
                    || (button == MouseButton::Right
                        && a.mods.alt_key()
                        && a.herramientas.ajustes(a.herramientas.activa).is_some());
                match state {
                    ElementState::Pressed
                        if permitido && a.captura == Captura::Ninguna && a.en_lienzo(pos) =>
                    {
                        a.boton_raton = Some(button);
                        a.raton(PenPhase::Down);
                    }
                    ElementState::Released if a.boton_raton == Some(button) => {
                        a.raton(PenPhase::Up);
                        a.boton_raton = None;
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, _event_loop: &ActiveEventLoop) {
        #[cfg(windows)]
        if let Some(a) = &self.activa
            && a.lapiz.as_ref().is_some_and(|l| l.has_pending())
        {
            a.window.request_redraw();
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

        let lienzo = Lienzo::nuevo(DOC_INICIAL.0, DOC_INICIAL.1, Color::WHITE);
        let lienzo_gpu = LienzoGpu::new(
            &estado_gpu.device,
            estado_gpu.target_format,
            lienzo.doc.width,
            lienzo.doc.height,
        );
        estado_gpu
            .renderer
            .write()
            .callback_resources
            .insert(lienzo_gpu);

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
            ver_depuracion: false,
            visible: false,
            captura: Captura::Ninguna,
            boton_raton: None,
            ultima_muestra: None,
            lienzo_rect: egui::Rect::NOTHING,
            lienzo_capa: None,
            origen: (0.0, 0.0),
            lienzo,
            herramientas: Herramientas::default(),
            gesto: None,
            cursor: None,
            espacio: false,
            mods: ModifiersState::empty(),
            paneles: true,
            pantalla_completa: false,
            nuevo: None,
            ver_atajos: false,
            ver_acerca: false,
            props_pendientes: None,
            hex: String::new(),
            salir: false,
            accion: None,
            actualizador: Default::default(),
            exportaciones: Vec::new(),
            auto: Autoguardado::new(),
            recuperables: crate::archivo::recuperables(),
            titulo_actual: String::new(),
        };
        activa.titulo();
        // Una ventana oculta no recibe WM_PAINT: el primer fotograma se dibuja a mano.
        activa.dibujar(event_loop, inicio);
        Ok(activa)
    }

    pub(crate) fn en_lienzo(&self, pos: egui::Pos2) -> bool {
        self.nuevo.is_none()
            && self.recuperables.is_empty()
            && self.lienzo_rect.contains(pos)
            && self.ctx.layer_id_at(pos) == self.lienzo_capa
    }

    /// Píxeles físicos del área cliente → píxeles físicos del visor.
    fn a_visor(&self, x: f64, y: f64) -> (f64, f64) {
        (x - self.origen.0, y - self.origen.1)
    }

    fn centro_visor(&self) -> (f64, f64) {
        (
            self.lienzo.vista.visor.0 / 2.0,
            self.lienzo.vista.visor.1 / 2.0,
        )
    }

    fn angulo(&self, v: (f64, f64)) -> f64 {
        let c = self.centro_visor();
        (v.1 - c.1).atan2(v.0 - c.0)
    }

    // ----- Entrada del lápiz y del ratón -------------------------------------

    // Capturar al pulsar, incluso si se suelta antes del siguiente fotograma.
    fn raton(&mut self, fase: PenPhase) {
        if let Some((x, y)) = self.cursor {
            let mut s = PenSample::mouse(x, y, fase);
            s.barrel = self.boton_raton == Some(MouseButton::Middle);
            self.procesar(s, egui_winit::pixels_per_point(&self.ctx, &self.window));
            self.window.request_redraw();
        }
    }

    fn procesar_lapiz(&mut self) {
        #[cfg(windows)]
        if let Some(l) = &self.lapiz {
            l.drain(&mut self.muestras);
        }
        let ppp = egui_winit::pixels_per_point(&self.ctx, &self.window);
        let mut muestras = std::mem::take(&mut self.muestras);
        for s in muestras.drain(..) {
            if self.boton_raton.is_none() {
                self.procesar(s, ppp);
            }
        }
        self.muestras = muestras;
    }

    pub(crate) fn interrumpir(&mut self) {
        if let Some(Gesto::Ajustar(g)) = self.gesto.take()
            && let Some(a) = self.herramientas.ajustes_mut(g.herramienta)
        {
            g.cancelar(a);
        }
        self.lienzo.terminar_trazo();
        self.boton_raton = None;
        self.captura = Captura::Ninguna;
        self.window.request_redraw();
    }

    fn procesar(&mut self, s: PenSample, ppp: f32) {
        self.stats.muestra(&s);
        self.ultima_muestra = Some(s.time_us);
        let pos = egui::pos2((s.x / ppp as f64) as f32, (s.y / ppp as f64) as f32);
        let lapiz = s.kind == PointerKind::Pen;
        if lapiz {
            match s.phase {
                PenPhase::Leave if self.captura != Captura::Lienzo => self.cursor = None,
                PenPhase::Leave => {}
                _ => self.cursor = Some((s.x, s.y)),
            }
        }
        let modifiers = self.ctx.input(|i| i.modifiers);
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
                if self.captura == Captura::Ninguna && self.en_lienzo(pos) {
                    self.captura = Captura::Lienzo;
                    self.empezar_gesto(&s, pos);
                } else if lapiz && self.captura == Captura::Ninguna {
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
                Captura::Lienzo => self.mover_gesto(&s, pos),
                Captura::Interfaz if lapiz => eventos.push(egui::Event::PointerMoved(pos)),
                _ => {}
            },
            PenPhase::Up | PenPhase::Cancel => {
                match self.captura {
                    Captura::Lienzo if s.phase == PenPhase::Cancel => self.interrumpir(),
                    Captura::Lienzo => self.terminar_gesto(&s, pos),
                    Captura::Interfaz if lapiz => eventos.push(egui::Event::PointerButton {
                        pos,
                        button: boton,
                        pressed: false,
                        modifiers,
                    }),
                    _ => {}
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

    fn empezar_gesto(&mut self, s: &PenSample, pos: egui::Pos2) {
        let v = self.a_visor(s.x, s.y);
        let pintar = |h: &Herramientas, borrar: bool| Gesto::Pintar {
            color: h.color,
            borrar,
        };
        let h = self.herramientas.activa;
        let gesto = if self.mods.alt_key()
            && !self.espacio
            && !s.eraser
            && self.boton_raton != Some(MouseButton::Middle)
            && let Some(a) = self.herramientas.ajustes(h)
        {
            Gesto::Ajustar(AjustePunta::nuevo(
                h,
                pos,
                a,
                !s.barrel && self.boton_raton != Some(MouseButton::Right),
            ))
        } else if s.barrel {
            Gesto::Desplazar(v)
        } else if self.espacio {
            if self.mods.control_key() {
                Gesto::Zoom { ancla: v, y: v.1 }
            } else if self.mods.shift_key() {
                Gesto::Rotar(self.angulo(v))
            } else {
                Gesto::Desplazar(v)
            }
        } else if s.eraser {
            pintar(&self.herramientas, true)
        } else if self.mods.alt_key() {
            Gesto::Cuentagotas
        } else {
            match self.herramientas.activa {
                Herramienta::Pincel | Herramienta::Lapiz => pintar(&self.herramientas, false),
                Herramienta::Borrador => pintar(&self.herramientas, true),
                Herramienta::Cuentagotas => Gesto::Cuentagotas,
                Herramienta::Mano => Gesto::Desplazar(v),
                Herramienta::Lupa => Gesto::Zoom { ancla: v, y: v.1 },
                Herramienta::GirarVista => Gesto::Rotar(self.angulo(v)),
            }
        };
        match gesto {
            Gesto::Pintar { color, borrar } => {
                let h = if borrar {
                    Herramienta::Borrador
                } else {
                    self.herramientas.activa
                };
                let doc = self.lienzo.vista.pantalla_a_doc(v);
                if let Some(ajustes) = self.herramientas.ajustes(h) {
                    self.lienzo.empezar_trazo(
                        doc,
                        s.pressure,
                        ajustes,
                        &self.herramientas.curva,
                        color,
                    );
                }
            }
            Gesto::Cuentagotas => self.cuentagotas(v),
            _ => {}
        }
        self.gesto = Some(gesto);
    }

    fn mover_gesto(&mut self, s: &PenSample, pos: egui::Pos2) {
        let v = self.a_visor(s.x, s.y);
        let Some(g) = self.gesto.as_mut() else {
            return;
        };
        match g {
            Gesto::Ajustar(g) => {
                if let Some(a) = self.herramientas.ajustes_mut(g.herramienta) {
                    g.mover(pos, a);
                }
            }
            Gesto::Pintar { .. } => {
                let doc = self.lienzo.vista.pantalla_a_doc(v);
                self.lienzo.seguir_trazo(doc, s.pressure);
            }
            Gesto::Desplazar(ultimo) => {
                let d = (v.0 - ultimo.0, v.1 - ultimo.1);
                *ultimo = v;
                self.lienzo.vista.desplazar(d);
            }
            Gesto::Zoom { ancla, y } => {
                let factor = ((*y - v.1) * 0.01).exp();
                *y = v.1;
                let ancla = *ancla;
                self.lienzo.vista.zoom_en(factor, ancla);
            }
            Gesto::Rotar(ultimo) => {
                let previo = *ultimo;
                let a = self.angulo(v);
                if let Some(Gesto::Rotar(u)) = self.gesto.as_mut() {
                    *u = a;
                }
                let c = self.centro_visor();
                self.lienzo.vista.rotar_en(a - previo, c);
            }
            Gesto::Cuentagotas => self.cuentagotas(v),
        }
    }

    fn terminar_gesto(&mut self, s: &PenSample, pos: egui::Pos2) {
        self.mover_gesto(s, pos);
        if let Some(Gesto::Ajustar(g)) = self.gesto
            && !g.arrastrando
            && g.tomar_color
        {
            self.cuentagotas(self.a_visor(s.x, s.y));
        }
        if let Some(Gesto::Pintar { color, borrar }) = self.gesto.take() {
            self.lienzo.terminar_trazo();
            if !borrar {
                self.herramientas.usar_color(color);
            }
        }
    }

    fn cuentagotas(&mut self, v: (f64, f64)) {
        let doc = self.lienzo.vista.pantalla_a_doc(v);
        if let Some(c) = self.lienzo.muestrear(doc) {
            self.herramientas.color = c;
        }
    }

    fn rueda(&mut self, delta: MouseScrollDelta) {
        if self.gesto.is_some() {
            return;
        }
        let Some(c) = self.cursor else {
            return;
        };
        let ppp = egui_winit::pixels_per_point(&self.ctx, &self.window) as f64;
        if !self.en_lienzo(egui::pos2((c.0 / ppp) as f32, (c.1 / ppp) as f32)) {
            return;
        }
        let y = match delta {
            MouseScrollDelta::LineDelta(_, y) => y as f64,
            MouseScrollDelta::PixelDelta(p) => p.y / 40.0,
        };
        if y == 0.0 {
            return;
        }
        if self.mods.shift_key() {
            let centro = self.centro_visor();
            self.lienzo
                .vista
                .rotar_en((15.0f64 * y.signum()).to_radians(), centro);
        } else {
            let v = self.a_visor(c.0, c.1);
            self.lienzo.vista.zoom_en(1.2f64.powf(y), v);
        }
        self.window.request_redraw();
    }

    // ----- Teclado ----------------------------------------------------------------

    fn tecla(&mut self, k: &winit::event::KeyEvent) {
        let pulsada = k.state == ElementState::Pressed;
        if pulsada && k.logical_key == Key::Named(NamedKey::Escape) {
            if matches!(self.gesto, Some(Gesto::Ajustar(_))) {
                self.interrumpir();
            } else {
                self.nuevo = None;
                self.ver_atajos = false;
                self.ver_acerca = false;
                self.actualizador.abierto = false;
                self.window.request_redraw();
            }
            return;
        }
        if k.logical_key == Key::Named(NamedKey::Space) {
            self.espacio = pulsada && !self.ctx.egui_wants_keyboard_input();
            self.window.request_redraw();
            return;
        }
        if !pulsada
            || self.ctx.egui_wants_keyboard_input()
            || self.gesto.is_some()
            || self.nuevo.is_some()
            || !self.recuperables.is_empty()
            || self.mods.super_key()
        {
            return;
        }
        let ctrl = self.mods.control_key();
        let mayus = self.mods.shift_key();
        let codigo = match k.physical_key {
            PhysicalKey::Code(c) => Some(c),
            PhysicalKey::Unidentified(_) => None,
        };

        // AltGr puede generar Ctrl+Alt en teclados españoles.
        if let Key::Character(c) = &k.logical_key {
            match c.as_str() {
                "[" | "{" => return self.hecho(|a| a.cambiar_punta(false, mayus)),
                "]" | "}" => return self.hecho(|a| a.cambiar_punta(true, mayus)),
                _ => {}
            }
        }
        if self.mods.alt_key() {
            return;
        }
        // Atajos que se repiten si se mantiene la tecla.
        match (codigo, ctrl, mayus) {
            (Some(KeyCode::Comma), false, _) => {
                return self.hecho(|a| a.cambiar_punta(false, mayus));
            }
            (Some(KeyCode::Period), false, _) => {
                return self.hecho(|a| a.cambiar_punta(true, mayus));
            }
            (Some(KeyCode::KeyZ), true, false) => return self.hecho(|a| a.lienzo.deshacer()),
            (Some(KeyCode::KeyZ), true, true) | (Some(KeyCode::KeyY), true, _) => {
                return self.hecho(|a| a.lienzo.rehacer());
            }
            _ => {}
        }
        if let Key::Character(c) = &k.logical_key {
            match c.as_str() {
                "+" if !ctrl => return self.hecho(|a| a.zoom_centro(Some(1.25))),
                "-" if !ctrl => return self.hecho(|a| a.zoom_centro(Some(0.8))),
                _ => {}
            }
        }
        if k.repeat {
            return;
        }

        match k.logical_key {
            Key::Named(NamedKey::F1) => return self.hecho(|a| a.ver_atajos = !a.ver_atajos),
            Key::Named(NamedKey::F12) => {
                return self.hecho(|a| a.ver_depuracion = !a.ver_depuracion);
            }
            Key::Named(NamedKey::F11) => return self.hecho(|a| a.alternar_pantalla_completa()),
            Key::Named(NamedKey::Tab) if !ctrl => return self.hecho(|a| a.paneles = !a.paneles),
            _ => {}
        }
        let Some(codigo) = codigo else {
            return;
        };
        if ctrl {
            match codigo {
                KeyCode::KeyN if mayus => self.hecho(|a| a.lienzo.nueva_capa()),
                KeyCode::KeyJ => self.hecho(|a| a.lienzo.duplicar_capa()),
                KeyCode::KeyI if mayus => self.pedir(Accion::Importar),
                KeyCode::KeyE if mayus => self.pedir(Accion::ExportarJpg),
                KeyCode::KeyN => self.pedir(Accion::Nuevo),
                KeyCode::KeyO => self.pedir(Accion::Abrir),
                KeyCode::KeyS if mayus => self.pedir(Accion::GuardarComo),
                KeyCode::KeyS => self.pedir(Accion::Guardar),
                KeyCode::KeyE => self.pedir(Accion::ExportarPng),
                KeyCode::Digit1 | KeyCode::Numpad1 => self.hecho(|a| a.zoom_centro(None)),
                KeyCode::Digit0 | KeyCode::Numpad0 => self.hecho(|a| a.lienzo.ajustar_vista()),
                _ => {}
            }
            return;
        }
        if let Key::Character(c) = &k.logical_key
            && let Ok(n @ 1..=9) = c.parse::<u8>()
            && let Some(a) = self.herramientas.ajustes_mut(self.herramientas.activa)
        {
            a.opacity = n as f32 / 10.0;
            self.window.request_redraw();
            return;
        }
        let herramienta = match codigo {
            KeyCode::KeyB => Some(Herramienta::Pincel),
            KeyCode::KeyP => Some(Herramienta::Lapiz),
            KeyCode::KeyE => Some(Herramienta::Borrador),
            KeyCode::KeyI => Some(Herramienta::Cuentagotas),
            KeyCode::KeyH => Some(Herramienta::Mano),
            KeyCode::KeyZ => Some(Herramienta::Lupa),
            KeyCode::KeyR if !mayus => Some(Herramienta::GirarVista),
            _ => None,
        };
        if let Some(h) = herramienta {
            return self.hecho(|a| a.herramientas.activa = h);
        }
        match codigo {
            KeyCode::Digit0 | KeyCode::Numpad0 if mayus => self.hecho(|a| {
                if let Some(p) = a.herramientas.ajustes_mut(a.herramientas.activa) {
                    p.opacity = 1.0;
                }
            }),
            KeyCode::KeyD => self.hecho(|a| {
                a.herramientas.color = Color::BLACK;
                a.herramientas.color_secundario = Color::WHITE;
            }),
            KeyCode::KeyR if mayus => self.hecho(|a| a.enderezar()),
            KeyCode::KeyX => self.hecho(|a| a.herramientas.intercambiar_colores()),
            KeyCode::KeyM if mayus => self.hecho(|a| a.lienzo.simetria = !a.lienzo.simetria),
            KeyCode::KeyM => self.hecho(|a| a.alternar_espejo()),
            KeyCode::Digit0 | KeyCode::Numpad0 => self.hecho(|a| a.lienzo.ajustar_vista()),
            KeyCode::NumpadAdd => self.hecho(|a| a.zoom_centro(Some(1.25))),
            KeyCode::NumpadSubtract => self.hecho(|a| a.zoom_centro(Some(0.8))),
            _ => {}
        }
    }

    /// Ejecuta una acción y pide un fotograma nuevo.
    fn hecho(&mut self, f: impl FnOnce(&mut Self)) {
        f(self);
        self.window.request_redraw();
    }

    fn cambiar_punta(&mut self, aumentar: bool, dureza: bool) {
        let h = self.herramientas.activa;
        if let Some(a) = self.herramientas.ajustes_mut(h) {
            if dureza {
                if a.antialias() {
                    a.hardness = (a.hardness + if aumentar { 0.1 } else { -0.1 }).clamp(0.0, 1.0);
                }
                return;
            }
            let factor = if aumentar { 1.15 } else { 1.0 / 1.15 };
            a.size = (a.size * factor).clamp(
                inkora_brush::BrushSettings::SIZE_MIN,
                inkora_brush::BrushSettings::SIZE_MAX,
            );
        }
    }

    /// Multiplica el zoom alrededor del centro del visor (`None` = 100 %).
    pub(crate) fn zoom_centro(&mut self, factor: Option<f64>) {
        let f = factor.unwrap_or(1.0 / self.lienzo.vista.zoom);
        let c = self.centro_visor();
        self.lienzo.vista.zoom_en(f, c);
    }

    pub(crate) fn alternar_espejo(&mut self) {
        self.lienzo.vista.espejo = !self.lienzo.vista.espejo;
    }

    pub(crate) fn enderezar(&mut self) {
        let c = self.centro_visor();
        let r = self.lienzo.vista.rotacion;
        self.lienzo.vista.rotar_en(-r, c);
    }

    pub(crate) fn alternar_pantalla_completa(&mut self) {
        self.pantalla_completa = !self.pantalla_completa;
        self.window.set_fullscreen(
            self.pantalla_completa
                .then_some(Fullscreen::Borderless(None)),
        );
    }

    // ----- Fotograma ----------------------------------------------------------------

    fn dibujar(&mut self, event_loop: &ActiveEventLoop, inicio: Instant) {
        let t0 = Instant::now();

        self.procesar_lapiz();
        let ultima_ts = self.ultima_muestra.take();

        let entrada = self.egui.take_egui_input(&self.window);
        let ctx = self.ctx.clone();
        let mut salida = ctx.run_ui(entrada, |ui| self.interfaz(ui));
        self.egui
            .handle_platform_output(&self.window, std::mem::take(&mut salida.platform_output));

        // Los tiles que cambiaron este fotograma se componen y se suben antes de pintar.
        if let Some(rs) = self.painter.render_state() {
            let mut r = rs.renderer.write();
            if let Some(gpu) = r.callback_resources.get_mut::<LienzoGpu>() {
                self.lienzo.subir(gpu, &rs.device, &rs.queue);
            }
        }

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

        // Las acciones con diálogos nativos van después de presentar el
        // fotograma, para que el menú ya se vea cerrado.
        if self.accion.is_some() {
            self.ejecutar_accion();
            self.window.request_redraw();
        }
        if self.salir {
            for tarea in self.exportaciones.drain(..) {
                let _ = tarea.join();
            }
            self.lienzo.terminar_trazo();
            // Cierre limpio: la copia de seguridad ya no hace falta.
            self.auto.descartar();
            event_loop.exit();
            return;
        }
        self.titulo();
        let autoguardado = self.autoguardar();

        let mut despertar = autoguardado;
        if let Some(vo) = salida.viewport_output.get(&ViewportId::ROOT) {
            if vo.repaint_delay.is_zero() {
                self.window.request_redraw();
            } else if vo.repaint_delay < Duration::from_secs(3600) {
                let t = Instant::now() + vo.repaint_delay;
                despertar = Some(despertar.map_or(t, |d| d.min(t)));
            }
        }
        event_loop.set_control_flow(match despertar {
            Some(t) => ControlFlow::WaitUntil(t),
            None => ControlFlow::Wait,
        });
    }
}
