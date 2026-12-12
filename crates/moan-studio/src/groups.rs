//! Mix groups: tracks whose Mute and Solo (and, in the Mixer, fader and pan) move together.
//!
//! Mute and Solo can be clicked in several places (the track header, the Mixer strip, a menu),
//! so instead of each place knowing about groups, the app looks once a frame at which tracks'
//! Mute or Solo changed and makes the rest of their group follow ([`propagate`]).
use crate::model::{Project, TrackKind};

/// Minimum VCA group fader trim in dB (`-24.0 dB`).
pub const MIN_VCA_TRIM_DB: f32 = -24.0;
/// Maximum VCA group fader trim in dB (`+12.0 dB`).
pub const MAX_VCA_TRIM_DB: f32 = 12.0;

/// Clamps a VCA group trim offset to the studio range `[-24.0, +12.0]` dB.
#[inline]
pub fn clamp_vca_trim_db(db: f32) -> f32 {
    if db.is_finite() {
        db.clamp(MIN_VCA_TRIM_DB, MAX_VCA_TRIM_DB)
    } else {
        0.0
    }
}

/// Non-destructive VCA fader trim for a mix group (`-24.0..=+12.0` dB, default `0.0`),
/// summed into member tracks' effective gain without moving their individual faders.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VcaGroupTrim {
    pub group_idx: usize,
    pub vca_trim_db: f32,
    pub active: bool,
}

impl Default for VcaGroupTrim {
    fn default() -> Self {
        Self {
            group_idx: 0,
            vca_trim_db: 0.0,
            active: true,
        }
    }
}

impl VcaGroupTrim {
    pub fn new(group_idx: usize, vca_trim_db: f32) -> Self {
        Self {
            group_idx,
            vca_trim_db: clamp_vca_trim_db(vca_trim_db),
            active: true,
        }
    }

    pub fn set_vca_trim_db(&mut self, db: f32) {
        self.vca_trim_db = clamp_vca_trim_db(db);
    }
}

/// Computes the effective track gain in dB for `track_idx`, summing the track's own fader,
/// its assigned VCA track trim (clamped to `-24.0..=+12.0` dB), and any enclosing folder stack
/// trims — without mutating individual track faders.
pub fn effective_track_gain_db(project: &Project, track_idx: usize) -> f32 {
    effective_track_gain_db_with_trims(project, track_idx, &[])
}

/// Computes the effective track gain in dB for `track_idx`, summing the track's own fader,
/// its assigned VCA track trim, enclosing folder stack trims, and any active [`VcaGroupTrim`]
/// entries matching the track's mix group (when the group's `volume` attribute is enabled) —
/// without moving individual track faders.
pub fn effective_track_gain_db_with_trims(
    project: &Project,
    track_idx: usize,
    group_trims: &[VcaGroupTrim],
) -> f32 {
    let Some(track) = project.tracks.get(track_idx) else {
        return 0.0;
    };
    if track.kind == TrackKind::Vca {
        return 0.0;
    }
    let vca_track_trim = project
        .vca_of(track_idx)
        .map_or(0.0, |v| clamp_vca_trim_db(v.volume_db));
    let folder_trim = project.folder_db_of(track_idx);
    let group_trim = match track.group {
        Some(gi) if project.groups.get(gi).is_some_and(|g| g.volume) => group_trims
            .iter()
            .filter(|t| t.active && t.group_idx == gi)
            .map(|t| clamp_vca_trim_db(t.vca_trim_db))
            .sum::<f32>(),
        _ => 0.0,
    };
    track.volume_db + vca_track_trim + folder_trim + group_trim
}

/// What Mute and Solo were at the end of the last frame, plus global VCA group trim state.
#[derive(Default)]
pub struct GroupWatch {
    mute: Vec<bool>,
    solo: Vec<bool>,
    /// Global VCA group trim offset in dB (`-24.0..=+12.0`, default `0.0`).
    pub vca_trim_db: f32,
}

impl GroupWatch {
    /// Forgets what it saw (a project was opened): the next frame only looks.
    pub fn reset(&mut self) {
        self.mute.clear();
        self.solo.clear();
        self.vca_trim_db = 0.0;
    }

    /// Sets the VCA trim offset in dB, clamped to `[-24.0, +12.0]`.
    pub fn set_vca_trim_db(&mut self, db: f32) {
        self.vca_trim_db = clamp_vca_trim_db(db);
    }
}

/// Makes the tracks of a group follow a track whose Mute or Solo was changed since the last
/// call, for the groups that have that attribute.
pub fn propagate(p: &mut Project, watch: &mut GroupWatch) {
    let n = p.tracks.len();
    if watch.mute.len() != n || watch.solo.len() != n {
        // First look, or tracks came and went: nothing to compare with.
        watch.mute = p.tracks.iter().map(|t| t.mute).collect();
        watch.solo = p.tracks.iter().map(|t| t.solo).collect();
        return;
    }
    if p.groups.is_empty() {
        for (i, t) in p.tracks.iter().enumerate() {
            watch.mute[i] = t.mute;
            watch.solo[i] = t.solo;
        }
        return;
    }
    let mut changes: Vec<(usize, bool, bool)> = Vec::new();
    for i in 0..n {
        if p.tracks[i].mute != watch.mute[i] {
            changes.push((i, true, p.tracks[i].mute));
        }
        if p.tracks[i].solo != watch.solo[i] {
            changes.push((i, false, p.tracks[i].solo));
        }
    }
    for (i, is_mute, on) in changes {
        let mates = if is_mute {
            p.group_mates(i, |g| g.mute)
        } else {
            p.group_mates(i, |g| g.solo)
        };
        for j in mates {
            if is_mute {
                p.tracks[j].mute = on;
            } else {
                p.tracks[j].solo = on;
            }
        }
    }
    for (i, t) in p.tracks.iter().enumerate() {
        watch.mute[i] = t.mute;
        watch.solo[i] = t.solo;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::TrackKind;

    fn project() -> Project {
        let mut p = Project::empty();
        for _ in 0..3 {
            p.add_track(TrackKind::Audio);
        }
        // Tracks 0, 1 and 2 are in one group, 3 is alone.
        let g = p.add_group("Drums").unwrap_or(0);
        for i in 0..3 {
            assert!(p.assign_group(i, Some(g)));
        }
        p
    }

    #[test]
    fn mute_and_solo_follow_the_group_and_only_when_the_group_has_them() {
        let mut p = project();
        let mut w = GroupWatch::default();
        propagate(&mut p, &mut w);
        p.tracks[1].mute = true;
        propagate(&mut p, &mut w);
        assert_eq!(
            p.tracks.iter().map(|t| t.mute).collect::<Vec<_>>(),
            [true, true, true, false]
        );
        // Un-muting one un-mutes them all.
        p.tracks[0].mute = false;
        propagate(&mut p, &mut w);
        assert!(p.tracks.iter().all(|t| !t.mute));
        p.tracks[2].solo = true;
        propagate(&mut p, &mut w);
        assert_eq!(
            p.tracks.iter().map(|t| t.solo).collect::<Vec<_>>(),
            [true, true, true, false]
        );
        // A group without Mute leaves the others alone.
        p.groups[0].mute = false;
        p.tracks[0].mute = true;
        propagate(&mut p, &mut w);
        assert_eq!(
            p.tracks.iter().map(|t| t.mute).collect::<Vec<_>>(),
            [true, false, false, false]
        );
        // A track outside every group changes alone.
        p.tracks[3].mute = true;
        propagate(&mut p, &mut w);
        assert!(!p.tracks[1].mute && p.tracks[3].mute);
        // Opening a project (reset) only looks.
        w.reset();
        p.groups[0].mute = true;
        p.tracks[1].mute = true;
        propagate(&mut p, &mut w);
        assert!(!p.tracks[2].mute);
    }

    #[test]
    fn groups_are_made_assigned_and_deleted_with_the_tracks_following() {
        let mut p = project();
        let second = p.add_group("Keys").unwrap_or(0);
        assert_eq!(second, 1);
        assert!(p.assign_group(3, Some(1)));
        assert!(!p.assign_group(3, Some(9)), "no such group");
        assert!(!p.assign_group(99, Some(0)), "no such track");
        assert_eq!(p.group_mates(0, |g| g.volume), [1, 2]);
        assert!(p.group_mates(3, |g| g.volume).is_empty());
        p.groups[0].volume = false;
        assert!(p.group_mates(0, |g| g.volume).is_empty());
        // A folder has no strip to group.
        let folder = p.add_track(TrackKind::Folder);
        assert!(!p.assign_group(folder, Some(0)));
        // Deleting the first group frees its tracks and moves the later group's number down.
        p.delete_group(0);
        assert_eq!(p.groups.len(), 1);
        assert_eq!(p.tracks[0].group, None);
        assert_eq!(p.tracks[3].group, Some(0));
        p.delete_group(5);
        // The limit.
        while p.add_group("x").is_some() {}
        assert_eq!(p.groups.len(), crate::model::MAX_GROUPS);
    }

    #[test]
    fn vca_group_fader_trim_sums_without_moving_individual_track_faders() {
        let mut p = project();
        // Set individual track faders; these must NEVER be mutated by VCA trims.
        p.tracks[0].volume_db = -3.0;
        p.tracks[1].volume_db = -6.0;
        p.tracks[3].volume_db = -1.5;

        // Add a VCA track and assign track 0 to it.
        let vca = p.add_track(TrackKind::Vca);
        p.tracks[vca].volume_db = -4.5;
        assert!(p.assign_vca(0, Some(vca)));

        // Direct VCA track trim via effective_track_gain_db.
        assert!((effective_track_gain_db(&p, 0) - (-7.5)).abs() < 1e-5);
        assert!((effective_track_gain_db(&p, 1) - (-6.0)).abs() < 1e-5);
        assert_eq!(effective_track_gain_db(&p, vca), 0.0);

        // Add active VCA group trims on group 0 (tracks 0, 1, 2) + an inactive trim + out-of-range clamp test.
        let mut t_clamped = VcaGroupTrim::new(0, 30.0); // clamps to +12.0
        assert_eq!(t_clamped.vca_trim_db, MAX_VCA_TRIM_DB);
        t_clamped.set_vca_trim_db(-3.0);

        let trims = vec![
            t_clamped,
            VcaGroupTrim {
                group_idx: 0,
                vca_trim_db: -50.0, // inactive -> ignored
                active: false,
            },
            VcaGroupTrim::new(0, -2.0), // second active trim on group 0 -> sums to -5.0
        ];

        // Track 0: -3.0 (track) + -4.5 (VCA track) + -5.0 (group trims) = -12.5 dB.
        assert!((effective_track_gain_db_with_trims(&p, 0, &trims) - (-12.5)).abs() < 1e-5);
        // Track 1: -6.0 (track) + -5.0 (group trims) = -11.0 dB.
        assert!((effective_track_gain_db_with_trims(&p, 1, &trims) - (-11.0)).abs() < 1e-5);
        // Track 3 (not in group 0): unchanged at -1.5 dB.
        assert!((effective_track_gain_db_with_trims(&p, 3, &trims) - (-1.5)).abs() < 1e-5);

        // Individual track faders remain completely untouched.
        assert_eq!(p.tracks[0].volume_db, -3.0);
        assert_eq!(p.tracks[1].volume_db, -6.0);
        assert_eq!(p.tracks[3].volume_db, -1.5);

        // Disabling group volume bypasses group trims.
        p.groups[0].volume = false;
        assert!((effective_track_gain_db_with_trims(&p, 1, &trims) - (-6.0)).abs() < 1e-5);

        // GroupWatch vca_trim_db defaults to 0.0 and clamps to [-24.0, +12.0].
        let mut w = GroupWatch::default();
        assert_eq!(w.vca_trim_db, 0.0);
        w.set_vca_trim_db(-40.0);
        assert_eq!(w.vca_trim_db, MIN_VCA_TRIM_DB);
        w.set_vca_trim_db(20.0);
        assert_eq!(w.vca_trim_db, MAX_VCA_TRIM_DB);
        w.reset();
        assert_eq!(w.vca_trim_db, 0.0);
    }
}
