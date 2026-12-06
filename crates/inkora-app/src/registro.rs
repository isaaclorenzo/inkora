//! Registro mínimo: a `%LOCALAPPDATA%\Inkora\inkora.log` y, en depuración, a la consola.

use std::fs::File;
use std::io::Write;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Instant;

struct Registro {
    archivo: Mutex<Option<File>>,
    inicio: Instant,
    nivel: log::LevelFilter,
}

impl log::Log for Registro {
    fn enabled(&self, m: &log::Metadata) -> bool {
        let t = m.target();
        // Las librerías gráficas hablan mucho: solo avisos y errores.
        let ruidoso = t.starts_with("wgpu") || t.starts_with("naga") || t.starts_with("egui");
        if ruidoso {
            m.level() <= log::Level::Warn
        } else {
            m.level() <= self.nivel
        }
    }

    fn log(&self, r: &log::Record) {
        if !self.enabled(r.metadata()) {
            return;
        }
        let ms = self.inicio.elapsed().as_secs_f64() * 1000.0;
        let linea = format!(
            "[{ms:9.1} ms] {:5} {}: {}\n",
            r.level(),
            r.target(),
            r.args()
        );
        if cfg!(debug_assertions) {
            eprint!("{linea}");
        }
        if let Ok(mut f) = self.archivo.lock()
            && let Some(f) = f.as_mut()
        {
            let _ = f.write_all(linea.as_bytes());
        }
    }

    fn flush(&self) {
        if let Ok(mut f) = self.archivo.lock()
            && let Some(f) = f.as_mut()
        {
            let _ = f.flush();
        }
    }
}

/// Carpeta de datos locales de Inkora (`%LOCALAPPDATA%\Inkora`).
pub fn carpeta_local() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    base.join("Inkora")
}

/// Carpeta de configuración de Inkora (`%APPDATA%\Inkora`).
#[allow(dead_code)] // la usarán ajustes.toml y diseño.json
pub fn carpeta_config() -> PathBuf {
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(carpeta_local);
    base.join("Inkora")
}

pub fn iniciar(inicio: Instant) {
    let dir = carpeta_local();
    let _ = std::fs::create_dir_all(&dir);
    let archivo = File::create(dir.join("inkora.log")).ok();
    let nivel = if cfg!(debug_assertions) {
        log::LevelFilter::Debug
    } else {
        log::LevelFilter::Info
    };
    let registro = Box::leak(Box::new(Registro {
        archivo: Mutex::new(archivo),
        inicio,
        nivel,
    }));
    if log::set_logger(registro).is_ok() {
        log::set_max_level(nivel);
    }
    // Un fallo queda en el registro con su origen, aunque no haya consola.
    let previo = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let pila = std::backtrace::Backtrace::force_capture();
        log::error!("PÁNICO: {info}\n{pila}");
        log::logger().flush();
        previo(info);
    }));
}
