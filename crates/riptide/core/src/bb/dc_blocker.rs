// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of sst-basic-blocks `dsp/DCBlocker.h` (Copyright 2019-2026 Paul Walker and the Surge
//! Synth Team, GPL-3.0-or-later).
//!
//! DCBlocker now lives in `OnePoles.h` alongside OnePoleLP/OnePoleHP. Kept as a forwarding
//! module for back-compat (sst-waveshapers and others include this).
pub use crate::bb::one_poles::DCBlocker;

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn forwards() {
        let mut d = DCBlocker::<4>::default();
        assert_eq!(d.step(1.0), 1.0);
    }
}
