//! A projected point-cloud preview for hosts that provide no wgpu device.
//! It uses the same packed meshes and articulation offsets as the Metal pass.
use super::{gpu, Scene, C};
use egui::{epaint::Mesh, vec2, Rect, Shape, Ui};
use std::sync::Arc;

#[derive(Clone)]
struct Preview {
    rect: Rect,
    scene: Scene,
    mesh: Arc<Mesh>,
}

pub(super) fn project(ui: &Ui, rect: Rect, scene: Scene) -> Shape {
    let key = ui.scope_id().with("Moan-Vox software");
    if let Some(old) = ui.ctx().data(|m| m.get_temp::<Preview>(key)) {
        if old.scene == scene && old.rect == rect {
            return old.mesh.into();
        }
    }
    let s = scene.uniform;
    let mut mesh = Mesh::default();
    let parts = [0, 1, 2, 4 + scene.hair, 3];
    for &part in &parts[..if scene.inside { 2 } else { 5 }] {
        let data = gpu::geometry(part);
        let count = u32::from_le_bytes(data[..4].try_into().unwrap()) as usize;
        for v in data[8..]
            .chunks_exact(40)
            .take(count)
            .step_by(if part == 2 { 4 } else { 2 })
        {
            let coord = |axis: usize| {
                let p = i16::from_le_bytes([v[axis * 2], v[axis * 2 + 1]]) as f32 * (4. / 32767.);
                let delta = |i: usize| v[20 + 4 * i + axis] as i8 as f32 / 508.;
                p + delta(0) * (s[24] - 0.55 * s[25] - s[11])
                    + delta(1) * s[25]
                    + delta(2) * s[26]
                    + delta(3) * s[27]
                    + delta(4) * s[11]
            };
            let x = coord(0) * s[0];
            let y = (coord(1) - 0.25) * s[1] + 7.25 + s[20];
            let z = coord(2) + s[21];
            let u = x * s[13] + z * s[12] + s[18];
            let h = y * s[15] - (z * s[13] - x * s[12]) * s[14] + s[19];
            let pos = rect.lerp_inside(vec2(0.5 + 0.5 * u * s[16], 0.5 - 0.5 * h * s[17]));
            if !rect.contains(pos) {
                continue;
            }
            let (size, color) = match part {
                0 => (2.4, C::from_rgba_unmultiplied(v[16], v[17], v[18], 145)),
                1 => (1.5, C::from_rgba_unmultiplied(v[16], v[17], v[18], 32)),
                2 => (1.2, C::from_rgba_unmultiplied(46, 137, 242, 75)),
                3 => (1.1, C::from_rgba_unmultiplied(94, 158, 238, 95)),
                _ => (
                    1.6,
                    C::from_rgba_unmultiplied(
                        (s[8] * 255.) as u8,
                        (s[9] * 255.) as u8,
                        (s[10] * 255.) as u8,
                        74,
                    ),
                ),
            };
            mesh.add_colored_rect(Rect::from_center_size(pos, vec2(size, size)), color);
        }
    }
    let mesh = Arc::new(mesh);
    ui.ctx().data_mut(|m| {
        m.insert_temp(
            key,
            Preview {
                rect,
                scene,
                mesh: mesh.clone(),
            },
        )
    });
    mesh.into()
}
