use std::sync::Arc;

use bytemuck::{Pod, Zeroable};
use iced::mouse;
use iced::wgpu;
use iced::widget::shader::{Action, Pipeline, Primitive, Program, Viewport};
use iced::{Event, Rectangle};
use lumify_theme::{BlurLayout, Rgba};

#[derive(Debug, Clone)]
pub struct WallpaperTexture {
    pub version: u64,
    pub width: u32,
    pub height: u32,
    pub rgba: Arc<Vec<u8>>,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
struct BackdropUniforms {
    resolution: [f32; 2],
    image_size: [f32; 2],
    anchor: [f32; 2],
    time: f32,
    blur_intensity: f32,
    darkness: f32,
    glass_mix: f32,
    has_wallpaper: f32,
    audio_energy: f32,
    blur_layout: u32,
    blur_spread: f32,
    motion_speed: f32,
    music_reactivity: f32,
    primary_color: [f32; 4],
    secondary_color: [f32; 4],
    tertiary_color: [f32; 4],
    surface_color: [f32; 4],
    audio_bands: [f32; 4],
}

#[derive(Debug, Clone)]
pub struct BackdropProgram {
    pub time: f32,
    pub blur_intensity: f32,
    pub darkness: f32,
    pub glass_mix: f32,
    pub audio_energy: f32,
    pub audio_bands: [f32; 4],
    pub blur_layout: BlurLayout,
    pub fullscreen_split_blur: bool,
    pub fs_viz_mode: u32,
    pub anchor: [f32; 2],
    pub blur_spread: f32,
    pub motion_speed: f32,
    pub music_reactivity: f32,
    pub primary: Rgba,
    pub secondary: Rgba,
    pub tertiary: Rgba,
    pub surface: Rgba,
    pub wallpaper: Option<WallpaperTexture>,
}

#[derive(Debug)]
pub struct BackdropPrimitive {
    uniforms: BackdropUniforms,
    wallpaper: Option<WallpaperTexture>,
}

pub struct BackdropPipeline {
    pipeline: wgpu::RenderPipeline,
    uniform_buffer: wgpu::Buffer,
    bind_group_layout: wgpu::BindGroupLayout,
    bind_group: wgpu::BindGroup,
    sampler: wgpu::Sampler,
    _texture: wgpu::Texture,
    uploaded_version: u64,
}

impl Pipeline for BackdropPipeline {
    fn new(device: &wgpu::Device, queue: &wgpu::Queue, format: wgpu::TextureFormat) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("lumify.backdrop.shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("backdrop.wgsl").into()),
        });

        let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("lumify.backdrop.bind_group_layout"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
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
                        multisampled: false,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });

        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("lumify.backdrop.pipeline_layout"),
            bind_group_layouts: &[&bind_group_layout],
            push_constant_ranges: &[],
        });

        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("lumify.backdrop.pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                buffers: &[],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::REPLACE),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                ..Default::default()
            },
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });

        let uniform_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("lumify.backdrop.uniforms"),
            size: std::mem::size_of::<BackdropUniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("lumify.backdrop.sampler"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            ..Default::default()
        });

        let (texture, texture_view) = create_rgba_texture(device, queue, 1, 1, &[24, 17, 21, 255]);
        let bind_group = create_backdrop_bind_group(
            device,
            &bind_group_layout,
            &uniform_buffer,
            &texture_view,
            &sampler,
        );

        Self {
            pipeline,
            uniform_buffer,
            bind_group_layout,
            bind_group,
            sampler,
            _texture: texture,
            uploaded_version: 0,
        }
    }
}

fn create_rgba_texture(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    width: u32,
    height: u32,
    rgba: &[u8],
) -> (wgpu::Texture, wgpu::TextureView) {
    let size = wgpu::Extent3d {
        width: width.max(1),
        height: height.max(1),
        depth_or_array_layers: 1,
    };
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("lumify.backdrop.wallpaper"),
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8UnormSrgb,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture: &texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        rgba,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(4 * width.max(1)),
            rows_per_image: Some(height.max(1)),
        },
        size,
    );
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    (texture, view)
}

fn create_backdrop_bind_group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    uniform_buffer: &wgpu::Buffer,
    texture_view: &wgpu::TextureView,
    sampler: &wgpu::Sampler,
) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("lumify.backdrop.bind_group"),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: uniform_buffer.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::TextureView(texture_view),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: wgpu::BindingResource::Sampler(sampler),
            },
        ],
    })
}

impl Primitive for BackdropPrimitive {
    type Pipeline = BackdropPipeline;

    fn prepare(
        &self,
        pipeline: &mut Self::Pipeline,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        bounds: &Rectangle,
        viewport: &Viewport,
    ) {
        if let Some(wp) = &self.wallpaper
            && wp.version != pipeline.uploaded_version
            && wp.rgba.len() == (wp.width * wp.height * 4) as usize
        {
            let (tex, view) = create_rgba_texture(device, queue, wp.width, wp.height, &wp.rgba);
            pipeline.bind_group = create_backdrop_bind_group(
                device,
                &pipeline.bind_group_layout,
                &pipeline.uniform_buffer,
                &view,
                &pipeline.sampler,
            );
            pipeline._texture = tex;
            pipeline.uploaded_version = wp.version;
        }

        let scale = viewport.scale_factor();
        let mut uniforms = self.uniforms;
        uniforms.resolution = [(bounds.width * scale).max(1.0), (bounds.height * scale).max(1.0)];
        queue.write_buffer(&pipeline.uniform_buffer, 0, bytemuck::bytes_of(&uniforms));
    }

    fn draw(&self, pipeline: &Self::Pipeline, render_pass: &mut wgpu::RenderPass<'_>) -> bool {
        render_pass.set_pipeline(&pipeline.pipeline);
        render_pass.set_bind_group(0, &pipeline.bind_group, &[]);
        render_pass.draw(0..3, 0..1);
        true
    }
}

impl<Message> Program<Message> for BackdropProgram {
    type State = ();
    type Primitive = BackdropPrimitive;

    fn draw(
        &self,
        _state: &Self::State,
        _cursor: mouse::Cursor,
        bounds: Rectangle,
    ) -> Self::Primitive {
        let (has_wp, img_size) = match &self.wallpaper {
            Some(wp) => (1.0, [wp.width as f32, wp.height as f32]),
            None => (0.0, [1.0, 1.0]),
        };

        BackdropPrimitive {
            uniforms: BackdropUniforms {
                resolution: [bounds.width.max(1.0), bounds.height.max(1.0)],
                image_size: img_size,
                anchor: self.anchor,
                time: self.time,
                blur_intensity: self.blur_intensity,
                darkness: self.darkness,
                glass_mix: self.glass_mix,
                has_wallpaper: has_wp,
                audio_energy: self.audio_energy,
                blur_layout: if self.fullscreen_split_blur {
                    8 + (self.fs_viz_mode % 4)
                } else {
                    self.blur_layout.shader_id()
                },
                blur_spread: self.blur_spread,
                motion_speed: self.motion_speed,
                music_reactivity: self.music_reactivity,
                primary_color: self.primary.to_array(),
                secondary_color: self.secondary.to_array(),
                tertiary_color: self.tertiary.to_array(),
                surface_color: self.surface.to_array(),
                audio_bands: self.audio_bands,
            },
            wallpaper: self.wallpaper.clone(),
        }
    }
}

// ---------------------------------------------------------------------------
// Optical Surface / Liquid Glass Shader
// ---------------------------------------------------------------------------

#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
struct GlassUniforms {
    size: [f32; 2],
    pointer_uv: [f32; 2],
    corner_radius: f32,
    glass_mix: f32,
    refraction: f32,
    dispersion: f32,
    rim_glow: f32,
    opacity: f32,
    border_width: f32,
    press_spring: f32,
    hover_spring: f32,
    time: f32,
    _pad0: f32,
    _pad1: f32,
    surface_color: [f32; 4],
    primary_color: [f32; 4],
    rim_color: [f32; 4],
}

#[derive(Debug, Clone)]
pub struct LiquidGlassProgram {
    pub corner_radius: f32,
    pub glass_mix: f32,
    pub refraction: f32,
    pub dispersion: f32,
    pub rim_glow: f32,
    pub opacity: f32,
    pub border_width: f32,
    pub press_spring: f32,
    pub time: f32,
    pub surface_color: Rgba,
    pub primary_color: Rgba,
    pub rim_color: Rgba,
}

#[derive(Debug, Default)]
pub struct LiquidGlassState {
    pointer_uv: [f32; 2],
    hovered: bool,
}

#[derive(Debug)]
pub struct LiquidGlassPrimitive {
    uniforms: GlassUniforms,
}

pub struct LiquidGlassPipeline {
    pipeline: wgpu::RenderPipeline,
    uniform_buffer: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
}

impl Pipeline for LiquidGlassPipeline {
    fn new(device: &wgpu::Device, _queue: &wgpu::Queue, format: wgpu::TextureFormat) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("lumify.liquid_glass.shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("liquid_glass.wgsl").into()),
        });

        let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("lumify.liquid_glass.bind_group_layout"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });

        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("lumify.liquid_glass.pipeline_layout"),
            bind_group_layouts: &[&bind_group_layout],
            push_constant_ranges: &[],
        });

        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("lumify.liquid_glass.pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                buffers: &[],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                ..Default::default()
            },
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });

        let uniform_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("lumify.liquid_glass.uniforms"),
            size: std::mem::size_of::<GlassUniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("lumify.liquid_glass.bind_group"),
            layout: &bind_group_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: uniform_buffer.as_entire_binding(),
            }],
        });

        Self {
            pipeline,
            uniform_buffer,
            bind_group,
        }
    }
}

impl Primitive for LiquidGlassPrimitive {
    type Pipeline = LiquidGlassPipeline;

    fn prepare(
        &self,
        pipeline: &mut Self::Pipeline,
        _device: &wgpu::Device,
        queue: &wgpu::Queue,
        bounds: &Rectangle,
        viewport: &Viewport,
    ) {
        let scale = viewport.scale_factor();
        let mut uniforms = self.uniforms;
        uniforms.size = [(bounds.width * scale).max(1.0), (bounds.height * scale).max(1.0)];
        uniforms.corner_radius *= scale;
        uniforms.border_width *= scale;
        queue.write_buffer(&pipeline.uniform_buffer, 0, bytemuck::bytes_of(&uniforms));
    }

    fn draw(&self, pipeline: &Self::Pipeline, render_pass: &mut wgpu::RenderPass<'_>) -> bool {
        render_pass.set_pipeline(&pipeline.pipeline);
        render_pass.set_bind_group(0, &pipeline.bind_group, &[]);
        render_pass.draw(0..3, 0..1);
        true
    }
}

impl<Message> Program<Message> for LiquidGlassProgram {
    type State = LiquidGlassState;
    type Primitive = LiquidGlassPrimitive;

    fn update(
        &self,
        state: &mut Self::State,
        event: &Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Option<Action<Message>> {
        if let Event::Mouse(mouse::Event::CursorMoved { .. }) = event {
            if let Some(pos) = cursor.position_in(bounds) {
                let next_uv = [
                    (pos.x / bounds.width.max(1.0)).clamp(0.0, 1.0),
                    (pos.y / bounds.height.max(1.0)).clamp(0.0, 1.0),
                ];
                let moved = (next_uv[0] - state.pointer_uv[0]).abs() > 0.015
                    || (next_uv[1] - state.pointer_uv[1]).abs() > 0.015;
                let entered = !state.hovered;
                state.pointer_uv = next_uv;
                state.hovered = true;
                if self.glass_mix > 0.01 && (entered || moved) {
                    return Some(Action::request_redraw());
                }
            } else if state.hovered {
                state.hovered = false;
                if self.glass_mix > 0.01 {
                    return Some(Action::request_redraw());
                }
            }
        }
        None
    }

    fn draw(
        &self,
        state: &Self::State,
        _cursor: mouse::Cursor,
        bounds: Rectangle,
    ) -> Self::Primitive {
        LiquidGlassPrimitive {
            uniforms: GlassUniforms {
                size: [bounds.width.max(1.0), bounds.height.max(1.0)],
                pointer_uv: if state.hovered {
                    state.pointer_uv
                } else {
                    [0.28, 0.18]
                },
                corner_radius: self.corner_radius,
                glass_mix: self.glass_mix,
                refraction: self.refraction,
                dispersion: self.dispersion,
                rim_glow: self.rim_glow,
                opacity: self.opacity,
                border_width: self.border_width,
                press_spring: self.press_spring,
                hover_spring: if state.hovered { 1.0 } else { 0.0 },
                time: self.time,
                _pad0: 0.0,
                _pad1: 0.0,
                surface_color: self.surface_color.to_array(),
                primary_color: self.primary_color.to_array(),
                rim_color: self.rim_color.to_array(),
            },
        }
    }
}

// ---------------------------------------------------------------------------
// Dedicated Right-Panel Cover Bleed Shader + Lumiya Modal Frosted Blur Shader
// (Each uses its own Pipeline singleton so textures/uniforms NEVER collide!)
// ---------------------------------------------------------------------------

#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
struct CoverBleedUniforms {
    resolution: [f32; 2],
    image_size: [f32; 2],
    corner_radius: f32,
    has_image: f32,
    fade: f32,
    mode: u32,
    surface_color: [f32; 4],
    primary_color: [f32; 4],
    secondary_color: [f32; 4],
}

fn create_cover_bleed_pipeline_parts(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    format: wgpu::TextureFormat,
    label_prefix: &str,
) -> (
    wgpu::RenderPipeline,
    wgpu::Buffer,
    wgpu::BindGroupLayout,
    wgpu::BindGroup,
    wgpu::Sampler,
    wgpu::Texture,
) {
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some(label_prefix),
        source: wgpu::ShaderSource::Wgsl(include_str!("cover_bleed.wgsl").into()),
    });

    let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some(label_prefix),
        entries: &[
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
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
                    multisampled: false,
                    view_dimension: wgpu::TextureViewDimension::D2,
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 2,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                count: None,
            },
        ],
    });

    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some(label_prefix),
        bind_group_layouts: &[&bind_group_layout],
        push_constant_ranges: &[],
    });

    let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(label_prefix),
        layout: Some(&pipeline_layout),
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some("vs_main"),
            buffers: &[],
            compilation_options: wgpu::PipelineCompilationOptions::default(),
        },
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: Some("fs_main"),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                write_mask: wgpu::ColorWrites::ALL,
            })],
            compilation_options: wgpu::PipelineCompilationOptions::default(),
        }),
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleList,
            ..Default::default()
        },
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        multiview: None,
        cache: None,
    });

    let uniform_buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label_prefix),
        size: std::mem::size_of::<CoverBleedUniforms>() as u64,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });

    let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some(label_prefix),
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        address_mode_u: wgpu::AddressMode::ClampToEdge,
        address_mode_v: wgpu::AddressMode::ClampToEdge,
        ..Default::default()
    });

    let (texture, view) = create_rgba_texture(device, queue, 1, 1, &[24, 17, 21, 255]);
    let bind_group =
        create_backdrop_bind_group(device, &bind_group_layout, &uniform_buffer, &view, &sampler);

    (
        pipeline,
        uniform_buffer,
        bind_group_layout,
        bind_group,
        sampler,
        texture,
    )
}

#[derive(Debug, Clone)]
pub struct CoverBleedProgram {
    pub corner_radius: f32,
    pub surface_color: Rgba,
    pub primary_color: Rgba,
    pub secondary_color: Rgba,
    pub cover: Option<WallpaperTexture>,
}

#[derive(Debug)]
pub struct CoverBleedPrimitive {
    uniforms: CoverBleedUniforms,
    cover: Option<WallpaperTexture>,
}

pub struct CoverBleedPipeline {
    pipeline: wgpu::RenderPipeline,
    uniform_buffer: wgpu::Buffer,
    bind_group_layout: wgpu::BindGroupLayout,
    bind_group: wgpu::BindGroup,
    sampler: wgpu::Sampler,
    _texture: wgpu::Texture,
    uploaded_version: u64,
}

impl Pipeline for CoverBleedPipeline {
    fn new(device: &wgpu::Device, queue: &wgpu::Queue, format: wgpu::TextureFormat) -> Self {
        let (pipeline, uniform_buffer, bind_group_layout, bind_group, sampler, texture) =
            create_cover_bleed_pipeline_parts(device, queue, format, "lumify.cover_bleed");
        Self {
            pipeline,
            uniform_buffer,
            bind_group_layout,
            bind_group,
            sampler,
            _texture: texture,
            uploaded_version: 0,
        }
    }
}

impl Primitive for CoverBleedPrimitive {
    type Pipeline = CoverBleedPipeline;

    fn prepare(
        &self,
        pipeline: &mut Self::Pipeline,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        bounds: &Rectangle,
        viewport: &Viewport,
    ) {
        if let Some(tex) = &self.cover
            && tex.version != pipeline.uploaded_version
            && tex.rgba.len() == (tex.width * tex.height * 4) as usize
        {
            let (gpu_tex, view) = create_rgba_texture(device, queue, tex.width, tex.height, &tex.rgba);
            pipeline.bind_group = create_backdrop_bind_group(
                device,
                &pipeline.bind_group_layout,
                &pipeline.uniform_buffer,
                &view,
                &pipeline.sampler,
            );
            pipeline._texture = gpu_tex;
            pipeline.uploaded_version = tex.version;
        }
        let scale = viewport.scale_factor();
        let mut u = self.uniforms;
        u.resolution = [(bounds.width * scale).max(1.0), (bounds.height * scale).max(1.0)];
        u.corner_radius *= scale;
        queue.write_buffer(&pipeline.uniform_buffer, 0, bytemuck::bytes_of(&u));
    }

    fn draw(&self, pipeline: &Self::Pipeline, render_pass: &mut wgpu::RenderPass<'_>) -> bool {
        render_pass.set_pipeline(&pipeline.pipeline);
        render_pass.set_bind_group(0, &pipeline.bind_group, &[]);
        render_pass.draw(0..3, 0..1);
        true
    }
}

impl<Message> Program<Message> for CoverBleedProgram {
    type State = ();
    type Primitive = CoverBleedPrimitive;

    fn draw(
        &self,
        _state: &Self::State,
        _cursor: mouse::Cursor,
        bounds: Rectangle,
    ) -> Self::Primitive {
        let (has_image, img_size) = match &self.cover {
            Some(c) => (1.0, [c.width as f32, c.height as f32]),
            None => (0.0, [1.0, 1.0]),
        };
        CoverBleedPrimitive {
            uniforms: CoverBleedUniforms {
                resolution: [bounds.width.max(1.0), bounds.height.max(1.0)],
                image_size: img_size,
                corner_radius: self.corner_radius,
                has_image,
                fade: 1.0,
                mode: 0,
                surface_color: self.surface_color.to_array(),
                primary_color: self.primary_color.to_array(),
                secondary_color: self.secondary_color.to_array(),
            },
            cover: self.cover.clone(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct ModalBlurProgram {
    pub fade: f32,
    pub surface_color: Rgba,
    pub primary_color: Rgba,
    pub secondary_color: Rgba,
    pub snapshot: Option<WallpaperTexture>,
}

#[derive(Debug)]
pub struct ModalBlurPrimitive {
    uniforms: CoverBleedUniforms,
    snapshot: Option<WallpaperTexture>,
}

pub struct ModalBlurPipeline {
    pipeline: wgpu::RenderPipeline,
    uniform_buffer: wgpu::Buffer,
    bind_group_layout: wgpu::BindGroupLayout,
    bind_group: wgpu::BindGroup,
    sampler: wgpu::Sampler,
    _texture: wgpu::Texture,
    uploaded_version: u64,
}

impl Pipeline for ModalBlurPipeline {
    fn new(device: &wgpu::Device, queue: &wgpu::Queue, format: wgpu::TextureFormat) -> Self {
        let (pipeline, uniform_buffer, bind_group_layout, bind_group, sampler, texture) =
            create_cover_bleed_pipeline_parts(device, queue, format, "lumify.modal_blur");
        Self {
            pipeline,
            uniform_buffer,
            bind_group_layout,
            bind_group,
            sampler,
            _texture: texture,
            uploaded_version: 0,
        }
    }
}

impl Primitive for ModalBlurPrimitive {
    type Pipeline = ModalBlurPipeline;

    fn prepare(
        &self,
        pipeline: &mut Self::Pipeline,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        bounds: &Rectangle,
        viewport: &Viewport,
    ) {
        if let Some(tex) = &self.snapshot
            && tex.version != pipeline.uploaded_version
            && tex.rgba.len() == (tex.width * tex.height * 4) as usize
        {
            let (gpu_tex, view) = create_rgba_texture(device, queue, tex.width, tex.height, &tex.rgba);
            pipeline.bind_group = create_backdrop_bind_group(
                device,
                &pipeline.bind_group_layout,
                &pipeline.uniform_buffer,
                &view,
                &pipeline.sampler,
            );
            pipeline._texture = gpu_tex;
            pipeline.uploaded_version = tex.version;
        }
        let scale = viewport.scale_factor();
        let mut u = self.uniforms;
        u.resolution = [(bounds.width * scale).max(1.0), (bounds.height * scale).max(1.0)];
        queue.write_buffer(&pipeline.uniform_buffer, 0, bytemuck::bytes_of(&u));
    }

    fn draw(&self, pipeline: &Self::Pipeline, render_pass: &mut wgpu::RenderPass<'_>) -> bool {
        render_pass.set_pipeline(&pipeline.pipeline);
        render_pass.set_bind_group(0, &pipeline.bind_group, &[]);
        render_pass.draw(0..3, 0..1);
        true
    }
}

impl<Message> Program<Message> for ModalBlurProgram {
    type State = ();
    type Primitive = ModalBlurPrimitive;

    fn draw(
        &self,
        _state: &Self::State,
        _cursor: mouse::Cursor,
        bounds: Rectangle,
    ) -> Self::Primitive {
        let (has_image, img_size) = match &self.snapshot {
            Some(c) => (1.0, [c.width as f32, c.height as f32]),
            None => (0.0, [1.0, 1.0]),
        };
        ModalBlurPrimitive {
            uniforms: CoverBleedUniforms {
                resolution: [bounds.width.max(1.0), bounds.height.max(1.0)],
                image_size: img_size,
                corner_radius: 0.0,
                has_image,
                fade: self.fade,
                mode: 1,
                surface_color: self.surface_color.to_array(),
                primary_color: self.primary_color.to_array(),
                secondary_color: self.secondary_color.to_array(),
            },
            snapshot: self.snapshot.clone(),
        }
    }
}
