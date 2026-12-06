//! Configuración de la GPU (wgpu sobre DirectX 12) para egui y el lienzo.

use std::sync::Arc;

use egui_wgpu::{SurfaceConfig, WgpuConfiguration, WgpuSetup, WgpuSetupCreateNew};

/// Qué GPU preferir. En portátiles con dos GPU, la integrada basta para
/// mostrar un lienzo 2D y gasta menos batería y memoria.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
#[allow(dead_code)] // Dedicada y Software se elegirán en ajustes
pub enum PreferenciaGpu {
    #[default]
    Integrada,
    Dedicada,
    /// Renderizador por software de Windows (WARP), sin GPU.
    Software,
}

/// Tamaño máximo de textura que pedimos al dispositivo: el lienzo vive en una
/// sola textura con mipmaps, así que limita el tamaño del documento.
pub const TEXTURA_MAX: u32 = 16384;

pub fn configuracion(pref: PreferenciaGpu, sin_vsync: bool) -> WgpuConfiguration {
    let mut instancia = wgpu::InstanceDescriptor::new_without_display_handle();
    instancia.backends = if cfg!(windows) {
        wgpu::Backends::DX12
    } else {
        wgpu::Backends::VULKAN
    };
    instancia.flags = wgpu::InstanceFlags::empty();
    // FXC (d3dcompiler_47.dll) viene con Windows; DXC sería otra DLL a distribuir.
    instancia.backend_options.dx12.shader_compiler = wgpu::Dx12Compiler::Fxc;

    let selector: egui_wgpu::NativeAdapterSelectorMethod =
        Arc::new(move |adapters, surface| elegir_adaptador(adapters, surface, pref));

    let setup = WgpuSetupCreateNew {
        instance_descriptor: instancia,
        display_handle: None,
        power_preference: match pref {
            PreferenciaGpu::Dedicada => wgpu::PowerPreference::HighPerformance,
            _ => wgpu::PowerPreference::LowPower,
        },
        native_adapter_selector: Some(selector),
        device_descriptor: Arc::new(|adapter| {
            let max = adapter.limits().max_texture_dimension_2d.min(TEXTURA_MAX);
            wgpu::DeviceDescriptor {
                label: Some("Inkora"),
                required_limits: wgpu::Limits {
                    max_texture_dimension_2d: max,
                    ..wgpu::Limits::default()
                },
                memory_hints: wgpu::MemoryHints::MemoryUsage,
                ..Default::default()
            }
        }),
    };

    WgpuConfiguration {
        surface: SurfaceConfig {
            present_mode: if sin_vsync {
                wgpu::PresentMode::AutoNoVsync
            } else {
                wgpu::PresentMode::AutoVsync
            },
            // Un solo fotograma en cola: el trazo aparece lo antes posible.
            desired_maximum_frame_latency: Some(1),
        },
        wgpu_setup: WgpuSetup::CreateNew(setup),
        ..Default::default()
    }
}

fn elegir_adaptador(
    adapters: &[wgpu::Adapter],
    surface: Option<&wgpu::Surface<'_>>,
    pref: PreferenciaGpu,
) -> Result<wgpu::Adapter, String> {
    use wgpu::DeviceType as D;
    let validos: Vec<&wgpu::Adapter> = adapters
        .iter()
        .filter(|a| surface.is_none_or(|s| a.is_surface_supported(s)))
        .collect();
    for a in &validos {
        let i = a.get_info();
        log::info!(
            "Adaptador disponible: {} ({:?}, {:?})",
            i.name,
            i.device_type,
            i.backend
        );
    }
    let orden: &[D] = match pref {
        PreferenciaGpu::Integrada => &[
            D::IntegratedGpu,
            D::DiscreteGpu,
            D::VirtualGpu,
            D::Other,
            D::Cpu,
        ],
        PreferenciaGpu::Dedicada => &[
            D::DiscreteGpu,
            D::IntegratedGpu,
            D::VirtualGpu,
            D::Other,
            D::Cpu,
        ],
        PreferenciaGpu::Software => &[D::Cpu],
    };
    for tipo in orden {
        if let Some(a) = validos.iter().find(|a| a.get_info().device_type == *tipo) {
            return Ok((*a).clone());
        }
    }
    validos
        .first()
        .map(|a| (*a).clone())
        .ok_or_else(|| "no hay ningún adaptador DirectX 12 compatible con la ventana".to_owned())
}

pub fn describir(adapter: &wgpu::Adapter) -> String {
    let i = adapter.get_info();
    let tipo = match i.device_type {
        wgpu::DeviceType::IntegratedGpu => "integrada",
        wgpu::DeviceType::DiscreteGpu => "dedicada",
        wgpu::DeviceType::Cpu => "software",
        _ => "otra",
    };
    format!("{} ({tipo}, {:?})", i.name, i.backend)
}
