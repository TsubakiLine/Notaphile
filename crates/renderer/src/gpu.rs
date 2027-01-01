use crate::tessellator::{
    tessellate_hover_reticle, tessellate_laser, tessellate_lasso_overlay, tessellate_shape_fill,
    tessellate_stroke, tessellate_stroke_with_replay, tessellate_zoom_source_box, StrokeVertex,
};
use crate::ui::{build_phase3_ui, UiState};
use audio_sync::ReplayState;
use bytemuck::{Pod, Zeroable};
use core_model::{ActiveTool, LassoMode, Rect, StrokeTool};
use ink_engine::{CanvasController, MotionSample, PointerAction, SplitWorkspace};
use pdf_engine::{quantize_zoom_bucket, PdfRenderedTile, PdfTileKey};
use raw_window_handle::{RawDisplayHandle, RawWindowHandle};
use std::collections::HashMap;

#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
struct PdfQuadVertex {
    pos_world: [f32; 2],
    uv: [f32; 2],
}

impl PdfQuadVertex {
    const fn vertex_layout() -> wgpu::VertexBufferLayout<'static> {
        const ATTRS: [wgpu::VertexAttribute; 2] = wgpu::vertex_attr_array![
            0 => Float32x2,
            1 => Float32x2
        ];
        wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<PdfQuadVertex>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &ATTRS,
        }
    }
}

#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
struct CameraUniform {
    camera_pos: [f32; 2],
    viewport_px: [f32; 2],
    zoom_density: f32,
    _pad0: f32,
    _pad1: [f32; 2],
}

#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
struct PageInstance {
    page_min: [f32; 2],
    page_size: [f32; 2],
    fill_color: [f32; 4],
    rule_color: [f32; 4],
    margin_color: [f32; 4],
    template_kind: u32,
    spacing_pt: f32,
}

impl PageInstance {
    const fn vertex_layout() -> wgpu::VertexBufferLayout<'static> {
        const ATTRS: [wgpu::VertexAttribute; 7] = wgpu::vertex_attr_array![
            0 => Float32x2,
            1 => Float32x2,
            2 => Float32x4,
            3 => Float32x4,
            4 => Float32x4,
            5 => Uint32,
            6 => Float32
        ];
        wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<PageInstance>() as u64,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &ATTRS,
        }
    }
}

impl StrokeVertex {
    const fn vertex_layout() -> wgpu::VertexBufferLayout<'static> {
        const ATTRS: [wgpu::VertexAttribute; 4] = wgpu::vertex_attr_array![
            0 => Float32x2,
            1 => Float32x4,
            2 => Float32,
            3 => Float32
        ];
        wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<StrokeVertex>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &ATTRS,
        }
    }
}

struct GpuMeshBuffers {
    vertex_buf: wgpu::Buffer,
    index_buf: wgpu::Buffer,
    vertex_capacity: usize,
    index_capacity: usize,
    index_count: u32,
    vertex_count: usize,
}

impl GpuMeshBuffers {
    fn new(device: &wgpu::Device, label: &str, init_verts: usize, init_indices: usize) -> Self {
        let vertex_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(&format!("{label}_vb")),
            size: (init_verts.max(64) * std::mem::size_of::<StrokeVertex>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let index_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(&format!("{label}_ib")),
            size: (init_indices.max(128) * std::mem::size_of::<u32>()) as u64,
            usage: wgpu::BufferUsages::INDEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Self {
            vertex_buf,
            index_buf,
            vertex_capacity: init_verts.max(64),
            index_capacity: init_indices.max(128),
            index_count: 0,
            vertex_count: 0,
        }
    }

    fn upload(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        label: &str,
        vertices: &[StrokeVertex],
        indices: &[u32],
    ) {
        self.vertex_count = vertices.len();
        self.index_count = indices.len() as u32;
        if vertices.is_empty() || indices.is_empty() {
            return;
        }
        if vertices.len() > self.vertex_capacity {
            let max_verts =
                (device.limits().max_buffer_size as usize) / std::mem::size_of::<StrokeVertex>();
            if vertices.len() > max_verts {
                log::warn!(
                    "{label}_vb exceeds max_buffer_size ({} > {}), truncating draw",
                    vertices.len(),
                    max_verts
                );
                self.vertex_count = 0;
                self.index_count = 0;
                return;
            }
            self.vertex_capacity = (vertices.len() * 2).next_power_of_two().min(max_verts);
            self.vertex_buf = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(&format!("{label}_vb")),
                size: (self.vertex_capacity * std::mem::size_of::<StrokeVertex>()) as u64,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
        }
        if indices.len() > self.index_capacity {
            let max_indices =
                (device.limits().max_buffer_size as usize) / std::mem::size_of::<u32>();
            if indices.len() > max_indices {
                log::warn!(
                    "{label}_ib exceeds max_buffer_size ({} > {}), truncating draw",
                    indices.len(),
                    max_indices
                );
                self.vertex_count = 0;
                self.index_count = 0;
                return;
            }
            self.index_capacity = (indices.len() * 2).next_power_of_two().min(max_indices);
            self.index_buf = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(&format!("{label}_ib")),
                size: (self.index_capacity * std::mem::size_of::<u32>()) as u64,
                usage: wgpu::BufferUsages::INDEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
        }
        queue.write_buffer(&self.vertex_buf, 0, bytemuck::cast_slice(vertices));
        queue.write_buffer(&self.index_buf, 0, bytemuck::cast_slice(indices));
    }
}

struct CameraSlot {
    buf: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
}

impl CameraSlot {
    fn new(device: &wgpu::Device, bgl: &wgpu::BindGroupLayout, label: &str) -> Self {
        let buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(label),
            size: std::mem::size_of::<CameraUniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some(&format!("{label}_bg")),
            layout: bgl,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: buf.as_entire_binding(),
            }],
        });
        Self { buf, bind_group }
    }

    fn write(&self, queue: &wgpu::Queue, uniform: CameraUniform) {
        queue.write_buffer(&self.buf, 0, bytemuck::bytes_of(&uniform));
    }
}

struct PaneGpuState {
    camera: CameraSlot,
    loupe_camera: CameraSlot,
    page_instance_buf: wgpu::Buffer,
    page_instance_capacity: usize,
    page_count: u32,
    pdf_quad_buf: wgpu::Buffer,
    pdf_quad_capacity: usize,
    pdf_draws: Vec<(PdfTileKey, u32)>,
    image_quad_buf: wgpu::Buffer,
    image_quad_capacity: usize,
    image_draws: Vec<(core_model::ImageId, u32)>,
    under_ink_mesh: GpuMeshBuffers,
    over_ink_mesh: GpuMeshBuffers,
    dynamic_under_mesh: GpuMeshBuffers,
    dynamic_over_mesh: GpuMeshBuffers,
    under_spans: Vec<(u32, u32, bool)>,
    dynamic_under_is_highlighter: bool,
}

impl PaneGpuState {
    fn new(device: &wgpu::Device, bgl: &wgpu::BindGroupLayout, tag: &str) -> Self {
        let page_instance_capacity = 16usize;
        let page_instance_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(&format!("{tag}_pages")),
            size: (page_instance_capacity * std::mem::size_of::<PageInstance>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let pdf_quad_capacity = 96usize;
        let pdf_quad_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(&format!("{tag}_pdf_quads")),
            size: (pdf_quad_capacity * std::mem::size_of::<PdfQuadVertex>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let image_quad_capacity = 96usize;
        let image_quad_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(&format!("{tag}_img_quads")),
            size: (image_quad_capacity * std::mem::size_of::<PdfQuadVertex>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Self {
            camera: CameraSlot::new(device, bgl, &format!("{tag}_cam")),
            loupe_camera: CameraSlot::new(device, bgl, &format!("{tag}_loupe_cam")),
            page_instance_buf,
            page_instance_capacity,
            page_count: 0,
            pdf_quad_buf,
            pdf_quad_capacity,
            pdf_draws: Vec::new(),
            image_quad_buf,
            image_quad_capacity,
            image_draws: Vec::new(),
            under_ink_mesh: GpuMeshBuffers::new(device, &format!("{tag}_under"), 2048, 4096),
            over_ink_mesh: GpuMeshBuffers::new(device, &format!("{tag}_over"), 4096, 8192),
            dynamic_under_mesh: GpuMeshBuffers::new(device, &format!("{tag}_dyn_u"), 1024, 2048),
            dynamic_over_mesh: GpuMeshBuffers::new(device, &format!("{tag}_dyn_o"), 2048, 4096),
            under_spans: Vec::new(),
            dynamic_under_is_highlighter: false,
        }
    }
}

/// 120Hz Vulkan/wgpu canvas + Split View + Zoom Loupe + PDF layer + layered ink + `egui` overlay.
pub struct NotaphileRenderer {
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    density: f32,

    paper_pipeline: wgpu::RenderPipeline,
    pdf_pipeline: wgpu::RenderPipeline,
    pdf_bgl: wgpu::BindGroupLayout,
    pdf_sampler: wgpu::Sampler,
    pdf_textures: HashMap<PdfTileKey, (wgpu::Texture, wgpu::BindGroup)>,
    image_textures: HashMap<core_model::ImageId, (wgpu::Texture, wgpu::BindGroup, u32, u32, usize)>,
    stroke_pipeline: wgpu::RenderPipeline,
    highlighter_pipeline: wgpu::RenderPipeline,
    msaa_samples: u32,
    msaa_view: Option<wgpu::TextureView>,
    stencil_view: wgpu::TextureView,
    panes: [PaneGpuState; 2],

    egui_ctx: egui::Context,
    egui_renderer: egui_wgpu::Renderer,
    pending_egui_events: Vec<egui::Event>,
    elapsed_secs: f64,
    last_replay_active: bool,
    pub ui_state: UiState,

    scratch_under_v: Vec<StrokeVertex>,
    scratch_under_i: Vec<u32>,
    scratch_over_v: Vec<StrokeVertex>,
    scratch_over_i: Vec<u32>,
}

fn create_msaa_view(
    device: &wgpu::Device,
    width: u32,
    height: u32,
    format: wgpu::TextureFormat,
    sample_count: u32,
) -> Option<wgpu::TextureView> {
    if sample_count <= 1 || width == 0 || height == 0 {
        return None;
    }
    let tex = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("Notaphile MSAA Color"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    Some(tex.create_view(&wgpu::TextureViewDescriptor::default()))
}

fn create_stencil_view(
    device: &wgpu::Device,
    width: u32,
    height: u32,
    sample_count: u32,
) -> wgpu::TextureView {
    let tex = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("Notaphile Stencil"),
        size: wgpu::Extent3d {
            width: width.max(1),
            height: height.max(1),
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: sample_count.max(1),
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Depth24PlusStencil8,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    tex.create_view(&wgpu::TextureViewDescriptor::default())
}

impl NotaphileRenderer {
    /// Initializes wgpu surface, device, pipelines, and `egui-wgpu` from raw OS handles.
    ///
    /// # Safety
    /// The caller must guarantee that `raw_display_handle` and `raw_window_handle` remain valid
    /// for the entire lifetime of this `NotaphileRenderer` (drop before `TerminateWindow`).
    pub unsafe fn new_with_raw_handles(
        raw_display_handle: RawDisplayHandle,
        raw_window_handle: RawWindowHandle,
        width: u32,
        height: u32,
        density: f32,
    ) -> Result<Self, String> {
        let width = width.max(1);
        let height = height.max(1);
        let density = density.max(0.5);

        let backends = if cfg!(target_os = "android") {
            wgpu::Backends::VULKAN
        } else {
            wgpu::Backends::all()
        };

        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends,
            ..wgpu::InstanceDescriptor::new_without_display_handle()
        });

        let surface = instance
            .create_surface_unsafe(wgpu::SurfaceTargetUnsafe::RawHandle {
                raw_display_handle: Some(raw_display_handle),
                raw_window_handle,
            })
            .map_err(|e| format!("create_surface_unsafe failed: {e:?}"))?;

        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: Some(&surface),
            force_fallback_adapter: false,
            ..Default::default()
        }))
        .map_err(|e| format!("request_adapter failed: {e:?}"))?;

        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("Notaphile Device"),
            required_features: wgpu::Features::empty(),
            required_limits: wgpu::Limits::downlevel_defaults().using_resolution(adapter.limits()),
            experimental_features: wgpu::ExperimentalFeatures::disabled(),
            memory_hints: wgpu::MemoryHints::Performance,
            trace: wgpu::Trace::Off,
        }))
        .map_err(|e| format!("request_device failed: {e:?}"))?;

        let caps = surface.get_capabilities(&adapter);
        let surface_format = caps
            .formats
            .iter()
            .copied()
            .find(|f| !f.is_srgb())
            .unwrap_or(caps.formats[0]);

        // Lock swapchain strictly to display VSync (120Hz on Tab S10) so no frames are wasted.
        let present_mode = if caps.present_modes.contains(&wgpu::PresentMode::Fifo) {
            wgpu::PresentMode::Fifo
        } else {
            caps.present_modes[0]
        };

        let alpha_mode = caps
            .alpha_modes
            .first()
            .copied()
            .unwrap_or(wgpu::CompositeAlphaMode::Auto);

        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format: surface_format,
            width,
            height,
            present_mode,
            desired_maximum_frame_latency: 1,
            alpha_mode,
            view_formats: vec![],
            color_space: wgpu::SurfaceColorSpace::Auto,
        };
        surface.configure(&device, &config);

        let fmt_features = adapter.get_texture_format_features(surface_format);
        let msaa_samples = if fmt_features.flags.contains(
            wgpu::TextureFormatFeatureFlags::MULTISAMPLE_X4
                | wgpu::TextureFormatFeatureFlags::MULTISAMPLE_RESOLVE,
        ) {
            4
        } else {
            1
        };
        let multisample = wgpu::MultisampleState {
            count: msaa_samples,
            mask: !0,
            alpha_to_coverage_enabled: false,
        };
        let msaa_view = create_msaa_view(&device, width, height, surface_format, msaa_samples);
        let stencil_view = create_stencil_view(&device, width, height, msaa_samples);

        let camera_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("camera_bgl"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });

        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("canvas_pipeline_layout"),
            bind_group_layouts: &[Some(&camera_bgl)],
            immediate_size: 0,
        });

        let paper_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("paper_shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders/paper.wgsl").into()),
        });
        let stroke_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("stroke_shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders/stroke.wgsl").into()),
        });
        let pdf_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("pdf_quad_shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders/pdf_quad.wgsl").into()),
        });

        let pdf_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("pdf_tex_bgl"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });

        let pdf_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("pdf_pipeline_layout"),
            bind_group_layouts: &[Some(&camera_bgl), Some(&pdf_bgl)],
            immediate_size: 0,
        });

        let pdf_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("pdf_sampler"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            ..Default::default()
        });

        let blend_alpha = Some(wgpu::BlendState::ALPHA_BLENDING);

        let stencil_ignore = Some(wgpu::DepthStencilState {
            format: wgpu::TextureFormat::Depth24PlusStencil8,
            depth_write_enabled: Some(false),
            depth_compare: Some(wgpu::CompareFunction::Always),
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        });
        let stencil_hl_face = wgpu::StencilFaceState {
            compare: wgpu::CompareFunction::NotEqual,
            fail_op: wgpu::StencilOperation::Keep,
            depth_fail_op: wgpu::StencilOperation::Keep,
            pass_op: wgpu::StencilOperation::Replace,
        };
        let stencil_hl = Some(wgpu::DepthStencilState {
            format: wgpu::TextureFormat::Depth24PlusStencil8,
            depth_write_enabled: Some(false),
            depth_compare: Some(wgpu::CompareFunction::Always),
            stencil: wgpu::StencilState {
                front: stencil_hl_face,
                back: stencil_hl_face,
                read_mask: 0xFF,
                write_mask: 0xFF,
            },
            bias: wgpu::DepthBiasState::default(),
        });

        let pdf_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("pdf_pipeline"),
            layout: Some(&pdf_pipeline_layout),
            vertex: wgpu::VertexState {
                module: &pdf_shader,
                entry_point: Some("vs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[Some(PdfQuadVertex::vertex_layout())],
            },
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                ..Default::default()
            },
            depth_stencil: stencil_ignore.clone(),
            multisample,
            fragment: Some(wgpu::FragmentState {
                module: &pdf_shader,
                entry_point: Some("fs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: surface_format,
                    blend: blend_alpha,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });

        let paper_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("paper_pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &paper_shader,
                entry_point: Some("vs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[Some(PageInstance::vertex_layout())],
            },
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                ..Default::default()
            },
            depth_stencil: stencil_ignore.clone(),
            multisample,
            fragment: Some(wgpu::FragmentState {
                module: &paper_shader,
                entry_point: Some("fs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: surface_format,
                    blend: blend_alpha,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });

        let stroke_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("stroke_pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &stroke_shader,
                entry_point: Some("vs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[Some(StrokeVertex::vertex_layout())],
            },
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                ..Default::default()
            },
            depth_stencil: stencil_ignore,
            multisample,
            fragment: Some(wgpu::FragmentState {
                module: &stroke_shader,
                entry_point: Some("fs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: surface_format,
                    blend: blend_alpha,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });

        let highlighter_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("highlighter_pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &stroke_shader,
                entry_point: Some("vs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[Some(StrokeVertex::vertex_layout())],
            },
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                ..Default::default()
            },
            depth_stencil: stencil_hl,
            multisample,
            fragment: Some(wgpu::FragmentState {
                module: &stroke_shader,
                entry_point: Some("fs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: surface_format,
                    blend: blend_alpha,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });

        let panes = [
            PaneGpuState::new(&device, &camera_bgl, "pane0"),
            PaneGpuState::new(&device, &camera_bgl, "pane1"),
        ];

        let egui_ctx = egui::Context::default();
        let egui_renderer = egui_wgpu::Renderer::new(
            &device,
            surface_format,
            egui_wgpu::RendererOptions {
                msaa_samples,
                depth_stencil_format: Some(wgpu::TextureFormat::Depth24PlusStencil8),
                ..Default::default()
            },
        );

        Ok(Self {
            surface,
            device,
            queue,
            config,
            density,
            paper_pipeline,
            pdf_pipeline,
            pdf_bgl,
            pdf_sampler,
            pdf_textures: HashMap::new(),
            image_textures: HashMap::new(),
            stroke_pipeline,
            highlighter_pipeline,
            msaa_samples,
            msaa_view,
            stencil_view,
            panes,
            egui_ctx,
            egui_renderer,
            pending_egui_events: Vec::with_capacity(64),
            elapsed_secs: 0.0,
            last_replay_active: false,
            ui_state: UiState::default(),
            scratch_under_v: Vec::with_capacity(2048),
            scratch_under_i: Vec::with_capacity(4096),
            scratch_over_v: Vec::with_capacity(4096),
            scratch_over_i: Vec::with_capacity(8192),
        })
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        if width > 0 && height > 0 && (self.config.width != width || self.config.height != height) {
            self.config.width = width;
            self.config.height = height;
            self.surface.configure(&self.device, &self.config);
            self.msaa_view = create_msaa_view(
                &self.device,
                width,
                height,
                self.config.format,
                self.msaa_samples,
            );
            self.stencil_view = create_stencil_view(
                &self.device,
                width,
                height,
                self.msaa_samples,
            );
        }
    }

    pub fn has_pdf_tile(&self, key: &PdfTileKey) -> bool {
        self.pdf_textures.contains_key(key)
    }

    /// Uploads a CPU-rasterized RGBA PDF page tile into GPU texture memory.
    pub fn upload_pdf_tile(&mut self, key: PdfTileKey, tile: &PdfRenderedTile) {
        if tile.width_px == 0
            || tile.height_px == 0
            || tile.rgba.len() != (tile.width_px * tile.height_px * 4) as usize
        {
            return;
        }
        let size = wgpu::Extent3d {
            width: tile.width_px,
            height: tile.height_px,
            depth_or_array_layers: 1,
        };
        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("pdf_page_tile"),
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        self.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &tile.rgba,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(4 * tile.width_px),
                rows_per_image: Some(tile.height_px),
            },
            size,
        );
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let bind_group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("pdf_tile_bg"),
            layout: &self.pdf_bgl,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&self.pdf_sampler),
                },
            ],
        });
        self.pdf_textures.insert(key, (texture, bind_group));
    }

    pub fn evict_pdf_tiles(&mut self, keys: &[PdfTileKey]) {
        for k in keys {
            self.pdf_textures.remove(k);
        }
    }

    pub fn upload_pdf_preview_texture(
        &mut self,
        pdf_id: String,
        page_idx: u32,
        w: u32,
        h: u32,
        rgba: &[u8],
    ) {
        if rgba.len() == (w * h * 4) as usize {
            if self.ui_state.pdf_preview_textures.len() > 48 {
                let to_drop = self.ui_state.pdf_preview_textures.len() - 48;
                let keys: Vec<(String, u32)> = self
                    .ui_state
                    .pdf_preview_textures
                    .keys()
                    .take(to_drop)
                    .cloned()
                    .collect();
                for k in keys {
                    self.ui_state.pdf_preview_textures.remove(&k);
                }
            }
            let color_img =
                egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], rgba);
            let handle = self.egui_ctx.load_texture(
                format!("pdf_prev_{pdf_id}_{page_idx}"),
                color_img,
                egui::TextureOptions::LINEAR,
            );
            self.ui_state
                .pdf_preview_textures
                .insert((pdf_id, page_idx), handle);
        }
    }

    pub fn set_density(&mut self, density: f32) {
        if density > 0.25 && density.is_finite() {
            self.density = density;
        }
    }

    pub fn hit_test_ui(&self, x_px: f32, y_px: f32) -> bool {
        let pos = egui::pos2(x_px / self.density, y_px / self.density);
        let bg_id = egui::LayerId::background().id;
        let root_id = egui::ViewportId::ROOT.root_ui_id();
        matches!(
            self.egui_ctx.layer_id_at(pos),
            Some(layer_id) if layer_id.id != bg_id && layer_id.id != root_id
        )
    }

    pub fn wants_keyboard_input(&self) -> bool {
        self.egui_ctx.egui_wants_keyboard_input()
    }

    pub fn clear_text_focus(&self) {
        if let Some(id) = self.egui_ctx.memory(|m| m.focused()) {
            self.egui_ctx.memory_mut(|m| m.surrender_focus(id));
        }
    }

    pub fn push_egui_event(&mut self, event: egui::Event) {
        self.pending_egui_events.push(event);
    }

    pub fn push_egui_pointer_event(&mut self, sample: &MotionSample) {
        let pos = egui::pos2(sample.x_px / self.density, sample.y_px / self.density);
        match sample.action {
            PointerAction::HoverEnter | PointerAction::HoverMove | PointerAction::Move => {
                self.pending_egui_events.push(egui::Event::PointerMoved(pos));
            }
            PointerAction::HoverExit => {
                self.pending_egui_events.push(egui::Event::PointerGone);
            }
            PointerAction::Down | PointerAction::PointerDown => {
                self.pending_egui_events.push(egui::Event::PointerMoved(pos));
                self.pending_egui_events.push(egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                });
            }
            PointerAction::Up | PointerAction::PointerUp => {
                self.pending_egui_events.push(egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                });
                self.pending_egui_events.push(egui::Event::PointerGone);
            }
            PointerAction::Cancel => {
                self.pending_egui_events.push(egui::Event::PointerGone);
            }
        }
    }

    fn prepare_pane(
        &mut self,
        pane_idx: usize,
        controller: &mut CanvasController,
        pane_rect: Rect,
        replay: Option<&ReplayState>,
    ) {
        controller
            .viewport
            .set_viewport_size(pane_rect.width(), pane_rect.height());

        let cam_uniform = CameraUniform {
            camera_pos: [controller.viewport.camera_x, controller.viewport.camera_y],
            viewport_px: [pane_rect.width(), pane_rect.height()],
            zoom_density: controller.viewport.scale_px_per_pt(),
            _pad0: 0.0,
            _pad1: [0.0, 0.0],
        };
        self.panes[pane_idx].camera.write(&self.queue, cam_uniform);

        if controller.zoom_window.enabled {
            let lr = controller
                .zoom_window
                .loupe_screen_rect(pane_rect.width(), pane_rect.height());
            let p_idx = controller
                .zoom_window
                .page_idx
                .min(controller.document.pages.len().saturating_sub(1));
            let page_origin = controller
                .document
                .page_rect_for_mode(p_idx, controller.scroll_mode)
                .map(|r| (r.min_x, r.min_y))
                .unwrap_or((0.0, 0.0));
            let src = controller.zoom_window.source_rect_pt;
            let scale_x = lr.width() / src.width().max(1.0);
            let scale_y = lr.height() / src.height().max(1.0);
            let s = scale_x.min(scale_y).max(0.1);
            let drawn_w = src.width() * s;
            let drawn_h = src.height() * s;
            let pad_x = (lr.width() - drawn_w) * 0.5 / s;
            let pad_y = (lr.height() - drawn_h) * 0.5 / s;
            let loupe_cam = CameraUniform {
                camera_pos: [page_origin.0 + src.min_x - pad_x, page_origin.1 + src.min_y - pad_y],
                viewport_px: [lr.width(), lr.height()],
                zoom_density: s,
                _pad0: 0.0,
                _pad1: [0.0, 0.0],
            };
            self.panes[pane_idx].loupe_camera.write(&self.queue, loupe_cam);
        }

        // Pages
        let visible = controller
            .document
            .visible_pages_for_mode(controller.viewport.visible_world_rect(), controller.scroll_mode);
        let desired_bucket = quantize_zoom_bucket(controller.viewport.zoom);
        let mut instances = Vec::with_capacity(visible.len());
        let mut pdf_verts: Vec<PdfQuadVertex> = Vec::with_capacity(visible.len() * 6);
        let mut pdf_draws: Vec<(PdfTileKey, u32)> = Vec::new();

        for &(p_idx, rect) in &visible {
            let tpl = controller.document.effective_template(p_idx);
            let bg = controller.document.effective_background(p_idx);
            if controller.document.infinite_canvas {
                let sp = tpl.spacing_pt().max(8.0);
                let vw = controller.viewport.visible_world_rect();
                let min_x = (vw.min_x / sp).floor() * sp - sp * 4.0;
                let min_y = (vw.min_y / sp).floor() * sp - sp * 4.0;
                instances.push(PageInstance {
                    page_min: [min_x, min_y],
                    page_size: [vw.width() + sp * 8.0, vw.height() + sp * 8.0],
                    fill_color: bg.fill_color().to_array(),
                    rule_color: bg.rule_color().to_array(),
                    margin_color: bg.margin_color().to_array(),
                    template_kind: tpl.shader_kind(),
                    spacing_pt: tpl.spacing_pt(),
                });
            } else {
                instances.push(PageInstance {
                    page_min: [rect.min_x, rect.min_y],
                    page_size: [rect.width(), rect.height()],
                    fill_color: bg.fill_color().to_array(),
                    rule_color: bg.rule_color().to_array(),
                    margin_color: bg.margin_color().to_array(),
                    template_kind: tpl.shader_kind(),
                    spacing_pt: tpl.spacing_pt(),
                });
            }

            if let Some(pdf_src) = &controller.document.pages[p_idx].pdf_background {
                let exact_key = PdfTileKey {
                    pdf_id: pdf_src.pdf_id.clone(),
                    page_index: pdf_src.page_index,
                    scale_bucket: desired_bucket,
                };
                let chosen_key = if self.pdf_textures.contains_key(&exact_key) {
                    Some(exact_key)
                } else {
                    self.pdf_textures
                        .keys()
                        .filter(|k| {
                            k.pdf_id == pdf_src.pdf_id && k.page_index == pdf_src.page_index
                        })
                        .min_by_key(|k| k.scale_bucket.abs_diff(desired_bucket))
                        .cloned()
                };
                if let Some(key) = chosen_key {
                    let first_vert = pdf_verts.len() as u32;
                    pdf_verts.extend_from_slice(&[
                        PdfQuadVertex { pos_world: [rect.min_x, rect.min_y], uv: [0.0, 0.0] },
                        PdfQuadVertex { pos_world: [rect.max_x, rect.min_y], uv: [1.0, 0.0] },
                        PdfQuadVertex { pos_world: [rect.min_x, rect.max_y], uv: [0.0, 1.0] },
                        PdfQuadVertex { pos_world: [rect.min_x, rect.max_y], uv: [0.0, 1.0] },
                        PdfQuadVertex { pos_world: [rect.max_x, rect.min_y], uv: [1.0, 0.0] },
                        PdfQuadVertex { pos_world: [rect.max_x, rect.max_y], uv: [1.0, 1.0] },
                    ]);
                    pdf_draws.push((key, first_vert));
                }
            }
        }
        let pane = &mut self.panes[pane_idx];
        pane.page_count = instances.len() as u32;
        pane.pdf_draws = pdf_draws;
        if !pdf_verts.is_empty() {
            if pdf_verts.len() > pane.pdf_quad_capacity {
                pane.pdf_quad_capacity = (pdf_verts.len() * 2).next_power_of_two();
                pane.pdf_quad_buf = self.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("pdf_quad_vb"),
                    size: (pane.pdf_quad_capacity * std::mem::size_of::<PdfQuadVertex>()) as u64,
                    usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });
            }
            self.queue
                .write_buffer(&pane.pdf_quad_buf, 0, bytemuck::cast_slice(&pdf_verts));
        }
        if !instances.is_empty() {
            if instances.len() > pane.page_instance_capacity {
                pane.page_instance_capacity = (instances.len() * 2).next_power_of_two();
                pane.page_instance_buf = self.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("page_instances"),
                    size: (pane.page_instance_capacity * std::mem::size_of::<PageInstance>())
                        as u64,
                    usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });
            }
            self.queue
                .write_buffer(&pane.page_instance_buf, 0, bytemuck::cast_slice(&instances));
        }

        // Page images & animated GIFs (rendered below all ink strokes, clipped to page bounds)
        let mut image_verts: Vec<PdfQuadVertex> = Vec::new();
        let mut image_draws: Vec<(core_model::ImageId, u32)> = Vec::new();
        let now_ms = (self.elapsed_secs * 1000.0).max(0.0) as u64;
        let vis_for_imgs = controller
            .document
            .visible_pages_for_mode(controller.viewport.visible_world_rect(), controller.scroll_mode);
        for (p_idx, world_rect) in vis_for_imgs {
            let Some(page) = controller.document.pages.get(p_idx) else {
                continue;
            };
            let (pw, ph) = page.size.dimensions();
            for img in &page.images {
                let w = img.width_px.max(1);
                let h = img.height_px.max(1);
                let expected_bytes = (w as usize) * (h as usize) * 4;

                // Pick current animation frame (0 = static/first frame in img.rgba_pixels)
                let (frame_idx, frame_pixels): (usize, &[u8]) = if img.anim_frames.is_empty() {
                    (0, &img.rgba_pixels)
                } else {
                    let d0 = img.first_frame_delay_ms.max(20) as u64;
                    let total_ms: u64 = d0
                        + img
                            .anim_frames
                            .iter()
                            .map(|(d, _)| (*d).max(20) as u64)
                            .sum::<u64>();
                    let mut cursor = now_ms % total_ms.max(1);
                    if cursor < d0 {
                        (0, &img.rgba_pixels)
                    } else {
                        cursor -= d0;
                        let mut chosen = (0usize, img.rgba_pixels.as_slice());
                        for (i, (delay, px)) in img.anim_frames.iter().enumerate() {
                            let d = (*delay).max(20) as u64;
                            if cursor < d {
                                chosen = (i + 1, px.as_slice());
                                break;
                            }
                            cursor -= d;
                        }
                        chosen
                    }
                };

                if frame_pixels.len() < expected_bytes {
                    continue;
                }

                let needs_create = match self.image_textures.get(&img.id) {
                    Some((_, _, tw, th, _)) => *tw != w || *th != h,
                    None => true,
                };
                if needs_create {
                    let size = wgpu::Extent3d {
                        width: w,
                        height: h,
                        depth_or_array_layers: 1,
                    };
                    let texture = self.device.create_texture(&wgpu::TextureDescriptor {
                        label: Some("page_image"),
                        size,
                        mip_level_count: 1,
                        sample_count: 1,
                        dimension: wgpu::TextureDimension::D2,
                        format: wgpu::TextureFormat::Rgba8Unorm,
                        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                        view_formats: &[],
                    });
                    self.queue.write_texture(
                        wgpu::TexelCopyTextureInfo {
                            texture: &texture,
                            mip_level: 0,
                            origin: wgpu::Origin3d::ZERO,
                            aspect: wgpu::TextureAspect::All,
                        },
                        &frame_pixels[..expected_bytes],
                        wgpu::TexelCopyBufferLayout {
                            offset: 0,
                            bytes_per_row: Some(4 * w),
                            rows_per_image: Some(h),
                        },
                        size,
                    );
                    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
                    let bind_group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                        label: Some("page_image_bg"),
                        layout: &self.pdf_bgl,
                        entries: &[
                            wgpu::BindGroupEntry {
                                binding: 0,
                                resource: wgpu::BindingResource::TextureView(&view),
                            },
                            wgpu::BindGroupEntry {
                                binding: 1,
                                resource: wgpu::BindingResource::Sampler(&self.pdf_sampler),
                            },
                        ],
                    });
                    self.image_textures
                        .insert(img.id, (texture, bind_group, w, h, frame_idx));
                } else if let Some((tex, _, _, _, cur_frame)) = self.image_textures.get_mut(&img.id)
                {
                    if *cur_frame != frame_idx {
                        let size = wgpu::Extent3d {
                            width: w,
                            height: h,
                            depth_or_array_layers: 1,
                        };
                        self.queue.write_texture(
                            wgpu::TexelCopyTextureInfo {
                                texture: tex,
                                mip_level: 0,
                                origin: wgpu::Origin3d::ZERO,
                                aspect: wgpu::TextureAspect::All,
                            },
                            &frame_pixels[..expected_bytes],
                            wgpu::TexelCopyBufferLayout {
                                offset: 0,
                                bytes_per_row: Some(4 * w),
                                rows_per_image: Some(h),
                            },
                            size,
                        );
                        *cur_frame = frame_idx;
                    }
                }

                // Compute quad world coordinates and UVs, clipping cleanly to page bounds
                // when not in infinite canvas mode.
                let r_w = img.rect.width().max(1.0);
                let r_h = img.rect.height().max(1.0);
                let u0_full = img.crop.min_x.clamp(0.0, 0.99);
                let v0_full = img.crop.min_y.clamp(0.0, 0.99);
                let u1_full = img.crop.max_x.clamp(u0_full + 0.01, 1.0);
                let v1_full = img.crop.max_y.clamp(v0_full + 0.01, 1.0);

                let (lx0, ly0, lx1, ly1) = if controller.document.infinite_canvas {
                    (img.rect.min_x, img.rect.min_y, img.rect.max_x, img.rect.max_y)
                } else {
                    (
                        img.rect.min_x.clamp(0.0, pw),
                        img.rect.min_y.clamp(0.0, ph),
                        img.rect.max_x.clamp(0.0, pw),
                        img.rect.max_y.clamp(0.0, ph),
                    )
                };
                if lx1 <= lx0 || ly1 <= ly0 {
                    continue;
                }
                let tx0 = (lx0 - img.rect.min_x) / r_w;
                let tx1 = (lx1 - img.rect.min_x) / r_w;
                let ty0 = (ly0 - img.rect.min_y) / r_h;
                let ty1 = (ly1 - img.rect.min_y) / r_h;
                let u0 = u0_full + (u1_full - u0_full) * tx0;
                let u1 = u0_full + (u1_full - u0_full) * tx1;
                let v0 = v0_full + (v1_full - v0_full) * ty0;
                let v1 = v0_full + (v1_full - v0_full) * ty1;

                let (origin_x, origin_y) = if controller.document.infinite_canvas {
                    (0.0, 0.0)
                } else {
                    (world_rect.min_x, world_rect.min_y)
                };
                let wx0 = origin_x + lx0;
                let wy0 = origin_y + ly0;
                let wx1 = origin_x + lx1;
                let wy1 = origin_y + ly1;

                let first_vert = image_verts.len() as u32;
                image_verts.extend_from_slice(&[
                    PdfQuadVertex { pos_world: [wx0, wy0], uv: [u0, v0] },
                    PdfQuadVertex { pos_world: [wx1, wy0], uv: [u1, v0] },
                    PdfQuadVertex { pos_world: [wx0, wy1], uv: [u0, v1] },
                    PdfQuadVertex { pos_world: [wx1, wy0], uv: [u1, v0] },
                    PdfQuadVertex { pos_world: [wx1, wy1], uv: [u1, v1] },
                    PdfQuadVertex { pos_world: [wx0, wy1], uv: [u0, v1] },
                ]);
                image_draws.push((img.id, first_vert));
            }
        }
        let pane = &mut self.panes[pane_idx];
        pane.image_draws = image_draws;
        if !image_verts.is_empty() {
            if image_verts.len() > pane.image_quad_capacity {
                pane.image_quad_capacity = (image_verts.len() * 2).next_power_of_two();
                pane.image_quad_buf = self.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("img_quads"),
                    size: (pane.image_quad_capacity * std::mem::size_of::<PdfQuadVertex>()) as u64,
                    usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });
            }
            self.queue
                .write_buffer(&pane.image_quad_buf, 0, bytemuck::cast_slice(&image_verts));
        }

        // Committed strokes
        if controller.dirty_strokes || replay.is_some() {
            controller.dirty_strokes = false;
            self.scratch_under_v.clear();
            self.scratch_under_i.clear();
            self.scratch_over_v.clear();
            self.scratch_over_i.clear();

            self.panes[pane_idx].under_spans.clear();
            for (p_idx, page) in controller.document.pages.iter().enumerate() {
                let Some(rect) = controller
                    .document
                    .page_rect_for_mode(p_idx, controller.scroll_mode)
                else {
                    continue;
                };
                let origin = (rect.min_x, rect.min_y);
                let sticky_start = self.scratch_under_i.len() as u32;
                // Render sticky note background cards beneath all ink strokes so users can
                // draw directly on top of sticky notes (including outside the page bounds).
                for sticky in &page.sticky_notes {
                    let fill = sticky.color.fill_color();
                    let col = [fill.r, fill.g, fill.b, fill.a];
                    let x0 = origin.0 + sticky.rect.min_x;
                    let y0 = origin.1 + sticky.rect.min_y;
                    let x1 = origin.0 + sticky.rect.max_x;
                    let y1 = origin.1 + sticky.rect.max_y;
                    let base = self.scratch_under_v.len() as u32;
                    self.scratch_under_v.extend_from_slice(&[
                        StrokeVertex { pos_world: [x0, y0], color: col, edge_dist: 0.0, brush_kind: crate::tessellator::BRUSH_FILL },
                        StrokeVertex { pos_world: [x1, y0], color: col, edge_dist: 0.0, brush_kind: crate::tessellator::BRUSH_FILL },
                        StrokeVertex { pos_world: [x1, y1], color: col, edge_dist: 0.0, brush_kind: crate::tessellator::BRUSH_FILL },
                        StrokeVertex { pos_world: [x0, y1], color: col, edge_dist: 0.0, brush_kind: crate::tessellator::BRUSH_FILL },
                    ]);
                    self.scratch_under_i
                        .extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
                }
                let sticky_end = self.scratch_under_i.len() as u32;
                if sticky_end > sticky_start {
                    self.panes[pane_idx]
                        .under_spans
                        .push((sticky_start, sticky_end - sticky_start, false));
                }
                for stroke in &page.strokes {
                    let fill_start = self.scratch_under_i.len() as u32;
                    tessellate_shape_fill(
                        stroke,
                        origin,
                        &mut self.scratch_under_v,
                        &mut self.scratch_under_i,
                    );
                    let fill_end = self.scratch_under_i.len() as u32;
                    if fill_end > fill_start {
                        self.panes[pane_idx]
                            .under_spans
                            .push((fill_start, fill_end - fill_start, false));
                    }
                    if stroke.style.tool == StrokeTool::Highlighter {
                        let hl_start = self.scratch_under_i.len() as u32;
                        tessellate_stroke_with_replay(
                            stroke,
                            origin,
                            replay,
                            &mut self.scratch_under_v,
                            &mut self.scratch_under_i,
                        );
                        let hl_end = self.scratch_under_i.len() as u32;
                        if hl_end > hl_start {
                            self.panes[pane_idx]
                                .under_spans
                                .push((hl_start, hl_end - hl_start, true));
                        }
                    } else {
                        tessellate_stroke_with_replay(
                            stroke,
                            origin,
                            replay,
                            &mut self.scratch_over_v,
                            &mut self.scratch_over_i,
                        );
                    }
                }
            }
            self.panes[pane_idx].under_ink_mesh.upload(
                &self.device,
                &self.queue,
                "under_ink",
                &self.scratch_under_v,
                &self.scratch_under_i,
            );
            self.panes[pane_idx].over_ink_mesh.upload(
                &self.device,
                &self.queue,
                "over_ink",
                &self.scratch_over_v,
                &self.scratch_over_i,
            );
        }

        // Dynamic geometry (active stroke, lasso overlay, laser, zoom box, hover reticle)
        self.scratch_under_v.clear();
        self.scratch_under_i.clear();
        self.scratch_over_v.clear();
        self.scratch_over_i.clear();

        self.panes[pane_idx].dynamic_under_is_highlighter = false;
        if let Some(active) = &controller.active_stroke {
            if let Some(rect) = controller
                .document
                .page_rect_for_mode(active.page_index, controller.scroll_mode)
            {
                let origin = (rect.min_x, rect.min_y);
                let live_stroke_smoothed;
                let stroke_ref = if active.snapped_shape.is_none()
                    && active.stroke.style.note_brush
                    && active.stroke.style.tool == StrokeTool::Pen
                    && active.stroke.points.len() >= 3
                {
                    let mut cloned = active.stroke.clone();
                    cloned.points = ink_engine::smoothing::smooth_note_brush_points(
                        &active.stroke.points,
                        controller.note_brush_smoothing,
                    );
                    live_stroke_smoothed = cloned;
                    &live_stroke_smoothed
                } else {
                    &active.stroke
                };
                if stroke_ref.style.tool == StrokeTool::Highlighter {
                    self.panes[pane_idx].dynamic_under_is_highlighter = true;
                    tessellate_stroke(
                        stroke_ref,
                        origin,
                        &mut self.scratch_under_v,
                        &mut self.scratch_under_i,
                    );
                } else {
                    self.panes[pane_idx].dynamic_under_is_highlighter = false;
                    tessellate_stroke(
                        stroke_ref,
                        origin,
                        &mut self.scratch_over_v,
                        &mut self.scratch_over_i,
                    );
                }
            }
        }

        // Lasso overlay
        let lasso_page = controller
            .active_lasso_page
            .or_else(|| controller.selection.as_ref().map(|s| s.page_idx));
        if let Some(l_idx) = lasso_page {
            if let Some(rect) = controller
                .document
                .page_rect_for_mode(l_idx, controller.scroll_mode)
            {
                tessellate_lasso_overlay(
                    &controller.active_lasso_path,
                    controller.lasso_mode == LassoMode::Rectangular,
                    (rect.min_x, rect.min_y),
                    controller.selection.as_ref().map(|s| s.bounds),
                    controller.viewport.zoom,
                    &mut self.scratch_over_v,
                    &mut self.scratch_over_i,
                );
            }
        }

        // Zoom window source box indicator
        if controller.zoom_window.enabled {
            let z_idx = controller
                .zoom_window
                .page_idx
                .min(controller.document.pages.len().saturating_sub(1));
            if let Some(rect) = controller
                .document
                .page_rect_for_mode(z_idx, controller.scroll_mode)
            {
                tessellate_zoom_source_box(
                    (rect.min_x, rect.min_y),
                    controller.zoom_window.source_rect_pt,
                    controller.zoom_window.auto_advance_ratio,
                    controller.viewport.zoom,
                    &mut self.scratch_over_v,
                    &mut self.scratch_over_i,
                );
            }
        }

        // Laser pointer
        if controller.laser.current_pos.is_some() || !controller.laser.trail.is_empty() {
            tessellate_laser(
                &controller.laser,
                controller.viewport.zoom,
                &mut self.scratch_over_v,
                &mut self.scratch_over_i,
            );
        }

        // Eraser & hover reticle (keep eraser circle visible both on hover and active S Pen press)
        let screen_const_eraser_r = controller.eraser_radius_pt / controller.viewport.zoom.max(0.1);
        if let Some((wx, wy)) = controller.active_eraser_world_pos() {
            tessellate_hover_reticle(
                (wx, wy),
                screen_const_eraser_r,
                controller.palm_rejection.hover.tilt_rad,
                controller.palm_rejection.hover.orientation_rad,
                true,
                &mut self.scratch_over_v,
                &mut self.scratch_over_i,
            );
        } else if let Some((wx, wy)) = controller.hover_world_pos() {
            let eraser_active = controller.effective_tool() == ActiveTool::Eraser
                || controller.palm_rejection.hover.side_button_held;
            let radius = if eraser_active {
                screen_const_eraser_r
            } else {
                (controller.current_draw_style().width_pt * 0.5).max(3.5)
            };
            tessellate_hover_reticle(
                (wx, wy),
                radius,
                controller.palm_rejection.hover.tilt_rad,
                controller.palm_rejection.hover.orientation_rad,
                eraser_active,
                &mut self.scratch_over_v,
                &mut self.scratch_over_i,
            );
        }

        self.panes[pane_idx].dynamic_under_mesh.upload(
            &self.device,
            &self.queue,
            "dyn_under",
            &self.scratch_under_v,
            &self.scratch_under_i,
        );
        self.panes[pane_idx].dynamic_over_mesh.upload(
            &self.device,
            &self.queue,
            "dyn_over",
            &self.scratch_over_v,
            &self.scratch_over_i,
        );
    }

    fn draw_mesh_slice(rpass: &mut wgpu::RenderPass<'_>, mesh: &GpuMeshBuffers) {
        if mesh.index_count > 0 {
            rpass.set_vertex_buffer(0, mesh.vertex_buf.slice(..));
            rpass.set_index_buffer(mesh.index_buf.slice(..), wgpu::IndexFormat::Uint32);
            rpass.draw_indexed(0..mesh.index_count, 0, 0..1);
        }
    }

    fn draw_pane_region(
        &self,
        rpass: &mut wgpu::RenderPass<'_>,
        pane: &PaneGpuState,
        cam: &CameraSlot,
        region: Rect,
    ) {
        let rx = region.min_x.max(0.0);
        let ry = region.min_y.max(0.0);
        let rw = region.width().max(1.0).min(self.config.width as f32 - rx);
        let rh = region.height().max(1.0).min(self.config.height as f32 - ry);
        if rw < 1.0 || rh < 1.0 {
            return;
        }
        rpass.set_viewport(rx, ry, rw, rh, 0.0, 1.0);
        rpass.set_scissor_rect(rx as u32, ry as u32, rw as u32, rh as u32);

        if pane.page_count > 0 {
            rpass.set_pipeline(&self.paper_pipeline);
            rpass.set_bind_group(0, &cam.bind_group, &[]);
            rpass.set_vertex_buffer(0, pane.page_instance_buf.slice(..));
            rpass.draw(0..6, 0..pane.page_count);
        }

        if !pane.pdf_draws.is_empty() {
            rpass.set_pipeline(&self.pdf_pipeline);
            rpass.set_bind_group(0, &cam.bind_group, &[]);
            rpass.set_vertex_buffer(0, pane.pdf_quad_buf.slice(..));
            for (tile_key, first_vert) in &pane.pdf_draws {
                if let Some((_, tex_bg)) = self.pdf_textures.get(tile_key) {
                    rpass.set_bind_group(1, tex_bg, &[]);
                    rpass.draw(*first_vert..(*first_vert + 6), 0..1);
                }
            }
        }

        if !pane.image_draws.is_empty() {
            rpass.set_pipeline(&self.pdf_pipeline);
            rpass.set_bind_group(0, &cam.bind_group, &[]);
            rpass.set_vertex_buffer(0, pane.image_quad_buf.slice(..));
            for (img_id, first_vert) in &pane.image_draws {
                if let Some((_, tex_bg, _, _, _)) = self.image_textures.get(img_id) {
                    rpass.set_bind_group(1, tex_bg, &[]);
                    rpass.draw(*first_vert..(*first_vert + 6), 0..1);
                }
            }
        }

        if pane.under_ink_mesh.index_count > 0
            || pane.over_ink_mesh.index_count > 0
            || pane.dynamic_under_mesh.index_count > 0
            || pane.dynamic_over_mesh.index_count > 0
        {
            rpass.set_bind_group(0, &cam.bind_group, &[]);
            let mut stencil_ref: u32 = 1;
            if pane.under_ink_mesh.index_count > 0 {
                rpass.set_vertex_buffer(0, pane.under_ink_mesh.vertex_buf.slice(..));
                rpass.set_index_buffer(
                    pane.under_ink_mesh.index_buf.slice(..),
                    wgpu::IndexFormat::Uint32,
                );
                for &(start, count, is_hl) in &pane.under_spans {
                    if count == 0 {
                        continue;
                    }
                    if is_hl {
                        rpass.set_pipeline(&self.highlighter_pipeline);
                        rpass.set_stencil_reference(stencil_ref);
                        stencil_ref = if stencil_ref >= 255 { 1 } else { stencil_ref + 1 };
                    } else {
                        rpass.set_pipeline(&self.stroke_pipeline);
                    }
                    rpass.draw_indexed(start..(start + count), 0, 0..1);
                }
            }
            if pane.dynamic_under_mesh.index_count > 0 {
                if pane.dynamic_under_is_highlighter {
                    rpass.set_pipeline(&self.highlighter_pipeline);
                    rpass.set_stencil_reference(stencil_ref);
                } else {
                    rpass.set_pipeline(&self.stroke_pipeline);
                }
                Self::draw_mesh_slice(rpass, &pane.dynamic_under_mesh);
            }
            rpass.set_pipeline(&self.stroke_pipeline);
            Self::draw_mesh_slice(rpass, &pane.over_ink_mesh);
            Self::draw_mesh_slice(rpass, &pane.dynamic_over_mesh);
        }
    }

    /// Convenience single-controller render helper.
    pub fn render(&mut self, controller: &mut CanvasController, dt_secs: f32) -> Result<(), String> {
        let mut dummy_ws = SplitWorkspace::new(
            self.config.width as f32,
            self.config.height as f32,
            self.density,
        );
        std::mem::swap(&mut dummy_ws.primary, controller);
        let res = self.render_workspace(&mut dummy_ws, dt_secs);
        std::mem::swap(&mut dummy_ws.primary, controller);
        res
    }

    /// Renders a single or split-pane `SplitWorkspace` without Note Replay dimming.
    pub fn render_workspace(
        &mut self,
        workspace: &mut SplitWorkspace,
        dt_secs: f32,
    ) -> Result<(), String> {
        self.render_workspace_with_replay(workspace, None, dt_secs)
    }

    /// Renders a single or split-pane `SplitWorkspace` + Zoom Window Loupe + Note Replay + `egui` UI.
    pub fn render_workspace_with_replay(
        &mut self,
        workspace: &mut SplitWorkspace,
        replay: Option<&ReplayState>,
        dt_secs: f32,
    ) -> Result<(), String> {
        self.elapsed_secs += dt_secs.max(0.0) as f64;
        self.ui_state.record_frame_timing(dt_secs);

        let replay_now = replay.is_some();
        if self.last_replay_active && !replay_now {
            workspace.primary.dirty_strokes = true;
            workspace.secondary.dirty_strokes = true;
        }
        self.last_replay_active = replay_now;

        let total_w = self.config.width as f32;
        let total_h = self.config.height as f32;
        workspace.set_viewport_size(total_w, total_h, self.density);

        let screen_rect_dp = egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(total_w / self.density, total_h / self.density),
        );
        let mut raw_input = egui::RawInput {
            screen_rect: Some(screen_rect_dp),
            time: Some(self.elapsed_secs),
            events: std::mem::take(&mut self.pending_egui_events),
            ..Default::default()
        };
        {
            let root_vp = raw_input
                .viewports
                .entry(egui::ViewportId::ROOT)
                .or_default();
            root_vp.native_pixels_per_point = Some(self.density);
            root_vp.inner_rect = Some(screen_rect_dp);
        }

        let mut full_output = self.egui_ctx.run_pass(raw_input, |ctx| {
            build_phase3_ui(ctx, workspace, &mut self.ui_state, total_w, total_h);
        });
        let egui_ppp = full_output.pixels_per_point;

        for (id, image_deltas) in &full_output.textures_delta.set {
            for image_delta in image_deltas {
                self.egui_renderer
                    .update_texture(&self.device, &self.queue, *id, image_delta);
            }
        }
        let freed_textures = std::mem::take(&mut full_output.textures_delta.free);
        full_output.textures_delta.clear();

        let (left_r, right_opt) = workspace.pane_viewport_rects(total_w, total_h);
        self.prepare_pane(0, &mut workspace.primary, left_r, replay);
        if let Some(right_r) = right_opt {
            self.prepare_pane(1, &mut workspace.secondary, right_r, replay);
        }

        self.ui_state.last_vertex_count = self.panes[0].under_ink_mesh.vertex_count
            + self.panes[0].over_ink_mesh.vertex_count
            + self.panes[0].dynamic_over_mesh.vertex_count;

        if self.image_textures.len() > 64 {
            let mut active = std::collections::HashSet::new();
            for page in &workspace.primary.document.pages {
                for img in &page.images {
                    active.insert(img.id);
                }
            }
            if workspace.split_enabled {
                for page in &workspace.secondary.document.pages {
                    for img in &page.images {
                        active.insert(img.id);
                    }
                }
            }
            self.image_textures.retain(|id, _| active.contains(id));
        }

        let surface_texture = match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(tex)
            | wgpu::CurrentSurfaceTexture::Suboptimal(tex) => tex,
            wgpu::CurrentSurfaceTexture::Lost | wgpu::CurrentSurfaceTexture::Outdated => {
                self.surface.configure(&self.device, &self.config);
                for id in &freed_textures {
                    self.egui_renderer.free_texture(id);
                }
                return Ok(());
            }
            wgpu::CurrentSurfaceTexture::Timeout | wgpu::CurrentSurfaceTexture::Occluded => {
                for id in &freed_textures {
                    self.egui_renderer.free_texture(id);
                }
                return Ok(());
            }
            wgpu::CurrentSurfaceTexture::Validation => {
                for id in &freed_textures {
                    self.egui_renderer.free_texture(id);
                }
                return Err("Surface texture validation error".to_string());
            }
        };

        let view = surface_texture
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());

        let paint_jobs = self.egui_ctx.tessellate(full_output.shapes, egui_ppp);

        let screen_descriptor = egui_wgpu::ScreenDescriptor {
            size_in_pixels: [self.config.width, self.config.height],
            pixels_per_point: egui_ppp,
        };

        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("Notaphile Frame Encoder"),
            });

        let extra_cmds = self.egui_renderer.update_buffers(
            &self.device,
            &self.queue,
            &mut encoder,
            &paint_jobs,
            &screen_descriptor,
        );

        let clear_color = if self.ui_state.dark_mode {
            wgpu::Color {
                r: 0.055,
                g: 0.060,
                b: 0.072,
                a: 1.0,
            }
        } else {
            wgpu::Color {
                r: 0.875,
                g: 0.892,
                b: 0.918,
                a: 1.0,
            }
        };

        {
            let (color_view, resolve_target) = if let Some(msaa) = &self.msaa_view {
                (msaa, Some(&view))
            } else {
                (&view, None)
            };
            let mut rpass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Notaphile Main Pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: color_view,
                    depth_slice: None,
                    resolve_target,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(clear_color),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.stencil_view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Discard,
                    }),
                    stencil_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(0),
                        store: wgpu::StoreOp::Discard,
                    }),
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });

            self.draw_pane_region(&mut rpass, &self.panes[0], &self.panes[0].camera, left_r);
            if let Some(right_r) = right_opt {
                self.draw_pane_region(&mut rpass, &self.panes[1], &self.panes[1].camera, right_r);
            }
        }

        // Render Zoom Loupe(s) in a fresh render pass with cleared stencil so main-pane
        // highlighter stencil values cannot clip loupe highlighter strokes.
        let primary_loupe = workspace.primary.zoom_window.enabled;
        let secondary_loupe = right_opt.is_some() && workspace.secondary.zoom_window.enabled;
        if primary_loupe || secondary_loupe {
            let (color_view, resolve_target) = if let Some(msaa) = &self.msaa_view {
                (msaa, Some(&view))
            } else {
                (&view, None)
            };
            let mut lpass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Notaphile Loupe Pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: color_view,
                    depth_slice: None,
                    resolve_target,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.stencil_view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Discard,
                    }),
                    stencil_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(0),
                        store: wgpu::StoreOp::Discard,
                    }),
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            if primary_loupe {
                let lr = workspace
                    .primary
                    .zoom_window
                    .loupe_screen_rect(left_r.width(), left_r.height());
                let loupe_screen = Rect::from_xywh(left_r.min_x, lr.min_y, lr.width(), lr.height());
                self.draw_pane_region(
                    &mut lpass,
                    &self.panes[0],
                    &self.panes[0].loupe_camera,
                    loupe_screen,
                );
            }
            if let Some(right_r) = right_opt {
                if secondary_loupe {
                    let lr = workspace
                        .secondary
                        .zoom_window
                        .loupe_screen_rect(right_r.width(), right_r.height());
                    let loupe_screen =
                        Rect::from_xywh(right_r.min_x, lr.min_y, lr.width(), lr.height());
                    self.draw_pane_region(
                        &mut lpass,
                        &self.panes[1],
                        &self.panes[1].loupe_camera,
                        loupe_screen,
                    );
                }
            }
        }

        {
            let (color_view, resolve_target) = if let Some(msaa) = &self.msaa_view {
                (msaa, Some(&view))
            } else {
                (&view, None)
            };
            let mut rpass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Notaphile Egui Pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: color_view,
                    depth_slice: None,
                    resolve_target,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.stencil_view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Discard,
                    }),
                    stencil_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(0),
                        store: wgpu::StoreOp::Discard,
                    }),
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });

            // Reset full-screen viewport/scissor before rendering egui overlay
            rpass.set_viewport(0.0, 0.0, total_w, total_h, 0.0, 1.0);
            rpass.set_scissor_rect(0, 0, self.config.width, self.config.height);

            let mut static_rpass = rpass.forget_lifetime();
            self.egui_renderer
                .render(&mut static_rpass, &paint_jobs, &screen_descriptor);
        }

        let mut cmd_bufs = extra_cmds;
        cmd_bufs.push(encoder.finish());
        self.queue.submit(cmd_bufs);
        self.queue.present(surface_texture);

        for id in &freed_textures {
            self.egui_renderer.free_texture(id);
        }

        Ok(())
    }
}

/// Decoded static image or animated GIF returned by [`decode_image_or_gif`].
#[derive(Clone, Debug)]
pub struct DecodedImage {
    pub width_px: u32,
    pub height_px: u32,
    pub rgba_pixels: Vec<u8>,
    /// Delay in ms for frame 0 (`rgba_pixels`) when `anim_frames` is non-empty.
    pub first_frame_delay_ms: u32,
    /// Extra frames `(delay_ms, rgba_pixels)` for animated GIFs. Empty for static images.
    pub anim_frames: Vec<(u32, Vec<u8>)>,
}

const MAX_STATIC_DIM_PX: u32 = 1280;
const MAX_GIF_DIM_PX: u32 = 512;
const MAX_GIF_FRAMES: usize = 60;

/// Decodes PNG/JPEG/GIF image bytes (including animated GIFs) using pure Rust `image`.
/// Static images are capped to `1280px` longest side; animated GIFs are capped to `640px`
/// and `120` frames to stay within mobile GPU texture & RAM budgets.
pub fn decode_image_or_gif(bytes: &[u8]) -> Result<DecodedImage, String> {
    let is_gif = bytes.len() >= 6 && (&bytes[..6] == b"GIF87a" || &bytes[..6] == b"GIF89a");
    if is_gif {
        use image::AnimationDecoder;
        let decoder = image::codecs::gif::GifDecoder::new(std::io::Cursor::new(bytes))
            .map_err(|e| format!("gif decode failed: {e}"))?;
        let mut frames = Vec::new();
        let mut target_size: Option<(u32, u32)> = None;
        for frame_res in decoder.into_frames().take(MAX_GIF_FRAMES) {
            let frame = frame_res.map_err(|e| format!("gif frame decode failed: {e}"))?;
            let (numer, denom) = frame.delay().numer_denom_ms();
            let raw_delay = if denom == 0 { 100 } else { numer / denom };
            let delay_ms = if raw_delay == 0 {
                100
            } else {
                raw_delay.clamp(20, 5000)
            };
            let buf = frame.into_buffer();
            let (orig_w, orig_h) = buf.dimensions();
            let rgba = if orig_w > MAX_GIF_DIM_PX || orig_h > MAX_GIF_DIM_PX {
                let resized = image::DynamicImage::ImageRgba8(buf)
                    .resize(MAX_GIF_DIM_PX, MAX_GIF_DIM_PX, image::imageops::FilterType::Triangle)
                    .to_rgba8();
                target_size = Some(resized.dimensions());
                resized.into_raw()
            } else {
                target_size = Some((orig_w, orig_h));
                buf.into_raw()
            };
            frames.push((delay_ms, rgba));
        }
        if let Some((first_delay, first_rgba)) = frames.first().cloned() {
            let (w, h) = target_size.unwrap_or((1, 1));
            let anim_frames = if frames.len() > 1 {
                frames.into_iter().skip(1).collect()
            } else {
                Vec::new()
            };
            return Ok(DecodedImage {
                width_px: w.max(1),
                height_px: h.max(1),
                rgba_pixels: first_rgba,
                first_frame_delay_ms: if anim_frames.is_empty() { 0 } else { first_delay },
                anim_frames,
            });
        }
    }

    let mut dyn_img =
        image::load_from_memory(bytes).map_err(|e| format!("image decode failed: {e}"))?;
    if dyn_img.width() > MAX_STATIC_DIM_PX || dyn_img.height() > MAX_STATIC_DIM_PX {
        dyn_img = dyn_img.resize(
            MAX_STATIC_DIM_PX,
            MAX_STATIC_DIM_PX,
            image::imageops::FilterType::Triangle,
        );
    }
    let rgba = dyn_img.to_rgba8();
    let (w, h) = rgba.dimensions();
    Ok(DecodedImage {
        width_px: w,
        height_px: h,
        rgba_pixels: rgba.into_raw(),
        first_frame_delay_ms: 0,
        anim_frames: Vec::new(),
    })
}

/// Decodes PNG/JPEG/GIF image bytes into `(width_px, height_px, rgba_pixels)` using pure Rust `image`,
/// capping the longest side to `1280px` so large camera-roll photos stay within GPU texture & RAM budgets.
pub fn decode_image_bytes(bytes: &[u8]) -> Result<(u32, u32, Vec<u8>), String> {
    let decoded = decode_image_or_gif(bytes)?;
    Ok((decoded.width_px, decoded.height_px, decoded.rgba_pixels))
}
