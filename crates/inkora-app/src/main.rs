//! Inkora: estudio de ilustración digital ultraligero.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod acciones;
mod actualizar;
mod app;
mod archivo;
mod autoprueba;
mod comandos;
mod depuracion;
mod dialogos;
mod gfx;
mod herramientas;
mod iconos;
mod inicio_ui;
mod interfaz;
mod lienzo;
mod manga_ui;
mod onomatopeyas;
mod paneles;
mod portable;
mod preferencias;
#[cfg(test)]
mod pruebas;
mod recorte_ui;
mod registro;
mod sistema;
mod tema;
mod texto_ui;
mod textos;
mod trazados_ui;

use std::time::Instant;

use winit::event_loop::{ControlFlow, EventLoop};

fn main() -> anyhow::Result<()> {
    let inicio = Instant::now();
    registro::iniciar(inicio);
    log::info!("Inkora {} iniciando", env!("CARGO_PKG_VERSION"));

    let event_loop = EventLoop::new()?;
    // Sin eventos no hay trabajo: 0 % de CPU en reposo.
    event_loop.set_control_flow(ControlFlow::Wait);
    // Un documento pasado como argumento (doble clic en un .ink o «Abrir con»).
    let abrir = std::env::args_os()
        .skip(1)
        .map(std::path::PathBuf::from)
        .find(|r| r.is_file());
    let mut app = app::App::new(inicio, abrir);
    event_loop.run_app(&mut app)?;
    Ok(())
}
