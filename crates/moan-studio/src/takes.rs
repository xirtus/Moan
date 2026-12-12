//! Take folders, as in Logic: recording with the Cycle on makes a new take on every pass, and
//! the passes are kept together in one region. A comp says which take plays in each stretch
//! (the last take everywhere to begin with); the notes of the comp are copied into the
//! region's own `notes`, so the engine, the Piano Roll and the Event list need no special case.

use crate::model::{CompSegment, Control, Note, Take, TakeFolder};
use std::f32::consts::FRAC_PI_2;

const EPS: f32 = 1e-4;

/// Default equal-power crossfade duration (5 ms) applied at audio comping take transitions
/// so take switches have zero clicks or discontinuities.
pub const DEFAULT_COMP_CROSSFADE_MS: f32 = 5.0;

/// One audio comping slice selecting a specific take over `[start_sample, end_sample)`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AudioCompSlice {
    pub start_sample: usize,
    pub end_sample: usize,
    pub take: usize,
}

/// Renders a mono comped audio buffer from multiple aligned `takes` according to `slices`,
/// applying an equal-power cosine/sine crossfade (`cos(θ)` / `sin(θ)`, `cos² + sin² = 1`)
/// of duration `crossfade_ms` (typically [`DEFAULT_COMP_CROSSFADE_MS`] = 5 ms) across every
/// contiguous transition between different takes so boundaries are click-free.
pub fn render_comped_audio(
    takes: &[&[f32]],
    slices: &[AudioCompSlice],
    sample_rate: f32,
    crossfade_ms: f32,
) -> Vec<f32> {
    if slices.is_empty() || takes.is_empty() {
        return Vec::new();
    }

    let mut ordered: Vec<AudioCompSlice> = slices
        .iter()
        .copied()
        .filter(|s| s.end_sample > s.start_sample)
        .collect();
    if ordered.is_empty() {
        return Vec::new();
    }
    ordered.sort_by_key(|s| s.start_sample);

    let total_len = ordered.iter().map(|s| s.end_sample).max().unwrap_or(0);
    let mut out = vec![0.0f32; total_len];

    let sample_at = |take_idx: usize, pos: usize| -> f32 {
        takes
            .get(take_idx)
            .and_then(|buf| buf.get(pos))
            .copied()
            .filter(|v| v.is_finite())
            .unwrap_or(0.0)
    };

    // 1. Copy each slice's raw audio into the output buffer.
    for s in &ordered {
        for pos in s.start_sample..s.end_sample {
            out[pos] = sample_at(s.take, pos);
        }
    }

    // 2. Apply equal-power cosine crossfade across every transition between different takes.
    let xfade_samples = if sample_rate.is_finite()
        && sample_rate > 0.0
        && crossfade_ms.is_finite()
        && crossfade_ms > 0.0
    {
        (sample_rate * crossfade_ms * 0.001).round() as usize
    } else {
        0
    };

    if xfade_samples >= 2 {
        for pair in ordered.windows(2) {
            let prev = pair[0];
            let next = pair[1];
            if prev.take == next.take || prev.end_sample != next.start_sample {
                continue;
            }
            let boundary = next.start_sample;
            let prev_len = prev.end_sample - prev.start_sample;
            let next_len = next.end_sample - next.start_sample;
            // Keep each side within half of its slice so neighbouring crossfades never collide.
            let half = (xfade_samples / 2)
                .min(prev_len / 2)
                .min(next_len / 2);
            if half == 0 {
                continue;
            }
            let xf_start = boundary - half;
            let xf_end = boundary + half;
            let xf_len = xf_end - xf_start;
            let denom = (xf_len + 1) as f32;

            for (k, pos) in (xf_start..xf_end).enumerate() {
                let t = (k + 1) as f32 / denom;
                let theta = t * FRAC_PI_2;
                let fade_out = theta.cos();
                let fade_in = theta.sin();
                let a = sample_at(prev.take, pos);
                let b = sample_at(next.take, pos);
                out[pos] = a * fade_out + b * fade_in;
            }
        }
    }

    out
}

impl TakeFolder {
    /// A folder of `takes` over `len` beats whose comp plays the last take throughout.
    pub fn new(takes: Vec<Take>, len: f32) -> Self {
        let last = takes.len().saturating_sub(1);
        Self {
            comp: vec![CompSegment {
                start: 0.0,
                end: len,
                take: last,
            }],
            takes,
            len,
            open: false,
        }
    }

    /// The notes and controllers the comp plays: each take contributes what starts inside
    /// the stretches that use it.
    pub fn flatten(&self) -> (Vec<Note>, Vec<Control>) {
        let mut notes = Vec::new();
        let mut controls = Vec::new();
        for seg in &self.comp {
            let Some(take) = self.takes.get(seg.take) else {
                continue;
            };
            let inside = |start: f32| start >= seg.start - EPS && start < seg.end - EPS;
            notes.extend(take.notes.iter().filter(|n| inside(n.start)).copied());
            controls.extend(take.controls.iter().filter(|c| inside(c.start)).copied());
        }
        notes.sort_by(|a, b| a.start.total_cmp(&b.start).then(a.pitch.cmp(&b.pitch)));
        controls.sort_by(|a, b| a.start.total_cmp(&b.start));
        (notes, controls)
    }

    /// Copies the comp into a region's own notes and controllers.
    pub fn apply(&self, notes: &mut Vec<Note>, controls: &mut Vec<Control>) {
        (*notes, *controls) = self.flatten();
    }

    /// Split at Playhead on a take folder, `at` beats from its start: each take is cut as a MIDI
    /// region is (see `region_edit::cut_notes`) and the comp is cut too, so the two folders play
    /// the same passage on either side of the cut.
    pub fn split(&self, at: f32) -> (TakeFolder, TakeFolder) {
        let at = at.clamp(0.0, self.len);
        let (mut left, mut right) = (Vec::new(), Vec::new());
        for take in &self.takes {
            let (ln, lc, rn, rc) = crate::region_edit::cut_notes(&take.notes, &take.controls, at);
            left.push(Take {
                notes: ln,
                controls: lc,
            });
            right.push(Take {
                notes: rn,
                controls: rc,
            });
        }
        let (mut left_comp, mut right_comp) = (Vec::new(), Vec::new());
        for seg in &self.comp {
            if seg.start < at - EPS {
                left_comp.push(CompSegment {
                    end: seg.end.min(at),
                    ..*seg
                });
            }
            if seg.end > at + EPS {
                right_comp.push(CompSegment {
                    start: seg.start.max(at) - at,
                    end: seg.end - at,
                    take: seg.take,
                });
            }
        }
        (
            TakeFolder {
                takes: left,
                comp: left_comp,
                len: at,
                open: self.open,
            },
            TakeFolder {
                takes: right,
                comp: right_comp,
                len: self.len - at,
                open: self.open,
            },
        )
    }

    /// Joins `right` after `left`, where the two are next to each other: take N of `right`
    /// follows take N of `left`, and the comp follows too (neighbours of one take join up). Only
    /// folders with the same number of takes join; `None` for any other.
    pub fn joined(left: &TakeFolder, right: &TakeFolder) -> Option<TakeFolder> {
        if left.takes.len() != right.takes.len() {
            return None;
        }
        let off = left.len;
        let takes = left
            .takes
            .iter()
            .zip(&right.takes)
            .map(|(a, b)| Take {
                notes: a
                    .notes
                    .iter()
                    .copied()
                    .chain(b.notes.iter().map(|n| Note {
                        start: n.start + off,
                        ..*n
                    }))
                    .collect(),
                controls: a
                    .controls
                    .iter()
                    .copied()
                    .chain(b.controls.iter().map(|c| Control {
                        start: c.start + off,
                        ..*c
                    }))
                    .collect(),
            })
            .collect();
        let mut comp = left.comp.clone();
        for seg in &right.comp {
            let seg = CompSegment {
                start: seg.start + off,
                end: seg.end + off,
                take: seg.take,
            };
            match comp.last_mut() {
                Some(prev) if prev.take == seg.take && (seg.start - prev.end).abs() < EPS => {
                    prev.end = seg.end;
                }
                _ => comp.push(seg),
            }
        }
        Some(TakeFolder {
            takes,
            comp,
            len: left.len + right.len,
            open: left.open,
        })
    }

    /// Logic's swipe on a take: the stretch `a..b` (beats) now plays `take`. The rest of the
    /// comp keeps what it had, and neighbouring stretches of the same take join up.
    pub fn swipe(&mut self, take: usize, a: f32, b: f32) {
        if take >= self.takes.len() {
            return;
        }
        let (a, b) = if a <= b { (a, b) } else { (b, a) };
        let (a, b) = (a.clamp(0.0, self.len), b.clamp(0.0, self.len));
        if b - a < EPS {
            return;
        }
        let mut out: Vec<CompSegment> = Vec::new();
        for seg in &self.comp {
            if seg.start < a - EPS {
                out.push(CompSegment {
                    end: seg.end.min(a),
                    ..*seg
                });
            }
            if seg.end > b + EPS {
                out.push(CompSegment {
                    start: seg.start.max(b),
                    ..*seg
                });
            }
        }
        out.push(CompSegment {
            start: a,
            end: b,
            take,
        });
        out.sort_by(|x, y| x.start.total_cmp(&y.start));
        let mut merged: Vec<CompSegment> = Vec::new();
        for seg in out {
            match merged.last_mut() {
                Some(prev) if prev.take == seg.take && (seg.start - prev.end).abs() < EPS => {
                    prev.end = seg.end;
                }
                _ => merged.push(seg),
            }
        }
        self.comp = merged;
    }

    /// Converts the folder's beat-based comp segments into sample-accurate [`AudioCompSlice`]s
    /// for use with [`render_comped_audio`].
    pub fn audio_comp_slices(&self, bpm: f32, sample_rate: f32) -> Vec<AudioCompSlice> {
        if !bpm.is_finite() || bpm <= 0.0 || !sample_rate.is_finite() || sample_rate <= 0.0 {
            return Vec::new();
        }
        let samples_per_beat = (60.0 / bpm) * sample_rate;
        self.comp
            .iter()
            .filter_map(|seg| {
                let start_sample = (seg.start.max(0.0) * samples_per_beat).round() as usize;
                let end_sample = (seg.end.max(0.0) * samples_per_beat).round() as usize;
                (end_sample > start_sample).then_some(AudioCompSlice {
                    start_sample,
                    end_sample,
                    take: seg.take,
                })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn note(start: f32) -> Note {
        Note {
            start,
            len: 0.5,
            pitch: 60,
            vel: 100,
        }
    }

    fn folder() -> TakeFolder {
        // Take 0 plays at 0, 2, 5; take 1 at 1, 3, 6. Eight beats long.
        let take = |starts: &[f32]| Take {
            notes: starts.iter().map(|&s| note(s)).collect(),
            controls: Vec::new(),
        };
        TakeFolder::new(vec![take(&[0.0, 2.0, 5.0]), take(&[1.0, 3.0, 6.0])], 8.0)
    }

    fn starts(f: &TakeFolder) -> Vec<f32> {
        f.flatten().0.iter().map(|n| n.start).collect()
    }

    #[test]
    fn the_last_take_plays_everywhere_to_begin_with() {
        let f = folder();
        assert_eq!(f.comp.len(), 1);
        assert_eq!(starts(&f), vec![1.0, 3.0, 6.0]);
    }

    #[test]
    fn a_swipe_takes_over_only_its_stretch() {
        let mut f = folder();
        f.swipe(0, 1.5, 5.5);
        assert_eq!(
            f.comp
                .iter()
                .map(|s| (s.start, s.end, s.take))
                .collect::<Vec<_>>(),
            vec![(0.0, 1.5, 1), (1.5, 5.5, 0), (5.5, 8.0, 1)]
        );
        assert_eq!(starts(&f), vec![1.0, 2.0, 5.0, 6.0]);
    }

    #[test]
    fn swiping_backwards_and_past_the_ends_is_fine() {
        let mut f = folder();
        f.swipe(0, 20.0, -3.0);
        assert_eq!(f.comp.len(), 1);
        assert_eq!(f.comp[0].take, 0);
        assert_eq!(starts(&f), vec![0.0, 2.0, 5.0]);
    }

    #[test]
    fn neighbouring_stretches_of_one_take_join_up() {
        let mut f = folder();
        f.swipe(0, 2.0, 4.0);
        f.swipe(0, 4.0, 6.0);
        assert_eq!(f.comp.len(), 3);
        assert_eq!((f.comp[1].start, f.comp[1].end), (2.0, 6.0));
        // Swiping the same take back over everything leaves one stretch.
        f.swipe(1, 0.0, 8.0);
        assert_eq!(f.comp.len(), 1);
    }

    #[test]
    fn a_tiny_or_unknown_swipe_changes_nothing() {
        let mut f = folder();
        let before = f.clone();
        f.swipe(0, 3.0, 3.0);
        f.swipe(9, 0.0, 4.0);
        assert_eq!(f, before);
    }

    #[test]
    fn controllers_follow_the_comp_too() {
        let mut f = folder();
        f.takes[0].controls.push(Control {
            start: 0.0,
            num: 64,
            val: 127,
        });
        f.takes[1].controls.push(Control {
            start: 0.0,
            num: 64,
            val: 0,
        });
        assert_eq!(f.flatten().1[0].val, 0);
        f.swipe(0, 0.0, 4.0);
        assert_eq!(f.flatten().1[0].val, 127);
    }

    #[test]
    fn a_split_folder_plays_each_side_of_the_cut_and_joins_back_to_the_same_folder() {
        let mut f = folder();
        f.swipe(0, 1.5, 5.5);
        let (left, right) = f.split(4.0);
        assert_eq!((left.len, right.len), (4.0, 4.0));
        // The comp is cut: take 1 then take 0 on the left, take 0 then take 1 on the right.
        assert_eq!(
            right
                .comp
                .iter()
                .map(|s| (s.start, s.end, s.take))
                .collect::<Vec<_>>(),
            vec![(0.0, 1.5, 0), (1.5, 4.0, 1)]
        );
        assert_eq!(starts(&left), vec![1.0, 2.0]);
        assert_eq!(starts(&right), vec![1.0, 2.0]);
        let joined = TakeFolder::joined(&left, &right).unwrap();
        assert_eq!(joined, f, "the two pieces make the folder again");
    }

    #[test]
    fn folders_join_only_with_the_same_number_of_takes() {
        let f = folder();
        let (left, _) = f.split(4.0);
        let mut other = f.clone();
        other.takes.pop();
        assert!(TakeFolder::joined(&left, &other).is_none());
        assert!(TakeFolder::joined(&other, &left).is_none());
    }

    #[test]
    fn audio_comp_crossfade_eliminates_clicks_at_take_boundaries() {
        let sr = 48_000.0;
        let total = 48_000; // 1.0 s
        let boundary = 24_000; // 0.5 s

        // Worst-case polarity flip: Take 0 is +0.8 DC, Take 1 is -0.8 DC (hard cut jump = 1.6).
        let take0 = vec![0.8f32; total];
        let take1 = vec![-0.8f32; total];
        let slices = vec![
            AudioCompSlice {
                start_sample: 0,
                end_sample: boundary,
                take: 0,
            },
            AudioCompSlice {
                start_sample: boundary,
                end_sample: total,
                take: 1,
            },
        ];

        // Without crossfade (0 ms), the boundary has a 1.6 full-scale click.
        let hard = render_comped_audio(&[&take0, &take1], &slices, sr, 0.0);
        let hard_max_step = hard
            .windows(2)
            .map(|w| (w[1] - w[0]).abs())
            .fold(0.0f32, f32::max);
        assert!(
            (hard_max_step - 1.6).abs() < 1e-4,
            "hard cut should jump by 1.6, got {hard_max_step}"
        );

        // With 5 ms equal-power cosine crossfade (240 samples at 48 kHz), there is zero click!
        let smooth = render_comped_audio(&[&take0, &take1], &slices, sr, DEFAULT_COMP_CROSSFADE_MS);
        assert_eq!(smooth.len(), total);
        let smooth_max_step = smooth
            .windows(2)
            .map(|w| (w[1] - w[0]).abs())
            .fold(0.0f32, f32::max);
        assert!(
            smooth_max_step < 0.02,
            "5 ms equal-power crossfade must eliminate boundary click (max step {smooth_max_step:.5})"
        );
        // Outside the 5 ms crossfade window, original takes are untouched.
        assert!((smooth[0] - 0.8).abs() < 1e-6);
        assert!((smooth[total - 1] - (-0.8)).abs() < 1e-6);

        // Equal-power property at exact midpoint: cos(pi/4) = sin(pi/4) = sqrt(0.5),
        // so +0.8 * cos(pi/4) + (-0.8) * sin(pi/4) = 0.0.
        assert!(
            smooth[boundary].abs() < 0.02,
            "midpoint of opposing takes should cross near 0.0, got {}",
            smooth[boundary]
        );

        // Verify TakeFolder::audio_comp_slices conversion at 120 BPM (0.5 s/beat -> 24000 samples/beat).
        let mut f = folder();
        f.swipe(0, 1.0, 3.0);
        let converted = f.audio_comp_slices(120.0, sr);
        assert_eq!(converted.len(), 3);
        assert_eq!(converted[0], AudioCompSlice { start_sample: 0, end_sample: 24_000, take: 1 });
        assert_eq!(converted[1], AudioCompSlice { start_sample: 24_000, end_sample: 72_000, take: 0 });
        assert_eq!(converted[2], AudioCompSlice { start_sample: 72_000, end_sample: 192_000, take: 1 });
    }
}
