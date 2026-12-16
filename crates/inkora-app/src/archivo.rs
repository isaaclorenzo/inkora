//! Abrir, guardar, exportar e importar; autoguardado y recuperación.
//!
//! Las acciones que abren un diálogo nativo se piden desde la interfaz y se
//! ejecutan al final del fotograma, fuera del código de egui.

use std::path::{Path, PathBuf};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use inkora_io::{Guardado, Recuperable};
use rfd::{FileDialog, MessageButtons, MessageDialog, MessageDialogResult, MessageLevel};

use crate::app::Activa;
use crate::lienzo::Lienzo;
use crate::{registro, textos as t};

/// Cada cuánto se guarda una copia de seguridad si hay cambios.
const INTERVALO_AUTOGUARDADO: Duration = Duration::from_secs(120);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Accion {
    Nuevo,
    Crear(u32, u32, bool),
    Recuperar(usize),
    Actualizar,
    Abrir,
    Guardar,
    GuardarComo,
    ExportarPng,
    ExportarJpg,
    Importar,
    Salir,
}

type ResultadoHilo = (Guardado, anyhow::Result<()>, u64);

pub(crate) struct Autoguardado {
    ruta: PathBuf,
    guardado: Option<Guardado>,
    hilo: Option<JoinHandle<ResultadoHilo>>,
    /// Versión del documento que está en la copia de seguridad.
    version: u64,
    ultimo: Instant,
}

impl Autoguardado {
    pub(crate) fn new() -> Self {
        let carpeta = inkora_io::carpeta_recuperacion(&registro::carpeta_local());
        Self {
            ruta: carpeta.join(format!("autoguardado-{}.inkora", std::process::id())),
            guardado: Some(Guardado::new()),
            hilo: None,
            version: 0,
            ultimo: Instant::now(),
        }
    }

    /// Recoge el resultado del hilo si ya terminó.
    fn recoger(&mut self) {
        if !self.hilo.as_ref().is_some_and(|h| h.is_finished()) {
            return;
        }
        let Some(h) = self.hilo.take() else {
            return;
        };
        match h.join() {
            Ok((g, r, version)) => {
                match r {
                    Ok(()) => {
                        self.version = version;
                        log::info!("Autoguardado en {}", self.ruta.display());
                    }
                    Err(e) => log::warn!("Falló el autoguardado: {e:#}"),
                }
                self.guardado = Some(g);
            }
            Err(_) => {
                log::error!("El hilo de autoguardado terminó con un pánico");
                self.guardado = Some(Guardado::new());
            }
        }
    }

    /// Lanza una copia de seguridad en segundo plano si toca. Devuelve cuándo
    /// habrá que volver a comprobarlo.
    fn quizas(&mut self, l: &Lienzo) -> Option<Instant> {
        self.recoger();
        if !l.modificado && l.version != self.version {
            self.descartar();
            self.reiniciar(l.version);
        }
        if l.version == self.version || !l.modificado {
            return None;
        }
        let toca = self.ultimo + INTERVALO_AUTOGUARDADO;
        if Instant::now() < toca || l.pintando() || self.hilo.is_some() {
            return Some(toca.max(Instant::now() + Duration::from_secs(1)));
        }
        let Some(mut g) = self.guardado.take() else {
            return Some(Instant::now() + Duration::from_secs(1));
        };
        // Clonar el documento solo copia punteros a los tiles.
        let doc = l.doc.clone();
        let ruta = self.ruta.clone();
        let version = l.version;
        self.ultimo = Instant::now();
        let hilo = std::thread::Builder::new()
            .name("autoguardado".into())
            .spawn(move || {
                if let Some(c) = ruta.parent() {
                    let _ = std::fs::create_dir_all(c);
                }
                let r = g.guardar(&doc, &ruta);
                (g, r, version)
            });
        match hilo {
            Ok(h) => self.hilo = Some(h),
            Err(e) => {
                log::warn!("No se pudo lanzar el autoguardado: {e}");
                self.guardado = Some(Guardado::new());
            }
        }
        Some(self.ultimo + INTERVALO_AUTOGUARDADO)
    }

    /// Borra la copia de seguridad (cierre limpio o documento guardado).
    pub(crate) fn descartar(&mut self) {
        if let Some(h) = self.hilo.take() {
            let _ = h.join();
        }
        inkora_io::borrar_recuperacion(&self.ruta);
        self.guardado = Some(Guardado::new());
    }

    /// El documento cambió por completo (nuevo, abierto o guardado).
    pub(crate) fn reiniciar(&mut self, version: u64) {
        self.version = version;
        self.ultimo = Instant::now();
    }
}

pub(crate) fn recuperables() -> Vec<Recuperable> {
    let propio = format!("autoguardado-{}.inkora", std::process::id());
    inkora_io::listar_recuperables(&registro::carpeta_local())
        .into_iter()
        .filter(|r| {
            r.ruta
                .file_name()
                .is_none_or(|n| n.to_string_lossy() != propio)
        })
        .collect()
}

fn filtro_inkora(d: FileDialog) -> FileDialog {
    d.add_filter(t::F_INKORA, &["inkora"])
}

impl Activa {
    pub(crate) fn pedir(&mut self, a: Accion) {
        self.accion = Some(a);
        self.window.request_redraw();
    }

    fn dialogo(&self) -> FileDialog {
        let d = FileDialog::new().set_parent(&*self.window);
        match self.lienzo.ruta.as_deref().and_then(Path::parent) {
            Some(dir) => d.set_directory(dir),
            None => d,
        }
    }

    fn error(&self, titulo: &str, e: &anyhow::Error) {
        log::error!("{titulo}: {e:#}");
        let _ = MessageDialog::new()
            .set_parent(&*self.window)
            .set_level(MessageLevel::Error)
            .set_title(titulo)
            .set_description(format!("{e:#}"))
            .set_buttons(MessageButtons::Ok)
            .show();
    }

    /// Si hay cambios sin guardar, pregunta. Devuelve `true` si se puede seguir.
    fn confirmar_cambios(&mut self) -> bool {
        if !self.lienzo.modificado {
            return true;
        }
        let r = MessageDialog::new()
            .set_parent(&*self.window)
            .set_level(MessageLevel::Warning)
            .set_title(t::D_CAMBIOS_TITULO)
            .set_description(t::D_CAMBIOS.replace("{}", &self.lienzo.nombre()))
            .set_buttons(MessageButtons::YesNoCancelCustom(
                t::B_GUARDAR.into(),
                t::B_NO_GUARDAR.into(),
                t::B_CANCELAR.into(),
            ))
            .show();
        match r {
            MessageDialogResult::Custom(s) if s == t::B_GUARDAR => self.guardar(false),
            MessageDialogResult::Yes => self.guardar(false),
            MessageDialogResult::Custom(s) if s == t::B_NO_GUARDAR => true,
            MessageDialogResult::No => true,
            _ => false,
        }
    }

    /// Ejecuta la acción pendiente (al final del fotograma).
    pub(crate) fn ejecutar_accion(&mut self) {
        let Some(a) = self.accion.take() else {
            return;
        };
        self.interrumpir();
        if let Some((i, antes)) = self.props_pendientes.take() {
            self.lienzo.registrar_props(i, antes);
        }
        match a {
            Accion::Nuevo => self.abrir_nuevo(),
            Accion::Crear(ancho, alto, transparente) => {
                if self.confirmar_cambios() {
                    let papel = if transparente {
                        inkora_core::Color::TRANSPARENT
                    } else {
                        inkora_core::Color::WHITE
                    };
                    self.lienzo = Lienzo::nuevo(ancho, alto, papel);
                    self.auto.descartar();
                    self.auto.reiniciar(0);
                }
            }
            Accion::Recuperar(i) => {
                if self.confirmar_cambios()
                    && let Some(r) = self.recuperables.get(i)
                {
                    let ruta = r.ruta.clone();
                    if self.abrir(&ruta, true) {
                        self.recuperables.remove(i);
                    }
                }
            }
            Accion::Actualizar => {
                if self.lienzo.modificado && !self.guardar(false) {
                    return;
                }
                match self.actualizador.instalar() {
                    Ok(()) => self.salir = true,
                    Err(e) => self.error(t::M_ACTUALIZAR, &e),
                }
            }
            Accion::Abrir => {
                if !self.confirmar_cambios() {
                    return;
                }
                if let Some(ruta) = filtro_inkora(self.dialogo()).pick_file() {
                    self.abrir(&ruta, false);
                }
            }
            Accion::Guardar => {
                self.guardar(false);
            }
            Accion::GuardarComo => {
                self.guardar(true);
            }
            Accion::ExportarPng | Accion::ExportarJpg => self.exportar(a == Accion::ExportarJpg),
            Accion::Importar => self.importar(),
            Accion::Salir => {
                if self.confirmar_cambios() {
                    self.salir = true;
                }
            }
        }
        self.titulo();
    }

    /// Abre un `.inkora`. Un archivo recuperado se abre como documento sin guardar.
    fn abrir(&mut self, ruta: &Path, recuperado: bool) -> bool {
        match inkora_io::abrir(ruta) {
            Ok((doc, guardado)) => {
                let mut l = if recuperado {
                    Lienzo::desde(doc, None, Guardado::new())
                } else {
                    Lienzo::desde(doc, Some(ruta.to_path_buf()), guardado)
                };
                if recuperado {
                    l.marcar_recuperado();
                    inkora_io::borrar_recuperacion(ruta);
                }
                self.auto.descartar();
                self.lienzo = l;
                self.auto
                    .reiniciar(if recuperado { 0 } else { self.lienzo.version });
                log::info!("Abierto {}", ruta.display());
                true
            }
            Err(e) => {
                self.error(t::E_ABRIR, &e);
                false
            }
        }
    }

    /// Guarda el documento. Devuelve `false` si se canceló o falló.
    fn guardar(&mut self, como: bool) -> bool {
        let ruta = match (&self.lienzo.ruta, como) {
            (Some(r), false) => r.clone(),
            _ => {
                let d = filtro_inkora(self.dialogo())
                    .set_file_name(format!("{}.inkora", self.lienzo.nombre()));
                let Some(mut r) = d.save_file() else {
                    return false;
                };
                if r.extension().is_none() {
                    r.set_extension("inkora");
                }
                r
            }
        };
        let inicio = Instant::now();
        let l = &mut self.lienzo;
        match l.guardado.guardar(&l.doc, &ruta) {
            Ok(()) => {
                log::info!(
                    "Guardado {} en {:.0} ms",
                    ruta.display(),
                    inicio.elapsed().as_secs_f64() * 1000.0
                );
                l.ruta = Some(ruta);
                l.marcar_guardado();
                let v = l.version;
                self.auto.descartar();
                self.auto.reiniciar(v);
                true
            }
            Err(e) => {
                self.error(t::E_GUARDAR, &e);
                false
            }
        }
    }

    fn exportar(&mut self, jpg: bool) {
        let (nombre, ext) = if jpg {
            (t::F_JPG, "jpg")
        } else {
            (t::F_PNG, "png")
        };
        let d = self
            .dialogo()
            .add_filter(nombre, &[ext])
            .set_file_name(format!("{}.{ext}", self.lienzo.nombre()));
        let Some(mut ruta) = d.save_file() else {
            return;
        };
        if ruta.extension().is_none() {
            ruta.set_extension(ext);
        }
        // La composición y la codificación van en segundo plano: el documento
        // se clona barato (solo punteros a tiles).
        let doc = self.lienzo.doc.clone();
        self.exportaciones.retain(|h| !h.is_finished());
        let tarea = std::thread::Builder::new()
            .name("exportar".into())
            .spawn(move || {
                let inicio = Instant::now();
                let r = if jpg {
                    inkora_io::exportar_jpg(&doc, &ruta)
                } else {
                    inkora_io::exportar_png(&doc, &ruta)
                };
                match r {
                    Ok(()) => log::info!(
                        "Exportado {} en {:.0} ms",
                        ruta.display(),
                        inicio.elapsed().as_secs_f64() * 1000.0
                    ),
                    Err(e) => {
                        log::error!("{}: {e:#}", t::E_EXPORTAR);
                        let _ = MessageDialog::new()
                            .set_level(MessageLevel::Error)
                            .set_title(t::E_EXPORTAR)
                            .set_description(format!("{e:#}"))
                            .show();
                    }
                }
            });
        match tarea {
            Ok(h) => self.exportaciones.push(h),
            Err(e) => self.error(t::E_EXPORTAR, &e.into()),
        }
    }

    fn importar(&mut self) {
        let d = self
            .dialogo()
            .add_filter(t::F_IMAGENES, &["png", "jpg", "jpeg"]);
        let Some(ruta) = d.pick_file() else {
            return;
        };
        match inkora_io::importar_imagen(&ruta) {
            Ok((_, _, grid)) => {
                let nombre = ruta
                    .file_stem()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_else(|| t::CAPA.to_string());
                self.lienzo.importar_capa(nombre, grid);
            }
            Err(e) => self.error(t::E_IMPORTAR, &e),
        }
    }

    /// Autoguardado; devuelve cuándo hay que volver a despertar para hacerlo.
    pub(crate) fn autoguardar(&mut self) -> Option<Instant> {
        self.auto.quizas(&self.lienzo)
    }

    /// Título de la ventana: nombre del documento y marca de cambios.
    pub(crate) fn titulo(&mut self) {
        let marca = if self.lienzo.modificado { " •" } else { "" };
        let titulo = format!("{}{marca} — {}", self.lienzo.nombre(), t::NOMBRE_APP);
        if titulo != self.titulo_actual {
            self.window.set_title(&titulo);
            self.titulo_actual = titulo;
        }
    }
}
