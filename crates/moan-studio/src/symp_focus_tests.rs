use super::*;
use egui::{Event, Modifiers, PointerButton, RawInput, Vec2};

struct Workspace {
    ctx: egui::Context,
    rack: SympRackState,
    project: Project,
    audition: Vec<Audition>,
    arrange: Rect,
}

impl Workspace {
    fn new(instrument: &'static str) -> Self {
        Self {
            ctx: egui::Context::default(),
            rack: SympRackState {
                open: true,
                focused: true,
                focus_placement: FocusPlacement::Floating,
                selected_id: instrument,
                ..Default::default()
            },
            project: Project::empty(),
            audition: Vec::new(),
            arrange: Rect::NOTHING,
        }
    }

    fn frame(&mut self, events: Vec<Event>) -> egui::FullOutput {
        let ctx = self.ctx.clone();
        let mut output = ctx.run_ui(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 820.0))),
                events,
                ..Default::default()
            },
            |ui| {
                begin_workspace(ui, &mut self.rack);
                if self.rack.mixer_docked() {
                    egui::Panel::bottom("test_bottom_row")
                        .exact_size(350.0)
                        .show(ui, |ui| {
                            show_mixer_dock(
                                ui,
                                &mut self.rack,
                                &mut self.project,
                                &mut self.audition,
                                true,
                            );
                        });
                }
                show_workspace_tile(ui, &mut self.rack, &mut self.project, &mut self.audition);
                self.arrange = ui.available_rect_before_wrap();
                show_symp_window(&ctx, &mut self.rack, &mut self.project, &mut self.audition);
            },
        );
        output.textures_delta.clear();
        output
    }

    fn rect(&self) -> Rect {
        self.ctx
            .memory(|memory| memory.area_rect(egui::Id::unique("symp_instrument_focus")))
            .unwrap()
    }

    fn click(&mut self, label: &str) {
        let output = self.frame(vec![]);
        let position = output
            .shapes
            .iter()
            .find_map(|shape| text_center(&shape.shape, label))
            .unwrap_or_else(|| panic!("button {label} is missing"));
        self.frame(vec![Event::PointerMoved(position), button(position, true)]);
        self.frame(vec![button(position, false)]);
    }
}

fn text_center(shape: &Shape, label: &str) -> Option<Pos2> {
    match shape {
        Shape::Text(text) if text.galley.job.text == label => {
            Some(text.visual_bounding_rect().center())
        }
        Shape::Vec(shapes) => shapes.iter().find_map(|shape| text_center(shape, label)),
        _ => None,
    }
}

fn button(pos: Pos2, pressed: bool) -> Event {
    Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    }
}

#[test]
fn focus_grip_moves_the_titleless_window_and_escape_restores_the_browser() {
    let mut w = Workspace::new("org.symp.freyja");
    w.frame(vec![]);
    w.frame(vec![]);
    let start = w.rect();
    let grip = start.min + vec2(21.0, 15.0);
    let delta = vec2(54.0, 32.0);
    w.frame(vec![Event::PointerMoved(grip), button(grip, true)]);
    w.frame(vec![Event::PointerMoved(grip + delta)]);
    w.frame(vec![button(grip + delta, false)]);
    w.frame(vec![]);
    assert!(
        w.rect().left() > start.left() + 30.0,
        "grip did not move the window"
    );
    assert!(w.rect().top() > start.top(), "window did not move down");
    w.frame(vec![Event::Key {
        key: egui::Key::Escape,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    }]);
    assert!(w.rack.open && !w.rack.focused);
}

#[test]
fn tile_buttons_reserve_arrange_width_detach_and_close() {
    let mut w = Workspace::new("org.symp.hexafm");
    w.frame(vec![]);
    w.frame(vec![]);
    let arrange = w.arrange;
    w.click("Tile right");
    w.frame(vec![]);
    assert_eq!(w.rack.focus_placement, FocusPlacement::Right);
    assert!(w.arrange.right() < arrange.right() - 300.0);
    assert_eq!(w.arrange.left(), arrange.left());
    w.click("Assign");
    assert_eq!(w.rack.web_track(&w.project), Some(0));

    w.click("Tile left");
    w.frame(vec![]);
    assert_eq!(w.rack.focus_placement, FocusPlacement::Left);
    assert!(w.arrange.left() > arrange.left() + 300.0);
    assert_eq!(w.arrange.right(), arrange.right());

    w.click("Float");
    w.frame(vec![]);
    assert_eq!(w.rack.focus_placement, FocusPlacement::Floating);
    assert_eq!(w.arrange, arrange);

    w.rack.web_note = Some((0, 60));
    w.click("Close");
    assert!(!w.rack.open);
    assert!(!w.rack.focused);
    assert!(w.audition.contains(&Audition::OffTrack {
        pitch: 60,
        track: 0
    }));
}

#[test]
fn edge_snap_targets_the_workspace() {
    let workspace = Rect::from_min_size(pos2(200.0, 70.0), Vec2::new(900.0, 600.0));
    assert_eq!(
        focus_edge(workspace, pos2(215.0, 140.0)),
        Some(FocusPlacement::Left)
    );
    assert_eq!(
        focus_edge(workspace, pos2(1090.0, 140.0)),
        Some(FocusPlacement::Right)
    );
    assert_eq!(
        focus_edge(workspace, pos2(500.0, 658.0)),
        Some(FocusPlacement::Dock)
    );
    assert_eq!(focus_edge(workspace, pos2(500.0, 140.0)), None);
    assert_eq!(focus_edge(workspace, pos2(215.0, 20.0)), None);
}

#[test]
fn dragging_the_grip_to_the_left_edge_tiles_it() {
    let mut w = Workspace::new("org.symp.halcyon");
    w.frame(vec![]);
    w.frame(vec![]);
    let grip = w.rect().min + vec2(21.0, 15.0);
    let edge = pos2(12.0, grip.y);
    w.frame(vec![Event::PointerMoved(grip), button(grip, true)]);
    w.frame(vec![Event::PointerMoved(edge)]);
    w.frame(vec![button(edge, false)]);
    w.frame(vec![]);
    assert_eq!(w.rack.focus_placement, FocusPlacement::Left);
    assert!(w.arrange.left() > 300.0);
}

#[test]
fn faceplate_capture_has_bounds_without_the_workspace_controls() {
    let mut w = Workspace::new("org.symp.freyja");
    w.rack.capture_focus = true;
    w.frame(vec![]);
    let output = w.frame(vec![]);
    assert!(!output
        .shapes
        .iter()
        .any(|shape| text_center(&shape.shape, "Close").is_some()));
    let crop = w
        .ctx
        .data(|data| data.get_temp::<Rect>(egui::Id::unique("symp_focus_bounds")))
        .unwrap();
    assert!(crop.width() > 600.0 && crop.height() > 400.0);
    assert!(w.ctx.viewport_rect().contains_rect(crop));
}

#[test]
fn catalog_panels_render_when_tiled() {
    std::thread::Builder::new()
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            for entry in CATALOG {
                let mut workspace = Workspace::new(entry.id);
                workspace.rack.focus_placement = FocusPlacement::Right;
                let output = workspace.frame(vec![]);
                assert!(
                    !workspace.rack.param_specs.is_empty(),
                    "{} has no active engine",
                    entry.id
                );
                assert!(
                    !output.shapes.is_empty()
                        && (400.0..1000.0).contains(&workspace.arrange.right()),
                    "{} did not draw in a side tile",
                    entry.id
                );
                workspace.rack.focus_placement = FocusPlacement::Dock;
                let output = workspace.frame(vec![]);
                assert!(
                    output
                        .shapes
                        .iter()
                        .any(|shape| text_center(&shape.shape, "Close").is_some())
                        && workspace.arrange.bottom() < 500.0
                        && workspace.rack.focus_rendered_in_workspace,
                    "{} did not draw in the mixer dock",
                    entry.id
                );
            }
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn mixer_input_opens_closes_and_reopens_its_instrument_below_the_timeline() {
    let ctx = egui::Context::default();
    let mut project = Project::empty();
    let mut state = crate::UiState::new();
    let instrument = moan_symp::find_entry("org.symp.hexafm").unwrap();
    state.suite.symp.open_instrument(instrument.id);
    state.suite.symp.ensure_loaded();
    state.suite.symp.apply_preset(4);
    state.suite.symp.assign_to_selected_track(&mut project);
    state.suite.symp.open = false;
    state.suite.symp.focused = false;
    let rev = project.song_rev;
    let mut timeline = Rect::NOTHING;
    let mut frame = |events| {
        let mut output = ctx.run_ui(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 820.0))),
                events,
                ..Default::default()
            },
            |ui| {
                crate::bottom_workspace(
                    ui,
                    &mut project,
                    &mut state,
                    &crate::mixer::Meters::default(),
                );
                timeline = ui.available_rect_before_wrap();
                show_symp_window(
                    &ctx,
                    &mut state.suite.symp,
                    &mut project,
                    &mut state.audition,
                );
            },
        );
        output.textures_delta.clear();
        (
            output,
            timeline,
            state.suite.symp.mixer_docked(),
            state.suite.symp.preset_index,
            project.song_rev,
        )
    };
    let locate = |output: &egui::FullOutput, label: &str| {
        output
            .shapes
            .iter()
            .find_map(|shape| text_center(&shape.shape, label))
            .unwrap_or_else(|| panic!("missing {label}"))
    };
    let _ = frame(vec![]);
    let (out, original_timeline, docked, _, _) = frame(vec![]);
    assert!(!docked);
    let slot_pos = locate(&out, "HexaFM");
    frame(vec![Event::PointerMoved(slot_pos), button(slot_pos, true)]);
    frame(vec![button(slot_pos, false)]);
    let (out, docked_timeline, docked, preset, song_rev) = frame(vec![]);
    assert!(docked);
    assert_eq!(docked_timeline, original_timeline);
    assert_eq!(song_rev, rev);
    assert_eq!(preset, 4);
    let close = locate(&out, "Close");
    assert!(close.x > slot_pos.x + 400.0);
    assert!(close.y >= docked_timeline.bottom());
    assert!(slot_pos.y > docked_timeline.bottom());

    frame(vec![Event::PointerMoved(close), button(close, true)]);
    frame(vec![button(close, false)]);
    let (_, _, docked, _, _) = frame(vec![]);
    assert!(!docked);
    frame(vec![Event::PointerMoved(slot_pos), button(slot_pos, true)]);
    frame(vec![button(slot_pos, false)]);
    let (_, _, docked, _, song_rev) = frame(vec![]);
    assert!(docked);
    assert_eq!(song_rev, rev);
}
