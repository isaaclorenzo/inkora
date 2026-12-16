//! Actualización manual del ejecutable portable desde las versiones de GitHub.
use std::fs;
use std::io::{BufRead, BufReader};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::thread::JoinHandle;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result, ensure};

use crate::archivo::Accion;

const VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Default)]
pub(crate) struct Actualizador {
    pub abierto: bool,
    tarea: Option<JoinHandle<Result<Respuesta>>>,
    lista: Option<Descarga>,
    mensaje: String,
}

enum Respuesta {
    AlDia,
    SinPublicaciones,
    Nueva(Descarga),
}

struct Descarga {
    ruta: PathBuf,
    version: String,
    hash: String,
    entregada: bool,
}

impl Drop for Descarga {
    fn drop(&mut self) {
        if !self.entregada {
            let _ = fs::remove_file(&self.ruta);
            if let Some(dir) = self.ruta.parent() {
                let _ = fs::remove_dir(dir);
            }
        }
    }
}

fn comando(accion: &str) -> Result<Command> {
    let sistema = PathBuf::from(std::env::var_os("SystemRoot").context("No se encuentra Windows")?);
    let mut cmd = Command::new(sistema.join(r"System32\WindowsPowerShell\v1.0\powershell.exe"));
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW
    }
    cmd.args(["-NoLogo", "-NoProfile", "-NonInteractive", "-Command"])
        .arg(format!("{}\n{accion}", include_str!("actualizar.ps1")))
        .env("INKORA_VERSION", VERSION)
        .stdin(Stdio::null());
    Ok(cmd)
}

fn buscar() -> Result<Respuesta> {
    let exe = std::env::current_exe()?;
    let id = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
    let dir = exe.with_file_name(format!(".inkora-{}-{id}", std::process::id()));
    fs::create_dir(&dir).context("Se necesita permiso de escritura junto a Inkora")?;
    let mut descarga = Descarga {
        ruta: dir.join("inkora.tmp"),
        version: String::new(),
        hash: String::new(),
        entregada: false,
    };
    let salida = comando("Get-InkoraUpdate")?
        .env("INKORA_TEMP", &descarga.ruta)
        .output()?;
    if !salida.status.success() {
        log::warn!(
            "GitHub Releases: {}",
            String::from_utf8_lossy(&salida.stderr)
        );
        anyhow::bail!(
            "No se pudo consultar GitHub o verificar el archivo. Revisa la conexión y el registro de Inkora."
        );
    }
    match std::str::from_utf8(&salida.stdout)?
        .trim()
        .trim_start_matches('\u{feff}')
    {
        "al-dia" => Ok(Respuesta::AlDia),
        "sin-publicaciones" => Ok(Respuesta::SinPublicaciones),
        texto => {
            let (version, hash) = texto.split_once(' ').context("Respuesta incompleta")?;
            ensure!(
                version.starts_with('v')
                    && hash.len() == 64
                    && hash.bytes().all(|b| b.is_ascii_hexdigit()),
                "Respuesta no válida"
            );
            descarga.version = version.to_owned();
            descarga.hash = hash.to_owned();
            Ok(Respuesta::Nueva(descarga))
        }
    }
}

impl Actualizador {
    pub fn interfaz(&mut self, ctx: &egui::Context) -> Option<Accion> {
        if self.tarea.as_ref().is_some_and(|t| t.is_finished())
            && let Some(t) = self.tarea.take()
        {
            self.mensaje = match t
                .join()
                .unwrap_or_else(|_| Err(anyhow::anyhow!("Falló la consulta")))
            {
                Ok(Respuesta::AlDia) => "Ya tienes la última versión estable.".into(),
                Ok(Respuesta::SinPublicaciones) => {
                    "Aún no hay versiones estables publicadas.".into()
                }
                Ok(Respuesta::Nueva(d)) => {
                    let msg = format!(
                        "Inkora {} está lista. Se verificó la descarga con SHA-256.",
                        d.version
                    );
                    self.lista = Some(d);
                    msg
                }
                Err(e) => format!("{e:#}"),
            };
        }
        let mut accion = None;
        egui::Window::new("Actualizaciones de Inkora")
            .open(&mut self.abierto)
            .collapsible(false)
            .resizable(false)
            .default_width(360.0)
            .show(ctx, |ui| {
                ui.strong(format!("Versión instalada  {VERSION}"));
                ui.hyperlink_to("Ver versiones en GitHub", "https://github.com/isaaclorenzo/inkora/releases");
                ui.separator();
                if !self.mensaje.is_empty() {
                    ui.label(&self.mensaje);
                }
                if self.tarea.is_some() {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label("Buscando y verificando la actualización…");
                    });
                    ctx.request_repaint_after(Duration::from_millis(150));
                } else if self.lista.is_some() {
                    ui.label("Guarda tu dibujo antes de reiniciar. La versión anterior se conservará junto al ejecutable.");
                    ui.horizontal(|ui| {
                        if ui.button("Actualizar y reiniciar").clicked() {
                            accion = Some(Accion::Actualizar);
                        }
                        if ui.button("Descartar descarga").clicked() {
                            self.lista = None;
                            self.mensaje.clear();
                        }
                    });
                } else {
                    ui.label("Si hay una versión más reciente, se descargará en segundo plano. Tú decides cuándo instalarla.");
                    if ui.button("Buscar y descargar").clicked() {
                        self.mensaje.clear();
                        match std::thread::Builder::new().name("actualizaciones".into()).spawn(buscar) {
                            Ok(t) => self.tarea = Some(t),
                            Err(e) => self.mensaje = e.to_string(),
                        }
                    }
                }
            });
        accion
    }

    pub fn instalar(&mut self) -> Result<()> {
        let d = self.lista.as_mut().context("No hay descarga pendiente")?;
        let mut hijo = comando("Install-InkoraUpdate")?
            .env("INKORA_EXE", std::env::current_exe()?)
            .env("INKORA_PID", std::process::id().to_string())
            .env("INKORA_TEMP", &d.ruta)
            .env("INKORA_HASH", &d.hash)
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()?;
        let mut linea = String::new();
        BufReader::new(
            hijo.stdout
                .take()
                .context("Sin respuesta del actualizador")?,
        )
        .read_line(&mut linea)?;
        if linea.trim().trim_start_matches('\u{feff}') != "OK" {
            let _ = hijo.wait();
            anyhow::bail!(
                "No se pudo validar el archivo. Descarta la descarga y vuelve a intentarlo."
            );
        }
        // El ayudante espera el cierre limpio y se encarga del archivo temporal.
        d.entregada = true;
        Ok(())
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn powershell_integrado_lee_versiones_sin_red() {
        let salida = comando(r#"
            $asset = @{ name = 'inkora.exe'; state = 'uploaded'; digest = 'sha256:' + ('a' * 64); size = 123 }
            $r = @{ tag_name = 'v99.0.0'; assets = @($asset) }
            $valido = Get-InkoraAsset $r $env:INKORA_VERSION
            [Console]::WriteLine("OK $($valido.name)")
        "#).unwrap().output().unwrap();
        assert!(
            salida.status.success(),
            "{}",
            String::from_utf8_lossy(&salida.stderr)
        );
        assert!(String::from_utf8_lossy(&salida.stdout).contains("OK inkora.exe"));
    }
}
