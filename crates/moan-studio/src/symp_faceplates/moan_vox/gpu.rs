//! Offscreen depth-tested model, composited as an egui native texture. Only
//! re-render when the camera, lens, articulation or singer changes.
use super::Scene;
use eframe::{
    egui_wgpu::RenderState,
    wgpu::{self as w, util::DeviceExt},
};
use std::{cell::RefCell, io::Read};
thread_local! {
    static DESKTOP:RefCell<Option<(RenderState,Option<Renderer>)>>=const{RefCell::new(None)};
}
pub(crate) fn init(state: &RenderState) {
    DESKTOP.with_borrow_mut(|slot| *slot = Some((state.clone(), None)));
}

pub(super) fn frame(scene: Scene) -> Option<egui::TextureId> {
    DESKTOP.with_borrow_mut(|slot| {
        let (rs, renderer) = slot.as_mut()?;
        let r = renderer.get_or_insert_with(|| Renderer::new(&rs.device));
        if r.previous != Some(scene) {
            let resize = r.previous.is_none_or(|prev| prev.size != scene.size);
            r.draw(&rs.device, &rs.queue, scene);
            if resize {
                let mut painter = rs.renderer.write();
                let view = &r.target.as_ref().unwrap().view;
                if let Some(id) = r.id {
                    painter.update_egui_texture_from_wgpu_texture(
                        &rs.device,
                        view,
                        w::FilterMode::Linear,
                        id,
                    );
                } else {
                    r.id = Some(painter.register_native_texture(
                        &rs.device,
                        view,
                        w::FilterMode::Linear,
                    ));
                }
            }
        }
        r.id
    })
}

fn number(data: &[u8]) -> usize {
    u32::from_le_bytes(data[..4].try_into().unwrap()) as usize
}
pub(super) fn geometry(id: usize) -> Vec<u8> {
    let mut data = &include_bytes!("anatomy.bin")[..];
    for _ in 0..id {
        data = &data[4 + number(data)..];
    }
    let mut raw = Vec::new();
    flate2::read::GzDecoder::new(&data[4..4 + number(data)])
        .read_to_end(&mut raw)
        .expect("embedded Moan-Vox mesh");
    raw
}
struct Mesh {
    vertices: w::Buffer,
    indices: w::Buffer,
    len: u32,
}
impl Mesh {
    fn load(device: &w::Device, id: usize) -> Self {
        let raw = geometry(id);
        let len = number(&raw[4..]) as u32;
        let (vertices, indices) = raw[8..].split_at(number(&raw) * 40);
        let buffer = |contents: &[u8], usage| {
            device.create_buffer_init(&w::util::BufferInitDescriptor {
                label: Some("Moan-Vox geometry"),
                contents,
                usage,
            })
        };
        Self {
            vertices: buffer(vertices, w::BufferUsages::VERTEX),
            indices: buffer(indices, w::BufferUsages::INDEX),
            len,
        }
    }
    fn draw(&self, pass: &mut w::RenderPass<'_>) {
        if self.len == 0 {
            return;
        }
        pass.set_vertex_buffer(0, self.vertices.slice(..));
        pass.set_index_buffer(self.indices.slice(..), w::IndexFormat::Uint32);
        pass.draw_indexed(0..self.len, 0, 0..1);
    }
}
const COLOR: w::TextureFormat = w::TextureFormat::Rgba8Unorm;
const DEPTH: w::TextureFormat = w::TextureFormat::Depth32Float;
struct Target {
    view: w::TextureView,
    depth: w::TextureView,
}
impl Target {
    fn new(device: &w::Device, [width, height]: [u32; 2]) -> Self {
        let texture = |format, usage| {
            device
                .create_texture(&w::TextureDescriptor {
                    label: Some("Moan-Vox viewport"),
                    size: w::Extent3d {
                        width,
                        height,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: w::TextureDimension::D2,
                    format,
                    usage: w::TextureUsages::RENDER_ATTACHMENT | usage,
                    view_formats: &[],
                })
                .create_view(&Default::default())
        };
        Self {
            view: texture(
                COLOR,
                w::TextureUsages::TEXTURE_BINDING | w::TextureUsages::COPY_SRC,
            ),
            depth: texture(DEPTH, w::TextureUsages::empty()),
        }
    }
}
struct Renderer {
    solid: w::RenderPipeline,
    translucent: w::RenderPipeline,
    mask: w::RenderPipeline,
    skin: w::RenderPipeline,
    uniform: w::Buffer,
    group: w::BindGroup,
    parts: [Mesh; 4],
    hair: Option<(usize, Mesh)>,
    previous: Option<Scene>,
    target: Option<Target>,
    id: Option<egui::TextureId>,
}
impl Renderer {
    fn new(device: &w::Device) -> Self {
        let module = device.create_shader_module(w::ShaderModuleDescriptor {
            label: Some("Moan-Vox head"),
            source: w::ShaderSource::Wgsl(include_str!("head.wgsl").into()),
        });
        let uniform = device.create_buffer(&w::BufferDescriptor {
            label: Some("Moan-Vox parameters"),
            size: 112,
            usage: w::BufferUsages::UNIFORM | w::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let layout = device.create_bind_group_layout(&w::BindGroupLayoutDescriptor {
            label: None,
            entries: &[w::BindGroupLayoutEntry {
                binding: 0,
                visibility: w::ShaderStages::VERTEX_FRAGMENT,
                ty: w::BindingType::Buffer {
                    ty: w::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: w::BufferSize::new(112),
                },
                count: None,
            }],
        });
        let group = device.create_bind_group(&w::BindGroupDescriptor {
            label: None,
            layout: &layout,
            entries: &[w::BindGroupEntry {
                binding: 0,
                resource: uniform.as_entire_binding(),
            }],
        });
        let layout = device.create_pipeline_layout(&w::PipelineLayoutDescriptor {
            label: None,
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = |label, skin: bool, depth, mask: bool| {
            let attributes = w::vertex_attr_array![
                 0=>Sint16x4, 1=>Snorm8x4, 2=>Unorm16x2, 3=>Unorm8x4,
                 4=>Sint8x4,5=>Sint8x4,6=>Sint8x4,7=>Sint8x4,8=>Sint8x4
            ];
            device.create_render_pipeline(&w::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&layout),
                vertex: w::VertexState {
                    module: &module,
                    entry_point: Some("vs"),
                    compilation_options: Default::default(),
                    buffers: &[Some(w::VertexBufferLayout {
                        array_stride: 40,
                        step_mode: w::VertexStepMode::Vertex,
                        attributes: &attributes,
                    })],
                },
                primitive: w::PrimitiveState {
                    cull_mode: skin.then_some(w::Face::Back),
                    ..Default::default()
                },
                depth_stencil: Some(w::DepthStencilState {
                    format: DEPTH,
                    depth_write_enabled: Some(depth),
                    depth_compare: Some(w::CompareFunction::LessEqual),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                fragment: Some(w::FragmentState {
                    module: &module,
                    entry_point: Some("fs"),
                    compilation_options: Default::default(),
                    targets: &[Some(w::ColorTargetState {
                        format: COLOR,
                        blend: Some(w::BlendState::ALPHA_BLENDING),
                        write_mask: if mask {
                            w::ColorWrites::empty()
                        } else {
                            w::ColorWrites::ALL
                        },
                    })],
                }),
                multisample: Default::default(),
                multiview_mask: None,
                cache: None,
            })
        };
        Self {
            solid: pipeline("Moan-Vox solid", false, true, false),
            translucent: pipeline("Moan-Vox passages", false, false, false),
            mask: pipeline("Moan-Vox skin depth", true, true, true),
            skin: pipeline("Moan-Vox skin", true, false, false),
            uniform,
            group,
            parts: std::array::from_fn(|i| Mesh::load(device, i)),
            hair: None,
            previous: None,
            target: None,
            id: None,
        }
    }

    fn draw(&mut self, device: &w::Device, queue: &w::Queue, scene: Scene) {
        if self.previous.is_none_or(|prev| prev.size != scene.size) {
            self.target = Some(Target::new(device, scene.size));
        }
        if !scene.inside && self.hair.as_ref().is_none_or(|(id, _)| *id != scene.hair) {
            self.hair = Some((scene.hair, Mesh::load(device, 4 + scene.hair)));
        }
        let target = self.target.as_ref().unwrap();
        let mut bytes = [0; 112];
        for (f, chunk) in scene.uniform.iter().zip(bytes.chunks_exact_mut(4)) {
            chunk.copy_from_slice(&f.to_le_bytes());
        }
        queue.write_buffer(&self.uniform, 0, &bytes);
        let mut encoder = device.create_command_encoder(&Default::default());
        let mut pass = encoder.begin_render_pass(&w::RenderPassDescriptor {
            label: Some("Moan-Vox anatomy"),
            color_attachments: &[Some(w::RenderPassColorAttachment {
                view: &target.view,
                depth_slice: None,
                resolve_target: None,
                ops: w::Operations {
                    load: w::LoadOp::Clear(w::Color::TRANSPARENT),
                    store: w::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: Some(w::RenderPassDepthStencilAttachment {
                view: &target.depth,
                depth_ops: Some(w::Operations {
                    load: w::LoadOp::Clear(1.),
                    store: w::StoreOp::Discard,
                }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_bind_group(0, &self.group, &[]);
        pass.set_pipeline(&self.solid);
        self.parts[0].draw(&mut pass);
        pass.set_pipeline(&self.translucent);
        self.parts[1].draw(&mut pass);
        if !scene.inside {
            // Keep only the nearest skin layer without occluding the airway beneath.
            pass.set_pipeline(&self.mask);
            self.parts[2].draw(&mut pass);
            pass.set_pipeline(&self.skin);
            self.parts[2].draw(&mut pass);
            pass.set_pipeline(&self.solid);
            self.hair.as_ref().unwrap().1.draw(&mut pass);
            self.parts[3].draw(&mut pass);
        }
        drop(pass);
        queue.submit([encoder.finish()]);
        self.previous = Some(scene);
    }
}

#[cfg(test)]
mod tests {
    use super::super::{models, View};
    use super::*;

    fn wait<F: std::future::Future>(future: F) -> F::Output {
        let mut future = std::pin::pin!(future);
        let mut cx = std::task::Context::from_waker(std::task::Waker::noop());
        loop {
            if let std::task::Poll::Ready(value) = future.as_mut().poll(&mut cx) {
                return value;
            }
            std::thread::yield_now();
        }
    }

    #[test]
    fn all_designs_have_valid_controls() {
        let specs = moan_symp::chimera_bridge::CHIMERA_PARAM_SPECS;
        assert_eq!(models().len(), 37);
        for model in models() {
            let mut v = specs.map(|p| p.default);
            model.apply(&mut v);
            for (val, spec) in v.iter().zip(&specs) {
                assert!(
                    (spec.min..=spec.max).contains(val),
                    "{} {} {}",
                    model.name,
                    spec.name,
                    val
                );
            }
        }
    }

    #[test]
    #[ignore = "Requires a native graphics adapter"]
    fn render_anatomy() {
        let instance = w::Instance::default();
        let adapter = wait(instance.request_adapter(&Default::default())).unwrap();
        println!("{:?}", adapter.get_info());
        let (device, queue) = wait(adapter.request_device(&Default::default())).unwrap();
        let mut renderer = Renderer::new(&device);
        let mut v = moan_symp::chimera_bridge::CHIMERA_PARAM_SPECS.map(|s| s.default);
        let buffer = device.create_buffer(&w::BufferDescriptor {
            label: None,
            size: 512 * 640 * 4,
            usage: w::BufferUsages::COPY_DST | w::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        for (i, m) in models().iter().enumerate() {
            m.apply(&mut v);
            let mut view = View {
                model: i,
                ..Default::default()
            };
            for inside in [false, true] {
                if inside && i != 0 {
                    continue;
                }
                view.inside = inside;
                view.reset();
                let scene = view.scene([512, 640], &v);
                renderer.draw(&device, &queue, scene);
                let mut encoder = device.create_command_encoder(&Default::default());
                let texture = renderer.target.as_ref().unwrap().view.texture();
                encoder.copy_texture_to_buffer(
                    texture.as_image_copy(),
                    w::TexelCopyBufferInfo {
                        buffer: &buffer,
                        layout: w::TexelCopyBufferLayout {
                            offset: 0,
                            bytes_per_row: Some(512 * 4),
                            rows_per_image: None,
                        },
                    },
                    texture.size(),
                );
                queue.submit([encoder.finish()]);
                let slice = buffer.slice(..);
                slice.map_async(w::MapMode::Read, |r| r.unwrap());
                device.poll(w::PollType::wait_indefinitely()).unwrap();
                let bytes = slice.get_mapped_range().unwrap();
                let mut rgb = Vec::new();
                let mut blue = 0;
                let mut warm = 0;
                for px in bytes.chunks_exact(4) {
                    if px[2] > 60 && px[0] < px[2] / 2 {
                        blue += 1;
                    }
                    if px[0] > 90 && px[2] < px[0] {
                        warm += 1;
                    }
                    for j in 0..3 {
                        rgb.push(
                            px[j]
                                .saturating_add(((255 - px[3]) as u16 * [4, 8, 15][j] / 255) as u8),
                        );
                    }
                }
                assert!(
                    warm > 500 && (inside || blue > 1000),
                    "{}: warm={warm}, blue={blue}",
                    m.name
                );
                if let Ok(dir) = std::env::var("MOAN_VOX_CAPTURE") {
                    let name = if inside { "Tract" } else { &m.name };
                    image::save_buffer(
                        format!("{dir}/MoanVox-{name}.png"),
                        &rgb,
                        512,
                        640,
                        image::ColorType::Rgb8,
                    )
                    .unwrap();
                }
                drop(bytes);
                buffer.unmap();
            }
        }
    }
    // Exercise the complete editor, including native texture registration and egui compositing.
    #[test]
    #[ignore = "Requires a native graphics adapter"]
    fn render_editor() {
        use eframe::egui_wgpu;
        let instance = w::Instance::default();
        let adapter = wait(instance.request_adapter(&Default::default())).unwrap();
        let (device, queue) = wait(adapter.request_device(&Default::default())).unwrap();
        let rs = RenderState {
            instance,
            adapter,
            available_adapters: vec![],
            target_format: COLOR,
            device: device.clone(),
            queue: queue.clone(),
            renderer: std::sync::Arc::new(egui::epaint::mutex::RwLock::new(
                egui_wgpu::Renderer::new(&device, COLOR, Default::default()),
            )),
        };
        init(&rs);
        let ctx = egui::Context::default();
        let specs = moan_symp::chimera_bridge::CHIMERA_PARAM_SPECS;
        let mut v = specs.map(|s| s.default);
        models()[0].apply(&mut v);
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(832., 426.),
            )),
            ..Default::default()
        };
        let mut out = ctx.run_ui(input, |ui| {
            assert!(!super::super::draw(ui, &specs, &mut v));
        });
        let jobs = ctx.tessellate(out.shapes, out.pixels_per_point);
        let mut renderer = rs.renderer.write();
        let screen = egui_wgpu::ScreenDescriptor {
            size_in_pixels: [832, 426],
            pixels_per_point: 1.,
        };
        for (id, delta) in &out.textures_delta.set {
            for part in delta {
                renderer.update_texture(&device, &queue, *id, part);
            }
        }
        out.textures_delta.clear();
        let target = Target::new(&device, screen.size_in_pixels);
        let mut encoder = device.create_command_encoder(&Default::default());
        let commands = renderer.update_buffers(&device, &queue, &mut encoder, &jobs, &screen);
        let mut pass = encoder
            .begin_render_pass(&w::RenderPassDescriptor {
                label: None,
                color_attachments: &[Some(w::RenderPassColorAttachment {
                    view: &target.view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: w::Operations {
                        load: w::LoadOp::Clear(w::Color::BLACK),
                        store: w::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            })
            .forget_lifetime();
        renderer.render(&mut pass, &jobs, &screen);
        drop(pass);
        let buffer = device.create_buffer(&w::BufferDescriptor {
            label: None,
            size: 832 * 426 * 4,
            usage: w::BufferUsages::COPY_DST | w::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        encoder.copy_texture_to_buffer(
            target.view.texture().as_image_copy(),
            w::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: w::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(832 * 4),
                    rows_per_image: None,
                },
            },
            target.view.texture().size(),
        );
        queue.submit(commands.into_iter().chain([encoder.finish()]));
        let slice = buffer.slice(..);
        slice.map_async(w::MapMode::Read, |r| r.unwrap());
        device.poll(w::PollType::wait_indefinitely()).unwrap();
        let bytes = slice.get_mapped_range().unwrap();
        assert!(
            bytes
                .chunks_exact(4)
                .filter(|px| px[0] > 180 && px[1] < 130)
                .count()
                > 500
        );
        if let Ok(dir) = std::env::var("MOAN_VOX_CAPTURE") {
            image::save_buffer(
                format!("{dir}/MoanVox-editor.png"),
                &bytes,
                832,
                426,
                image::ColorType::Rgba8,
            )
            .unwrap();
        }
    }
}
