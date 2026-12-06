//! Visualización del lienzo en la GPU.
//!
//! La GPU solo muestra: la composición de capas se hace en CPU y aquí se
//! suben los tiles que cambian a una textura del tamaño del documento con su
//! cadena de mipmaps, que se dibuja con zoom, rotación y espejo.

use inkora_core::{IRect, TILE, Tile, TileCoord, Vista};

const FORMATO: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Uniforme {
    m: [f32; 4],
    t_visor: [f32; 4],
    doc: [f32; 4],
    papel: [f32; 4],
    extra: [f32; 4],
}

/// Parámetros de dibujo de un fotograma.
#[derive(Clone, Copy, Debug)]
pub struct Dibujo {
    pub vista: Vista,
    /// Color del papel premultiplicado (alfa 0 = ajedrezado).
    pub papel: [f32; 4],
    /// Lado de los cuadros del ajedrezado, en píxeles físicos.
    pub cuadro: f32,
}

pub struct LienzoGpu {
    tam: (u32, u32),
    niveles: u32,
    textura: wgpu::Texture,
    vistas_mip: Vec<wgpu::TextureView>,
    destino_srgb: bool,

    pipeline: wgpu::RenderPipeline,
    bgl: wgpu::BindGroupLayout,
    bind_group: wgpu::BindGroup,
    uniforme: wgpu::Buffer,
    s_lineal: wgpu::Sampler,
    s_cercano: wgpu::Sampler,

    mip_pipeline: wgpu::RenderPipeline,
    mip_bgl: wgpu::BindGroupLayout,
    mip_grupos: Vec<wgpu::BindGroup>,

    /// Región del nivel 0 cuyos mipmaps hay que regenerar.
    sucio: IRect,
}

impl LienzoGpu {
    pub fn new(device: &wgpu::Device, destino: wgpu::TextureFormat, ancho: u32, alto: u32) -> Self {
        let destino_srgb = destino.is_srgb();
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("lienzo"),
            source: wgpu::ShaderSource::Wgsl(include_str!("lienzo.wgsl").into()),
        });
        let shader_mip = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("mip"),
            source: wgpu::ShaderSource::Wgsl(include_str!("mip.wgsl").into()),
        });

        let bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("lienzo"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("lienzo"),
            bind_group_layouts: &[Some(&bgl)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("lienzo"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleStrip,
                ..Default::default()
            },
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: destino,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });

        let mip_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("mip"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: false },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            }],
        });
        let mip_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("mip"),
            bind_group_layouts: &[Some(&mip_bgl)],
            immediate_size: 0,
        });
        let mip_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("mip"),
            layout: Some(&mip_layout),
            vertex: wgpu::VertexState {
                module: &shader_mip,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader_mip,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: FORMATO,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });

        let s_lineal = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("lineal"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });
        let s_cercano = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("cercano"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Nearest,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });
        let uniforme = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("vista"),
            size: std::mem::size_of::<Uniforme>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let (textura, vistas_mip, niveles) = crear_textura(device, ancho, alto);
        let bind_group = crear_grupo(device, &bgl, &uniforme, &textura, &s_lineal, &s_cercano);
        let mip_grupos = crear_grupos_mip(device, &mip_bgl, &vistas_mip);
        log::info!("Lienzo GPU {ancho}×{alto}, {niveles} niveles de mipmap");

        Self {
            tam: (ancho, alto),
            niveles,
            textura,
            vistas_mip,
            destino_srgb,
            pipeline,
            bgl,
            bind_group,
            uniforme,
            s_lineal,
            s_cercano,
            mip_pipeline,
            mip_bgl,
            mip_grupos,
            sucio: IRect::EMPTY,
        }
    }

    pub fn tam(&self) -> (u32, u32) {
        self.tam
    }

    /// Nuevo tamaño de documento: la textura se recrea vacía (transparente).
    pub fn redimensionar(&mut self, device: &wgpu::Device, ancho: u32, alto: u32) {
        if self.tam == (ancho, alto) {
            return;
        }
        self.recrear(device, ancho, alto);
    }

    /// Recrea la textura vacía (transparente) aunque el tamaño no cambie.
    pub fn recrear(&mut self, device: &wgpu::Device, ancho: u32, alto: u32) {
        let (t, v, n) = crear_textura(device, ancho, alto);
        self.textura = t;
        self.vistas_mip = v;
        self.niveles = n;
        self.tam = (ancho, alto);
        self.bind_group = crear_grupo(
            device,
            &self.bgl,
            &self.uniforme,
            &self.textura,
            &self.s_lineal,
            &self.s_cercano,
        );
        self.mip_grupos = crear_grupos_mip(device, &self.mip_bgl, &self.vistas_mip);
        self.sucio = IRect::EMPTY;
    }

    /// Sube un tile compuesto (`None` = transparente) al nivel 0.
    pub fn subir_tile(&mut self, queue: &wgpu::Queue, c: TileCoord, tile: Option<&Tile>) {
        let doc = IRect::from_size(self.tam.0, self.tam.1);
        let r = IRect::of_tile(c).intersect(&doc);
        if r.is_empty() {
            return;
        }
        let vacio;
        let datos = match tile {
            Some(t) => t.bytes(),
            None => {
                vacio = Tile::empty_ref();
                vacio.bytes()
            }
        };
        // Los tiles empiezan en múltiplos de 64 y el documento en 0: solo puede
        // recortarse por la derecha o por abajo.
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &self.textura,
                mip_level: 0,
                origin: wgpu::Origin3d {
                    x: r.x0 as u32,
                    y: r.y0 as u32,
                    z: 0,
                },
                aspect: wgpu::TextureAspect::All,
            },
            datos,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(TILE as u32 * 4),
                rows_per_image: Some(TILE as u32),
            },
            wgpu::Extent3d {
                width: r.width() as u32,
                height: r.height() as u32,
                depth_or_array_layers: 1,
            },
        );
        self.sucio = self.sucio.union(&r);
    }

    /// Regenera los mipmaps de la región modificada desde la última llamada.
    pub fn actualizar_mips(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) {
        if self.sucio.is_empty() || self.niveles <= 1 {
            self.sucio = IRect::EMPTY;
            return;
        }
        let mut enc = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("mips"),
        });
        let mut r = self.sucio;
        for nivel in 1..self.niveles {
            let (w, h) = tam_nivel(self.tam, nivel);
            r = IRect::new(r.x0 >> 1, r.y0 >> 1, (r.x1 + 1) >> 1, (r.y1 + 1) >> 1)
                .intersect(&IRect::from_size(w, h));
            if r.is_empty() {
                break;
            }
            let mut pase = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("mip"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &self.vistas_mip[nivel as usize],
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pase.set_pipeline(&self.mip_pipeline);
            pase.set_bind_group(0, &self.mip_grupos[nivel as usize - 1], &[]);
            pase.set_scissor_rect(
                r.x0 as u32,
                r.y0 as u32,
                r.width() as u32,
                r.height() as u32,
            );
            pase.draw(0..3, 0..1);
        }
        queue.submit(Some(enc.finish()));
        self.sucio = IRect::EMPTY;
    }

    /// Prepara el uniforme de la vista. `visor` es el tamaño en píxeles del
    /// rectángulo donde se dibuja (el de la llamada de pintado de egui).
    pub fn preparar(&self, queue: &wgpu::Queue, d: &Dibujo) {
        let (m, t) = d.vista.matriz();
        let u = Uniforme {
            m: [m[0] as f32, m[1] as f32, m[2] as f32, m[3] as f32],
            t_visor: [
                t.0 as f32,
                t.1 as f32,
                d.vista.visor.0 as f32,
                d.vista.visor.1 as f32,
            ],
            doc: [
                self.tam.0 as f32,
                self.tam.1 as f32,
                if d.vista.zoom >= 2.0 { 1.0 } else { 0.0 },
                d.cuadro.max(2.0),
            ],
            papel: d.papel,
            extra: [if self.destino_srgb { 1.0 } else { 0.0 }, 0.0, 0.0, 0.0],
        };
        queue.write_buffer(&self.uniforme, 0, bytemuck::bytes_of(&u));
    }

    /// Dibuja el lienzo en el pase de render actual.
    pub fn pintar(&self, pase: &mut wgpu::RenderPass<'static>) {
        pase.set_pipeline(&self.pipeline);
        pase.set_bind_group(0, &self.bind_group, &[]);
        pase.draw(0..4, 0..1);
    }

    /// Vista de un nivel de mipmap cuyo lado mayor no pasa de `lado` (para el navegador).
    pub fn vista_reducida(&self, lado: u32) -> (wgpu::TextureView, (u32, u32)) {
        let mut nivel = 0;
        while nivel + 1 < self.niveles {
            let (w, h) = tam_nivel(self.tam, nivel);
            if w.max(h) <= lado {
                break;
            }
            nivel += 1;
        }
        let vista = self.textura.create_view(&wgpu::TextureViewDescriptor {
            label: Some("navegador"),
            base_mip_level: nivel,
            mip_level_count: Some(1),
            ..Default::default()
        });
        (vista, tam_nivel(self.tam, nivel))
    }

    /// Memoria de vídeo aproximada de la textura del lienzo.
    pub fn bytes(&self) -> u64 {
        (0..self.niveles)
            .map(|n| {
                let (w, h) = tam_nivel(self.tam, n);
                w as u64 * h as u64 * 4
            })
            .sum()
    }
}

fn tam_nivel(tam: (u32, u32), nivel: u32) -> (u32, u32) {
    ((tam.0 >> nivel).max(1), (tam.1 >> nivel).max(1))
}

fn crear_textura(
    device: &wgpu::Device,
    ancho: u32,
    alto: u32,
) -> (wgpu::Texture, Vec<wgpu::TextureView>, u32) {
    let max = device.limits().max_texture_dimension_2d;
    let (ancho, alto) = (ancho.clamp(1, max), alto.clamp(1, max));
    let niveles = 32 - ancho.max(alto).leading_zeros();
    let textura = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("documento"),
        size: wgpu::Extent3d {
            width: ancho,
            height: alto,
            depth_or_array_layers: 1,
        },
        mip_level_count: niveles,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: FORMATO,
        usage: wgpu::TextureUsages::TEXTURE_BINDING
            | wgpu::TextureUsages::COPY_DST
            | wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    let vistas = (0..niveles)
        .map(|n| {
            textura.create_view(&wgpu::TextureViewDescriptor {
                label: Some("mip"),
                base_mip_level: n,
                mip_level_count: Some(1),
                ..Default::default()
            })
        })
        .collect();
    (textura, vistas, niveles)
}

fn crear_grupo(
    device: &wgpu::Device,
    bgl: &wgpu::BindGroupLayout,
    uniforme: &wgpu::Buffer,
    textura: &wgpu::Texture,
    s_lineal: &wgpu::Sampler,
    s_cercano: &wgpu::Sampler,
) -> wgpu::BindGroup {
    let vista = textura.create_view(&wgpu::TextureViewDescriptor::default());
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("lienzo"),
        layout: bgl,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: uniforme.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::TextureView(&vista),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: wgpu::BindingResource::Sampler(s_lineal),
            },
            wgpu::BindGroupEntry {
                binding: 3,
                resource: wgpu::BindingResource::Sampler(s_cercano),
            },
        ],
    })
}

fn crear_grupos_mip(
    device: &wgpu::Device,
    bgl: &wgpu::BindGroupLayout,
    vistas: &[wgpu::TextureView],
) -> Vec<wgpu::BindGroup> {
    vistas
        .iter()
        .take(vistas.len().saturating_sub(1))
        .map(|v| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("mip"),
                layout: bgl,
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(v),
                }],
            })
        })
        .collect()
}
