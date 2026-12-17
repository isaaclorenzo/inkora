//! Bucle principal: ventana, entrada (lápiz, ratón, teclado), interfaz y presentación.

use std::num::NonZeroU32;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use egui::ViewportId;
use inkora_brush::InputPoint;
use inkora_core::{Afin, Color, LayerProps, Mask, MaskOp};
use inkora_input::{PenPhase, PenSample, PointerKind};
use inkora_render::LienzoGpu;
#[cfg(windows)]
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use winit::application::ApplicationHandler;
use winit::event::{ElementState, MouseButton, MouseScrollDelta, StartCause, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow};
use winit::keyboard::{Key, ModifiersState, NamedKey};
use winit::window::{Fullscreen, Window, WindowId};

use crate::archivo::Autoguardado;
use crate::comandos::{Atajo, Atajos, Comando};
use crate::depuracion::Estadisticas;
use crate::dialogos::Dialogo;
use crate::herramientas::{FormaMarco, Herramienta, Herramientas, ModoLazo};
use crate::lienzo::Lienzo;
use crate::preferencias::Preferencias;
use crate::{gfx, sistema, textos as t};

pub struct App {
    inicio: Instant,
    activa: Option<Activa>,
    /// Archivo pasado por la línea de órdenes (doble clic en un `.ink`).
    abrir: Option<PathBuf>,
}

impl App {
    pub fn new(inicio: Instant, abrir: Option<PathBuf>) -> Self {
        Self {
            inicio,
            activa: None,
            abrir,
        }
    }
}

fn punta_arrastrada(tam: f32, dureza: f32, dx: f32, dy: f32) -> (f32, f32) {
    use inkora_brush::BrushSettings;
    let nuevo = (tam * (dx / 100.0).exp2()).clamp(BrushSettings::SIZE_MIN, BrushSettings::SIZE_MAX);
    (nuevo, (dureza + dy / 180.0).clamp(0.0, 1.0))
}

#[test]
fn gesto_alt_por_eje_y_con_limites() {
    assert_eq!(punta_arrastrada(20.0, 0.5, 100.0, 0.0), (40.0, 0.5));
    assert_eq!(punta_arrastrada(20.0, 0.5, -100.0, 0.0), (10.0, 0.5));
    assert_eq!(punta_arrastrada(20.0, 0.5, 0.0, -200.0), (20.0, 0.0));
    assert_eq!(punta_arrastrada(20.0, 0.5, 0.0, 200.0), (20.0, 1.0));
}

/// Quién recibe el trazo en curso.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Captura {
    Ninguna,
    Lienzo,
    Interfaz,
}

/// Asa de la transformación libre.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Asa {
    Mover,
    Rotar,
    /// Esquina o borde: (−1, 0 o 1) en x e y respecto al centro.
    Escalar(i8, i8),
}

/// Qué hace el arrastre en curso sobre el lienzo. Las posiciones de vista
/// están en píxeles físicos del visor; las de documento, en píxeles del documento.
/// Caja del marco de selección ajustada a la cuadrícula de píxeles: entran
/// todos los píxeles que toca el cursor, del primero al último. La vista
/// previa usa la misma caja, así que lo que se ve es lo que se selecciona.
pub(crate) fn caja_marco(inicio: (f64, f64), fin: (f64, f64)) -> (f64, f64, f64, f64) {
    let x0 = inicio.0.min(fin.0).floor();
    let y0 = inicio.1.min(fin.1).floor();
    let x1 = inicio.0.max(fin.0).floor() + 1.0;
    let y1 = inicio.1.max(fin.1).floor() + 1.0;
    (x0, y0, x1, y1)
}

#[derive(Clone, PartialEq, Debug)]
pub(crate) enum Gesto {
    AjustarPunta {
        inicio: (f64, f64),
        tam: f32,
        dureza: f32,
        arrastre: bool,
        tomar_color: bool,
    },
    Pintar {
        color: Color,
    },
    Desplazar((f64, f64)),
    Zoom {
        ancla: (f64, f64),
        y: f64,
    },
    Rotar(f64),
    Cuentagotas,
    Marco {
        inicio: (f64, f64),
        fin: (f64, f64),
        op: MaskOp,
    },
    Lazo {
        puntos: Vec<(f32, f32)>,
        op: MaskOp,
    },
    Degradado {
        inicio: (f64, f64),
        fin: (f64, f64),
    },
    Transformar {
        asa: Asa,
        inicio: (f64, f64),
        m0: Afin,
    },
    Pluma {
        trazado: usize,
        nodo: usize,
        que: crate::trazados_ui::AgarrePluma,
        ultimo: (f32, f32),
    },
    Mesa {
        mesa: usize,
        que: crate::trazados_ui::AgarreMesa,
        inicio: (f64, f64),
        r0: inkora_core::IRect,
    },
    /// Arrastre para crear un texto (clic: texto de punto; arrastre: caja).
    TextoNuevo {
        inicio: (f64, f64),
        fin: (f64, f64),
    },
    /// Arrastre que selecciona letras del texto en edición.
    TextoSeleccion,
    /// Ctrl + arrastre (o arrastre del globo): mueve el texto en edición.
    TextoMover {
        ultimo: (f64, f64),
    },
    /// Arrastre de la punta de la cola del globo.
    TextoCola,
    Recorte {
        agarre: crate::recorte_ui::AgarreRecorte,
        inicio: (f64, f64),
        r0: crate::recorte_ui::Recorte,
    },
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
    boton_lienzo: Option<MouseButton>,
    pub(crate) lienzo_rect: egui::Rect,
    pub(crate) lienzo_capa: Option<egui::LayerId>,
    /// Esquina del visor en píxeles físicos del área cliente.
    pub(crate) origen: (f64, f64),

    pub(crate) prefs: Preferencias,
    pub(crate) atajos: Atajos,
    pub(crate) lienzo: Lienzo,
    pub(crate) herramientas: Herramientas,
    pub(crate) gesto: Option<Gesto>,
    /// Última posición conocida del puntero (píxeles físicos del área cliente).
    pub(crate) cursor: Option<(f64, f64)>,
    pub(crate) espacio: bool,
    pub(crate) mods: ModifiersState,
    /// Último punto pintado (Mayús + clic traza una recta desde él).
    pub(crate) ultimo_punto: Option<(f64, f64)>,
    /// Vértices del lazo poligonal en curso (documento).
    pub(crate) poligono: Vec<(f32, f32)>,
    /// Recorrido automático de comandos y herramientas (`INKORA_AUTOPRUEBA`).
    pub(crate) autoprueba: Option<crate::autoprueba::Autoprueba>,

    pub(crate) paneles: bool,
    pub(crate) pantalla_completa: bool,
    pub(crate) dialogo: Option<Dialogo>,
    pub(crate) editor_pincel: bool,
    pub(crate) ver_referencias: bool,
    pub(crate) ver_atajos: bool,
    pub(crate) ver_acerca: bool,
    pub(crate) props_pendientes: Option<(usize, LayerProps)>,
    pub(crate) hex: String,
    pub(crate) salir: bool,
    pub(crate) categoria: String,
    pub(crate) renombrando: Option<(usize, String)>,
    pub(crate) ultimo_filtro: Option<(inkora_core::filters::Filtro, &'static str)>,
    pub(crate) cache: crate::interfaz::Cache,

    pub(crate) accion: Option<Comando>,
    pub(crate) archivos_soltados: Vec<PathBuf>,
    pub(crate) abrir_reciente: Option<PathBuf>,
    /// Copia interna por si el portapapeles del sistema no está disponible.
    pub(crate) portapapeles: Option<(u32, u32, Vec<u8>)>,
    pub(crate) auto: Autoguardado,
    pub(crate) recuperables: Vec<inkora_io::Recuperable>,
    pub(crate) titulo_actual: String,
    pub(crate) fuentes_ui: crate::texto_ui::SelectorFuentes,
    /// Estilo elegido para las onomatopeyas.
    pub(crate) estilo_sfx: usize,
    pub(crate) actualizador: crate::actualizar::Actualizador,
    pub(crate) pagina_inicio: crate::inicio_ui::Inicio,
    /// Fallos recientes atrapados (para no quedarse en un bucle de errores).
    pub(crate) fallos: Vec<Instant>,
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.activa.is_some() {
            return;
        }
        match Activa::crear(event_loop, self.inicio) {
            Ok(mut a) => {
                if let Some(r) = self.abrir.take() {
                    a.abrir_ruta(&r);
                } else if a.prefs.inicio_al_arrancar && a.autoprueba.is_none() {
                    // Sin archivo que abrir: la página de inicio.
                    a.abrir_inicio();
                }
                self.activa = Some(a);
            }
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
                a.pedir(Comando::Salir);
                return;
            }
            WindowEvent::RedrawRequested => {
                let inicio = self.inicio;
                let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    a.dibujar(event_loop, inicio)
                }));
                if r.is_err() {
                    a.tras_fallo(event_loop);
                }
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
                a.espacio = false;
                a.mods = ModifiersState::empty();
                if matches!(a.gesto, Some(Gesto::AjustarPunta { .. })) {
                    a.cancelar_punta();
                    a.captura = Captura::Ninguna;
                }
                if a.boton_lienzo.take().is_some() {
                    let (x, y) = a.cursor.unwrap_or_default();
                    a.muestras.push(PenSample::mouse(x, y, PenPhase::Cancel));
                }
            }
            WindowEvent::DroppedFile(ruta) => {
                a.archivos_soltados.push(ruta.clone());
                a.window.request_redraw();
            }
            _ => {}
        }

        let respuesta = a.egui.on_window_event(&a.window, &event);
        if respuesta.repaint {
            a.window.request_redraw();
        }

        match event {
            WindowEvent::ModifiersChanged(m) => a.mods = m.state(),
            WindowEvent::KeyboardInput { event: k, .. } => {
                if k.logical_key == Key::Named(NamedKey::Space) {
                    a.espacio =
                        k.state == ElementState::Pressed && !a.ctx.egui_wants_keyboard_input();
                    a.window.request_redraw();
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                a.cursor = Some((position.x, position.y));
                if a.boton_lienzo.is_some() {
                    a.muestras
                        .push(PenSample::mouse(position.x, position.y, PenPhase::Move));
                }
                a.window.request_redraw();
            }
            WindowEvent::CursorLeft { .. } => {
                if a.captura != Captura::Lienzo {
                    a.cursor = None;
                }
            }
            WindowEvent::MouseWheel { delta, .. } => a.rueda(delta),
            WindowEvent::MouseInput { state, button, .. } => {
                if state == ElementState::Released && a.boton_lienzo != Some(button) {
                    return;
                }
                if state == ElementState::Pressed
                    && (a.boton_lienzo.is_some()
                        || !(matches!(button, MouseButton::Left | MouseButton::Middle)
                            || (button == MouseButton::Right && a.puede_ajustar())))
                {
                    return;
                }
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
                let mut s = match state {
                    ElementState::Pressed if a.captura == Captura::Ninguna && a.en_lienzo(pos) => {
                        a.boton_lienzo = Some(button);
                        if button != MouseButton::Middle && a.puede_ajustar() {
                            // Fijar Alt al pulsar, aunque se suelte antes del siguiente cuadro.
                            let v = a.a_visor(x, y);
                            a.captura = Captura::Lienzo;
                            a.ajustar_punta(v, button == MouseButton::Left);
                            a.window.request_redraw();
                            return;
                        }
                        PenSample::mouse(x, y, PenPhase::Down)
                    }
                    ElementState::Released => {
                        a.boton_lienzo = None;
                        PenSample::mouse(x, y, PenPhase::Up)
                    }
                    _ => return,
                };
                s.barrel = button == MouseButton::Middle;
                a.muestras.push(s);
                a.window.request_redraw();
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
            a.guardar_prefs();
            #[cfg(windows)]
            drop(a.lapiz.take());
            a.painter.destroy();
        }
        log::info!("Inkora se cierra");
        log::logger().flush();
    }
}

impl Activa {
    /// Un fallo interno no cierra el programa: se guarda una copia de
    /// seguridad, se deja el gesto en curso y se sigue. Si se repite sin
    /// parar, se cierra con la copia lista para recuperarla al volver.
    fn tras_fallo(&mut self, event_loop: &ActiveEventLoop) {
        let ahora = Instant::now();
        self.fallos
            .retain(|t| ahora.duration_since(*t) < std::time::Duration::from_secs(10));
        self.fallos.push(ahora);
        self.gesto = None;
        self.captura = Captura::Ninguna;
        self.muestras.clear();
        self.boton_lienzo = None;
        self.dialogo = None;
        self.auto.de_emergencia(&self.lienzo);
        if self.autoprueba.is_some() {
            log::error!("AUTOPRUEBA: fallo interno");
            log::logger().flush();
            std::process::exit(1);
        }
        if self.fallos.len() >= 3 {
            sistema::mensaje_error(t::ERROR_FATAL);
            event_loop.exit();
            return;
        }
        self.lienzo.avisar(t::AV_FALLO_EVITADO);
        self.window.request_redraw();
    }

    fn crear(event_loop: &ActiveEventLoop, inicio: Instant) -> anyhow::Result<Self> {
        let mut prefs = Preferencias::cargar();
        // El valor de fábrica antiguo era 200: ahora son 250 pasos.
        if prefs.historial_pasos == 200 {
            prefs.historial_pasos = 250;
        }
        if !prefs.minimalista {
            prefs.minimalista = true;
            prefs.panel_comic = false;
            prefs.ver_paleta = false;
        }
        // Las fuentes del texto se cargan mientras se abre la ventana.
        crate::texto_ui::cargar_en_segundo_plano();
        #[cfg_attr(not(windows), allow(unused_mut))]
        let mut attrs = Window::default_attributes()
            .with_title(t::NOMBRE_APP)
            .with_inner_size(winit::dpi::LogicalSize::new(1440.0, 900.0))
            .with_min_inner_size(winit::dpi::LogicalSize::new(800.0, 500.0))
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
        crate::tema::fuentes(&ctx);
        crate::tema::aplicar(&ctx, &prefs);

        let preferencia = if prefs.gpu_dedicada {
            gfx::PreferenciaGpu::Dedicada
        } else {
            gfx::PreferenciaGpu::Integrada
        };
        let config = gfx::configuracion(preferencia, false);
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

        let lienzo = Lienzo::nuevo(
            prefs.ultimo_ancho,
            prefs.ultimo_alto,
            Color::WHITE,
            prefs.ultimo_dpi,
        );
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

        // Biblioteca de pinceles: los integrados y los del usuario.
        let mut biblioteca = inkora_brush::Biblioteca::integrada();
        let avisos = inkora_io::pinceles::cargar_usuario(
            &mut biblioteca,
            &inkora_io::pinceles::carpeta_usuario(),
        );
        for a in avisos {
            log::warn!("Pincel de usuario ignorado: {a}");
        }
        let herramientas = Herramientas::new(&prefs, biblioteca);
        let categoria = herramientas
            .biblioteca
            .buscar(&herramientas.pincel)
            .map(|p| p.categoria.clone())
            .unwrap_or_else(|| "Tinta".into());
        let atajos = Atajos::new(&prefs.atajos);
        let mut auto = Autoguardado::new();
        auto.intervalo = Duration::from_secs(prefs.autoguardado_min.max(1) as u64 * 60);
        auto.activo = prefs.autoguardado_min > 0;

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
            boton_lienzo: None,
            lienzo_rect: egui::Rect::NOTHING,
            lienzo_capa: None,
            origen: (0.0, 0.0),
            prefs,
            atajos,
            lienzo,
            herramientas,
            gesto: None,
            cursor: None,
            espacio: false,
            mods: ModifiersState::empty(),
            ultimo_punto: None,
            poligono: Vec::new(),
            autoprueba: crate::autoprueba::Autoprueba::desde_entorno(),
            paneles: true,
            pantalla_completa: false,
            dialogo: None,
            editor_pincel: false,
            ver_referencias: false,
            ver_atajos: false,
            ver_acerca: false,
            props_pendientes: None,
            hex: String::new(),
            salir: false,
            categoria,
            renombrando: None,
            ultimo_filtro: None,
            cache: Default::default(),
            accion: None,
            archivos_soltados: Vec::new(),
            abrir_reciente: None,
            portapapeles: None,
            auto,
            recuperables: crate::archivo::recuperables(),
            titulo_actual: String::new(),
            fuentes_ui: Default::default(),
            estilo_sfx: 0,
            actualizador: Default::default(),
            pagina_inicio: Default::default(),
            fallos: Vec::new(),
        };
        activa.aplicar_historial();
        activa.titulo();
        activa.buscar_actualizaciones_al_arrancar();
        // Una ventana oculta no recibe WM_PAINT: el primer fotograma se dibuja a mano.
        activa.dibujar(event_loop, inicio);
        Ok(activa)
    }

    pub(crate) fn aplicar_historial(&mut self) {
        self.lienzo.historial.budget = self.prefs.historial_mb as usize * 1024 * 1024;
        self.lienzo.historial.max_steps = self.prefs.historial_pasos as usize;
    }

    pub(crate) fn guardar_prefs(&mut self) {
        self.herramientas.recordar(&mut self.prefs);
        self.prefs.atajos = self.atajos.cambios();
        self.prefs.guardar();
    }

    pub(crate) fn en_lienzo(&self, pos: egui::Pos2) -> bool {
        self.lienzo_rect.contains(pos) && self.ctx.layer_id_at(pos) == self.lienzo_capa
    }

    /// Píxeles físicos del área cliente → píxeles físicos del visor.
    fn a_visor(&self, x: f64, y: f64) -> (f64, f64) {
        // El ratón da la esquina del píxel de la pantalla; lo que está bajo
        // el cursor es su centro. Sin esto, a mucho zoom la selección y los
        // trazos quedaban medio píxel corridos. (El lápiz da posiciones con
        // decimales y no se toca.)
        let centro = |v: f64| if v.fract() == 0.0 { v + 0.5 } else { v };
        (centro(x) - self.origen.0, centro(y) - self.origen.1)
    }

    fn centro_visor(&self) -> (f64, f64) {
        (
            self.lienzo.vista.visor.0 / 2.0,
            self.lienzo.vista.visor.1 / 2.0,
        )
    }

    /// Centro de la vista en coordenadas del documento.
    pub(crate) fn centro_doc(&self) -> (f64, f64) {
        self.lienzo.vista.pantalla_a_doc(self.centro_visor())
    }

    fn angulo(&self, v: (f64, f64)) -> f64 {
        let c = self.centro_visor();
        (v.1 - c.1).atan2(v.0 - c.0)
    }

    // ----- Entrada del lápiz y del ratón -------------------------------------

    pub(crate) fn procesar(&mut self, s: PenSample, ppp: f32) {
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
                    self.empezar_gesto(&s);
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
                Captura::Lienzo => self.mover_gesto(&s),
                Captura::Interfaz if lapiz => eventos.push(egui::Event::PointerMoved(pos)),
                _ => {}
            },
            PenPhase::Up | PenPhase::Cancel => {
                match self.captura {
                    Captura::Lienzo => self.terminar_gesto(&s),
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

    fn punto(&self, s: &PenSample, doc: (f64, f64)) -> InputPoint {
        let mut p = InputPoint::new(doc.0 as f32, doc.1 as f32, s.pressure.clamp(0.0, 1.0));
        p.tilt_x = s.tilt_x;
        p.tilt_y = s.tilt_y;
        p.rotation = s.rotation;
        p.time = s.time_us as f64 / 1e6;
        p
    }

    /// Operación de selección según los modificadores (como en Photoshop).
    fn op_seleccion(&self) -> MaskOp {
        match (self.mods.shift_key(), self.mods.alt_key()) {
            (true, true) => MaskOp::Intersect,
            (true, false) => MaskOp::Add,
            (false, true) => MaskOp::Subtract,
            _ => self.herramientas.sel_op,
        }
    }

    fn puede_ajustar(&self) -> bool {
        self.mods.alt_key()
            && !self.espacio
            && self.dialogo.is_none()
            && self.lienzo.transformacion.is_none()
            && self.herramientas.activa.pinta()
    }

    fn ajustar_punta(&mut self, inicio: (f64, f64), tomar_color: bool) {
        if let Some(a) = self.herramientas.ajustes(self.herramientas.activa) {
            self.gesto = Some(Gesto::AjustarPunta {
                inicio,
                tam: a.size,
                dureza: a.hardness,
                arrastre: false,
                tomar_color,
            });
        }
    }

    fn cancelar_punta(&mut self) {
        if let Some(Gesto::AjustarPunta { tam, dureza, .. }) = self.gesto.take()
            && let Some(a) = self.herramientas.ajustes_mut(self.herramientas.activa)
        {
            a.size = tam;
            a.hardness = dureza;
        }
    }

    fn empezar_gesto(&mut self, s: &PenSample) {
        let v = self.a_visor(s.x, s.y);
        let doc = self.lienzo.vista.pantalla_a_doc(v);
        let h = self.herramientas.activa;
        if self.puede_ajustar() && !s.barrel {
            self.ajustar_punta(v, true);
            return;
        }
        // Navegación temporal: tienen prioridad.
        let gesto = if s.barrel {
            Gesto::Desplazar(v)
        } else if self.espacio {
            if self.mods.control_key() {
                Gesto::Zoom { ancla: v, y: v.1 }
            } else if self.mods.shift_key() {
                Gesto::Rotar(self.angulo(v))
            } else {
                Gesto::Desplazar(v)
            }
        } else if self.dialogo.is_some() {
            // Con un diálogo abierto el lienzo solo se mira: navegar y
            // tomar colores.
            match self.herramientas.activa {
                Herramienta::Mano => Gesto::Desplazar(v),
                Herramienta::Lupa => Gesto::Zoom { ancla: v, y: v.1 },
                Herramienta::GirarVista => Gesto::Rotar(self.angulo(v)),
                Herramienta::Cuentagotas => Gesto::Cuentagotas,
                _ if self.mods.alt_key() => Gesto::Cuentagotas,
                _ => return,
            }
        } else if let Some(g) = self.gesto_transformacion(v, doc) {
            g
        } else if s.eraser {
            self.empezar_trazo(s, doc, Herramienta::Borrador);
            Gesto::Pintar {
                color: self.herramientas.color,
            }
        } else if self.mods.alt_key()
            && (h.pinta() || h == Herramienta::Relleno || h == Herramienta::Degradado)
        {
            Gesto::Cuentagotas
        } else {
            match h {
                Herramienta::Pincel | Herramienta::Borrador => {
                    self.empezar_trazo(s, doc, h);
                    Gesto::Pintar {
                        color: self.herramientas.color,
                    }
                }
                Herramienta::Cuentagotas => Gesto::Cuentagotas,
                Herramienta::Mano => Gesto::Desplazar(v),
                Herramienta::Lupa => Gesto::Zoom { ancla: v, y: v.1 },
                Herramienta::GirarVista => Gesto::Rotar(self.angulo(v)),
                Herramienta::Marco => Gesto::Marco {
                    inicio: doc,
                    fin: doc,
                    op: self.op_seleccion(),
                },
                Herramienta::Lazo if self.herramientas.lazo == ModoLazo::Libre => Gesto::Lazo {
                    puntos: vec![(doc.0 as f32, doc.1 as f32)],
                    op: self.op_seleccion(),
                },
                Herramienta::Lazo => {
                    self.clic_poligono(doc);
                    return;
                }
                Herramienta::Varita => {
                    let op = self.op_seleccion();
                    let h = &self.herramientas;
                    let m = self.lienzo.region(doc, h.tolerancia, h.contiguo, h.muestra);
                    let m = if self.herramientas.sel_suave {
                        m.feather(0.6, self.lienzo.bounds())
                    } else {
                        m
                    };
                    self.lienzo.seleccionar(m, op);
                    return;
                }
                Herramienta::Relleno => {
                    let h = &self.herramientas;
                    let (color, tol, cont, mu, exp) =
                        (h.color, h.tolerancia, h.contiguo, h.muestra, h.expandir);
                    self.lienzo.rellenar(doc, color, tol, cont, mu, exp);
                    return;
                }
                Herramienta::Degradado => Gesto::Degradado {
                    inicio: doc,
                    fin: doc,
                },
                // Cada gesto de la Pluma o de la Mesa es un paso del historial.
                Herramienta::Pluma => {
                    self.lienzo.abrir_extras();
                    match self.pluma_presionar(doc) {
                        Some(g) => g,
                        None => {
                            self.lienzo.cerrar_extras(t::HIS_PLUMA);
                            return;
                        }
                    }
                }
                Herramienta::Mesa => {
                    self.lienzo.abrir_extras();
                    match self.mesa_presionar(doc) {
                        Some(g) => g,
                        None => {
                            self.lienzo.cerrar_extras(t::HIS_MESA);
                            return;
                        }
                    }
                }
                Herramienta::Recortar => self.recorte_presionar(doc),
                Herramienta::Texto => match self.texto_presionar(doc) {
                    Some(g) => g,
                    None => return,
                },
                Herramienta::Mover => {
                    if self.lienzo.empezar_transformacion(true) {
                        let m0 = self
                            .lienzo
                            .transformacion
                            .as_ref()
                            .map(|t| t.m)
                            .unwrap_or(Afin::IDENTIDAD);
                        Gesto::Transformar {
                            asa: Asa::Mover,
                            inicio: doc,
                            m0,
                        }
                    } else {
                        return;
                    }
                }
            }
        };
        if gesto == Gesto::Cuentagotas {
            self.cuentagotas(v);
        }
        self.gesto = Some(gesto);
    }

    fn empezar_trazo(&mut self, s: &PenSample, doc: (f64, f64), h: Herramienta) {
        let Some(pincel) = self.herramientas.resuelto(h) else {
            return;
        };
        let color = self.herramientas.color;
        let recta = self.mods.shift_key().then_some(self.ultimo_punto).flatten();
        let curva = self.herramientas.curva.clone();
        let simular = self.prefs.presion_raton && s.kind != PointerKind::Pen;
        match recta {
            Some(desde) => {
                // Mayús + clic: recta desde el último punto.
                let mut p0 = self.punto(s, desde);
                p0.time = 0.0;
                if !self
                    .lienzo
                    .empezar_trazo(p0, pincel, &curva, color, simular)
                {
                    return;
                }
                let d = ((doc.0 - desde.0).powi(2) + (doc.1 - desde.1).powi(2)).sqrt();
                let n = (d / 2.0).ceil().max(1.0) as usize;
                for k in 1..=n {
                    let f = k as f64 / n as f64;
                    let q = (
                        desde.0 + (doc.0 - desde.0) * f,
                        desde.1 + (doc.1 - desde.1) * f,
                    );
                    let mut ip = self.punto(s, q);
                    ip.time = f * 0.2;
                    self.lienzo.seguir_trazo(ip);
                }
            }
            None => {
                let p = self.punto(s, doc);
                self.lienzo.empezar_trazo(p, pincel, &curva, color, simular);
            }
        }
        self.ultimo_punto = Some(doc);
    }

    fn clic_poligono(&mut self, doc: (f64, f64)) {
        let p = (doc.0 as f32, doc.1 as f32);
        // Cerrar al pulsar cerca del primer punto.
        if let Some(&p0) = self.poligono.first() {
            let zoom = self.lienzo.vista.zoom as f32;
            let d = ((p.0 - p0.0).powi(2) + (p.1 - p0.1).powi(2)).sqrt() * zoom;
            if self.poligono.len() >= 3 && d < 10.0 {
                self.cerrar_poligono();
                return;
            }
        }
        self.poligono.push(p);
    }

    pub(crate) fn cerrar_poligono(&mut self) {
        let puntos = std::mem::take(&mut self.poligono);
        if puntos.len() >= 3 {
            let m = Mask::polygon(&puntos, self.lienzo.bounds());
            let op = self.op_seleccion();
            self.lienzo.seleccionar(m, op);
        }
    }

    /// Si hay una transformación libre en curso, qué asa hay bajo el puntero.
    fn gesto_transformacion(&mut self, v: (f64, f64), doc: (f64, f64)) -> Option<Gesto> {
        let tr = self.lienzo.transformacion.as_ref()?;
        let m0 = tr.m;
        if tr.solo_mover {
            return Some(Gesto::Transformar {
                asa: Asa::Mover,
                inicio: doc,
                m0,
            });
        }
        let o = tr.origen;
        let (x0, y0, x1, y1) = (o.x0 as f64, o.y0 as f64, o.x1 as f64, o.y1 as f64);
        let pantalla = |p: (f64, f64)| self.lienzo.vista.doc_a_pantalla(m0.aplicar(p));
        let ppp = self.ctx.pixels_per_point() as f64;
        let radio = 9.0 * ppp;
        let mut mejor: Option<(f64, Asa)> = None;
        for (sx, sy) in [
            (-1i8, -1i8),
            (0, -1),
            (1, -1),
            (1, 0),
            (1, 1),
            (0, 1),
            (-1, 1),
            (-1, 0),
        ] {
            let px = x0 + (x1 - x0) * (sx as f64 + 1.0) / 2.0;
            let py = y0 + (y1 - y0) * (sy as f64 + 1.0) / 2.0;
            let q = pantalla((px, py));
            let d = ((q.0 - v.0).powi(2) + (q.1 - v.1).powi(2)).sqrt();
            if d < radio && mejor.is_none_or(|(m, _)| d < m) {
                mejor = Some((d, Asa::Escalar(sx, sy)));
            }
        }
        let asa = match mejor {
            Some((_, a)) => a,
            None => {
                let inv = m0.inversa()?;
                let l = inv.aplicar(doc);
                if l.0 >= x0 && l.0 <= x1 && l.1 >= y0 && l.1 <= y1 {
                    Asa::Mover
                } else {
                    Asa::Rotar
                }
            }
        };
        Some(Gesto::Transformar {
            asa,
            inicio: doc,
            m0,
        })
    }

    fn mover_gesto(&mut self, s: &PenSample) {
        let v = self.a_visor(s.x, s.y);
        let doc = self.lienzo.vista.pantalla_a_doc(v);
        let Some(g) = self.gesto.as_mut() else {
            return;
        };
        match g {
            Gesto::AjustarPunta {
                inicio,
                tam,
                dureza,
                arrastre,
                ..
            } => {
                let escala = self.ctx.pixels_per_point() as f64;
                let dx = ((v.0 - inicio.0) / escala) as f32;
                let dy = ((v.1 - inicio.1) / escala) as f32;
                *arrastre |= dx.hypot(dy) >= 3.0;
                if *arrastre
                    && let Some(a) = self.herramientas.ajustes_mut(self.herramientas.activa)
                {
                    (a.size, a.hardness) = punta_arrastrada(*tam, *dureza, dx, dy);
                }
            }
            Gesto::Pintar { .. } => {
                let p = InputPoint {
                    x: doc.0 as f32,
                    y: doc.1 as f32,
                    pressure: s.pressure.clamp(0.0, 1.0),
                    tilt_x: s.tilt_x,
                    tilt_y: s.tilt_y,
                    rotation: s.rotation,
                    time: s.time_us as f64 / 1e6,
                };
                self.lienzo.seguir_trazo(p);
                self.ultimo_punto = Some(doc);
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
            Gesto::TextoNuevo { .. }
            | Gesto::TextoSeleccion
            | Gesto::TextoMover { .. }
            | Gesto::TextoCola => self.texto_mover(doc),
            Gesto::Recorte { .. } => self.recorte_mover(doc),
            Gesto::Marco { inicio, fin, .. } => {
                let mut f = doc;
                if self.mods.shift_key() && !matches!(self.herramientas.sel_op, MaskOp::Add) {
                    // Mayús: cuadrado / círculo.
                    let (dx, dy) = (f.0 - inicio.0, f.1 - inicio.1);
                    let l = dx.abs().max(dy.abs());
                    f = (inicio.0 + l * dx.signum(), inicio.1 + l * dy.signum());
                }
                *fin = f;
            }
            Gesto::Lazo { puntos, .. } => {
                let p = (doc.0 as f32, doc.1 as f32);
                if puntos
                    .last()
                    .is_none_or(|q| (q.0 - p.0).abs() + (q.1 - p.1).abs() >= 1.0)
                {
                    puntos.push(p);
                }
            }
            Gesto::Pluma {
                trazado,
                nodo,
                que,
                ultimo,
            } => {
                let (t, n, q, u) = (*trazado, *nodo, *que, *ultimo);
                let nuevo = self.pluma_arrastrar(t, n, q, u, doc);
                if let Some(Gesto::Pluma { ultimo, .. }) = self.gesto.as_mut() {
                    *ultimo = nuevo;
                }
            }
            Gesto::Mesa {
                mesa,
                que,
                inicio,
                r0,
            } => {
                let (m, q, i, r) = (*mesa, *que, *inicio, *r0);
                self.mesa_arrastrar(m, q, i, r, doc);
            }
            Gesto::Degradado { inicio, fin } => {
                let mut f = doc;
                if self.mods.shift_key() {
                    // Mayús: ángulos de 45°.
                    let (dx, dy) = (f.0 - inicio.0, f.1 - inicio.1);
                    let a = (dy.atan2(dx) / std::f64::consts::FRAC_PI_4).round()
                        * std::f64::consts::FRAC_PI_4;
                    let l = (dx * dx + dy * dy).sqrt();
                    f = (inicio.0 + l * a.cos(), inicio.1 + l * a.sin());
                }
                *fin = f;
                let (i, f) = (*inicio, *fin);
                let (c0, c1) = self.colores_degradado();
                let tipo = self.herramientas.degradado;
                self.lienzo.previa_degradado(tipo, i, f, c0, c1);
            }
            Gesto::Transformar { asa, inicio, m0 } => {
                let (asa, inicio, m0) = (*asa, *inicio, *m0);
                let m = self.calcular_transformacion(asa, inicio, m0, doc);
                if let Some(tr) = self.lienzo.transformacion.as_mut() {
                    tr.m = m;
                }
                self.lienzo.actualizar_transformacion(true);
            }
        }
    }

    pub(crate) fn colores_degradado(&self) -> (Color, Color) {
        let h = &self.herramientas;
        match h.colores_degradado {
            crate::herramientas::ColoresDegradado::PrincipalSecundario => {
                (h.color, h.color_secundario)
            }
            crate::herramientas::ColoresDegradado::PrincipalTransparente => {
                (h.color, Color { a: 0.0, ..h.color })
            }
        }
    }

    fn calcular_transformacion(
        &self,
        asa: Asa,
        inicio: (f64, f64),
        m0: Afin,
        doc: (f64, f64),
    ) -> Afin {
        let Some(tr) = self.lienzo.transformacion.as_ref() else {
            return m0;
        };
        let o = tr.origen;
        match asa {
            Asa::Mover => {
                let (mut dx, mut dy) = (doc.0 - inicio.0, doc.1 - inicio.1);
                if self.mods.shift_key() {
                    if dx.abs() > dy.abs() {
                        dy = 0.0;
                    } else {
                        dx = 0.0;
                    }
                }
                Afin::traslacion(dx.round(), dy.round()).tras(&m0)
            }
            Asa::Rotar => {
                let c = m0.aplicar(((o.x0 + o.x1) as f64 / 2.0, (o.y0 + o.y1) as f64 / 2.0));
                let a0 = (inicio.1 - c.1).atan2(inicio.0 - c.0);
                let a1 = (doc.1 - c.1).atan2(doc.0 - c.0);
                let mut d = a1 - a0;
                if self.mods.shift_key() {
                    let paso = 15f64.to_radians();
                    d = (d / paso).round() * paso;
                }
                Afin::traslacion(c.0, c.1)
                    .tras(&Afin::rotacion(d))
                    .tras(&Afin::traslacion(-c.0, -c.1))
                    .tras(&m0)
            }
            Asa::Escalar(sx, sy) => {
                let Some(inv) = m0.inversa() else { return m0 };
                let l = inv.aplicar(doc);
                let (x0, y0, x1, y1) = (o.x0 as f64, o.y0 as f64, o.x1 as f64, o.y1 as f64);
                let centro = self.mods.alt_key();
                // Punto fijo: la esquina opuesta (o el centro con Alt).
                let ax = if centro {
                    (x0 + x1) / 2.0
                } else if sx > 0 {
                    x0
                } else {
                    x1
                };
                let ay = if centro {
                    (y0 + y1) / 2.0
                } else if sy > 0 {
                    y0
                } else {
                    y1
                };
                let ex = if sx > 0 { x1 } else { x0 };
                let ey = if sy > 0 { y1 } else { y0 };
                let mut fx = if sx != 0 && (ex - ax).abs() > 1e-6 {
                    (l.0 - ax) / (ex - ax)
                } else {
                    1.0
                };
                let mut fy = if sy != 0 && (ey - ay).abs() > 1e-6 {
                    (l.1 - ay) / (ey - ay)
                } else {
                    1.0
                };
                // Proporcional por defecto en las esquinas; Mayús lo libera.
                if sx != 0 && sy != 0 && !self.mods.shift_key() {
                    let f = if fx.abs() > fy.abs() { fx } else { fy };
                    fx = f.abs() * fx.signum();
                    fy = f.abs() * fy.signum();
                }
                if fx.abs() < 1e-3 {
                    fx = 1e-3_f64.copysign(fx);
                }
                if fy.abs() < 1e-3 {
                    fy = 1e-3_f64.copysign(fy);
                }
                m0.tras(&Afin::traslacion(ax, ay))
                    .tras(&Afin::escala(fx, fy))
                    .tras(&Afin::traslacion(-ax, -ay))
            }
        }
    }

    fn terminar_gesto(&mut self, s: &PenSample) {
        if matches!(s.phase, PenPhase::Up) {
            self.mover_gesto(s);
        }
        if matches!(s.phase, PenPhase::Cancel)
            && matches!(self.gesto, Some(Gesto::AjustarPunta { .. }))
        {
            self.cancelar_punta();
            return;
        }
        match self.gesto.take() {
            Some(Gesto::AjustarPunta {
                inicio,
                arrastre: false,
                tomar_color: true,
                ..
            }) => self.cuentagotas(inicio),
            Some(Gesto::Pintar { color }) => {
                self.lienzo.terminar_trazo();
                if !self.herramientas.activa.eq(&Herramienta::Borrador) && !s.eraser {
                    self.herramientas.usar_color(color);
                }
            }
            Some(Gesto::Marco { inicio, fin, op }) => {
                if (fin.0 - inicio.0).abs() < 0.5 && (fin.1 - inicio.1).abs() < 0.5 {
                    // Un clic sin arrastrar deselecciona (como en Photoshop).
                    if op == MaskOp::Replace {
                        self.lienzo.deseleccionar();
                    }
                    return;
                }
                let (x0, y0, x1, y1) = caja_marco(inicio, fin);
                let b = self.lienzo.bounds();
                let m = match self.herramientas.marco {
                    FormaMarco::Rectangulo => Mask::rect(
                        inkora_core::IRect::new(x0 as i32, y0 as i32, x1 as i32, y1 as i32)
                            .intersect(&b),
                    ),
                    FormaMarco::Elipse => {
                        Mask::ellipse(x0 as f32, y0 as f32, x1 as f32, y1 as f32, b)
                    }
                };
                self.lienzo.seleccionar(m, op);
            }
            Some(Gesto::Lazo { puntos, op }) => {
                if puntos.len() >= 3 {
                    let m = Mask::polygon(&puntos, self.lienzo.bounds());
                    self.lienzo.seleccionar(m, op);
                } else if op == MaskOp::Replace {
                    self.lienzo.deseleccionar();
                }
            }
            Some(Gesto::Mesa { mesa, que, .. }) => {
                self.mesa_soltar(mesa, que);
                self.lienzo.cerrar_extras(t::HIS_MESA);
            }
            Some(Gesto::Pluma { .. }) => self.lienzo.cerrar_extras(t::HIS_PLUMA),
            Some(Gesto::TextoNuevo { inicio, fin }) => self.texto_soltar(inicio, fin),
            Some(Gesto::Degradado { inicio, fin }) => {
                if (fin.0 - inicio.0).abs() + (fin.1 - inicio.1).abs() < 1.0 {
                    self.lienzo.cancelar_previa();
                } else {
                    self.lienzo.confirmar_previa(t::HIS_DEGRADADO);
                }
            }
            Some(Gesto::Transformar { .. }) => {
                let solo = self
                    .lienzo
                    .transformacion
                    .as_ref()
                    .is_some_and(|t| t.solo_mover);
                if solo {
                    self.lienzo.aplicar_transformacion();
                } else {
                    self.lienzo.actualizar_transformacion(false);
                }
            }
            _ => {}
        }
    }

    fn cuentagotas(&mut self, v: (f64, f64)) {
        let doc = self.lienzo.vista.pantalla_a_doc(v);
        if let Some(c) = self.lienzo.muestrear(doc, false) {
            self.herramientas.color = c;
        }
    }

    fn rueda(&mut self, delta: MouseScrollDelta) {
        let Some(c) = self.cursor else {
            return;
        };
        let ppp = egui_winit::pixels_per_point(&self.ctx, &self.window) as f64;
        if !self.en_lienzo(egui::pos2((c.0 / ppp) as f32, (c.1 / ppp) as f32)) {
            return;
        }
        let (dx, y) = match delta {
            MouseScrollDelta::LineDelta(x, y) => (x as f64, y as f64),
            MouseScrollDelta::PixelDelta(p) => (p.x / 40.0, p.y / 40.0),
        };
        if y == 0.0 && dx == 0.0 {
            return;
        }
        if self.mods.shift_key() && !self.mods.control_key() {
            let centro = self.centro_visor();
            self.lienzo
                .vista
                .rotar_en((15.0f64 * y.signum()).to_radians(), centro);
        } else if self.mods.alt_key() && self.herramientas.activa.pinta() {
            // Alt + rueda: tamaño del pincel.
            self.cambiar_tamano(if y > 0.0 { 1.1 } else { 1.0 / 1.1 });
        } else {
            let v = self.a_visor(c.0, c.1);
            self.lienzo.vista.zoom_en(1.2f64.powf(y), v);
        }
        self.window.request_redraw();
    }

    // ----- Teclado ----------------------------------------------------------------

    /// Busca y ejecuta los atajos de las teclas pulsadas en este fotograma.
    fn teclado(&mut self, ctx: &egui::Context) {
        if ctx.egui_wants_keyboard_input()
            || self.dialogo.as_ref().is_some_and(|d| d.captura_teclado())
        {
            return;
        }
        // Escribiendo un texto, las teclas son letras.
        if self.teclado_texto(ctx) {
            return;
        }
        let eventos: Vec<egui::Event> = ctx.input(|i| i.events.clone());
        for e in eventos {
            // egui se queda con Ctrl+C, Ctrl+X y Ctrl+V y los convierte en
            // estos eventos (sin la tecla): se vuelven a tratar como atajos.
            let tecla = match e {
                egui::Event::Copy => Some(egui::Key::C),
                egui::Event::Cut => Some(egui::Key::X),
                egui::Event::Paste(_) | egui::Event::PasteImage(_) => Some(egui::Key::V),
                _ => None,
            };
            if let Some(k) = tecla {
                if self.dialogo.is_none()
                    && let Some(c) = self
                        .atajos
                        .buscar(&Atajo::de_evento(k, egui::Modifiers::COMMAND))
                {
                    self.ejecutar(c);
                }
                continue;
            }
            let egui::Event::Key {
                key,
                physical_key,
                pressed: true,
                repeat,
                modifiers,
            } = e
            else {
                continue;
            };
            // Teclas con significado fijo según el contexto.
            if !repeat && self.dialogo.is_none() && self.tecla_contexto(key, modifiers) {
                continue;
            }
            let logico = Atajo::de_evento(key, modifiers);
            let c = self.atajos.buscar(&logico).or_else(|| {
                physical_key
                    .filter(|p| *p != key)
                    .and_then(|p| self.atajos.buscar(&Atajo::de_evento(p, modifiers)))
            });
            match c {
                Some(c) if !repeat || c.repite() => self.ejecutar(c),
                Some(_) => {}
                None if !repeat => self.tecla_numero(key, modifiers),
                None => {}
            }
        }
    }

    /// Intro, Esc y flechas mientras se transforma o se hace un lazo poligonal.
    fn tecla_contexto(&mut self, key: egui::Key, m: egui::Modifiers) -> bool {
        use egui::Key as K;
        if self.pagina_inicio.abierta {
            if key == K::Escape {
                self.cerrar_inicio();
                return true;
            }
            // Con la página de inicio delante, el lienzo no recibe teclas.
            return !m.command && !m.ctrl;
        }
        if self.lienzo.transformacion.is_some() {
            match key {
                K::Enter => {
                    self.lienzo.aplicar_transformacion();
                    return true;
                }
                K::Escape => {
                    self.lienzo.cancelar_transformacion();
                    return true;
                }
                _ => {}
            }
        }
        if self.herramientas.activa == Herramienta::Pluma && self.pluma_tecla(key) {
            return true;
        }
        if self.herramientas.activa == Herramienta::Recortar
            && self.gesto.is_none()
            && !m.any()
            && self.recorte_tecla(key)
        {
            return true;
        }
        if !self.poligono.is_empty() {
            match key {
                K::Enter => {
                    self.cerrar_poligono();
                    return true;
                }
                K::Escape => {
                    self.poligono.clear();
                    return true;
                }
                K::Backspace => {
                    self.poligono.pop();
                    return true;
                }
                _ => {}
            }
        }
        if key == K::Escape && self.gesto.is_some() {
            self.lienzo.cancelar_previa();
            self.cancelar_punta();
            return true;
        }
        // Esc cierra las ventanas flotantes de consulta.
        if key == K::Escape && (self.ver_atajos || self.ver_acerca) {
            self.ver_atajos = false;
            self.ver_acerca = false;
            return true;
        }
        // Flechas con la herramienta Mover: empujar 1 px (10 con Mayús).
        if self.herramientas.activa == Herramienta::Mover && !m.command && !m.ctrl {
            let paso = if m.shift { 10.0 } else { 1.0 };
            let d = match key {
                K::ArrowLeft => Some((-paso, 0.0)),
                K::ArrowRight => Some((paso, 0.0)),
                K::ArrowUp => Some((0.0, -paso)),
                K::ArrowDown => Some((0.0, paso)),
                _ => None,
            };
            if let Some((dx, dy)) = d {
                if self.lienzo.empezar_transformacion(true)
                    && let Some(tr) = self.lienzo.transformacion.as_mut()
                {
                    tr.m = Afin::traslacion(dx, dy).tras(&tr.m);
                    self.lienzo.aplicar_transformacion();
                }
                return true;
            }
        }
        false
    }

    /// 1…9 y 0: opacidad del pincel del 10 al 100 % (como en Photoshop).
    fn tecla_numero(&mut self, key: egui::Key, m: egui::Modifiers) {
        use egui::Key as K;
        if m.any() {
            return;
        }
        let n = match key {
            K::Num1 => 1,
            K::Num2 => 2,
            K::Num3 => 3,
            K::Num4 => 4,
            K::Num5 => 5,
            K::Num6 => 6,
            K::Num7 => 7,
            K::Num8 => 8,
            K::Num9 => 9,
            K::Num0 => 10,
            _ => return,
        };
        let h = self.herramientas.activa;
        if let Some(a) = self.herramientas.ajustes_mut(h) {
            a.opacity = n as f32 / 10.0;
        }
    }

    pub(crate) fn cambiar_tamano(&mut self, factor: f32) {
        let h = if self.herramientas.activa.pinta() {
            self.herramientas.activa
        } else {
            Herramienta::Pincel
        };
        if let Some(a) = self.herramientas.ajustes_mut(h) {
            let n = (a.size * factor).clamp(
                inkora_brush::BrushSettings::SIZE_MIN,
                inkora_brush::BrushSettings::SIZE_MAX,
            );
            // Siempre al menos un píxel de cambio.
            a.size = if (n - a.size).abs() < 1.0 && a.size >= 2.0 {
                (a.size + factor.signum() * if factor > 1.0 { 1.0 } else { -1.0 }).max(1.0)
            } else {
                n
            };
        }
    }

    pub(crate) fn cambiar_dureza(&mut self, d: f32) {
        let h = self.herramientas.activa;
        if let Some(a) = self.herramientas.ajustes_mut(h) {
            a.hardness = (a.hardness + d).clamp(0.0, 1.0);
        }
    }

    /// Multiplica el zoom alrededor del centro del visor (`None` = 100 %).
    pub(crate) fn zoom_centro(&mut self, factor: Option<f64>) {
        let f = factor.unwrap_or(1.0 / self.lienzo.vista.zoom);
        let c = self.centro_visor();
        self.lienzo.vista.zoom_en(f, c);
    }

    pub(crate) fn girar_vista(&mut self, grados: f64) {
        let c = self.centro_visor();
        self.lienzo.vista.rotar_en(grados.to_radians(), c);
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
        // Con el lápiz quieto, el trazo estabilizado sigue llegando a él.
        if self.lienzo.pintando()
            && self
                .lienzo
                .esperar_trazo(inkora_input::now_us() as f64 / 1e6)
        {
            self.window.request_redraw();
        }

        self.autoprueba();
        let entrada = self.egui.take_egui_input(&self.window);
        let ctx = self.ctx.clone();
        // Un fallo dentro de la interfaz se atrapa aquí, para que egui cierre
        // el fotograma con normalidad y la ventana siga respondiendo.
        let mut fallo = false;
        let mut salida = ctx.run_ui(entrada, |ui| {
            let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                self.teclado(ui.ctx());
                self.interfaz(ui);
            }));
            fallo |= r.is_err();
        });
        if fallo {
            self.tras_fallo(event_loop);
        }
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
            self.ejecutar_pendiente();
            self.window.request_redraw();
        }
        if let Some(r) = self.abrir_reciente.take() {
            self.abrir_ruta(&r);
            self.window.request_redraw();
        }
        if !self.archivos_soltados.is_empty() {
            for r in std::mem::take(&mut self.archivos_soltados) {
                self.soltar_archivo(&r);
            }
            self.window.request_redraw();
        }
        if self.salir {
            self.lienzo.terminar_trazo();
            // Cierre limpio: la copia de seguridad ya no hace falta.
            self.auto.descartar();
            self.guardar_prefs();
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
