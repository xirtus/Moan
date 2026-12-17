//! Commit the hardware step grid to the DAW's native Pattern editor. Playback,
//! looping, transport changes and project persistence all use the usual song path.
use super::{dense, pattern, Rhythm, NOTES};
use crate::{
    model::{Generated, Generator, Project, Region, TrackKind},
    pattern::{PatternParams, PatternRow},
};
use egui::{Context, Id, Ui};

const EIGHT: &str = "org.symp.drums808";
const NINE: &str = "org.symp.drums909";
const SIX: &str = "org.symp.drums606";

/// The edit grid has one bit per step. Only the 808 has a global accent row.
#[derive(Clone, Copy)]
enum Grid {
    Eight(dense::Beat),
    Compact([u16; 4]),
}
impl Grid {
    fn read(ctx: &Context, id: &str) -> Self {
        if id == EIGHT {
            Self::Eight(dense::beat(ctx))
        } else {
            Self::Compact(pattern(ctx, id))
        }
    }
    fn save(self, ctx: &Context, id: &str) {
        match self {
            Self::Eight(beat) => ctx.data_mut(|d| {
                d.insert_temp(Id::unique("808-machine"), beat);
            }),
            Self::Compact(steps) => ctx.data_mut(|d| {
                d.get_temp_mut_or_default::<Rhythm>(Id::unique(("symp-rhythm", id)))
                    .steps = steps;
            }),
        }
    }
    fn params(&self) -> PatternParams {
        let (pitches, lanes): (&[u8], &[u16]) = match self {
            Self::Eight(b) => (&dense::NOTES_808, &b.steps[b.bank][1..]),
            Self::Compact(bits) => (&NOTES, bits),
        };
        let rows = pitches
            .iter()
            .zip(lanes)
            .map(|(&pitch, &bits)| {
                let mut row = PatternRow::new(pitch);
                for step in 0..16 {
                    if bits & (1 << step) != 0 {
                        let velocity = match self {
                            Self::Eight(b) => b.velocity(step),
                            Self::Compact(_) => 0.85,
                        };
                        row.steps[step] = (velocity * 127.).round() as u8;
                    }
                }
                row
            })
            .collect();
        PatternParams {
            rows,
            ..PatternParams::drums()
        }
    }

    /// Only claim patterns whose full settings can be represented by this panel.
    /// Preserve edited chances, swing, ties, pitches and velocities in the DAW.
    fn recall(mut self, source: &PatternParams) -> Option<Self> {
        let bits = |r: &PatternRow| {
            r.steps
                .iter()
                .take(16)
                .enumerate()
                .fold(0u16, |mask, (i, &v)| mask | (((v != 0) as u16) << i))
        };
        match &mut self {
            Self::Eight(b) => {
                let lanes = &mut b.steps[b.bank];
                lanes.fill(0);
                for (lane, row) in lanes[1..].iter_mut().zip(&source.rows) {
                    *lane = bits(row);
                }
                for row in &source.rows {
                    for (i, &v) in row.steps.iter().take(16).enumerate() {
                        if v > 95 {
                            lanes[0] |= 1 << i;
                            b.accent = ((v as f32 / 127. - 0.75) * 4.).clamp(0., 1.);
                        }
                    }
                }
            }
            Self::Compact(lanes) => {
                for (lane, row) in lanes.iter_mut().zip(&source.rows) {
                    *lane = bits(row);
                }
            }
        }
        (self.params() == *source).then_some(self)
    }
}
fn generated(r: &Region) -> Option<&PatternParams> {
    match &r.generated.as_ref()?.source {
        Generator::Pattern(p) => Some(p),
        _ => None,
    }
}
struct Target {
    track: usize,
    index: Option<usize>,
    bar: f32,
    length: f32,
    name: String,
}

impl Target {
    fn find(project: &Project, id: &str) -> Result<Self, &'static str> {
        let ti = project.selected_track;
        let Some(track) = project.tracks.get(ti) else {
            return Err("Select an instrument track");
        };
        if track.frozen {
            return Err("Unfreeze this track to edit its pattern");
        }
        if track.kind != TrackKind::Instrument || track.symp.as_ref().is_none_or(|s| s.id != id) {
            return Err("Assign this machine to an instrument track");
        }
        let bar0 = project
            .beats_to_bar(project.position_beats.max(0.) + 1e-8)
            .floor();
        let start = project.bar_to_beats(bar0);
        let end = start + 4.;
        let name = format!("Rhythm {} · 16 steps", &id[id.len() - 3..]);
        let mut index = None;
        for (i, r) in track.regions.iter().enumerate() {
            let a = project.region_start_beats(r);
            if a >= end - 1e-6 || project.region_end_beats(r) <= start + 1e-6 {
                continue;
            }
            if index.is_some()
                || r.name != name
                || (a - start).abs() > 1e-6
                || generated(r).is_none()
                || r.audio.is_some()
                || r.folder.is_some()
                || !r.controls.is_empty()
            {
                return Err("Move the playhead to four free beats");
            }
            index = Some(i);
        }
        Ok(Self {
            track: ti,
            index,
            bar: (bar0 + 1.) as f32,
            length: (project.beats_to_bar(end) - bar0) as f32,
            name,
        })
    }
    fn commit(&self, project: &mut Project, source: PatternParams) -> usize {
        let ri = if let Some(ri) = self.index {
            ri
        } else {
            project
                .add_midi_region(self.track, self.bar, self.length)
                .expect("validated instrument track")
        };
        let r = &mut project.tracks[self.track].regions[ri];
        r.name.clone_from(&self.name);
        r.generated = Some(Generated::new(Generator::Pattern(source)));
        project.regenerate(self.track, ri);
        ri
    }
}

pub(crate) fn rhythm_track(ui: &mut Ui, id: &str, project: &mut Project) {
    if !matches!(id, EIGHT | NINE | SIX) {
        return;
    }
    let grid = Grid::read(ui.ctx(), id);
    let target = Target::find(project, id);
    ui.horizontal_wrapped(|ui| {
        let Ok(target) = target else {
            ui.small(target.err().unwrap());
            return;
        };
        let existing = target
            .index
            .and_then(|ri| generated(&project.tracks[target.track].regions[ri]));
        let key = Id::unique(("rhythm-source", id, target.track, target.bar.to_bits()));
        let loaded = ui.data(|d| d.get_temp::<PatternParams>(key));
        let editable = existing.is_none() || existing == loaded.as_ref();
        let recall = existing.and_then(|p| grid.recall(p));
        let next = grid.params();
        let unchanged = existing == Some(&next);
        let has_hits = next.rows.iter().any(|r| r.steps.iter().any(|&v| v > 0));
        let label = if existing.is_none() {
            "Commit to Track"
        } else if unchanged {
            "On Track"
        } else {
            "Update Pattern"
        };
        let submit = ui
            .add_enabled(
                editable && !unchanged && (has_hits || existing.is_some()),
                egui::Button::new(label),
            )
            .on_hover_text(
                "Write 16 sixteenths at the current bar. MIDI follows the project tempo.",
            )
            .clicked();
        if ui
            .add_enabled(recall.is_some(), egui::Button::new("Recall"))
            .on_hover_text("Load this bar into the active pattern bank")
            .clicked()
        {
            recall.unwrap().save(ui.ctx(), id);
            ui.data_mut(|d| d.insert_temp(key, existing.unwrap().clone()));
        }
        if existing.is_some() && recall.is_none() {
            ui.small("Edit this pattern in the Step Sequencer");
        } else if !editable && !unchanged {
            ui.small("Recall before editing");
        } else {
            ui.small(format!(
                "Bar {:.0}   ·   {:.1} BPM",
                target.bar,
                project.tempo_at(project.position_beats)
            ));
        }
        if submit {
            target.commit(project, next.clone());
            ui.data_mut(|d| d.insert_temp(key, next));
        }
    });
    // Use the region's actual start and rate, including a region extended on
    // the timeline. Never schedule a second set of notes from the UI thread.
    if project.playing {
        if let Some(track) = project
            .tracks
            .get(project.selected_track)
            .filter(|t| t.symp.as_ref().is_some_and(|s| s.id == id))
        {
            for r in &track.regions {
                let Some(p) = generated(r) else { continue };
                let beat = project.position_beats - project.region_start_beats(r);
                if beat < 0.
                    || beat >= project.region_len_beats(r)
                    || p.steps != 16
                    || !r.name.starts_with("Rhythm ")
                {
                    continue;
                }
                let step = p.step_at(beat);
                let (rect, _) = ui.allocate_exact_size(
                    egui::vec2(ui.available_width(), 4.),
                    egui::Sense::hover(),
                );
                let width = rect.width() / 16.;
                ui.painter()
                    .rect_filled(rect, 1., egui::Color32::from_gray(52));
                ui.painter().rect_filled(
                    egui::Rect::from_min_size(
                        rect.min + egui::vec2(width * step as f32, 0.),
                        egui::vec2(width, 4.),
                    ),
                    1.,
                    super::ORANGE,
                );
                ui.ctx()
                    .request_repaint_after(std::time::Duration::from_millis(32));
                break;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{model::SympTrackUse, project_io, ui_test::Harness};

    fn project(id: &str) -> Project {
        let mut p = Project::empty();
        let inst = moan_symp::instantiate_instrument(id, 48000.).unwrap();
        p.tracks[0].symp = Some(SympTrackUse {
            id: id.to_owned(),
            preset: 0,
            params: inst
                .param_specs()
                .iter()
                .map(|s| inst.get_param(s.id))
                .collect(),
        });
        p
    }

    #[test]
    fn three_machines_commit_replace_and_recall_with_project_tempo() {
        for id in [EIGHT, NINE, SIX] {
            let mut p = project(id);
            p.sig = (3, 4);
            p.tempo = 137.;
            p.position_beats = 3.5;
            let ctx = Context::default();
            let grid = Grid::read(&ctx, id);
            let target = Target::find(&p, id).unwrap();
            let ri = target.commit(&mut p, grid.params());
            let r = &p.tracks[0].regions[ri];
            assert_eq!(r.start_bar, 2.);
            assert!((p.region_len_beats(r) - 4.).abs() < 1e-5);
            assert!(r.notes.iter().any(|n| n.pitch == 36 && n.start == 0.));
            assert!(r.notes.iter().any(|n| n.pitch == 38 && n.start == 1.));
            if id == EIGHT {
                assert!(r.notes.iter().any(|n| n.vel > 95));
                assert!(r.notes.iter().any(|n| n.vel == 95));
            }
            let mut edited = grid;
            match &mut edited {
                Grid::Eight(b) => b.steps[b.bank][1] ^= 2,
                Grid::Compact(l) => l[0] ^= 2,
            }
            let target = Target::find(&p, id).unwrap();
            assert_eq!(target.index, Some(ri));
            target.commit(&mut p, edited.params());
            assert_eq!(p.tracks[0].regions.len(), 1);
            let (doc, _) = project_io::to_doc(&p);
            let (p, _) = project_io::from_doc(&doc, std::path::Path::new("."), &ctx);
            let r = &p.tracks[0].regions[ri];
            assert!(r.notes.iter().any(|n| n.pitch == 36 && n.start == 0.25));
            let source = generated(r).unwrap();
            grid.recall(source).unwrap().save(&ctx, id);
            assert_eq!(&Grid::read(&ctx, id).params(), source);
            let mut complex = source.clone();
            complex.rows[0].chance[0] = 33;
            assert!(grid.recall(&complex).is_none());
        }
    }

    #[test]
    fn preserves_existing_regions_and_frozen_tracks() {
        let mut p = project(NINE);
        assert!(Target::find(&p, SIX).is_err());
        p.tracks[0].frozen = true;
        assert!(Target::find(&p, NINE).is_err());
        p.tracks[0].frozen = false;
        p.add_midi_region(0, 1.25, 1.).unwrap();
        assert!(Target::find(&p, NINE).is_err());
        p.position_beats = 8.;
        assert!(Target::find(&p, NINE).is_ok());
        assert_eq!(p.tracks[0].regions.len(), 1);
    }

    #[test]
    fn click_commit_change_recall_and_render_audio() {
        for id in [EIGHT, NINE, SIX] {
            let mut p = project(id);
            let mut harness = Harness::new(410., 90.);
            let commit = egui::pos2(26., 8.);
            harness.settle(|ui| rhythm_track(ui, id, &mut p));
            harness.click(commit, |ui| rhythm_track(ui, id, &mut p));
            assert_eq!(p.tracks[0].regions.len(), 1, "{id}");
            let origin = Grid::read(&harness.ctx, id).params();
            let mut changed = Grid::read(&harness.ctx, id);
            match &mut changed {
                Grid::Eight(b) => b.steps[b.bank][1] ^= 2,
                Grid::Compact(l) => l[0] ^= 2,
            }
            changed.save(&harness.ctx, id);
            harness.settle(|ui| rhythm_track(ui, id, &mut p));
            harness.click(egui::pos2(126., 8.), |ui| rhythm_track(ui, id, &mut p));
            assert_eq!(Grid::read(&harness.ctx, id).params(), origin, "{id} recall");
            changed.save(&harness.ctx, id);
            harness.settle(|ui| rhythm_track(ui, id, &mut p));
            harness.click(commit, |ui| rhythm_track(ui, id, &mut p));
            assert_eq!(p.tracks[0].regions.len(), 1);
            let r = &p.tracks[0].regions[0];
            assert_eq!(generated(r), Some(&changed.params()));
            let mut engine = moan_symp::instantiate_instrument(id, 48000.).unwrap();
            let events = r
                .notes
                .iter()
                .filter(|n| n.start == 0.)
                .map(|n| moan_symp::SympEvent {
                    sample_offset: 0,
                    kind: moan_symp::SympEventKind::NoteOn {
                        note: n.pitch,
                        velocity: n.vel as f32 / 127.,
                    },
                })
                .collect::<Vec<_>>();
            let mut wave = [0.; 4096];
            engine.process(&events, &mut wave, &mut [0.; 4096]);
            assert!(wave.iter().all(|s| s.is_finite()) && wave.iter().any(|s| s.abs() > 0.001));
        }
    }

    #[test]
    fn tile_drag_paints_and_erases_skipped_steps() {
        for id in [EIGHT, NINE, SIX] {
            let inst = moan_symp::instantiate_instrument(id, 48000.).unwrap();
            let specs = inst.param_specs();
            let mut v = specs
                .iter()
                .map(|s| inst.get_param(s.id))
                .collect::<Vec<_>>();
            let width = 410.;
            let mut harness = Harness::new(width, 330.);
            let mut run = |ui: &mut Ui| {
                let w = ui.available_width();
                if id == EIGHT {
                    dense::draw(ui, id, specs, &mut v, "Classic");
                } else {
                    super::super::rhythm(ui, id, specs, &mut v);
                }
                assert!(ui.min_rect().width() <= w + 0.5, "{id} spilled");
            };
            let step = |i: f32| {
                if id == EIGHT {
                    egui::pos2((365. + 66.65 * i) * width / 1448., 321. * width / 1448.)
                } else {
                    egui::pos2((52.5 + 41. * i) * width / 720., 261. * width / 720.)
                }
            };
            harness.settle(&mut run);
            for on in [true, false] {
                harness.drag(
                    &[step(1.), step(3.), step(2.)],
                    egui::PointerButton::Primary,
                    &mut run,
                );
                let source = Grid::read(&harness.ctx, id).params();
                for vel in &source.rows[0].steps[1..4] {
                    assert_eq!(*vel > 0, on, "{id} drag");
                }
            }
        }
    }
}
