use eframe::egui;
use eframe::egui_wgpu;
use eframe::wgpu;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct MaskUniforms {
    size_px: [f32; 2],
    radius_px: f32,
    _pad: f32,
}

const G2_MASK_WGSL: &str = r#"
struct MaskUniforms {
    size_px: vec2<f32>,
    radius_px: f32,
    _pad: f32,
};

@group(0) @binding(0)
var<uniform> u: MaskUniforms;

@vertex
fn vs_main(@builtin(vertex_index) vid: u32) -> @builtin(position) vec4<f32> {
    var pos = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -1.0),
        vec2<f32>(3.0, -1.0),
        vec2<f32>(-1.0, 3.0),
    );
    return vec4<f32>(pos[vid], 0.0, 1.0);
}

@fragment
fn fs_main(@builtin(position) frag: vec4<f32>) -> @location(0) vec4<f32> {
    let half = u.size_px * 0.5;
    let r = min(u.radius_px, min(half.x, half.y));
    let p = abs(frag.xy - half) - (half - vec2<f32>(r, r));
    if (p.x <= 0.0 || p.y <= 0.0) {
        discard;
    }
    let inv_r = 1.0 / max(r, 1.0);
    let nx = p.x * inv_r;
    let ny = p.y * inv_r;
    let lp = pow(pow(nx, 4.6) + pow(ny, 4.6), 1.0 / 4.6);
    let dist = (lp - 1.0) * r;
    let coverage = 1.0 - smoothstep(-0.75, 0.75, dist);
    return vec4<f32>(0.0, 0.0, 0.0, coverage);
}
"#;

struct WindowCornerMaskState {
    pipeline: wgpu::RenderPipeline,
    uniform_buf: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
}

impl WindowCornerMaskState {
    fn new(
        device: &wgpu::Device,
        target_format: wgpu::TextureFormat,
        surface_msaa_samples: u32,
    ) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("railbench_window_g2_mask_shader"),
            source: wgpu::ShaderSource::Wgsl(G2_MASK_WGSL.into()),
        });

        let uniform_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("railbench_window_g2_mask_uniforms"),
            size: std::mem::size_of::<MaskUniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("railbench_window_g2_mask_bgl"),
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

        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("railbench_window_g2_mask_bg"),
            layout: &bgl,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: uniform_buf.as_entire_binding(),
            }],
        });

        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("railbench_window_g2_mask_layout"),
            bind_group_layouts: &[&bgl],
            push_constant_ranges: &[],
        });

        // Multiply existing framebuffer RGB and Alpha by fragment coverage (0 outside squircle, 1 inside).
        let mul_by_src_alpha = wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::Zero,
            dst_factor: wgpu::BlendFactor::SrcAlpha,
            operation: wgpu::BlendOperation::Add,
        };

        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("railbench_window_g2_mask_pipeline"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                buffers: &[],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: target_format,
                    blend: Some(wgpu::BlendState {
                        color: mul_by_src_alpha,
                        alpha: mul_by_src_alpha,
                    }),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState {
                count: surface_msaa_samples.max(1),
                mask: !0,
                alpha_to_coverage_enabled: false,
            },
            multiview: None,
            cache: None,
        });

        Self {
            pipeline,
            uniform_buf,
            bind_group,
        }
    }
}

struct WindowCornerMaskCallback {
    radius_points: f32,
}

impl egui_wgpu::CallbackTrait for WindowCornerMaskCallback {
    fn prepare(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        screen_descriptor: &egui_wgpu::ScreenDescriptor,
        _egui_encoder: &mut wgpu::CommandEncoder,
        callback_resources: &mut egui_wgpu::CallbackResources,
    ) -> Vec<wgpu::CommandBuffer> {
        let state = callback_resources
            .entry::<WindowCornerMaskState>()
            .or_insert_with(|| {
                WindowCornerMaskState::new(
                    device,
                    wgpu::TextureFormat::Bgra8Unorm,
                    crate::viewer3d::WINDOW_MSAA_SAMPLES,
                )
            });

        let uniforms = MaskUniforms {
            size_px: [
                screen_descriptor.size_in_pixels[0] as f32,
                screen_descriptor.size_in_pixels[1] as f32,
            ],
            radius_px: self.radius_points * screen_descriptor.pixels_per_point,
            _pad: 0.0,
        };
        queue.write_buffer(&state.uniform_buf, 0, bytemuck::bytes_of(&uniforms));
        Vec::new()
    }

    fn paint(
        &self,
        _info: egui::PaintCallbackInfo,
        render_pass: &mut wgpu::RenderPass<'static>,
        callback_resources: &egui_wgpu::CallbackResources,
    ) {
        if let Some(state) = callback_resources.get::<WindowCornerMaskState>() {
            render_pass.set_pipeline(&state.pipeline);
            render_pass.set_bind_group(0, &state.bind_group, &[]);
            render_pass.draw(0..3, 0..1);
        }
    }
}

pub fn init_window_corner_mask(cc: &eframe::CreationContext<'_>, surface_msaa_samples: u32) {
    if let Some(render_state) = &cc.wgpu_render_state {
        let mut res = render_state.renderer.write();
        let state = WindowCornerMaskState::new(
            &render_state.device,
            render_state.target_format,
            surface_msaa_samples,
        );
        res.callback_resources.insert(state);
    }
}

/// Masks the 4 outer corners of a frameless transparent window to a true G2-continuous squircle
/// by punching transparent alpha (`rgba(0, 0, 0, 0)`) outside the curve on the GPU.
pub fn paint_window_g2_mask(ctx: &egui::Context, radius_points: f32) {
    if cfg!(target_os = "macos") || !crate::viewer3d::is_wgpu_renderer_active() {
        return;
    }
    let is_max_or_full = ctx.input(|i| {
        i.viewport().maximized.unwrap_or(false) || i.viewport().fullscreen.unwrap_or(false)
    });
    if is_max_or_full {
        return;
    }
    let screen = ctx.screen_rect();
    if screen.width() < 64.0 || screen.height() < 64.0 {
        return;
    }
    let painter = ctx.layer_painter(egui::LayerId::new(
        egui::Order::Foreground,
        egui::Id::new("railbench_window_g2_mask"),
    ));
    painter.add(egui_wgpu::Callback::new_paint_callback(
        screen,
        WindowCornerMaskCallback { radius_points },
    ));
}
