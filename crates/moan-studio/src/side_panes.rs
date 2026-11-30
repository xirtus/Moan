//! The small panes behind control bar buttons: the Toolbar, the Note Pad and Quick Help.
use crate::file_commands::{document_badge, FileCmd};
use crate::i18n::tr;
use crate::model::Project;
use egui::{pos2, vec2, Align2, Color32, FontId, Painter, Pos2, Rect, Sense, Shape, Stroke, StrokeKind};

/// Width of the Note Pad.
pub const NOTES_WIDTH: f32 = 260.0;
/// Height of the Toolbar row.
pub const TOOLBAR_HEIGHT: f32 = 34.0;

/// The longest note a project keeps, in characters.
pub const MAX_NOTES: usize = 100_000;

#[derive(Clone, Copy)]
enum ToolIcon {
    NewDoc,
    OpenDoc,
    SaveDoc,
    SaveAsDoc,
    Undo,
    Redo,
    NewTrack,
    Marker,
    Capture,
    ZoomIn,
    ZoomOut,
    ZoomFit,
}

fn draw_tool_icon(g: &Painter, c: Pos2, kind: ToolIcon, col: Color32) {
    let s = Stroke::new(1.3, col);
    match kind {
        ToolIcon::NewDoc => {
            let r = Rect::from_center_size(c, vec2(9.0, 11.0));
            g.rect_stroke(r, 1.2, s, StrokeKind::Middle);
            g.line_segment([c + vec2(-2.2, 0.5), c + vec2(2.2, 0.5)], s);
            g.line_segment([c + vec2(0.0, -1.7), c + vec2(0.0, 2.7)], s);
        }
        ToolIcon::OpenDoc => {
            let body = Rect::from_center_size(c + vec2(0.0, 1.0), vec2(11.0, 7.5));
            g.rect_stroke(body, 1.2, s, StrokeKind::Middle);
            g.add(Shape::line(
                vec![
                    pos2(body.left(), body.top()),
                    pos2(body.left() + 1.5, body.top() - 2.2),
                    pos2(body.left() + 5.0, body.top() - 2.2),
                    pos2(body.left() + 6.2, body.top()),
                ],
                s,
            ));
        }
        ToolIcon::SaveDoc | ToolIcon::SaveAsDoc => {
            let r = Rect::from_center_size(c, vec2(10.5, 10.5));
            g.rect_stroke(r, 1.4, s, StrokeKind::Middle);
            let shutter = Rect::from_min_size(pos2(r.left() + 2.5, r.top() + 0.5), vec2(5.0, 3.6));
            g.rect_stroke(shutter, 0.5, Stroke::new(1.0, col), StrokeKind::Middle);
            let label = Rect::from_min_size(pos2(r.left() + 2.2, r.bottom() - 4.0), vec2(6.0, 3.2));
            g.rect_filled(label, 0.5, col.gamma_multiply(0.55));
            if matches!(kind, ToolIcon::SaveAsDoc) {
                let p = c + vec2(4.2, -4.0);
                g.line_segment([p + vec2(-2.0, 0.0), p + vec2(2.0, 0.0)], Stroke::new(1.3, col));
                g.line_segment([p + vec2(0.0, -2.0), p + vec2(0.0, 2.0)], Stroke::new(1.3, col));
            }
        }
        ToolIcon::Undo => {
            g.add(Shape::line(
                vec![
                    c + vec2(-4.5, -1.0),
                    c + vec2(2.0, -1.0),
                    c + vec2(4.5, 1.5),
                    c + vec2(2.0, 4.0),
                ],
                s,
            ));
            g.add(Shape::line(
                vec![
                    c + vec2(-2.0, -3.5),
                    c + vec2(-4.8, -1.0),
                    c + vec2(-2.0, 1.5),
                ],
                s,
            ));
        }
        ToolIcon::Redo => {
            g.add(Shape::line(
                vec![
                    c + vec2(4.5, -1.0),
                    c + vec2(-2.0, -1.0),
                    c + vec2(-4.5, 1.5),
                    c + vec2(-2.0, 4.0),
                ],
                s,
            ));
            g.add(Shape::line(
                vec![
                    c + vec2(2.0, -3.5),
                    c + vec2(4.8, -1.0),
                    c + vec2(2.0, 1.5),
                ],
                s,
            ));
        }
        ToolIcon::NewTrack => {
            g.circle_stroke(c, 5.0, s);
            g.line_segment([c + vec2(-2.6, 0.0), c + vec2(2.6, 0.0)], s);
            g.line_segment([c + vec2(0.0, -2.6), c + vec2(0.0, 2.6)], s);
        }
        ToolIcon::Marker => {
            g.line_segment([c + vec2(-2.5, -5.0), c + vec2(-2.5, 5.0)], s);
            g.add(Shape::convex_polygon(
                vec![
                    c + vec2(-2.5, -5.0),
                    c + vec2(4.5, -2.2),
                    c + vec2(-2.5, 0.6),
                ],
                col,
                Stroke::NONE,
            ));
        }
        ToolIcon::Capture => {
            g.circle_stroke(c, 5.0, s);
            g.circle_filled(c, 2.6, Color32::from_rgb(0xe6, 0x34, 0x2c));
        }
        ToolIcon::ZoomIn | ToolIcon::ZoomOut | ToolIcon::ZoomFit => {
            let glass = c + vec2(-1.2, -1.2);
            g.circle_stroke(glass, 4.0, s);
            g.line_segment([c + vec2(1.8, 1.8), c + vec2(4.8, 4.8)], Stroke::new(1.5, col));
            match kind {
                ToolIcon::ZoomIn => {
                    g.line_segment([glass + vec2(-2.0, 0.0), glass + vec2(2.0, 0.0)], Stroke::new(1.1, col));
                    g.line_segment([glass + vec2(0.0, -2.0), glass + vec2(0.0, 2.0)], Stroke::new(1.1, col));
                }
                ToolIcon::ZoomOut => {
                    g.line_segment([glass + vec2(-2.0, 0.0), glass + vec2(2.0, 0.0)], Stroke::new(1.1, col));
                }
                ToolIcon::ZoomFit => {
                    g.rect_stroke(Rect::from_center_size(glass, vec2(3.4, 3.4)), 0.4, Stroke::new(1.0, col), StrokeKind::Middle);
                }
                _ => {}
            }
        }
    }
}

/// Draws a tactile macOS/KDE toolbar pill button with a vector icon, label and optional dirty dot.
#[allow(clippy::too_many_arguments)]
fn toolbar_pill(
    ui: &mut egui::Ui,
    icon: ToolIcon,
    label: &str,
    enabled: bool,
    highlight_dot: Option<Color32>,
    tip: Option<String>,
) -> bool {
    let font = FontId::proportional(11.5);
    let tw = ui
        .painter()
        .layout_no_wrap(label.to_string(), font.clone(), Color32::WHITE)
        .size()
        .x;
    let dot_extra = if highlight_dot.is_some() { 9.0 } else { 0.0 };
    let w = 24.0 + tw + 10.0 + dot_extra;
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, resp) = ui.allocate_exact_size(vec2(w, 24.0), sense);
    if let Some(tip) = tip {
        resp.clone().on_hover_text(tip);
    }
    let g = ui.painter();
    let hot = enabled && resp.hovered();
    let bg = if !enabled {
        Color32::from_rgb(0x21, 0x22, 0x27)
    } else if hot {
        Color32::from_rgb(0x36, 0x39, 0x44)
    } else {
        Color32::from_rgb(0x29, 0x2a, 0x31)
    };
    g.rect_filled(rect, 5.0, bg);
    g.rect_stroke(
        rect,
        5.0,
        Stroke::new(
            1.0,
            if hot {
                Color32::from_rgb(0x52, 0x56, 0x66)
            } else if highlight_dot.is_some() {
                Color32::from_rgb(0x3a, 0x6a, 0xb8)
            } else {
                Color32::from_rgb(0x34, 0x36, 0x40)
            },
        ),
        StrokeKind::Inside,
    );
    let ink = if !enabled {
        Color32::from_gray(0x64)
    } else if hot {
        Color32::WHITE
    } else {
        Color32::from_rgb(0xde, 0xde, 0xe6)
    };
    draw_tool_icon(g, pos2(rect.left() + 12.0, rect.center().y), icon, ink);
    g.text(
        pos2(rect.left() + 23.0, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        font,
        ink,
    );
    if let Some(dot_col) = highlight_dot {
        let dc = pos2(rect.right() - 8.0, rect.center().y);
        g.circle_filled(
            dc,
            4.0,
            Color32::from_rgba_unmultiplied(dot_col.r(), dot_col.g(), dot_col.b(), 80),
        );
        g.circle_filled(dc, 2.5, dot_col);
    }
    enabled && resp.clicked()
}

/// The Toolbar under the control bar (Logic: View > Show Toolbar): document Save/Save As/Open/New
/// parity, edit & zoom tools with vector icons, and a live document status pill.
pub fn toolbar(ui: &mut egui::Ui, p: &mut Project, s: &mut crate::UiState) {
    let ctx = ui.ctx().clone();
    let fmt_key = |cmd: FileCmd| cmd.shortcut().map(|k| ctx.format_shortcut(&k));
    ui.horizontal_centered(|ui| {
        ui.add_space(8.0);
        // Document group: New, Open, Save (with dirty indicator), Save As.
        for (icon, label, cmd, dot) in [
            (ToolIcon::NewDoc, tr("New…"), FileCmd::New, None),
            (ToolIcon::OpenDoc, tr("Open…"), FileCmd::Open, None),
            (
                ToolIcon::SaveDoc,
                tr("Save"),
                FileCmd::Save,
                s.dirty.then_some(Color32::from_rgb(0xf5, 0x9e, 0x0b)),
            ),
            (ToolIcon::SaveAsDoc, tr("Save As…"), FileCmd::SaveAs, None),
        ] {
            let tip = fmt_key(cmd).map(|k| format!("{label} ({k})"));
            if toolbar_pill(ui, icon, label, true, dot, tip) {
                s.file_cmd = Some(cmd);
            }
        }
        ui.separator();

        // Edit & arrangement tools.
        let actions = [
            (ToolIcon::Undo, "Undo"),
            (ToolIcon::Redo, "Redo"),
            (ToolIcon::NewTrack, "New"),
            (ToolIcon::Marker, "Create Marker"),
            (ToolIcon::Capture, "Capture Recording"),
            (ToolIcon::ZoomIn, "Zoom In"),
            (ToolIcon::ZoomOut, "Zoom Out"),
            (ToolIcon::ZoomFit, "Zoom to Fit"),
        ];
        for (idx, (icon, label)) in actions.into_iter().enumerate() {
            if idx == 2 || idx == 5 {
                ui.separator();
            }
            let on = crate::menus::enabled(label, p, s);
            if toolbar_pill(ui, icon, tr(label), on, None, None) {
                crate::menus::apply(label, p, s);
            }
        }

        // Right-aligned live document pill (filename* + dirty dot + reveal/save-as click).
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.add_space(8.0);
            let badge = document_badge(&p.name, s.current_path.as_deref(), s.dirty);
            let dot_col = if s.dirty {
                Color32::from_rgb(0xf5, 0x9e, 0x0b)
            } else if s.has_path {
                Color32::from_rgb(0x38, 0xc9, 0x7c)
            } else {
                Color32::from_rgb(0x6e, 0x72, 0x80)
            };
            let tip = match &s.current_path {
                Some(path) => Some(path.display().to_string()),
                None => Some(tr("Save As…").to_string()),
            };
            if toolbar_pill(ui, ToolIcon::SaveDoc, &badge, true, Some(dot_col), tip) {
                if s.has_path {
                    s.reveal_cmd = true;
                } else {
                    s.file_cmd = Some(FileCmd::SaveAs);
                }
            }
        });
    });
}

/// The Note Pad: free text saved with the project (Logic: Project Notes).
pub fn note_pad(ui: &mut egui::Ui, p: &mut Project) {
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.add_space(8.0);
        ui.strong(tr("Notes"));
    });
    ui.add_space(4.0);
    egui::ScrollArea::vertical().show(ui, |ui| {
        ui.add_sized(
            ui.available_size(),
            egui::TextEdit::multiline(&mut p.notes).char_limit(MAX_NOTES),
        );
    });
}

/// How to do the main things, in a window of its own.
pub fn quick_help(ctx: &egui::Context, s: &mut crate::UiState) {
    egui::Window::new(tr("Quick Help"))
        .open(&mut s.show_quick_help)
        .resizable(false)
        .default_width(320.0)
        .show(ctx, |ui| {
            for line in [
                tr("Space plays and stops. Drag a file onto the window to add it."),
                tr("To record audio, pick the input in the track's Input slot, press R, then Record and Play."),
                tr("To record MIDI, press R on an instrument track, then Record and Play."),
                tr("The I button lets you hear an audio track's input. Use headphones to avoid feedback."),
                tr("With Count-in on, recording starts after one bar of clicks."),
                tr("Capture Recording turns what you just played on a MIDI keyboard into a region."),
            ] {
                ui.label(line);
                ui.add_space(4.0);
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toolbar_renders_document_controls_and_queues_new_file_cmd() {
        let mut h = crate::ui_test::Harness::new(1400.0, 60.0);
        let mut p = Project::empty();
        let mut s = crate::UiState::new();
        s.dirty = true;
        h.frame(vec![], |ui| toolbar(ui, &mut p, &mut s));
        // First pill on the left is New… (starts at x ~ 14, y ~ 17).
        h.click(pos2(36.0, 17.0), |ui| toolbar(ui, &mut p, &mut s));
        assert_eq!(s.file_cmd, Some(FileCmd::New));

        // Clicking the right-aligned document pill when unsaved triggers Save As….
        s.file_cmd = None;
        h.click(pos2(1350.0, 17.0), |ui| toolbar(ui, &mut p, &mut s));
        assert_eq!(s.file_cmd, Some(FileCmd::SaveAs));

        // When saved (has_path), clicking the document pill reveals the file in Finder.
        s.file_cmd = None;
        s.has_path = true;
        s.current_path = Some(std::path::PathBuf::from("/tmp/Song.prowave"));
        h.click(pos2(1350.0, 17.0), |ui| toolbar(ui, &mut p, &mut s));
        assert!(s.reveal_cmd);
    }
}
