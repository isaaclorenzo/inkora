//! Actualizaciones sin reinstalar a mano.
//!
//! Inkora consulta la última versión publicada (GitHub Releases o un JSON
//! propio), descarga su instalador y lo ejecuta en modo silencioso sobre la
//! instalación actual: los ajustes, pinceles y fuentes propias no se tocan.
//! Al terminar, Inkora vuelve a abrirse sola. También se puede actualizar
//! con un instalador ya descargado («Actualizar desde un archivo…»).

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc;

use anyhow::{Context, Result, bail};
use egui::RichText;

use crate::app::Activa;
use crate::iconos as ic;
use crate::tema;

/// Dónde se publica cada versión. Con el repositorio privado, GitHub no
/// responde sin credenciales: se puede cambiar la dirección en las
/// preferencias (por ejemplo, a un JSON propio) o actualizar desde archivo.
pub const FUENTE_POR_DEFECTO: &str =
    "https://api.github.com/repos/isaaclorenzo/inkora/releases/latest";

/// Una versión como (mayor, menor, parche).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version(pub u32, pub u32, pub u32);

impl Version {
    pub fn actual() -> Self {
        Self::leer(env!("CARGO_PKG_VERSION")).unwrap_or(Version(0, 0, 0))
    }

    /// Lee «1.2.3», «v1.2» o «Inkora 1.2.3-beta» (lo de detrás se ignora).
    pub fn leer(s: &str) -> Option<Self> {
        let s = s.trim();
        let i = s.find(|c: char| c.is_ascii_digit())?;
        let mut partes = s[i..]
            .split(|c: char| !c.is_ascii_digit() && c != '.')
            .next()?
            .split('.')
            .map(|p| p.parse::<u32>().ok());
        let a = partes.next()??;
        let b = partes.next().flatten().unwrap_or(0);
        let c = partes.next().flatten().unwrap_or(0);
        Some(Version(a, b, c))
    }
}

impl std::fmt::Display for Version {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}.{}.{}", self.0, self.1, self.2)
    }
}

/// Una versión publicada.
#[derive(Clone, Debug, PartialEq)]
pub struct Publicada {
    pub version: Version,
    /// Qué trae de nuevo (texto libre).
    pub notas: String,
    /// Dirección del instalador.
    pub url: String,
    portable: bool,
    hash: String,
}

/// Interpreta la respuesta: la de GitHub Releases (`tag_name`, `body`,
/// `assets`) o un JSON propio (`version`, `notas`, `url`).
fn interpretar(v: &serde_json::Value, portable: bool) -> Result<Publicada> {
    if let Some(tag) = v["tag_name"].as_str() {
        let version = Version::leer(tag).context("la etiqueta no tiene número de versión")?;
        if tag != format!("v{version}")
            || v["draft"].as_bool().unwrap_or(false)
            || v["prerelease"].as_bool().unwrap_or(false)
        {
            bail!("la publicación no es estable");
        }
        let nombre = if portable {
            "inkora.exe".to_owned()
        } else {
            format!("Inkora-{version}-instalador.exe")
        };
        let asset = v["assets"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|a| a["name"] == nombre)
            .context("falta la edición de Inkora correspondiente a tu instalación")?;
        let url = asset["browser_download_url"]
            .as_str()
            .filter(|u| u.starts_with("https://"))
            .context("dirección de descarga no válida")?
            .to_owned();
        let hash = asset["digest"]
            .as_str()
            .and_then(|s| s.strip_prefix("sha256:"))
            .filter(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit()))
            .context("falta la suma SHA-256 de GitHub")?
            .to_owned();
        return Ok(Publicada {
            version,
            notas: v["body"].as_str().unwrap_or("").trim().to_string(),
            url,
            portable,
            hash,
        });
    }
    let version = v["version"]
        .as_str()
        .and_then(Version::leer)
        .context("falta «version»")?;
    let url = v["url"].as_str().context("falta «url»")?.to_string();
    Ok(Publicada {
        version,
        notas: v["notas"].as_str().unwrap_or("").trim().to_string(),
        url,
        portable: false,
        hash: String::new(),
    })
}

fn agente(segundos: u64) -> ureq::Agent {
    use ureq::tls::{RootCerts, TlsConfig};
    ureq::Agent::config_builder()
        .tls_config(
            TlsConfig::builder()
                .root_certs(RootCerts::PlatformVerifier)
                .build(),
        )
        .timeout_global(Some(std::time::Duration::from_secs(segundos)))
        .user_agent(concat!("Inkora/", env!("CARGO_PKG_VERSION")))
        .build()
        .new_agent()
}

/// Pregunta por la última versión publicada.
pub fn consultar(fuente: &str) -> Result<Publicada> {
    if !fuente.starts_with("https://") {
        bail!("la fuente de actualizaciones debe usar HTTPS");
    }
    let mut r = agente(20)
        .get(fuente)
        .header("Accept", "application/vnd.github+json")
        .call()
        .map_err(|e| match e {
            ureq::Error::StatusCode(404) => anyhow::anyhow!(
                "no hay versiones publicadas a la vista (si el repositorio es privado, \
                 GitHub no las enseña sin permiso)"
            ),
            otro => anyhow::anyhow!("no se pudo conectar: {otro}"),
        })?;
    let datos = r.body_mut().with_config().limit(4 << 20).read_to_vec()?;
    let v: serde_json::Value = serde_json::from_slice(&datos).context("la respuesta no es JSON")?;
    let portable = fuente == FUENTE_POR_DEFECTO
        && !std::env::current_exe()?
            .with_file_name("desinstalar.exe")
            .is_file();
    let p = interpretar(&v, portable)?;
    if fuente == FUENTE_POR_DEFECTO
        && !p.url.starts_with(&format!(
            "https://github.com/isaaclorenzo/inkora/releases/download/v{}/",
            p.version
        ))
    {
        bail!("la descarga no corresponde a Inkora");
    }
    Ok(p)
}

/// Descarga el instalador a la carpeta temporal, contando el progreso en
/// milésimas.
pub fn descargar(p: &Publicada, progreso: &AtomicU32) -> Result<PathBuf> {
    use std::io::{Read, Write};
    if !p.url.starts_with("https://") {
        bail!("la descarga debe usar HTTPS");
    }
    let mut r = agente(1800)
        .get(&p.url)
        .call()
        .context("no se pudo descargar el instalador")?;
    let total = r
        .headers()
        .get("content-length")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse::<u64>().ok())
        .unwrap_or(0);
    let dir = std::env::temp_dir().join(format!(
        "inkora-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)?
            .as_nanos()
    ));
    std::fs::create_dir(&dir)?;
    let destino = dir.join(format!("Inkora-{}-instalador.exe", p.version));
    let parcial = destino.with_extension("descargando");
    let mut f = std::fs::File::create(&parcial)?;
    let mut lector = r.body_mut().with_config().limit(1 << 30).reader();
    let mut buf = vec![0u8; 1 << 16];
    let mut hecho = 0u64;
    loop {
        let n = lector.read(&mut buf)?;
        if n == 0 {
            break;
        }
        f.write_all(&buf[..n])?;
        hecho += n as u64;
        if let Some(milesimas) = (hecho * 1000).checked_div(total) {
            progreso.store(milesimas.min(1000) as u32, Ordering::Relaxed);
        }
    }
    f.sync_all()?;
    drop(f);
    comprobar_instalador(&parcial)?;
    std::fs::rename(&parcial, &destino)?;
    progreso.store(1000, Ordering::Relaxed);
    Ok(destino)
}

/// Comprueba que el archivo parece un instalador de Inkora (un .exe de
/// Windows con el nombre de Inkora dentro).
pub fn comprobar_instalador(ruta: &Path) -> Result<()> {
    let datos = std::fs::read(ruta).context("no se pudo leer el instalador")?;
    if datos.len() < 64 * 1024 || &datos[..2] != b"MZ" {
        bail!("el archivo no es un programa de Windows");
    }
    // El nombre del producto va en los datos de versión (UTF-16).
    let nombre: Vec<u8> = "Inkora"
        .encode_utf16()
        .flat_map(|c| c.to_le_bytes())
        .collect();
    if !datos.windows(nombre.len()).any(|w| w == nombre.as_slice()) {
        bail!("el archivo no es un instalador de Inkora");
    }
    Ok(())
}

pub(crate) enum Archivo {
    Portable(crate::portable::Descarga),
    Instalador(PathBuf),
}

// ───────────────────────────── Interfaz ─────────────────────────────

pub(crate) enum Estado {
    Nada,
    Buscando,
    AlDia,
    Disponible(Publicada),
    Descargando(Publicada, Arc<AtomicU32>),
    Lista(Publicada, Archivo),
    Error(String),
}

enum Mensaje {
    Consulta(Result<Publicada>),
    Descarga(Publicada, Result<Archivo>),
}

pub(crate) struct Actualizador {
    pub abierto: bool,
    pub estado: Estado,
    /// La comprobación la pidió el usuario (si no, solo se avisa si hay algo).
    pedida: bool,
    enviar: mpsc::Sender<Mensaje>,
    recibir: mpsc::Receiver<Mensaje>,
}

impl Default for Actualizador {
    fn default() -> Self {
        let (enviar, recibir) = mpsc::channel();
        Self {
            abierto: false,
            estado: Estado::Nada,
            pedida: false,
            enviar,
            recibir,
        }
    }
}

impl Actualizador {
    pub fn buscar(&mut self, fuente: String, pedida: bool) {
        if matches!(self.estado, Estado::Buscando | Estado::Descargando(..)) {
            return;
        }
        self.pedida = pedida;
        if pedida {
            self.abierto = true;
        }
        self.estado = Estado::Buscando;
        let tx = self.enviar.clone();
        std::thread::spawn(move || {
            let _ = tx.send(Mensaje::Consulta(consultar(&fuente)));
        });
    }

    fn descargar(&mut self, p: Publicada) {
        let progreso = Arc::new(AtomicU32::new(0));
        self.estado = Estado::Descargando(p.clone(), progreso.clone());
        let tx = self.enviar.clone();
        std::thread::spawn(move || {
            let r = if p.portable {
                crate::portable::descargar(&p.version.to_string()).map(Archivo::Portable)
            } else {
                descargar(&p, &progreso).map(Archivo::Instalador)
            };
            let _ = tx.send(Mensaje::Descarga(p, r));
        });
    }

    /// Recoge lo que terminó en segundo plano. Devuelve si hay una versión
    /// nueva que avisar.
    fn recoger(&mut self) -> bool {
        let mut nueva = false;
        while let Ok(m) = self.recibir.try_recv() {
            match m {
                Mensaje::Consulta(Ok(p)) if p.version > Version::actual() => {
                    log::info!("hay una versión nueva: {}", p.version);
                    self.estado = Estado::Disponible(p);
                    nueva = true;
                }
                Mensaje::Consulta(Ok(_)) => self.estado = Estado::AlDia,
                Mensaje::Consulta(Err(e)) => {
                    log::info!("no se pudo buscar actualizaciones: {e:#}");
                    self.estado = if self.pedida {
                        Estado::Error(format!("{e:#}"))
                    } else {
                        Estado::Nada
                    };
                }
                Mensaje::Descarga(p, Ok(ruta)) => self.estado = Estado::Lista(p, ruta),
                Mensaje::Descarga(_, Err(e)) => self.estado = Estado::Error(format!("{e:#}")),
            }
        }
        nueva
    }

    pub fn hay_novedad(&self) -> bool {
        matches!(
            self.estado,
            Estado::Disponible(_) | Estado::Descargando(..) | Estado::Lista(..)
        )
    }
}

impl Activa {
    /// Comprobación automática al arrancar (como mucho una vez al día).
    pub(crate) fn buscar_actualizaciones_al_arrancar(&mut self) {
        if !self.prefs.buscar_actualizaciones || std::env::var_os("INKORA_AUTOPRUEBA").is_some() {
            return;
        }
        let ahora = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        if ahora.saturating_sub(self.prefs.ultima_busqueda) < 20 * 3600 {
            return;
        }
        self.prefs.ultima_busqueda = ahora;
        let fuente = self.fuente_actualizaciones();
        self.actualizador.buscar(fuente, false);
    }

    pub(crate) fn fuente_actualizaciones(&self) -> String {
        let f = self.prefs.fuente_actualizaciones.trim();
        if f.is_empty() {
            FUENTE_POR_DEFECTO.to_string()
        } else {
            f.to_string()
        }
    }

    pub(crate) fn actualizar_desde_archivo(&mut self) {
        let Some(ruta) = rfd::FileDialog::new()
            .set_title("Elige el instalador de la versión nueva")
            .add_filter("Instalador de Inkora", &["exe"])
            .pick_file()
        else {
            return;
        };
        self.actualizador.abierto = true;
        match comprobar_instalador(&ruta) {
            Ok(()) => {
                let version = ruta
                    .file_name()
                    .and_then(|n| Version::leer(&n.to_string_lossy()))
                    .unwrap_or(Version::actual());
                let p = Publicada {
                    version,
                    notas: String::new(),
                    url: String::new(),
                    portable: false,
                    hash: String::new(),
                };
                self.actualizador.estado = Estado::Lista(p, Archivo::Instalador(ruta));
            }
            Err(e) => self.actualizador.estado = Estado::Error(format!("{e:#}")),
        }
    }

    fn instalar_ahora(&mut self) {
        // Antes de cerrar, lo que no esté guardado.
        if !self.confirmar_cambios() {
            return;
        }
        let Estado::Lista(p, archivo) = &mut self.actualizador.estado else {
            return;
        };
        let resultado = match archivo {
            Archivo::Portable(d) => crate::portable::instalar(d),
            Archivo::Instalador(ruta) => crate::portable::instalar_paquete(ruta, &p.hash),
        };
        match resultado {
            Ok(()) => self.salir = true,
            Err(e) => self.actualizador.estado = Estado::Error(format!("{e:#}")),
        }
    }

    /// Ventana de actualizaciones (y el aviso cuando hay una versión nueva).
    pub(crate) fn ventana_actualizar(&mut self, ctx: &egui::Context) {
        if self.actualizador.recoger() {
            self.actualizador.abierto = true;
        }
        if matches!(
            self.actualizador.estado,
            Estado::Buscando | Estado::Descargando(..)
        ) {
            ctx.request_repaint_after(std::time::Duration::from_millis(150));
        }
        if !self.actualizador.abierto {
            return;
        }
        let mut abierto = true;
        let mut accion: Option<Accion> = None;
        egui::Window::new(format!("{}  Actualizaciones", ic::ROCKET_LAUNCH))
            .open(&mut abierto)
            .collapsible(false)
            .resizable(false)
            .default_width(420.0)
            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .show(ctx, |ui| {
                ui.set_min_width(400.0);
                let actual = Version::actual();
                ui.label(
                    RichText::new(format!("Tienes Inkora {actual}"))
                        .color(tema::tenue(ui)),
                );
                ui.add_space(6.0);
                match &self.actualizador.estado {
                    Estado::Nada => {
                        ui.label("Busca si hay una versión nueva. Tus ajustes, pinceles y fuentes se conservan.");
                    }
                    Estado::Buscando => {
                        ui.horizontal(|ui| {
                            ui.spinner();
                            ui.label("Buscando una versión nueva…");
                        });
                    }
                    Estado::AlDia => {
                        ui.label(
                            RichText::new(format!("{}  Ya tienes la última versión.", ic::SEAL_CHECK))
                                .strong(),
                        );
                    }
                    Estado::Disponible(p) => {
                        ui.label(
                            RichText::new(format!("{}  ¡Inkora {} está lista!", ic::CONFETTI, p.version))
                                .size(18.0)
                                .strong()
                                .color(tema::ACENTO),
                        );
                        notas(ui, &p.notas);
                        ui.add_space(6.0);
                        if ui
                            .button(format!("{}  Descargar e instalar", ic::CLOUD_ARROW_DOWN))
                            .clicked()
                        {
                            accion = Some(Accion::Descargar(p.clone()));
                        }
                    }
                    Estado::Descargando(p, progreso) => {
                        let f = progreso.load(Ordering::Relaxed) as f32 / 1000.0;
                        ui.label(format!("Descargando Inkora {}…", p.version));
                        if p.portable { ui.spinner(); ui.label("Verificando la descarga de GitHub…"); }
                        else { ui.add(egui::ProgressBar::new(f).show_percentage().animate(true)); }
                    }
                    Estado::Lista(p, _) => {
                        ui.label(
                            RichText::new(format!("{}  Inkora {} descargada", ic::SEAL_CHECK, p.version))
                                .strong(),
                        );
                        notas(ui, &p.notas);
                        ui.label(
                            "Inkora se cerrará un momento, se actualizará sola y volverá a abrirse. \
                             Windows puede pedirte permiso para instalarla.",
                        );
                        ui.add_space(6.0);
                        if ui
                            .button(format!("{}  Actualizar y reiniciar", ic::ROCKET_LAUNCH))
                            .clicked()
                        {
                            accion = Some(Accion::Instalar);
                        }
                    }
                    Estado::Error(e) => {
                        ui.label(RichText::new(format!("{}  {e}", ic::WARNING)).color(tema::tenue(ui)));
                    }
                }
                ui.add_space(8.0);
                ui.separator();
                ui.horizontal(|ui| {
                    let ocupado = matches!(
                        self.actualizador.estado,
                        Estado::Buscando | Estado::Descargando(..)
                    );
                    if ui
                        .add_enabled(!ocupado, egui::Button::new(format!("{}  Buscar otra vez", ic::ARROWS_CLOCKWISE)))
                        .clicked()
                    {
                        accion = Some(Accion::Buscar);
                    }
                    if ui
                        .add_enabled(!ocupado, egui::Button::new(format!("{}  Desde un archivo…", ic::FOLDER_OPEN)))
                        .on_hover_text("Usa un instalador de Inkora que ya hayas descargado")
                        .clicked()
                    {
                        accion = Some(Accion::Archivo);
                    }
                });
                ui.checkbox(
                    &mut self.prefs.buscar_actualizaciones,
                    "Buscar versiones nuevas al abrir Inkora",
                );
            });
        if !abierto {
            self.actualizador.abierto = false;
        }
        match accion {
            Some(Accion::Buscar) => {
                let f = self.fuente_actualizaciones();
                self.actualizador.buscar(f, true);
            }
            Some(Accion::Archivo) => self.actualizar_desde_archivo(),
            Some(Accion::Descargar(p)) => self.actualizador.descargar(p),
            Some(Accion::Instalar) => self.instalar_ahora(),
            None => {}
        }
    }
}

enum Accion {
    Buscar,
    Archivo,
    Descargar(Publicada),
    Instalar,
}

fn notas(ui: &mut egui::Ui, notas: &str) {
    if notas.is_empty() {
        return;
    }
    ui.add_space(4.0);
    egui::ScrollArea::vertical()
        .max_height(180.0)
        .show(ui, |ui| {
            ui.label(RichText::new(notas).small());
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versiones() {
        assert_eq!(Version::leer("v1.2.3"), Some(Version(1, 2, 3)));
        assert_eq!(Version::leer("0.2"), Some(Version(0, 2, 0)));
        assert_eq!(
            Version::leer("Inkora-0.3.1-instalador.exe"),
            Some(Version(0, 3, 1))
        );
        assert_eq!(Version::leer("1.0.0-beta"), Some(Version(1, 0, 0)));
        assert_eq!(Version::leer("sin número"), None);
        assert!(Version(0, 10, 0) > Version(0, 9, 9));
        assert!(Version(1, 0, 0) > Version(0, 99, 99));
    }

    #[test]
    fn respuesta_de_github_y_propia() {
        let gh = serde_json::json!({
            "tag_name": "v0.3.0",
            "body": "Globos nuevos",
            "assets": [
                {"name": "notas.txt", "browser_download_url": "https://x/notas.txt"},
                {"name": "Inkora-0.3.0-instalador.exe", "browser_download_url": "https://x/i.exe","digest":format!("sha256:{}","a".repeat(64))},
                {"name": "inkora.exe", "browser_download_url": "https://x/inkora.exe","digest":format!("sha256:{}","b".repeat(64))}
            ]
        });
        let portable = interpretar(&gh, true).unwrap();
        assert!(portable.portable);
        assert_eq!(portable.hash, "b".repeat(64));
        let mut mala = gh.clone();
        mala["prerelease"] = true.into();
        assert!(interpretar(&mala, true).is_err());
        mala["prerelease"] = false.into();
        mala["assets"][2]["digest"] = "".into();
        assert!(interpretar(&mala, true).is_err());
        let p = interpretar(&gh, false).unwrap();
        assert_eq!(p.version, Version(0, 3, 0));
        assert_eq!(p.url, "https://x/i.exe");
        assert_eq!(p.notas, "Globos nuevos");
        let sin = serde_json::json!({"tag_name": "v1.0.0", "assets": []});
        assert!(interpretar(&sin, false).is_err());
        let propia =
            serde_json::json!({"version": "0.4.1", "url": "https://y/i.exe", "notas": "Hola"});
        let p = interpretar(&propia, false).unwrap();
        assert_eq!(
            (p.version, p.url.as_str()),
            (Version(0, 4, 1), "https://y/i.exe")
        );
    }

    #[test]
    fn solo_acepta_instaladores_de_inkora() {
        let dir = std::env::temp_dir().join("inkora-pruebas-actualizar");
        std::fs::create_dir_all(&dir).unwrap();
        let malo = dir.join("malo.exe");
        std::fs::write(&malo, b"hola").unwrap();
        assert!(comprobar_instalador(&malo).is_err());
        let mut bueno = b"MZ".to_vec();
        bueno.resize(70 * 1024, 0);
        bueno.extend("Inkora".encode_utf16().flat_map(|c| c.to_le_bytes()));
        let ruta = dir.join("bueno.exe");
        std::fs::write(&ruta, &bueno).unwrap();
        assert!(comprobar_instalador(&ruta).is_ok());
    }
}
