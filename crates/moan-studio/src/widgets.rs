//! Small Logic-style widgets shared by the local toolbars (Tracks area, Mixer).
use crate::i18n::tr;
use egui::{
    pos2, vec2, Align2, Color32, FontId, Id, Painter, Pos2, Rect, Response, Sense, Shape, Stroke,
    Ui,
};

pub const TEXT: Color32 = Color32::from_rgb(0xdc, 0xdc, 0xdc);
pub const TEXT_DIM: Color32 = Color32::from_rgb(0x96, 0x96, 0x96);
pub const BTN_BG: Color32 = Color32::from_rgb(0x58, 0x58, 0x58);
pub const BLUE: Color32 = Color32::from_rgb(0x2f, 0x6f, 0xd8);

pub fn stroke(c: Color32) -> Stroke {
    Stroke::new(1.3, c)
}

/// Whether `resp` asks for its right-click menu this frame: a right-click (or long touch), and
/// on macOS also a Control-click, as with a one-button mouse or a trackpad.
pub fn context_click(resp: &Response) -> bool {
    let control_click =
        cfg!(target_os = "macos") && resp.clicked() && resp.ctx.input(|i| i.modifiers.ctrl);
    resp.secondary_clicked() || control_click
}

/// Right-click menu at the pointer for `resp` (see [`context_click`]). Closes when an entry is
/// clicked, the pointer clicks elsewhere or Escape is pressed.
pub fn context_menu(resp: &Response, add_contents: impl FnOnce(&mut Ui)) {
    context_menu_shown(resp, false, add_contents);
}

/// [`context_menu`], or with `shown` the menu open over the middle of `resp` without a click
/// (only for the layout pictures, `--shots`).
pub fn context_menu_shown(resp: &Response, shown: bool, add_contents: impl FnOnce(&mut Ui)) {
    let open = if context_click(resp) || shown {
        Some(egui::SetOpenCommand::Bool(true))
    } else if resp.clicked() {
        Some(egui::SetOpenCommand::Bool(false))
    } else {
        None
    };
    let popup = egui::Popup::menu(resp).open_memory(open);
    let popup = if shown {
        popup.at_position(resp.rect.center())
    } else {
        popup.at_pointer_fixed()
    };
    popup.show(|ui| {
        ui.set_min_width(190.0);
        add_contents(ui);
    });
}

/// Text button with a small down chevron (Logic's "Edit ⌄"). Returns the response and width.
pub fn menu_title(
    ui: &Ui,
    g: &Painter,
    left: f32,
    cy: f32,
    label: &str,
    id: Id,
) -> (Response, f32) {
    let label = tr(label);
    let font = FontId::proportional(13.0);
    let w = g.layout_no_wrap(label.into(), font.clone(), TEXT).size().x + 22.0;
    let r = Rect::from_min_size(pos2(left, cy - 10.0), vec2(w, 20.0));
    let resp = ui.interact(r, id, Sense::click());
    if resp.hovered() {
        g.rect_filled(r, 4.0, Color32::from_white_alpha(14));
    }
    g.text(
        pos2(r.left() + 6.0, cy),
        Align2::LEFT_CENTER,
        label,
        font,
        TEXT,
    );
    let c = pos2(r.right() - 8.0, cy + 1.0);
    g.add(Shape::line(
        vec![
            c + vec2(-3.0, -1.5),
            c + vec2(0.0, 1.5),
            c + vec2(3.0, -1.5),
        ],
        stroke(TEXT_DIM),
    ));
    (resp, w)
}

/// Popup button with a double chevron (Logic's "Smart ⇕").
pub fn popup_button(ui: &Ui, g: &Painter, rect: Rect, id: Id, text: &str) -> Response {
    let resp = ui.interact(rect, id, Sense::click());
    g.rect_filled(
        rect,
        4.0,
        if resp.hovered() {
            Color32::from_gray(0x60)
        } else {
            BTN_BG
        },
    );
    // Long values (some languages) end in "…" instead of running under the arrows.
    let font = FontId::proportional(12.5);
    let shown = crate::mixer::elide(g, text, &font, rect.width() - 26.0);
    g.text(
        pos2(rect.left() + 8.0, rect.center().y),
        Align2::LEFT_CENTER,
        shown,
        font,
        TEXT,
    );
    let c = pos2(rect.right() - 9.0, rect.center().y);
    g.add(Shape::line(
        vec![
            c + vec2(-2.5, -1.5),
            c + vec2(0.0, -4.0),
            c + vec2(2.5, -1.5),
        ],
        stroke(TEXT),
    ));
    g.add(Shape::line(
        vec![c + vec2(-2.5, 1.5), c + vec2(0.0, 4.0), c + vec2(2.5, 1.5)],
        stroke(TEXT),
    ));
    resp
}

/// Back chevron at the start of a local toolbar (dim: nothing to go back to yet).
pub fn back_chevron(g: &Painter, at: egui::Pos2) {
    g.add(Shape::line(
        vec![
            at + vec2(3.0, -5.0),
            at + vec2(-2.0, 0.0),
            at + vec2(3.0, 5.0),
        ],
        stroke(TEXT_DIM),
    ));
}

/// Entries that exist in Logic but are not implemented yet are drawn disabled.
/// Undo and Redo entries for the local Edit menus, greyed when there is nothing to undo or
/// redo. The one picked goes to `pick` (and from there to `UiState::undo_cmd`).
pub fn undo_items(
    ui: &mut Ui,
    can_undo: bool,
    can_redo: bool,
    pick: &mut Option<crate::undo::UndoCmd>,
) {
    use egui::{Key, KeyboardShortcut, Modifiers};
    let key = |m, k| ui.ctx().format_shortcut(&KeyboardShortcut::new(m, k));
    let (undo_key, redo_key) = (
        key(Modifiers::COMMAND, Key::Z),
        key(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z),
    );
    if ui
        .add_enabled(
            can_undo,
            egui::Button::new(tr("Undo")).shortcut_text(undo_key),
        )
        .clicked()
    {
        *pick = Some(crate::undo::UndoCmd::Undo);
        ui.close();
    }
    if ui
        .add_enabled(
            can_redo,
            egui::Button::new(tr("Redo")).shortcut_text(redo_key),
        )
        .clicked()
    {
        *pick = Some(crate::undo::UndoCmd::Redo);
        ui.close();
    }
}

pub fn todo_item(ui: &mut Ui, label: &str) {
    ui.add_enabled(false, egui::Button::new(tr(label)));
}

/// Horizontal slider (thin groove, round knob). Returns the new 0..1 value when dragged.
pub fn slider_h(
    ui: &Ui,
    g: &Painter,
    rect: Rect,
    id: Id,
    value: f32,
    enabled: bool,
) -> Option<f32> {
    let cy = rect.center().y;
    let v = value.clamp(0.0, 1.0);
    let groove = Rect::from_min_max(pos2(rect.left(), cy - 2.0), pos2(rect.right(), cy + 2.0));
    g.rect_filled(groove, 2.0, Color32::from_gray(0x24));
    let knob = pos2(rect.left() + 6.0 + (rect.width() - 12.0) * v, cy);
    let (fill, edge) = if enabled {
        (Color32::from_gray(0xc4), Color32::from_gray(0x70))
    } else {
        (Color32::from_gray(0x6a), Color32::from_gray(0x50))
    };
    g.circle_filled(knob, 6.0, fill);
    g.circle_stroke(knob, 6.0, Stroke::new(1.0, edge));
    if !enabled {
        return None;
    }
    let resp = ui.interact(rect.expand2(vec2(2.0, 5.0)), id, Sense::click_and_drag());
    resp.interact_pointer_pos()
        .map(|p| ((p.x - rect.left() - 6.0) / (rect.width() - 12.0)).clamp(0.0, 1.0))
}

/// Logic's rotary knob: dark bezel, bipolar LED arc, metallic domed body, crisp pointer, and
/// calibrated detent ticks. `value` runs from -1 (full left) to 1 (full right), 0 = up.
pub fn draw_knob(g: &Painter, c: Pos2, r: f32, value: f32) {
    let v = value.clamp(-1.0, 1.0);
    let arc_r = r + 3.0;
    // Soft shadow and dark bezel.
    g.circle_filled(c + vec2(0.0, 1.2), r + 2.4, Color32::from_black_alpha(95));
    g.circle_filled(c, r + 1.8, Color32::from_rgb(0x1b, 0x1b, 0x20));

    // Recessed bipolar LED track (-135°..+135° from 12 o'clock).
    let arc_pts = |start_deg: f32, end_deg: f32, steps: usize| -> Vec<Pos2> {
        (0..=steps)
            .map(|i| {
                let deg = start_deg + (end_deg - start_deg) * (i as f32 / steps as f32);
                let a = (deg - 90.0).to_radians();
                c + vec2(a.cos(), a.sin()) * arc_r
            })
            .collect()
    };
    g.add(Shape::line(
        arc_pts(-135.0, 135.0, 24),
        Stroke::new(1.8, Color32::from_rgb(0x2c, 0x2c, 0x33)),
    ));
    // Active bipolar glow arc from center (0°) to current angle.
    if v.abs() > 0.02 {
        let end_deg = v * 135.0;
        let steps = ((v.abs() * 14.0).ceil() as usize).max(3);
        let pts = arc_pts(0.0, end_deg, steps);
        g.add(Shape::line(
            pts.clone(),
            Stroke::new(3.2, Color32::from_rgba_unmultiplied(0x3a, 0x9b, 0xff, 70)),
        ));
        g.add(Shape::line(
            pts,
            Stroke::new(1.9, Color32::from_rgb(0x4a, 0xb0, 0xff)),
        ));
    }

    // Center detent tick at 12 o'clock + flanking bottom ticks (5 and 7 o'clock).
    let top_a = (-90.0f32).to_radians();
    let top_d = vec2(top_a.cos(), top_a.sin());
    g.line_segment(
        [c + top_d * (arc_r - 0.5), c + top_d * (arc_r + 2.4)],
        Stroke::new(
            1.2,
            if v.abs() <= 0.02 {
                Color32::from_rgb(0x66, 0xc2, 0xff)
            } else {
                Color32::from_gray(0x88)
            },
        ),
    );
    for deg in [-140.0f32, 140.0] {
        let a = (deg - 90.0).to_radians();
        let d = vec2(a.cos(), a.sin());
        g.line_segment(
            [c + d * (r + 3.6), c + d * (r + 5.6)],
            Stroke::new(1.0, Color32::from_gray(0x9a)),
        );
    }

    // Domed metallic body: darker rim, brushed centre and subtle top-left specular highlight.
    g.circle_filled(c, r, Color32::from_rgb(0x52, 0x54, 0x5c));
    g.circle_filled(
        c + vec2(-r * 0.1, -r * 0.14),
        r * 0.84,
        Color32::from_rgb(0x76, 0x79, 0x84),
    );
    g.circle_filled(
        c + vec2(-r * 0.2, -r * 0.28),
        r * 0.44,
        Color32::from_rgb(0x98, 0x9c, 0xa8),
    );
    g.circle_stroke(c, r, Stroke::new(1.0, Color32::from_rgb(0x3a, 0x3b, 0x42)));

    // Pointer line with glowing tip.
    let a = (-90.0 + v * 135.0).to_radians();
    let d = vec2(a.cos(), a.sin());
    g.line_segment(
        [c + d * (r * 0.18), c + d * (r * 0.88)],
        Stroke::new(1.9, Color32::from_gray(0xf8)),
    );
}
