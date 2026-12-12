// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of `chowdsp/shared/FIRFIlter.h` (Surge XT, GPL-3.0-or-later; Jatin Chowdhury, after
//! <https://github.com/jatinchowdhury18/FIRBenchmarks/blob/master/src/InnerProdFIR.h>).
//! Simple stereo FIR with a double-buffered state and inner-product evaluation.
use alloc::vec;
use alloc::vec::Vec;

pub struct FirFilter {
    h: Vec<f32>,
    order: usize,
    z: [Vec<f32>; 2],
    z_ptr: usize,
}

impl FirFilter {
    pub fn new(order: usize) -> Self {
        let order = order.max(1);
        FirFilter {
            h: vec![0.0; order],
            order,
            z: [vec![0.0; 2 * order], vec![0.0; 2 * order]],
            z_ptr: 0,
        }
    }

    pub fn reset(&mut self) {
        self.z_ptr = 0;
        for z in self.z.iter_mut() {
            for x in z.iter_mut() {
                *x = 0.0;
            }
        }
    }

    pub fn set_coefs(&mut self, coefs: &[f32]) {
        self.h.copy_from_slice(&coefs[..self.order]);
    }

    #[inline]
    fn inner(z: &[f32], h: &[f32]) -> f32 {
        // std::inner_product(..., 0.0f): left-to-right float accumulation
        let mut acc = 0.0f32;
        for (a, b) in z.iter().zip(h.iter()) {
            acc += a * b;
        }
        acc
    }

    #[inline]
    pub fn process(&mut self, l: &mut [f32], r: &mut [f32], num_samples: usize) {
        let order = self.order;
        for n in 0..num_samples {
            let zp = self.z_ptr;
            // insert input into double-buffered state
            self.z[0][zp] = l[n];
            self.z[0][zp + order] = l[n];
            self.z[1][zp] = r[n];
            self.z[1][zp + order] = r[n];
            // compute inner products
            l[n] = Self::inner(&self.z[0][zp..zp + order], &self.h);
            r[n] = Self::inner(&self.z[1][zp..zp + order], &self.h);
            self.z_ptr = if zp == 0 { order - 1 } else { zp - 1 }; // iterate state pointer in reverse
        }
    }

    #[inline]
    pub fn process_bypassed(&mut self, l: &[f32], r: &[f32], num_samples: usize) {
        let order = self.order;
        for n in 0..num_samples {
            let zp = self.z_ptr;
            self.z[0][zp] = l[n];
            self.z[0][zp + order] = l[n];
            self.z[1][zp] = r[n];
            self.z[1][zp + order] = r[n];
            self.z_ptr = if zp == 0 { order - 1 } else { zp - 1 };
        }
    }
}
