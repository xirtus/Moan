// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of Surge `src/common/dsp/vembertech/lipol.h` (Copyright 2004-2018 Claes Johanson /
//! Vember Audio, 2018-2026 the Surge Synth Team, GPL-3.0-or-later).
//!
//! The vembertech `lipol_ps` is now an alias of sst-basic-blocks `lipol_sse` without first run
//! checks; see [`crate::bb::block_interpolators::LipolSse`].
use crate::bb::block_interpolators::LipolSse;
use crate::consts::{BLOCK_SIZE, BLOCK_SIZE_OS, BLOCK_SIZE_OS_QUAD, BLOCK_SIZE_QUAD};

/// `lipol_ps = lipol_sse<BLOCK_SIZE_OS, false>`
pub type LipolPs = LipolSse<BLOCK_SIZE_OS, false, BLOCK_SIZE_OS_QUAD>;
/// `lipol_ps_blocksz = lipol_sse<BLOCK_SIZE, false>`
pub type LipolPsBlocksz = LipolSse<BLOCK_SIZE, false, BLOCK_SIZE_QUAD>;

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn no_first_run_check() {
        let mut l = LipolPsBlocksz::new();
        l.set_target(1.0);
        let mut out = [0.0f32; BLOCK_SIZE];
        l.store_block(&mut out);
        // ramps from 0 since there is no first-run snap
        assert!(out[0] > 0.0 && out[0] < 0.1);
        assert!((out[BLOCK_SIZE - 1] - 1.0).abs() < 1e-6);
        let mut p = LipolPs::new();
        p.set_target_instant(0.5);
        let mut o2 = [0.0f32; BLOCK_SIZE_OS];
        p.store_block(&mut o2);
        assert!(o2.iter().all(|&v| v == 0.5));
    }
}
