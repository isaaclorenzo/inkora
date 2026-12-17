//! Ayudante de Windows para actualizaciones portables y con instalador.
use anyhow::{Context, Result, ensure};
use std::fs;
use std::io::{BufRead, BufReader};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};
const VERSION: &str = env!("CARGO_PKG_VERSION");

pub struct Descarga {
    ruta: PathBuf,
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

pub fn descargar(version: &str) -> Result<Descarga> {
    let exe = std::env::current_exe()?;
    let id = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
    let dir = exe.with_file_name(format!(".inkora-{}-{id}", std::process::id()));
    fs::create_dir(&dir).context("Se necesita permiso de escritura junto a Inkora")?;
    let mut descarga = Descarga {
        ruta: dir.join("inkora.exe"),
        hash: String::new(),
        entregada: false,
    };
    let salida = comando("Get-InkoraUpdate")?
        .env("INKORA_TEMP", &descarga.ruta)
        .env("INKORA_EXE", std::env::current_exe()?)
        .output()?;
    ensure!(
        salida.status.success(),
        "No se pudo descargar o validar la firma de la actualización."
    );
    let texto = std::str::from_utf8(&salida.stdout)?
        .trim()
        .trim_start_matches('\u{feff}');
    let (tag, hash) = texto
        .split_once(' ')
        .context("La versión ya no está disponible")?;
    ensure!(
        tag == format!("v{version}")
            && hash.len() == 64
            && hash.bytes().all(|b| b.is_ascii_hexdigit()),
        "Cambió la publicación. Vuelve a buscar actualizaciones."
    );
    descarga.hash = hash.into();
    Ok(descarga)
}

fn preparar(accion: &str, ruta: &std::path::Path, hash: &str) -> Result<()> {
    let mut hijo = comando(accion)?
        .env("INKORA_EXE", std::env::current_exe()?)
        .env("INKORA_TEMP", ruta)
        .env("INKORA_HASH", hash)
        .env("INKORA_PID", std::process::id().to_string())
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
            "No se pudo verificar el origen, la firma o el contenido de la actualización."
        )
    }
    Ok(())
}

pub fn instalar(d: &mut Descarga) -> Result<()> {
    preparar("Install-InkoraUpdate", &d.ruta, &d.hash)?;
    d.entregada = true;
    Ok(())
}

pub fn instalar_paquete(ruta: &std::path::Path, hash: &str) -> Result<()> {
    preparar("Install-InkoraPackage", ruta, hash)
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
