// SPDX-License-Identifier: GPL-3.0-only
//! Resource-frugal `wgpu` / WGSL renderer and automatic 2D `egui::Painter` fallback
//! for EuropaRack's West Coast modular faceplates, vactrol LEDs, phosphor oscilloscope,
//! and analytical catenary patch cables.
//!
//! Architecture mirrors `symp_gpu.rs`: pre-allocated `UNIFORM_STRIDE = 256` dynamic-offset
//! uniform ring (`MAX_MODULAR_DRAWS = 128`) with **zero** per-frame GPU buffer, texture, or
//! pipeline allocations, single-pass analytical SDF shaders, and idle-friendly redraw gating.

use eframe::egui_wgpu::{self, CallbackResources, CallbackTrait, RenderState, ScreenDescriptor};
use eframe::wgpu;
use egui::{pos2, vec2, Color32, CornerRadius, PaintCallbackInfo, Pos2, Rect, Shape, Stroke, StrokeKind};
use moan_modular::ScopeTelemetrySnapshot;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

pub const MAX_MODULAR_DRAWS: u64 = 128;
pub const UNIFORM_STRIDE: u64 = 256;
const UNIFORM_BYTES: usize = 208; // 13 * vec4<f32> = 208 bytes (<= 256 stride, 16-byte aligned)
const SKIP_SLOT: u32 = u32::MAX;

static GPU_READY: AtomicBool = AtomicBool::new(false);

/// Returns `true` when the `wgpu` modular shader pipeline was initialized at startup.
#[inline]
pub fn is_available() -> bool {
    GPU_READY.load(Ordering::Relaxed)
}

/// West Coast & Eurorack faceplate material presets.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum FaceplateStyle {
    #[default]
    ObsidianBlack,
    AnodizedAluminum,
    ChampagneGold,
}

impl FaceplateStyle {
    pub const ALL: [Self; 3] = [
        Self::ObsidianBlack,
        Self::AnodizedAluminum,
        Self::ChampagneGold,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::ObsidianBlack => "Matte Obsidian",
            Self::AnodizedAluminum => "Anodized Aluminum",
            Self::ChampagneGold => "Champagne Gold",
        }
    }

    #[inline]
    fn shader_id(self) -> f32 {
        match self {
            Self::AnodizedAluminum => 0.0,
            Self::ObsidianBlack => 1.0,
            Self::ChampagneGold => 2.0,
        }
    }

    #[inline]
    pub fn base_color(self, dark_room: bool) -> Color32 {
        match (self, dark_room) {
            (Self::AnodizedAluminum, false) => Color32::from_rgb(0xb8, 0xbe, 0xc8),
            (Self::AnodizedAluminum, true) => Color32::from_rgb(0x36, 0x3a, 0x42),
            (Self::ObsidianBlack, false) => Color32::from_rgb(0x1f, 0x21, 0x27),
            (Self::ObsidianBlack, true) => Color32::from_rgb(0x14, 0x15, 0x1a),
            (Self::ChampagneGold, false) => Color32::from_rgb(0xc7, 0xb0, 0x82),
            (Self::ChampagneGold, true) => Color32::from_rgb(0x38, 0x30, 0x21),
        }
    }

    #[inline]
    pub fn text_color(self, dark_room: bool) -> Color32 {
        match (self, dark_room) {
            (Self::AnodizedAluminum | Self::ChampagneGold, false) => {
                Color32::from_rgb(0x14, 0x16, 0x1b)
            }
            _ => Color32::from_rgb(0xec, 0xef, 0xf5),
        }
    }

    #[inline]
    pub fn subtext_color(self, dark_room: bool) -> Color32 {
        match (self, dark_room) {
            (Self::AnodizedAluminum | Self::ChampagneGold, false) => {
                Color32::from_rgb(0x45, 0x4b, 0x56)
            }
            _ => Color32::from_rgb(0x94, 0x9c, 0xaa),
        }
    }
}

/// Returns `true` only when the rack has active audio, LED decay, cable drag, or telemetry deltas.
/// Silent idle racks return `false` so background repaint CPU/GPU cost stays at 0%.
pub fn should_repaint(
    snap: &ScopeTelemetrySnapshot,
    prev: &ScopeTelemetrySnapshot,
    cable_drag_active: bool,
    external_telemetry_changed: bool,
) -> bool {
    if cable_drag_active || external_telemetry_changed {
        return true;
    }
    const PEAK_THRESHOLD: f32 = 1.0e-4;
    const LED_THRESHOLD: f32 = 1.0e-3;
    if snap.peak_l > PEAK_THRESHOLD || snap.peak_r > PEAK_THRESHOLD {
        return true;
    }
    if snap.vactrol_led.iter().any(|&v| v > LED_THRESHOLD) {
        return true;
    }
    snap.write_cursor != prev.write_cursor || snap.vactrol_led != prev.vactrol_led
}

/// Registers the modular WGSL shader pipeline in `eframe`'s `wgpu` callback resources.
/// Safe to call with `None` (headless / `--screenshot` / `--bench` / `--export-canvas`).
pub fn init(render_state: Option<&RenderState>) {
    let Some(rs) = render_state else {
        GPU_READY.store(false, Ordering::Relaxed);
        return;
    };
    let device = &rs.device;
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("modular_rack_shader"),
        source: wgpu::ShaderSource::Wgsl(MODULAR_SHADER_WGSL.into()),
    });

    let uniform_buf = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("modular_gpu_uniforms"),
        size: MAX_MODULAR_DRAWS * UNIFORM_STRIDE,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });

    let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("modular_gpu_bgl"),
        entries: &[wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: true,
                min_binding_size: wgpu::BufferSize::new(UNIFORM_BYTES as u64),
            },
            count: None,
        }],
    });

    let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("modular_gpu_bg"),
        layout: &bind_group_layout,
        entries: &[wgpu::BindGroupEntry {
            binding: 0,
            resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                buffer: &uniform_buf,
                offset: 0,
                size: wgpu::BufferSize::new(UNIFORM_BYTES as u64),
            }),
        }],
    });

    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("modular_gpu_pipeline_layout"),
        bind_group_layouts: &[Some(&bind_group_layout)],
        immediate_size: 0,
    });

    let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("modular_gpu_pipeline"),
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

    rs.renderer.write().callback_resources.insert(ModularGpuResources {
        pipeline,
        bind_group,
        uniform_buf,
        next_slot: AtomicU32::new(0),
    });
    GPU_READY.store(true, Ordering::Relaxed);
}

struct ModularGpuResources {
    pipeline: wgpu::RenderPipeline,
    bind_group: wgpu::BindGroup,
    uniform_buf: wgpu::Buffer,
    next_slot: AtomicU32,
}

impl ModularGpuResources {
    #[inline]
    fn try_alloc_slot(next_slot: &AtomicU32) -> Option<u32> {
        let slot = next_slot.fetch_add(1, Ordering::Relaxed);
        if (slot as u64) < MAX_MODULAR_DRAWS {
            Some(slot)
        } else {
            None
        }
    }
}

#[derive(Clone, Copy)]
struct ModularUniforms {
    color_a: [f32; 4],
    color_b: [f32; 4],
    rect_uv: [f32; 4], // mode (0=faceplate, 1=scope, 2=cable), style_id, aspect, time_sec
    geom_a: [f32; 4],
    geom_b: [f32; 4],
    wave: [[f32; 4]; 8], // 32 waveform samples
}

impl ModularUniforms {
    fn to_bytes(&self) -> [u8; UNIFORM_BYTES] {
        let mut out = [0u8; UNIFORM_BYTES];
        let mut off = 0usize;
        for arr in [
            self.color_a,
            self.color_b,
            self.rect_uv,
            self.geom_a,
            self.geom_b,
        ] {
            for f in arr {
                out[off..off + 4].copy_from_slice(&f.to_ne_bytes());
                off += 4;
            }
        }
        for vec4 in self.wave {
            for f in vec4 {
                out[off..off + 4].copy_from_slice(&f.to_ne_bytes());
                off += 4;
            }
        }
        out
    }
}

struct ModularCallback {
    uniforms: ModularUniforms,
    slot: AtomicU32,
}

impl CallbackTrait for ModularCallback {
    fn prepare(
        &self,
        _device: &wgpu::Device,
        queue: &wgpu::Queue,
        _screen_descriptor: &ScreenDescriptor,
        _egui_encoder: &mut wgpu::CommandEncoder,
        callback_resources: &mut CallbackResources,
    ) -> Vec<wgpu::CommandBuffer> {
        if let Some(res) = callback_resources.get::<ModularGpuResources>() {
            if let Some(slot) = ModularGpuResources::try_alloc_slot(&res.next_slot) {
                self.slot.store(slot, Ordering::Relaxed);
                let offset = (slot as u64) * UNIFORM_STRIDE;
                queue.write_buffer(&res.uniform_buf, offset, &self.uniforms.to_bytes());
            } else {
                self.slot.store(SKIP_SLOT, Ordering::Relaxed);
            }
        }
        Vec::new()
    }

    fn finish_prepare(
        &self,
        _device: &wgpu::Device,
        _queue: &wgpu::Queue,
        _egui_encoder: &mut wgpu::CommandEncoder,
        callback_resources: &mut CallbackResources,
    ) -> Vec<wgpu::CommandBuffer> {
        if let Some(res) = callback_resources.get::<ModularGpuResources>() {
            res.next_slot.store(0, Ordering::Relaxed);
        }
        Vec::new()
    }

    fn paint(
        &self,
        _info: PaintCallbackInfo,
        render_pass: &mut wgpu::RenderPass<'static>,
        callback_resources: &CallbackResources,
    ) {
        if let Some(res) = callback_resources.get::<ModularGpuResources>() {
            let slot = self.slot.load(Ordering::Relaxed);
            if (slot as u64) < MAX_MODULAR_DRAWS {
                let dyn_offset = slot * (UNIFORM_STRIDE as u32);
                render_pass.set_pipeline(&res.pipeline);
                render_pass.set_bind_group(0, &res.bind_group, &[dyn_offset]);
                render_pass.draw(0..6, 0..1);
            }
        }
    }
}

#[inline]
fn c32_to_f32(c: Color32) -> [f32; 4] {
    [
        c.r() as f32 / 255.0,
        c.g() as f32 / 255.0,
        c.b() as f32 / 255.0,
        c.a() as f32 / 255.0,
    ]
}

/// Returns an `egui::Shape` painting a West Coast / Eurorack faceplate with subtle shadows and
/// live vactrol LEDs via WGSL, or `Shape::Noop` when GPU is unavailable (2D fallback draws instead).
pub fn faceplate_shape(
    rect: Rect,
    style: FaceplateStyle,
    dark_room: bool,
    accent: Color32,
    leds: [f32; 2],
    peak: f32,
) -> Shape {
    if !is_available() || rect.width() < 8.0 || rect.height() < 8.0 {
        return Shape::Noop;
    }
    let aspect = rect.width() / rect.height().max(1.0);
    let cb = ModularCallback {
        uniforms: ModularUniforms {
            color_a: c32_to_f32(style.base_color(dark_room)),
            color_b: c32_to_f32(accent),
            rect_uv: [0.0, style.shader_id(), aspect, 0.0],
            geom_a: [
                leds[0].clamp(0.0, 1.0),
                leds[1].clamp(0.0, 1.0),
                peak.clamp(0.0, 1.0),
                8.0 / rect.height().max(16.0),
            ],
            geom_b: [
                1.0,
                if dark_room { 1.0 } else { 0.0 },
                0.28,
                2.0,
            ],
            wave: [[0.0; 4]; 8],
        },
        slot: AtomicU32::new(0),
    };
    Shape::Callback(egui_wgpu::Callback::new_paint_callback(rect, cb))
}

/// Paints a module faceplate using either the GPU shader or the crisp 2D `egui::Painter` fallback.
pub fn paint_faceplate(
    ui: &egui::Ui,
    rect: Rect,
    style: FaceplateStyle,
    dark_room: bool,
    accent: Color32,
    leds: [f32; 2],
    peak: f32,
) {
    if is_available() {
        ui.painter().add(faceplate_shape(
            rect, style, dark_room, accent, leds, peak,
        ));
    } else {
        paint_faceplate_2d(ui.painter(), rect, style, dark_room, accent, leds);
    }
}

/// Pure 2D fallback for module faceplates (headless `--screenshot`, `--bench`, software mode).
pub fn paint_faceplate_2d(
    g: &egui::Painter,
    rect: Rect,
    style: FaceplateStyle,
    dark_room: bool,
    accent: Color32,
    leds: [f32; 2],
) {
    // Subtle crisp drop shadow
    let shadow_rect = rect.translate(vec2(1.5, 2.5));
    g.rect_filled(
        shadow_rect,
        CornerRadius::same(6),
        Color32::from_rgba_unmultiplied(0, 0, 0, 72),
    );

    let bg = style.base_color(dark_room);
    let border = if dark_room {
        Color32::from_rgb(0x2e, 0x32, 0x3c)
    } else {
        Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 110)
    };
    g.rect(rect, CornerRadius::same(5), bg, Stroke::new(1.0, border), StrokeKind::Inside);

    // Top brushed highlight hairline
    g.line_segment(
        [pos2(rect.left() + 6.0, rect.top() + 1.5), pos2(rect.right() - 6.0, rect.top() + 1.5)],
        Stroke::new(0.8, Color32::from_rgba_unmultiplied(255, 255, 255, 28)),
    );

    // Corner mounting screws
    let screw_col = Color32::from_rgb(0x6e, 0x74, 0x80);
    for p in [
        pos2(rect.left() + 7.0, rect.top() + 7.0),
        pos2(rect.right() - 7.0, rect.top() + 7.0),
        pos2(rect.left() + 7.0, rect.bottom() - 7.0),
        pos2(rect.right() - 7.0, rect.bottom() - 7.0),
    ] {
        g.circle_stroke(p, 2.5, Stroke::new(0.8, screw_col));
    }

    // Two live vactrol LEDs at top-right of module panel
    for (i, &lv) in leds.iter().enumerate() {
        let lv = lv.clamp(0.0, 1.0);
        let c = pos2(rect.right() - 18.0 - (i as f32) * 11.0, rect.top() + 10.0);
        let alpha = (40.0 + lv * 215.0) as u8;
        let led_col = Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), alpha);
        if lv > 0.05 {
            g.circle_filled(
                c,
                5.5,
                Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), (lv * 70.0) as u8),
            );
        }
        g.circle_filled(c, 3.0, led_col);
    }
}

/// Paints the embedded live phosphor oscilloscope + vactrol decay meter driven by `ScopeTelemetrySnapshot`.
pub fn paint_scope(
    ui: &egui::Ui,
    rect: Rect,
    snap: &ScopeTelemetrySnapshot,
    accent: Color32,
    accent2: Color32,
    time_sec: f32,
) {
    if rect.width() < 16.0 || rect.height() < 16.0 {
        return;
    }
    if is_available() {
        let mut wave = [[0.0f32; 4]; 8];
        for i in 0..32 {
            let idx = (i * 4).min(snap.waveform.len() - 1);
            let s = snap.waveform[idx];
            wave[i / 4][i % 4] = if s.is_finite() { s.clamp(-1.0, 1.0) } else { 0.0 };
        }
        let vac_avg = snap.vactrol_led.iter().copied().fold(0.0f32, f32::max).clamp(0.0, 1.0);
        let aspect = rect.width() / rect.height().max(1.0);
        let cb = ModularCallback {
            uniforms: ModularUniforms {
                color_a: c32_to_f32(accent),
                color_b: c32_to_f32(accent2),
                rect_uv: [1.0, 0.0, aspect, time_sec],
                geom_a: [
                    snap.peak_l.clamp(0.0, 1.0),
                    snap.peak_r.clamp(0.0, 1.0),
                    vac_avg,
                    (snap.write_cursor as f32 % 128.0) / 128.0,
                ],
                geom_b: [
                    snap.vactrol_led[0].clamp(0.0, 1.0),
                    snap.vactrol_led[1].clamp(0.0, 1.0),
                    snap.vactrol_led[2].clamp(0.0, 1.0),
                    snap.vactrol_led[3].clamp(0.0, 1.0),
                ],
                wave,
            },
            slot: AtomicU32::new(SKIP_SLOT),
        };
        ui.painter()
            .add(egui_wgpu::Callback::new_paint_callback(rect, cb));
    } else {
        paint_scope_2d(ui.painter(), rect, snap, accent, accent2);
    }
}

/// Pure 2D fallback for embedded live oscilloscope & vactrol decay meter.
pub fn paint_scope_2d(
    g: &egui::Painter,
    rect: Rect,
    snap: &ScopeTelemetrySnapshot,
    accent: Color32,
    accent2: Color32,
) {
    g.rect(
        rect,
        CornerRadius::same(5),
        Color32::from_rgb(0x09, 0x0b, 0x10),
        Stroke::new(1.0, Color32::from_rgb(0x28, 0x2c, 0x36)),
        StrokeKind::Inside,
    );

    // Subtle graticule
    let grid = Color32::from_rgba_unmultiplied(255, 255, 255, 16);
    let scope_rect = Rect::from_min_max(rect.min + vec2(4.0, 4.0), pos2(rect.max.x - 18.0, rect.max.y - 4.0));
    g.line_segment(
        [
            pos2(scope_rect.left(), scope_rect.center().y),
            pos2(scope_rect.right(), scope_rect.center().y),
        ],
        Stroke::new(0.7, grid),
    );

    if scope_rect.width() > 8.0 {
        let pts: Vec<Pos2> = snap
            .waveform
            .iter()
            .enumerate()
            .map(|(i, &s)| {
                let t = i as f32 / (snap.waveform.len().saturating_sub(1).max(1)) as f32;
                let sample = if s.is_finite() { s.clamp(-1.0, 1.0) } else { 0.0 };
                pos2(
                    scope_rect.left() + t * scope_rect.width(),
                    scope_rect.center().y - sample * (scope_rect.height() * 0.42),
                )
            })
            .collect();
        g.add(Shape::line(pts, Stroke::new(1.5, accent)));
    }

    // Vactrol decay meter on the right side
    let meter_rect = Rect::from_min_max(
        pos2(rect.right() - 12.0, rect.top() + 5.0),
        pos2(rect.right() - 5.0, rect.bottom() - 5.0),
    );
    g.rect_filled(meter_rect, CornerRadius::same(2), Color32::from_rgb(0x16, 0x19, 0x20));
    let vac = snap.vactrol_led.iter().copied().fold(0.0f32, f32::max).clamp(0.0, 1.0);
    if vac > 0.01 {
        let fill_h = meter_rect.height() * vac;
        let fill = Rect::from_min_max(
            pos2(meter_rect.left(), meter_rect.bottom() - fill_h),
            meter_rect.max,
        );
        g.rect_filled(fill, CornerRadius::same(2), accent2);
    }
}

/// Paints an analytical catenary patch cable with sag & sway via WGSL (or 2D fallback).
pub fn paint_cable(
    ui: &egui::Ui,
    p0: Pos2,
    p1: Pos2,
    color: Color32,
    attenuation: f32,
    time_sec: f32,
    active_sway: bool,
) {
    let dist = p0.distance(p1);
    let sag_px = (22.0 + dist * 0.16).clamp(18.0, 96.0);
    let pad = 16.0;
    let min_x = p0.x.min(p1.x) - pad;
    let max_x = p0.x.max(p1.x) + pad;
    let min_y = p0.y.min(p1.y) - pad;
    let max_y = p0.y.max(p1.y) + sag_px + pad;
    let bounds = Rect::from_min_max(pos2(min_x, min_y), pos2(max_x, max_y));

    if is_available() && bounds.width() > 4.0 && bounds.height() > 4.0 {
        let inv_w = 1.0 / bounds.width();
        let inv_h = 1.0 / bounds.height();
        let u0 = (p0.x - bounds.left()) * inv_w;
        let v0 = (p0.y - bounds.top()) * inv_h;
        let u1 = (p1.x - bounds.left()) * inv_w;
        let v1 = (p1.y - bounds.top()) * inv_h;
        let sag_uv = sag_px * inv_h;
        let sway_uv = if active_sway { 4.5 * inv_h } else { 0.0 };
        let aspect = bounds.width() / bounds.height().max(1.0);
        let thickness_uv = (3.4 + (attenuation.abs() - 1.0).max(0.0) * 0.8) * inv_h;

        let cb = ModularCallback {
            uniforms: ModularUniforms {
                color_a: c32_to_f32(color),
                color_b: [1.0, 0.96, 0.88, 1.0],
                rect_uv: [2.0, 0.0, aspect, time_sec],
                geom_a: [u0, v0, u1, v1],
                geom_b: [sag_uv, sway_uv, thickness_uv, if attenuation < 0.0 { 1.0 } else { 0.0 }],
                wave: [[0.0; 4]; 8],
            },
            slot: AtomicU32::new(SKIP_SLOT),
        };
        ui.painter()
            .add(egui_wgpu::Callback::new_paint_callback(bounds, cb));
    } else {
        paint_cable_2d(ui.painter(), p0, p1, color, attenuation, sag_px);
    }
}

/// Pure 2D fallback for catenary patch cables.
pub fn paint_cable_2d(
    g: &egui::Painter,
    p0: Pos2,
    p1: Pos2,
    color: Color32,
    attenuation: f32,
    sag_px: f32,
) {
    let mid = pos2(0.5 * (p0.x + p1.x), 0.5 * (p0.y + p1.y) + sag_px);
    let steps = 14usize;
    let mut pts = Vec::with_capacity(steps + 1);
    for i in 0..=steps {
        let t = i as f32 / steps as f32;
        let omt = 1.0 - t;
        let x = omt * omt * p0.x + 2.0 * omt * t * mid.x + t * t * p1.x;
        let y = omt * omt * p0.y + 2.0 * omt * t * mid.y + t * t * p1.y;
        pts.push(pos2(x, y));
    }
    let shadow_pts: Vec<Pos2> = pts.iter().map(|p| *p + vec2(1.0, 3.0)).collect();
    g.add(Shape::line(
        shadow_pts,
        Stroke::new(3.5, Color32::from_rgba_unmultiplied(0, 0, 0, 70)),
    ));
    let width = if attenuation.abs() > 1.2 { 3.2 } else { 2.5 };
    g.add(Shape::line(pts, Stroke::new(width, color)));
    g.circle_filled(p0, 4.0, color);
    g.circle_filled(p1, 4.0, color);
}

const MODULAR_SHADER_WGSL: &str = r#"
struct ModularUniforms {
    color_a: vec4<f32>,
    color_b: vec4<f32>,
    rect_uv: vec4<f32>, // mode, style_id, aspect, time_sec
    geom_a: vec4<f32>,
    geom_b: vec4<f32>,
    wave: array<vec4<f32>, 8>,
};

@group(0) @binding(0)
var<uniform> u: ModularUniforms;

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

fn render_faceplate(uv: vec2<f32>) -> vec4<f32> {
    let aspect = u.rect_uv.z;
    let p = (uv - vec2<f32>(0.5, 0.5)) * vec2<f32>(aspect, 1.0);
    let half_sz = vec2<f32>(0.5 * aspect, 0.5);
    let r = clamp(u.geom_a.w, 0.01, 0.08);
    let d = sd_rounded_box(p, half_sz, r);
    let alpha = 1.0 - smoothstep(-0.005, 0.005, d);
    if (alpha <= 0.001) {
        return vec4<f32>(0.0, 0.0, 0.0, 0.0);
    }

    var col = u.color_a.rgb;
    let style = u.rect_uv.y;

    // Subtle overhead studio gradient
    let grad = mix(1.07, 0.90, uv.y);
    col = col * grad;

    if (style < 0.5) {
        // Anodized Aluminum: fine horizontal grain
        let streak = (hash12(vec2<f32>(floor(uv.y * 360.0), floor(uv.x * 20.0))) - 0.5) * 0.024;
        col = col + vec3<f32>(streak);
    } else if (style < 1.5) {
        // Matte Obsidian Black: fine bead-blasted micro-texture
        let grain = (hash12(floor(uv * 280.0)) - 0.5) * 0.014;
        col = col + vec3<f32>(grain);
    } else {
        // Champagne Gold West Coast: subtle brushed warm sheen
        let streak = (hash12(vec2<f32>(floor(uv.y * 300.0), floor(uv.x * 16.0))) - 0.5) * 0.020;
        let band = exp(-pow((uv.y - 0.25) * 3.5, 2.0)) * 0.04;
        col = col + vec3<f32>(streak + band);
    }

    // Crisp recessed rim + top hairline highlight
    let rim = smoothstep(-0.014, -0.002, d) * alpha;
    col = mix(col, u.color_b.rgb, rim * 0.24);
    let top_hi = exp(-uv.y * 28.0) * 0.08;
    col = col + vec3<f32>(top_hi);

    // Live vactrol LEDs at top-right of panel
    let led0_pos = vec2<f32>((0.5 - 0.09) * aspect, -0.43);
    let led1_pos = vec2<f32>((0.5 - 0.16) * aspect, -0.43);
    let d_led0 = length(p - led0_pos);
    let d_led1 = length(p - led1_pos);
    let l0 = clamp(u.geom_a.x, 0.0, 1.0);
    let l1 = clamp(u.geom_a.y, 0.0, 1.0);
    col = col + u.color_b.rgb * (exp(-d_led0 * 55.0) * (0.25 + 1.15 * l0));
    col = col + u.color_b.rgb * (exp(-d_led1 * 55.0) * (0.25 + 1.15 * l1));

    return vec4<f32>(col, alpha);
}

fn sample_wave(t: f32) -> f32 {
    let idx_f = clamp(t, 0.0, 1.0) * 31.0;
    let i0 = u32(floor(idx_f));
    let i1 = min(i0 + 1u, 31u);
    let frac = idx_f - floor(idx_f);
    let s0 = u.wave[i0 / 4u][i0 % 4u];
    let s1 = u.wave[i1 / 4u][i1 % 4u];
    return mix(s0, s1, frac);
}

fn render_scope(uv: vec2<f32>) -> vec4<f32> {
    let aspect = u.rect_uv.z;
    let p = (uv - vec2<f32>(0.5, 0.5)) * vec2<f32>(aspect, 1.0);
    let half_sz = vec2<f32>(0.5 * aspect, 0.5);
    let d = sd_rounded_box(p, half_sz, 0.05);
    let alpha = 1.0 - smoothstep(-0.008, 0.008, d);
    if (alpha <= 0.001) {
        return vec4<f32>(0.0, 0.0, 0.0, 0.0);
    }

    var col = vec3<f32>(0.032, 0.042, 0.062);
    // Faint graticule
    let gx = smoothstep(0.015, 0.0, abs(fract(uv.x * 8.0) - 0.5) * 0.5);
    let gy = smoothstep(0.018, 0.0, abs(fract(uv.y * 4.0) - 0.5) * 0.5);
    col = col + u.color_a.rgb * 0.05 * max(gx, gy);

    // Waveform area (left 88%)
    if (uv.x < 0.88) {
        let tx = uv.x / 0.88;
        let w = sample_wave(tx);
        let wy = 0.5 - clamp(w, -1.0, 1.0) * 0.40;
        let dist = abs(uv.y - wy);
        let core = exp(-dist * 75.0);
        let halo = exp(-dist * 16.0) * 0.30;
        col = col + u.color_a.rgb * (core + halo);
    } else if (uv.x > 0.91 && uv.x < 0.97 && uv.y > 0.08 && uv.y < 0.92) {
        // Right-edge Vactrol Decay Meter
        let norm_y = 1.0 - (uv.y - 0.08) / 0.84;
        let vac = clamp(u.geom_a.z, 0.0, 1.0);
        let lit = step(norm_y, vac);
        col = mix(vec3<f32>(0.08, 0.09, 0.12), u.color_b.rgb * 1.1, lit);
    }

    let rim = smoothstep(-0.020, -0.004, d);
    col = col + u.color_a.rgb * rim * 0.25;
    return vec4<f32>(col, alpha);
}

fn cable_point(t: f32) -> vec2<f32> {
    let p0 = u.geom_a.xy;
    let p1 = u.geom_a.zw;
    let sag = u.geom_b.x;
    let sway = u.geom_b.y * sin(u.rect_uv.w * 2.1 + t * 3.14159);
    let base = mix(p0, p1, t);
    // Analytical parabolic/catenary sag + subtle sway
    let arch = 4.0 * t * (1.0 - t);
    return vec2<f32>(base.x + sway * arch * 0.35, base.y + (sag + sway) * arch);
}

fn sd_segment(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>) -> f32 {
    let pa = p - a;
    let ba = b - a;
    let h = clamp(dot(pa, ba) / max(dot(ba, ba), 1.0e-6), 0.0, 1.0);
    return length(pa - ba * h);
}

fn render_cable(uv: vec2<f32>) -> vec4<f32> {
    let aspect = u.rect_uv.z;
    let scale = vec2<f32>(aspect, 1.0);
    let p = uv * scale;
    let shadow_p = (uv - vec2<f32>(0.004, 0.015)) * scale;

    var min_d = 10.0;
    var min_sd = 10.0;
    var prev = cable_point(0.0) * scale;
    for (var i = 1; i <= 10; i = i + 1) {
        let t = f32(i) / 10.0;
        let curr = cable_point(t) * scale;
        min_d = min(min_d, sd_segment(p, prev, curr));
        min_sd = min(min_sd, sd_segment(shadow_p, prev, curr));
        prev = curr;
    }

    let r = clamp(u.geom_b.z, 0.006, 0.05);
    let core_a = 1.0 - smoothstep(r * 0.55, r * 1.15, min_d);
    let shadow_a = (1.0 - smoothstep(r * 0.6, r * 2.0, min_sd)) * 0.28;

    // Subtle specular core highlight along cable centerline
    let spec = exp(-pow(min_d / max(r * 0.45, 0.002), 2.0)) * 0.28;
    var col = u.color_a.rgb + vec3<f32>(spec);

    // Endpoint jack collars
    let d0 = length(p - u.geom_a.xy * scale);
    let d1 = length(p - u.geom_a.zw * scale);
    let collar = max(1.0 - smoothstep(r * 1.1, r * 1.7, d0), 1.0 - smoothstep(r * 1.1, r * 1.7, d1));
    col = mix(col, u.color_b.rgb, collar * 0.55);

    let out_a = max(max(core_a, collar * 0.9), shadow_a * (1.0 - core_a));
    let out_col = mix(vec3<f32>(0.0, 0.0, 0.0), col, max(core_a, collar * 0.9));
    return vec4<f32>(out_col, out_a);
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let mode = u.rect_uv.x;
    if (mode < 0.5) {
        return render_faceplate(in.uv);
    } else if (mode < 1.5) {
        return render_scope(in.uv);
    } else {
        return render_cable(in.uv);
    }
}
"#;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slot_allocator_caps_at_max_draws_and_resets_between_frames() {
        let next_slot = AtomicU32::new(0);
        for expected in 0..(MAX_MODULAR_DRAWS as u32) {
            assert_eq!(ModularGpuResources::try_alloc_slot(&next_slot), Some(expected));
        }
        // Draws past MAX_MODULAR_DRAWS must be skipped rather than wrapping and overwriting slot 0.
        assert_eq!(ModularGpuResources::try_alloc_slot(&next_slot), None);
        assert_eq!(ModularGpuResources::try_alloc_slot(&next_slot), None);

        // finish_prepare resets counter to 0 for the next frame.
        next_slot.store(0, Ordering::Relaxed);
        assert_eq!(ModularGpuResources::try_alloc_slot(&next_slot), Some(0));
    }
}
