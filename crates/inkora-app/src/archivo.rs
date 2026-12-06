//! Abrir, guardar, exportar e importar; portapapeles; autoguardado y recuperación.
//!
//! Las acciones que abren un diálogo nativo se piden desde la interfaz y se
//! ejecutan al final del fotograma, fuera del código de egui.

use std::borrow::Cow;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use inkora_core::Reference;
use inkora_io::{Guardado, Recuperable};
use rfd::{FileDialog, MessageButtons, MessageDialog, MessageDialogResult, MessageLevel};

use crate::app::Activa;
use crate::lienzo::Lienzo;
use crate::{registro, textos as t};

/// Extensión de los documentos de Inkora (y la antigua, que se sigue abriendo).
pub const EXT: &str = "ink";
pub const EXT_ANTIGUA: &str = "inkora";
const IMAGENES: &[&str] = &["png", "jpg", "jpeg", "webp", "bmp", "gif", "tif", "tiff"];
const PINCELES: &[&str] = &["abr", "gbr", "gih", "pat", "kpp", "bundle", "sut"];

type ResultadoHilo = (Guardado, anyhow::Result<()>, u64);

pub(crate) struct Autoguardado {
    ruta: PathBuf,
    guardado: Option<Guardado>,
    hilo: Option<JoinHandle<ResultadoHilo>>,
    /// Versión del documento que está en la copia de seguridad.
    version: u64,
    ultimo: Instant,
    pub intervalo: Duration,
    pub activo: bool,
}

fn nombre_propio() -> String {
    format!("autoguardado-{}.{EXT}", std::process::id())
}

impl Autoguardado {
    pub(crate) fn new() -> Self {
        let carpeta = inkora_io::carpeta_recuperacion(&registro::carpeta_local());
        Self {
            ruta: carpeta.join(nombre_propio()),
            guardado: Some(Guardado::new()),
            hilo: None,
            version: 0,
            ultimo: Instant::now(),
            intervalo: Duration::from_secs(120),
            activo: true,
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
        if !self.activo || l.version == self.version || !l.modificado {
            return None;
        }
        let toca = self.ultimo + self.intervalo;
        if Instant::now() < toca || l.ocupado() || self.hilo.is_some() {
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
        Some(self.ultimo + self.intervalo)
    }

    /// Copia de seguridad inmediata tras un fallo, sin esperar al intervalo.
    pub(crate) fn de_emergencia(&mut self, l: &Lienzo) {
        if let Some(h) = self.hilo.take() {
            let _ = h.join();
        }
        if let Some(c) = self.ruta.parent() {
            let _ = std::fs::create_dir_all(c);
        }
        let doc = l.doc.clone();
        let ruta = self.ruta.clone();
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            Guardado::new().guardar(&doc, &ruta)
        }));
        match r {
            Ok(Ok(())) => {
                self.version = l.version;
                log::info!("Copia de emergencia en {}", self.ruta.display());
            }
            Ok(Err(e)) => log::error!("No se pudo hacer la copia de emergencia: {e:#}"),
            Err(_) => log::error!("La copia de emergencia también falló"),
        }
        self.guardado = Some(Guardado::new());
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
    let propio = nombre_propio();
    inkora_io::listar_recuperables(&registro::carpeta_local())
        .into_iter()
        .filter(|r| {
            let nombre = r
                .ruta
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            // Ni la propia ni la de otra ventana de Inkora que sigue abierta.
            nombre != propio && pid_de(&nombre).is_none_or(|pid| !crate::sistema::proceso_vivo(pid))
        })
        .collect()
}

/// PID del proceso que escribió `autoguardado-PID.ink`.
fn pid_de(nombre: &str) -> Option<u32> {
    nombre
        .strip_prefix("autoguardado-")?
        .split('.')
        .next()?
        .parse()
        .ok()
}

fn extension(r: &Path) -> String {
    r.extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default()
}

fn nombre_de(r: &Path) -> String {
    r.file_stem()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| t::CAPA.to_string())
}

impl Activa {
    pub(crate) fn dialogo_archivo(&self) -> FileDialog {
        let d = FileDialog::new().set_parent(&*self.window);
        let dir = self
            .lienzo
            .ruta
            .as_deref()
            .and_then(Path::parent)
            .map(Path::to_path_buf)
            .or_else(|| self.prefs.carpeta.clone())
            .or_else(|| {
                // La primera vez: Documentos\Inkora (donde la busca la página
                // de inicio).
                let c = crate::inicio_ui::carpeta_trabajos()?;
                std::fs::create_dir_all(&c).ok()?;
                Some(c)
            });
        match dir {
            Some(dir) => d.set_directory(dir),
            None => d,
        }
    }

    fn recordar_carpeta(&mut self, r: &Path) {
        if let Some(p) = r.parent() {
            self.prefs.carpeta = Some(p.to_path_buf());
        }
    }

    pub(crate) fn error(&self, titulo: &str, e: &anyhow::Error) {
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
    pub(crate) fn confirmar_cambios(&mut self) -> bool {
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

    pub(crate) fn accion_abrir(&mut self) {
        let d = self
            .dialogo_archivo()
            .add_filter(t::F_INKORA, &[EXT, EXT_ANTIGUA])
            .add_filter(t::F_IMAGENES, IMAGENES);
        if let Some(ruta) = d.pick_file() {
            self.abrir_ruta(&ruta);
        }
    }

    /// Abre lo que sea que llegue: un documento, una imagen (como documento
    /// nuevo) o un archivo de pinceles. Se usa al abrir desde el explorador.
    pub(crate) fn abrir_ruta(&mut self, ruta: &Path) {
        let ext = extension(ruta);
        if ext == EXT || ext == EXT_ANTIGUA {
            if self.confirmar_cambios() {
                self.abrir(ruta, false);
            }
        } else if PINCELES.contains(&ext.as_str()) {
            self.instalar_pinceles(&[ruta.to_path_buf()]);
        } else if IMAGENES.contains(&ext.as_str()) {
            if self.confirmar_cambios() {
                self.abrir_imagen(ruta);
            }
        } else {
            self.error(
                t::E_ABRIR,
                &anyhow::anyhow!("{}: {}", t::E_FORMATO, ruta.display()),
            );
        }
    }

    /// Un archivo soltado sobre la ventana: los documentos se abren, las
    /// imágenes se añaden como capa (con Alt, como referencia) y los pinceles se instalan.
    pub(crate) fn soltar_archivo(&mut self, ruta: &Path) {
        let ext = extension(ruta);
        if crate::texto_ui::es_fuente(ruta) {
            self.instalar_fuentes(&[ruta.to_path_buf()]);
        } else if IMAGENES.contains(&ext.as_str()) {
            if self.mods.alt_key() {
                self.referencia_desde(ruta);
            } else {
                self.capa_desde(ruta);
            }
        } else {
            self.abrir_ruta(ruta);
        }
    }

    /// Abre un `.ink`. Un archivo recuperado se abre como documento sin guardar.
    pub(crate) fn abrir(&mut self, ruta: &Path, recuperado: bool) {
        match inkora_io::abrir(ruta) {
            Ok((doc, guardado)) => {
                let mut l = if recuperado {
                    Lienzo::desde(doc, None, Guardado::new())
                } else {
                    Lienzo::desde(doc, Some(ruta.to_path_buf()), guardado)
                };
                if recuperado {
                    l.modificado = true;
                    l.version = 1;
                    inkora_io::borrar_recuperacion(ruta);
                }
                self.poner_lienzo(l);
                self.auto
                    .reiniciar(if recuperado { 0 } else { self.lienzo.version });
                if !recuperado {
                    self.prefs.reciente(ruta);
                    self.recordar_carpeta(ruta);
                }
                if !self.lienzo.doc.references.is_empty() {
                    self.ver_referencias = true;
                }
                log::info!("Abierto {}", ruta.display());
            }
            Err(e) => self.error(t::E_ABRIR, &e),
        }
    }

    /// Una imagen suelta se abre como documento nuevo de su tamaño.
    fn abrir_imagen(&mut self, ruta: &Path) {
        match inkora_io::importar_imagen(ruta) {
            Ok((w, h, grid)) => {
                let mut l = Lienzo::nuevo(w, h, inkora_core::Color::WHITE, 72.0);
                if let Some(c) = l.doc.layers.first_mut() {
                    c.name = nombre_de(ruta);
                    c.set_grid(grid);
                }
                let mut nuevo = Lienzo::desde(l.doc, None, Guardado::new());
                // El título (y el nombre que propone «Guardar») es el de la imagen.
                nuevo.titulo = nombre_de(ruta);
                self.poner_lienzo(nuevo);
                self.recordar_carpeta(ruta);
                log::info!("Imagen abierta como documento: {}", ruta.display());
            }
            Err(e) => self.error(t::E_ABRIR, &e),
        }
    }

    /// Sustituye el documento abierto.
    pub(crate) fn poner_lienzo(&mut self, l: Lienzo) {
        if self.pagina_inicio.abierta {
            self.cerrar_inicio();
        }
        self.lienzo = l;
        self.aplicar_historial();
        self.gesto = None;
        self.poligono.clear();
        self.props_pendientes = None;
        self.renombrando = None;
        self.cache = Default::default();
        self.auto.descartar();
        self.auto.reiniciar(self.lienzo.version);
    }

    /// Guarda el documento. Devuelve `false` si se canceló o falló.
    pub(crate) fn guardar(&mut self, como: bool) -> bool {
        self.lienzo.asentar();
        let actual = self
            .lienzo
            .ruta
            .clone()
            .filter(|r| extension(r) == EXT || extension(r) == EXT_ANTIGUA);
        let ruta = match (actual, como) {
            (Some(r), false) => r,
            _ => {
                let d = self
                    .dialogo_archivo()
                    .add_filter(t::F_INKORA, &[EXT])
                    .set_file_name(format!("{}.{EXT}", self.lienzo.nombre()));
                let Some(mut r) = d.save_file() else {
                    return false;
                };
                if extension(&r) != EXT {
                    r.set_extension(EXT);
                }
                r
            }
        };
        let inicio = Instant::now();
        let l = &mut self.lienzo;
        // Al guardar con otro nombre hay que escribir el archivo entero.
        if l.ruta.as_deref() != Some(ruta.as_path()) {
            l.guardado.olvidar();
        }
        match l.guardado.guardar(&l.doc, &ruta) {
            Ok(()) => {
                log::info!(
                    "Guardado {} en {:.0} ms",
                    ruta.display(),
                    inicio.elapsed().as_secs_f64() * 1000.0
                );
                l.ruta = Some(ruta.clone());
                l.modificado = false;
                l.avisar(t::AV_GUARDADO);
                let v = l.version;
                self.auto.descartar();
                self.auto.reiniciar(v);
                self.prefs.reciente(&ruta);
                self.recordar_carpeta(&ruta);
                true
            }
            Err(e) => {
                self.error(t::E_GUARDAR, &e);
                false
            }
        }
    }

    pub(crate) fn exportar(&mut self, jpg: bool) {
        self.lienzo.asentar();
        let (nombre, ext) = if jpg {
            (t::F_JPG, "jpg")
        } else {
            (t::F_PNG, "png")
        };
        let d = self
            .dialogo_archivo()
            .add_filter(nombre, &[ext])
            .set_file_name(format!("{}.{ext}", self.lienzo.nombre()));
        let Some(mut ruta) = d.save_file() else {
            return;
        };
        if ruta.extension().is_none() {
            ruta.set_extension(ext);
        }
        self.recordar_carpeta(&ruta);
        // La composición y la codificación van en segundo plano: el documento
        // se clona barato (solo punteros a tiles).
        let doc = self.lienzo.doc.clone();
        let _ = std::thread::Builder::new()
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
        self.lienzo.avisar(t::AV_EXPORTANDO);
    }

    pub(crate) fn importar_capa(&mut self) {
        let d = self.dialogo_archivo().add_filter(t::F_IMAGENES, IMAGENES);
        if let Some(rutas) = d.pick_files() {
            for r in rutas {
                self.capa_desde(&r);
            }
        }
    }

    fn capa_desde(&mut self, ruta: &Path) {
        match inkora_io::leer_rgba(ruta) {
            Ok((w, h, rgba)) => {
                let c = self.centro_pegado(w, h);
                self.lienzo.pegar(w, h, &rgba, c, nombre_de(ruta));
                self.recordar_carpeta(ruta);
            }
            Err(e) => self.error(t::E_IMPORTAR, &e),
        }
    }

    pub(crate) fn importar_referencia(&mut self) {
        let d = self.dialogo_archivo().add_filter(t::F_IMAGENES, IMAGENES);
        if let Some(rutas) = d.pick_files() {
            for r in rutas {
                self.referencia_desde(&r);
            }
        }
    }

    fn referencia_desde(&mut self, ruta: &Path) {
        match inkora_io::leer_rgba(ruta) {
            Ok((w, h, rgba)) => {
                self.lienzo.anadir_referencia(Reference {
                    name: nombre_de(ruta),
                    width: w,
                    height: h,
                    rgba: Arc::new(rgba),
                });
                self.ver_referencias = true;
                self.recordar_carpeta(ruta);
            }
            Err(e) => self.error(t::E_IMPORTAR, &e),
        }
    }

    pub(crate) fn importar_fuente(&mut self) {
        let d = self
            .dialogo_archivo()
            .add_filter(t::F_FUENTES, &["ttf", "otf", "ttc", "otc"])
            .add_filter(t::F_TODOS, &["*"]);
        if let Some(rutas) = d.pick_files() {
            self.instalar_fuentes(&rutas);
        }
    }

    pub(crate) fn importar_pinceles(&mut self) {
        let mut exts: Vec<&str> = PINCELES.to_vec();
        exts.extend_from_slice(&["png", "jpg", "jpeg", "webp"]);
        let d = self
            .dialogo_archivo()
            .add_filter(t::F_PINCELES, &exts)
            .add_filter(t::F_TODOS, &["*"]);
        if let Some(rutas) = d.pick_files() {
            self.instalar_pinceles(&rutas);
        }
    }

    /// Importa archivos de pinceles (ABR, GBR, GIH, PAT, KPP, bundle, SUT o
    /// imágenes como puntas) y los guarda en la carpeta del usuario.
    fn instalar_pinceles(&mut self, rutas: &[PathBuf]) {
        let dir = inkora_io::pinceles::carpeta_usuario();
        let mut nuevos = Vec::new();
        let mut errores = Vec::new();
        for r in rutas {
            let res = inkora_io::pinceles::importar(r).and_then(|p| {
                inkora_io::pinceles::instalar(
                    &mut self.herramientas.biblioteca,
                    &dir,
                    p,
                    t::CAT_IMPORTADOS,
                )
            });
            match res {
                Ok(i) => nuevos.extend(i.pinceles),
                Err(e) => errores.push(format!("{}: {e:#}", r.display())),
            }
        }
        if let Some(id) = nuevos.first() {
            self.categoria = t::CAT_IMPORTADOS.to_string();
            self.herramientas.elegir_pincel(id);
            self.cache.pinceles.clear();
            self.lienzo
                .avisar(format!("{}: {}", t::AV_PINCELES_IMPORTADOS, nuevos.len()));
        }
        if !errores.is_empty() {
            self.error(t::E_PINCELES, &anyhow::anyhow!(errores.join("\n")));
        }
    }

    // ----- Portapapeles ------------------------------------------------------

    /// Copia al portapapeles del sistema (y a uno interno por si falla).
    pub(crate) fn copiar_portapapeles(&mut self, combinado: bool) -> bool {
        self.lienzo.asentar();
        let Some((w, h, rgba)) = self.lienzo.copiar(combinado) else {
            self.lienzo.avisar(t::AV_NADA_QUE_COPIAR);
            return false;
        };
        let sistema = arboard::Clipboard::new().and_then(|mut c| {
            c.set_image(arboard::ImageData {
                width: w as usize,
                height: h as usize,
                bytes: Cow::Borrowed(&rgba),
            })
        });
        if let Err(e) = sistema {
            log::warn!("Portapapeles del sistema no disponible: {e}");
        }
        self.portapapeles = Some((w, h, rgba));
        self.lienzo.avisar(t::AV_COPIADO);
        true
    }

    /// Imagen del portapapeles del sistema. Acepta, por orden: una imagen
    /// (capturas, navegadores, otros programas), archivos de imagen copiados
    /// en el Explorador, una ruta a una imagen copiada como texto y el HTML
    /// de un navegador que apunta a un archivo local. Si el sistema no
    /// responde, se usa la copia interna.
    fn leer_portapapeles(&self) -> Option<(u32, u32, Vec<u8>)> {
        // Otro programa puede tener el portapapeles abierto un instante.
        let mut sistema = None;
        for intento in 0..5 {
            match arboard::Clipboard::new() {
                Ok(c) => {
                    sistema = Some(c);
                    break;
                }
                Err(e) => {
                    log::warn!("Portapapeles ocupado ({intento}): {e}");
                    std::thread::sleep(std::time::Duration::from_millis(30));
                }
            }
        }
        let Some(mut c) = sistema else {
            return self.portapapeles.clone();
        };
        match c.get_image() {
            Ok(img) if img.width > 0 && img.height > 0 => {
                return Some((img.width as u32, img.height as u32, img.bytes.into_owned()));
            }
            Ok(_) | Err(arboard::Error::ContentNotAvailable) => {}
            Err(e) => log::warn!("No se pudo leer la imagen del portapapeles: {e}"),
        }
        let mut rutas: Vec<PathBuf> = c.get().file_list().unwrap_or_default();
        if let Ok(texto) = c.get_text() {
            rutas.extend(rutas_en_texto(&texto));
        }
        if let Ok(html) = c.get().html() {
            rutas.extend(rutas_en_html(&html));
        }
        for r in rutas {
            if IMAGENES.contains(&extension(&r).as_str()) && r.is_file() {
                match inkora_io::leer_rgba(&r) {
                    Ok(img) => return Some(img),
                    Err(e) => log::warn!("No se pudo leer {}: {e:#}", r.display()),
                }
            }
        }
        None
    }

    /// Dónde se pega: el centro de la selección o el de la vista.
    fn centro_pegado(&self, w: u32, h: u32) -> (f64, f64) {
        if let Some(s) = &self.lienzo.doc.selection {
            let b = s.bounds();
            if !b.is_empty() {
                return ((b.x0 + b.x1) as f64 / 2.0, (b.y0 + b.y1) as f64 / 2.0);
            }
        }
        let (dw, dh) = self.lienzo.tam_f();
        let c = self.centro_doc();
        // Que no quede fuera del lienzo si la vista mira a otra parte.
        let x = c.0.clamp(0.0, dw);
        let y = c.1.clamp(0.0, dh);
        if (w as f64) >= dw && (h as f64) >= dh {
            return (dw / 2.0, dh / 2.0);
        }
        (x, y)
    }

    pub(crate) fn pegar_portapapeles(&mut self, referencia: bool) {
        let Some((w, h, rgba)) = self.leer_portapapeles() else {
            self.lienzo.avisar(t::AV_PORTAPAPELES_VACIO);
            return;
        };
        if referencia {
            let n = self.lienzo.doc.references.len() + 1;
            self.lienzo.anadir_referencia(Reference {
                name: format!("{} {n}", t::REFERENCIA),
                width: w,
                height: h,
                rgba: Arc::new(rgba),
            });
            self.ver_referencias = true;
        } else {
            let c = self.centro_pegado(w, h);
            self.lienzo.pegar(w, h, &rgba, c, t::PEGADO.to_string());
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

/// Rutas de archivo en un texto copiado (una por línea, con o sin comillas,
/// o como `file:///`).
fn rutas_en_texto(texto: &str) -> Vec<PathBuf> {
    texto
        .lines()
        .map(|l| l.trim().trim_matches('"').trim())
        .filter(|l| !l.is_empty() && l.len() < 1024)
        .map(|l| desde_url_archivo(l).unwrap_or_else(|| PathBuf::from(l)))
        .collect()
}

/// `file:///C:/carpeta/a%20b.png` → `C:/carpeta/a b.png`.
fn desde_url_archivo(s: &str) -> Option<PathBuf> {
    let resto = s.strip_prefix("file://")?;
    let resto = if resto.len() > 2 && resto.as_bytes()[2] == b':' {
        &resto[1..] // /C:/… en Windows
    } else {
        resto
    };
    let mut bytes = Vec::with_capacity(resto.len());
    let b = resto.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%'
            && i + 2 < b.len()
            && let Ok(v) = u8::from_str_radix(&resto[i + 1..i + 3], 16)
        {
            bytes.push(v);
            i += 3;
            continue;
        }
        bytes.push(b[i]);
        i += 1;
    }
    Some(PathBuf::from(String::from_utf8_lossy(&bytes).into_owned()))
}

/// Archivos locales a los que apuntan las imágenes de un HTML copiado.
fn rutas_en_html(html: &str) -> Vec<PathBuf> {
    let mut v = Vec::new();
    let mut resto = html;
    while let Some(i) = resto.find("src=") {
        resto = &resto[i + 4..];
        let comilla = resto.chars().next().unwrap_or(' ');
        if comilla != '"' && comilla != '\'' {
            continue;
        }
        let Some(fin) = resto[1..].find(comilla) else {
            break;
        };
        if let Some(r) = desde_url_archivo(&resto[1..1 + fin]) {
            v.push(r);
        }
        resto = &resto[1 + fin..];
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rutas_del_portapapeles() {
        assert_eq!(
            rutas_en_texto("\"C:\\Dibujos\\gato.png\"\r\n"),
            vec![PathBuf::from("C:\\Dibujos\\gato.png")]
        );
        assert_eq!(
            desde_url_archivo("file:///C:/Mis%20dibujos/gato.png"),
            Some(PathBuf::from("C:/Mis dibujos/gato.png"))
        );
        assert_eq!(
            desde_url_archivo("file:///home/ana/a.png"),
            Some(PathBuf::from("/home/ana/a.png"))
        );
        assert_eq!(
            rutas_en_html("<img alt=x src=\"file:///C:/a%20b.jpg\"><img src='https://x/y.png'>"),
            vec![PathBuf::from("C:/a b.jpg")]
        );
    }

    #[test]
    fn pid_del_autoguardado() {
        assert_eq!(pid_de("autoguardado-1234.ink"), Some(1234));
        assert_eq!(pid_de("autoguardado-77.inkora"), Some(77));
        assert_eq!(pid_de("otra-cosa.ink"), None);
        assert!(crate::sistema::proceso_vivo(std::process::id()));
    }
}
