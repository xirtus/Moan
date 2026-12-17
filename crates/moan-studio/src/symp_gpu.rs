//! GPU-accelerated `wgpu` / WGSL Liquid Glass, Photoreal Hardware Chassis, and Phosphor
//! CRT/OLED Scope renderer for Project SYMP inside Moan Studio.
//!
//! Runs natively on Metal (macOS), DX12/GL (Windows), and Vulkan/GL (Linux) via `egui_wgpu`,
//! with zero per-frame GPU buffer allocations and automatic fallback to 2D `egui` rendering
//! when running headless or without a `wgpu` render state.

use eframe::egui_wgpu::{self, CallbackResources, CallbackTrait, RenderState, ScreenDescriptor};
use eframe::wgpu;
use egui::{PaintCallbackInfo, Rect};
use moan_symp::{ChassisMaterial, DisplayWidget, FaceplateTheme};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

const MAX_DRAWS_PER_FRAME: u64 = 64;
const UNIFORM_STRIDE: u64 = 256; // 256-byte aligned for all Metal/Vulkan/DX12/GL adapters

static GPU_READY: AtomicBool = AtomicBool::new(false);

/// Returns `true` when the `wgpu` SYMP shader pipeline was initialized at startup.
#[inline]
pub fn is_available() -> bool {
    GPU_READY.load(Ordering::Relaxed)
}

/// Registers the SYMP WGSL shader pipeline in `eframe`'s `wgpu` callback resources.
/// Safe to call with `None` (headless / software fallback).
pub fn init(render_state: Option<&RenderState>) {
    let Some(rs) = render_state else {
        return;
    };
    crate::symp_faceplates::moan_vox::init(rs);
    let device = &rs.device;
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("symp_liquid_glass_shader"),
        source: wgpu::ShaderSource::Wgsl(SYMP_SHADER_WGSL.into()),
    });

    let uniform_buf = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("symp_gpu_uniforms"),
        size: MAX_DRAWS_PER_FRAME * UNIFORM_STRIDE,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });

    let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("symp_gpu_bgl"),
        entries: &[wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: true,
                min_binding_size: wgpu::BufferSize::new(112),
            },
            count: None,
        }],
    });

    let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("symp_gpu_bg"),
        layout: &bind_group_layout,
        entries: &[wgpu::BindGroupEntry {
            binding: 0,
            resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                buffer: &uniform_buf,
                offset: 0,
                size: wgpu::BufferSize::new(112),
            }),
        }],
    });

    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("symp_gpu_pipeline_layout"),
        bind_group_layouts: &[Some(&bind_group_layout)],
        immediate_size: 0,
    });

    let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("symp_gpu_pipeline"),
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
                format: rs.target_format,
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
        multiview_mask: None,
        cache: None,
    });

    rs.renderer.write().callback_resources.insert(SympGpuResources {
        pipeline,
        bind_group,
        uniform_buf,
        next_slot: AtomicU32::new(0),
    });
    GPU_READY.store(true, Ordering::Relaxed);
}

struct SympGpuResources {
    pipeline: wgpu::RenderPipeline,
    bind_group: wgpu::BindGroup,
    uniform_buf: wgpu::Buffer,
    next_slot: AtomicU32,
}

#[derive(Clone, Copy)]
struct SympUniforms {
    bg_color: [f32; 4],
    accent1: [f32; 4],
    accent2: [f32; 4],
    glass_glow: [f32; 4],
    params_a: [f32; 4], // time, mode (0=chassis, 1=scope), material_id, display_id
    params_b: [f32; 4], // p0, p1, p2, p3
    params_c: [f32; 4], // specular_alpha, wood_cheeks, aspect, corner_radius_norm
}

impl SympUniforms {
    fn to_bytes(&self) -> [u8; 112] {
        let mut out = [0u8; 112];
        let arrays = [
            self.bg_color,
            self.accent1,
            self.accent2,
            self.glass_glow,
            self.params_a,
            self.params_b,
            self.params_c,
        ];
        let mut off = 0usize;
        for arr in arrays {
            for f in arr {
                out[off..off + 4].copy_from_slice(&f.to_ne_bytes());
                off += 4;
            }
        }
        out
    }
}

struct SympCallback {
    uniforms: SympUniforms,
    slot: AtomicU32,
}

impl CallbackTrait for SympCallback {
    fn prepare(
        &self,
        _device: &wgpu::Device,
        queue: &wgpu::Queue,
        _screen_descriptor: &ScreenDescriptor,
        _egui_encoder: &mut wgpu::CommandEncoder,
        callback_resources: &mut CallbackResources,
    ) -> Vec<wgpu::CommandBuffer> {
        if let Some(res) = callback_resources.get::<SympGpuResources>() {
            let slot = res.next_slot.fetch_add(1, Ordering::Relaxed) % (MAX_DRAWS_PER_FRAME as u32);
            self.slot.store(slot, Ordering::Relaxed);
            let offset = (slot as u64) * UNIFORM_STRIDE;
            queue.write_buffer(&res.uniform_buf, offset, &self.uniforms.to_bytes());
        }
        Vec::new()
    }

    fn paint(
        &self,
        _info: PaintCallbackInfo,
        render_pass: &mut wgpu::RenderPass<'static>,
        callback_resources: &CallbackResources,
    ) {
        if let Some(res) = callback_resources.get::<SympGpuResources>() {
            let slot = self.slot.load(Ordering::Relaxed);
            let dyn_offset = (slot as u32) * (UNIFORM_STRIDE as u32);
            render_pass.set_pipeline(&res.pipeline);
            render_pass.set_bind_group(0, &res.bind_group, &[dyn_offset]);
            render_pass.draw(0..6, 0..1);
        }
    }
}

fn material_id(m: ChassisMaterial) -> f32 {
    match m {
        ChassisMaterial::WalnutAndObsidian => 0.0,
        ChassisMaterial::BrushedTitaniumGlass => 1.0,
        ChassisMaterial::CreamJapaneseAbs => 2.0,
        ChassisMaterial::TolexAndChrome => 3.0,
        ChassisMaterial::StudioRackSteel => 4.0,
        ChassisMaterial::AnodizedCrimson => 5.0,
        ChassisMaterial::MidnightSapphire => 6.0,
        ChassisMaterial::WarmBronzeAcoustic => 7.0,
    }
}

fn display_id(d: DisplayWidget) -> f32 {
    match d {
        DisplayWidget::PhosphorOscilloscope => 0.0,
        DisplayWidget::SpectrumAnalyzer32 => 1.0,
        DisplayWidget::ApuFiveChannelMeter => 2.0,
        DisplayWidget::SpatialRadarXY => 3.0,
        DisplayWidget::TapeHeadReel => 4.0,
        DisplayWidget::FilterResponseCurve => 5.0,
        DisplayWidget::GainReductionVu => 6.0,
        DisplayWidget::StepSequencer16 => 7.0,
        DisplayWidget::GrainCloudWaveform => 8.0,
        DisplayWidget::DualEnvelopeCurve => 9.0,
    }
}

/// Returns an `egui::Shape` that paints the GPU-accelerated photoreal hardware chassis &
/// Liquid Glass bezel inside `rect` (ideal for `painter.set(bg_idx, ...)` behind controls).
pub fn chassis_shape(rect: Rect, theme: &FaceplateTheme, time_sec: f32) -> egui::Shape {
    if !is_available() || rect.width() < 4.0 || rect.height() < 4.0 {
        return egui::Shape::Noop;
    }
    let aspect = rect.width() / rect.height().max(1.0);
    let cb = SympCallback {
        uniforms: SympUniforms {
            bg_color: theme.faceplate_bg.to_f32_array(),
            accent1: theme.primary_accent.to_f32_array(),
            accent2: theme.secondary_accent.to_f32_array(),
            glass_glow: theme.liquid_glass.border_glow.to_f32_array(),
            params_a: [time_sec, 0.0, material_id(theme.material), 0.0],
            params_b: [0.0, 0.0, 0.0, 0.0],
            params_c: [
                theme.liquid_glass.specular_alpha,
                if theme.wood_cheeks { 1.0 } else { 0.0 },
                aspect,
                10.0 / rect.height().max(20.0),
            ],
        },
        slot: AtomicU32::new(0),
    };
    egui::Shape::Callback(egui_wgpu::Callback::new_paint_callback(rect, cb))
}

/// Paints the GPU-accelerated animated Phosphor CRT / OLED hero display inside `rect`.
pub fn paint_hero_scope(
    ui: &egui::Ui,
    rect: Rect,
    theme: &FaceplateTheme,
    time_sec: f32,
    params: &[f32],
) {
    if !is_available() || rect.width() < 4.0 || rect.height() < 4.0 {
        return;
    }
    let aspect = rect.width() / rect.height().max(1.0);
    let p0 = params.first().copied().unwrap_or(0.5);
    let p1 = params.get(1).copied().unwrap_or(0.35);
    let p2 = params.get(2).copied().unwrap_or(0.6);
    let p3 = params.get(3).copied().unwrap_or(0.4);
    let cb = SympCallback {
        uniforms: SympUniforms {
            bg_color: theme.faceplate_bg.to_f32_array(),
            accent1: theme.primary_accent.to_f32_array(),
            accent2: theme.secondary_accent.to_f32_array(),
            glass_glow: theme.liquid_glass.border_glow.to_f32_array(),
            params_a: [
                time_sec,
                1.0,
                material_id(theme.material),
                display_id(theme.hero_display),
            ],
            params_b: [p0, p1, p2, p3],
            params_c: [
                theme.liquid_glass.specular_alpha,
                0.0,
                aspect,
                6.0 / rect.height().max(12.0),
            ],
        },
        slot: AtomicU32::new(0),
    };
    ui.painter()
        .add(egui_wgpu::Callback::new_paint_callback(rect, cb));
}

const SYMP_SHADER_WGSL: &str = r#"
struct Uniforms {
    bg_color: vec4<f32>,
    accent1: vec4<f32>,
    accent2: vec4<f32>,
    glass_glow: vec4<f32>,
    params_a: vec4<f32>, // time, mode, material_id, display_id
    params_b: vec4<f32>, // p0, p1, p2, p3
    params_c: vec4<f32>, // specular_alpha, wood_cheeks, aspect, corner_r
};

@group(0) @binding(0)
var<uniform> u: Uniforms;

struct VsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) vi: u32) -> VsOut {
    var positions = array<vec2<f32>, 6>(
        vec2<f32>(-1.0, -1.0),
        vec2<f32>( 1.0, -1.0),
        vec2<f32>( 1.0,  1.0),
        vec2<f32>(-1.0, -1.0),
        vec2<f32>( 1.0,  1.0),
        vec2<f32>(-1.0,  1.0),
    );
    var uvs = array<vec2<f32>, 6>(
        vec2<f32>(0.0, 1.0),
        vec2<f32>(1.0, 1.0),
        vec2<f32>(1.0, 0.0),
        vec2<f32>(0.0, 1.0),
        vec2<f32>(1.0, 0.0),
        vec2<f32>(0.0, 0.0),
    );
    var out: VsOut;
    out.pos = vec4<f32>(positions[vi], 0.0, 1.0);
    out.uv = uvs[vi];
    return out;
}

fn hash12(p: vec2<f32>) -> f32 {
    let p3 = fract(vec3<f32>(p.xyx) * 0.1031);
    let d = dot(p3, p3.yzx + 33.33);
    return fract((p3.x + p3.y) * d);
}

fn sd_rounded_box(p: vec2<f32>, b: vec2<f32>, r: f32) -> f32 {
    let q = abs(p) - b + vec2<f32>(r, r);
    return length(max(q, vec2<f32>(0.0, 0.0))) + min(max(q.x, q.y), 0.0) - r;
}

fn render_chassis(uv: vec2<f32>) -> vec4<f32> {
    let aspect = u.params_c.z;
    let p = (uv - vec2<f32>(0.5, 0.5)) * vec2<f32>(aspect, 1.0);
    let half_sz = vec2<f32>(0.5 * aspect, 0.5);
    let r = clamp(u.params_c.w, 0.005, 0.12);
    let d = sd_rounded_box(p, half_sz, r);
    let alpha = 1.0 - smoothstep(-0.004, 0.004, d);
    if (alpha <= 0.001) {
        return vec4<f32>(0.0, 0.0, 0.0, 0.0);
    }

    var col = u.bg_color.rgb;
    let mat = u.params_a.z;

    // Overhead studio lighting gradient + subtle depth vignette
    let top_light = mix(1.10, 0.88, uv.y);
    let radial = 1.0 - 0.16 * dot(uv - vec2<f32>(0.5, 0.35), uv - vec2<f32>(0.5, 0.35));
    col = col * top_light * radial;

    // Procedural material surface micro-grain
    if (mat < 1.5 || (mat > 3.5 && mat < 5.5)) {
        // Anisotropic horizontal brushed metal sheen
        let streak = hash12(vec2<f32>(floor(uv.y * 420.0), floor(uv.x * 24.0))) - 0.5;
        let sheen = sin(uv.x * 6.28318 + uv.y * 1.4) * 0.025;
        col = col + vec3<f32>(streak * 0.028 + sheen);
    } else if (mat < 2.5) {
        // 1983 Japanese Cream ABS subtle warm matte speckle + burgundy top pinstripe
        let grain = (hash12(floor(uv * 320.0)) - 0.5) * 0.018;
        col = col + vec3<f32>(grain);
        let stripe = smoothstep(0.014, 0.009, abs(uv.y - 0.125));
        col = mix(col, u.accent1.rgb, stripe * 0.65);
    } else if (mat < 3.5) {
        // Textured vintage amp tolex pebble
        let pebble = sin(uv.x * 260.0) * sin(uv.y * 180.0) * 0.022;
        col = col + vec3<f32>(pebble);
    } else {
        // Midnight Sapphire / Warm Bronze optical sheen
        let glass_band = exp(-pow((uv.y - 0.18 + uv.x * 0.12) * 5.5, 2.0));
        col = col + u.accent1.rgb * glass_band * 0.08;
    }

    // SexOS Liquid Glass top specular highlight & rim refraction
    let spec = clamp(u.params_c.x, 0.0, 1.0);
    let top_glaze = exp(-uv.y * 9.0) * (0.06 + 0.14 * spec);
    col = col + vec3<f32>(top_glaze);

    // Subtle glowing Liquid Glass hairline border
    let rim = smoothstep(-0.014, -0.002, d) * alpha;
    col = mix(col, u.glass_glow.rgb, rim * (0.45 + 0.4 * spec));

    // Procedural walnut / spruce wood end-cheeks
    if (u.params_c.y > 0.5) {
        let cheek_w = 0.022;
        let in_left = uv.x < cheek_w;
        let in_right = uv.x > (1.0 - cheek_w);
        if (in_left || in_right) {
            let lx = select((1.0 - uv.x) / cheek_w, uv.x / cheek_w, in_left);
            let grain = sin(uv.y * 90.0 + sin(uv.x * 400.0) * 1.6) * 0.5 + 0.5;
            let wood_dark = vec3<f32>(0.24, 0.13, 0.06);
            let wood_hi = vec3<f32>(0.42, 0.24, 0.11);
            var wcol = mix(wood_dark, wood_hi, grain * 0.65 + (1.0 - lx) * 0.25);
            // Soft inner bevel shadow where wood meets metal chassis
            wcol = wcol * mix(0.75, 1.05, smoothstep(0.0, 0.8, 1.0 - lx));
            col = wcol;
        }
    }

    return vec4<f32>(col, alpha);
}

fn render_scope(uv: vec2<f32>) -> vec4<f32> {
    let aspect = u.params_c.z;
    let p = (uv - vec2<f32>(0.5, 0.5)) * vec2<f32>(aspect, 1.0);
    let half_sz = vec2<f32>(0.5 * aspect, 0.5);
    let r = clamp(u.params_c.w, 0.02, 0.18);
    let d = sd_rounded_box(p, half_sz, r);
    let alpha = 1.0 - smoothstep(-0.01, 0.01, d);
    if (alpha <= 0.001) {
        return vec4<f32>(0.0, 0.0, 0.0, 0.0);
    }

    let t = u.params_a.x;
    let disp = u.params_a.w;
    let p0 = fract(abs(u.params_b.x) + 0.17);
    let p1 = fract(abs(u.params_b.y) + 0.31);
    let p2 = fract(abs(u.params_b.z) + 0.53);

    // Deep dark OLED / CRT phosphor glass background
    var col = vec3<f32>(0.032, 0.044, 0.068);
    // Recessed screen vignette
    let vig = 1.0 - 0.32 * dot(uv - vec2<f32>(0.5, 0.5), uv - vec2<f32>(0.5, 0.5));
    col = col * vig;

    // Fine CRT scanlines + faint graticule grid
    let scan = 0.94 + 0.06 * sin(uv.y * 190.0);
    col = col * scan;
    let gx = smoothstep(0.012, 0.0, abs(fract(uv.x * 8.0) - 0.5) * 0.5);
    let gy = smoothstep(0.020, 0.0, abs(fract(uv.y * 4.0) - 0.5) * 0.5);
    col = col + (u.accent1.rgb * 0.06) * max(gx, gy);

    let c1 = u.accent1.rgb;
    let c2 = u.accent2.rgb;

    if (disp > 0.5 && disp < 2.5) {
        // SpectrumAnalyzer32 (disp=1) or ApuFiveChannelMeter (disp=2)
        let bars = select(32.0, 5.0, disp > 1.5);
        let bi = floor(uv.x * bars);
        let bx = fract(uv.x * bars);
        let gap = smoothstep(0.08, 0.16, bx) * smoothstep(0.92, 0.84, bx);
        let norm_i = bi / bars;
        let h = 0.18 + 0.66 * abs(sin(norm_i * 7.0 + t * 2.2 + p0 * 6.0) * cos(norm_i * 3.1 - t * 1.4 + p1 * 4.0));
        let bar_y = 1.0 - uv.y;
        let inside = step(bar_y, h) * gap;
        let cap = exp(-abs(bar_y - h) * 32.0) * gap;
        let bar_col = mix(c1, c2, smoothstep(0.35, 0.85, bar_y));
        col = col + bar_col * inside * 0.85 + bar_col * cap * 0.75;
    } else if (disp > 2.5 && disp < 3.5) {
        // SpatialRadarXY: rotating sonar sweep + glowing azimuth beacon
        let rp = (uv - vec2<f32>(0.5, 0.5)) * vec2<f32>(aspect, 1.0);
        let rad = length(rp);
        let rings = exp(-abs(rad - 0.22) * 55.0) + exp(-abs(rad - 0.40) * 55.0);
        col = col + c1 * rings * 0.35;
        let ang = atan2(rp.y, rp.x);
        let sweep = fract((ang / 6.28318) - t * 0.35);
        let cone = exp(-sweep * 6.0) * step(rad, 0.42);
        col = col + c1 * cone * 0.32;
        let dot_pos = vec2<f32>(cos(t * 1.3 + p0 * 6.0) * 0.28, sin(t * 1.7 + p1 * 6.0) * 0.24);
        let beacon = exp(-length(rp - dot_pos) * 26.0);
        col = col + mix(c1, c2, 0.4) * beacon * 1.4;
    } else if (disp > 3.5 && disp < 4.5) {
        // TapeHeadReel: twin rotating spoked magnetic tape reels
        let rp = (uv - vec2<f32>(0.5, 0.5)) * vec2<f32>(aspect, 1.0);
        for (var i = 0; i < 2; i = i + 1) {
            let cx = select(0.55, -0.55, i == 0);
            let q = rp - vec2<f32>(cx, 0.0);
            let rd = length(q);
            let rim_r = exp(-abs(rd - 0.34) * 50.0) + exp(-abs(rd - 0.11) * 50.0);
            let a = atan2(q.y, q.x) + t * (1.8 + p0 * 2.0);
            let spokes = smoothstep(0.86, 0.98, cos(a * 3.0)) * step(0.11, rd) * step(rd, 0.34);
            col = col + mix(c1, c2, f32(i) * 0.35) * (rim_r * 0.8 + spokes * 0.55);
        }
    } else {
        // Glowing Phosphor Oscilloscope / Filter / Granular Wave with exponential bloom
        let env = sin(uv.x * 3.14159);
        let freq1 = 2.5 + p0 * 5.0;
        let freq2 = 5.5 + p1 * 6.0;
        let wave1 = 0.5 - (sin(uv.x * 6.28318 * freq1 - t * 3.2) * 0.22 + cos(uv.x * 6.28318 * freq2 + t * 2.1) * 0.11) * env;
        let wave2 = 0.5 - (sin(uv.x * 6.28318 * (freq1 * 0.5) + t * 1.7 + p2 * 4.0) * 0.18) * env;
        let dist1 = abs(uv.y - wave1);
        let dist2 = abs(uv.y - wave2);
        let core1 = exp(-dist1 * 75.0);
        let bloom1 = exp(-dist1 * 14.0) * 0.42;
        let core2 = exp(-dist2 * 55.0) * 0.55;
        let bloom2 = exp(-dist2 * 12.0) * 0.22;
        col = col + c1 * (core1 + bloom1) + c2 * (core2 + bloom2);
    }

    // Subtle top glass reflection + bezel rim
    let glass_hi = exp(-uv.y * 12.0) * 0.09;
    let rim = smoothstep(-0.025, -0.004, d);
    col = col + vec3<f32>(glass_hi) + c1 * rim * 0.38;

    return vec4<f32>(col, alpha);
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    if (u.params_a.y < 0.5) {
        return render_chassis(in.uv);
    } else {
        return render_scope(in.uv);
    }
}
"#;
