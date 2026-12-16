//! Inkora: estudio de ilustración digital ultraligero.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod actualizar;
mod app;
mod archivo;
mod depuracion;
mod gfx;
mod herramientas;
mod interfaz;
mod lienzo;
mod registro;
mod sistema;
mod tema;
mod textos;

use std::time::Instant;

use winit::event_loop::{ControlFlow, EventLoop};

fn main() -> anyhow::Result<()> {
    let inicio = Instant::now();
    registro::iniciar(inicio);
    log::info!("Inkora {} iniciando", env!("CARGO_PKG_VERSION"));

    let event_loop = EventLoop::new()?;
    // Sin eventos no hay trabajo: 0 % de CPU en reposo.
    event_loop.set_control_flow(ControlFlow::Wait);
    let mut app = app::App::new(inicio);
    event_loop.run_app(&mut app)?;
    Ok(())
}
