// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of sst-basic-blocks `dsp/LagCollection.h` (Copyright 2019-2026 Paul Walker and the
//! Surge Synth Team, GPL-3.0-or-later), with the `sst-cpputils` `active_set_overlay` intrusive
//! list it uses rebuilt over array indices.
use crate::bb::lag::LinearLag;

/// A lagger in the collection (`LagCollectionBase::Lagger`).
#[derive(Clone, Copy, Debug)]
pub struct Lagger {
    pub lag: LinearLag<f32, true>,
    pub index: usize,
    active_set_next: Option<usize>,
    active_set_prev: Option<usize>,
}

/// The CRTP hooks of `LagCollectionBase<N, T>`: `T::applyLag(index)` and
/// `T::lagCompleted(index)`. `apply_lag` receives the lagger's current value (`lags[index].lag.v`).
pub trait LagCollectionHandler {
    fn apply_lag(&mut self, index: usize, value: f32);
    fn lag_completed(&mut self, index: usize);
}

/// LagCollectionBase is a bucket of laggers which act as a group and allow you to easily manage
/// the active set. Basically use it with <128> to smooth midi ccs and stuff like that.
#[derive(Clone, Debug)]
pub struct LagCollectionBase<const N: usize> {
    pub lags: [Lagger; N],
    active_head: Option<usize>,
    pub active_count: usize,
}

impl<const N: usize> Default for LagCollectionBase<N> {
    fn default() -> Self {
        Self::new()
    }
}

impl<const N: usize> LagCollectionBase<N> {
    pub fn new() -> Self {
        let mut lags = [Lagger {
            lag: LinearLag::new(),
            index: 0,
            active_set_next: None,
            active_set_prev: None,
        }; N];
        for (i, l) in lags.iter_mut().enumerate() {
            l.index = i;
        }
        Self {
            lags,
            active_head: None,
            active_count: 0,
        }
    }

    pub fn set_rate_in_milliseconds(&mut self, rate: f64, sample_rate: f64, block_size_inv: f64) {
        for l in self.lags.iter_mut() {
            l.lag
                .set_rate_in_milliseconds(rate, sample_rate, block_size_inv);
        }
    }

    pub fn set_target_value(&mut self, index: usize, target: f32) {
        assert!(index < N);
        self.lags[index].lag.set_target(target);
        self.add_to_active(index);
    }

    // ---- active_set_overlay ----
    fn add_to_active(&mut self, s: usize) {
        if self.lags[s].active_set_next.is_none() && self.lags[s].active_set_prev.is_none() {
            // Add this to the list
            if Some(s) == self.active_head {
                // Nothing to do. We have a one element list
            } else {
                self.lags[s].active_set_next = self.active_head;
                if let Some(h) = self.active_head {
                    self.lags[h].active_set_prev = Some(s);
                }
                self.active_head = Some(s);
                self.active_count += 1;
            }
        }
    }

    fn remove_from_active(&mut self, s: usize) -> bool {
        let (nx, pv) = (self.lags[s].active_set_next, self.lags[s].active_set_prev);
        if !(nx.is_some() || pv.is_some() || Some(s) == self.active_head) {
            return false;
        }
        self.active_count -= 1;
        if Some(s) == self.active_head {
            self.active_head = nx;
        }
        if let Some(p) = pv {
            self.lags[p].active_set_next = nx;
        }
        if let Some(n) = nx {
            self.lags[n].active_set_prev = pv;
        }
        self.lags[s].active_set_next = None;
        self.lags[s].active_set_prev = None;
        true
    }

    /// Iterate the active set (head first, i.e. most recently added first).
    pub fn active_indices(&self) -> ActiveIter<'_, N> {
        ActiveIter {
            c: self,
            cur: self.active_head,
        }
    }

    pub fn is_lag_active(&self, index: usize) -> bool {
        self.lags[index].active_set_next.is_some()
            || self.lags[index].active_set_prev.is_some()
            || self.active_head == Some(index)
    }

    pub fn process_all<H: LagCollectionHandler + ?Sized>(&mut self, h: &mut H) {
        let mut it = self.active_head;
        while let Some(i) = it {
            // Lagger::process
            self.lags[i].lag.process();
            h.apply_lag(i, self.lags[i].lag.v);
            if !self.lags[i].lag.is_active() {
                h.lag_completed(i);
                let nx = self.lags[i].active_set_next;
                self.remove_from_active(i);
                it = nx;
            } else {
                it = self.lags[i].active_set_next;
            }
        }
    }

    pub fn snap_all_active_to_target<H: LagCollectionHandler + ?Sized>(&mut self, h: &mut H) {
        let mut it = self.active_head;
        while let Some(i) = it {
            // Lagger::snapToTarget
            self.lags[i].lag.snap_to_target();
            h.apply_lag(i, self.lags[i].lag.v);
            h.lag_completed(i);
            it = self.lags[i].active_set_next;
        }
        while let Some(h) = self.active_head {
            self.remove_from_active(h);
        }
    }
}

pub struct ActiveIter<'a, const N: usize> {
    c: &'a LagCollectionBase<N>,
    cur: Option<usize>,
}
impl<const N: usize> Iterator for ActiveIter<'_, N> {
    type Item = usize;
    fn next(&mut self) -> Option<usize> {
        let r = self.cur?;
        self.cur = self.c.lags[r].active_set_next;
        Some(r)
    }
}

/// Write-through destinations of a [`LagCollection`] (`std::array<float *, N> onto`).
pub struct OntoPointers<const N: usize>(pub [*mut f32; N]);

impl<const N: usize> LagCollectionHandler for OntoPointers<N> {
    fn apply_lag(&mut self, index: usize, value: f32) {
        let p = self.0[index];
        if !p.is_null() {
            // SAFETY: guaranteed by `LagCollection::set_target`'s contract.
            unsafe { *p = value };
        }
    }
    fn lag_completed(&mut self, _index: usize) {}
}

/// LagCollection is a LagCollectionBase which implements updates by direct write to a
/// `float *`. You can use other strategies by implementing a different [`LagCollectionHandler`]
/// and driving a [`LagCollectionBase`] with it.
pub struct LagCollection<const N: usize> {
    pub base: LagCollectionBase<N>,
    pub onto: OntoPointers<N>,
}

impl<const N: usize> Default for LagCollection<N> {
    fn default() -> Self {
        Self {
            base: LagCollectionBase::new(),
            onto: OntoPointers([core::ptr::null_mut(); N]),
        }
    }
}

impl<const N: usize> LagCollection<N> {
    pub fn set_rate_in_milliseconds(&mut self, rate: f64, sample_rate: f64, block_size_inv: f64) {
        self.base
            .set_rate_in_milliseconds(rate, sample_rate, block_size_inv);
    }
    /// # Safety
    /// `onto_p` must be null or valid for writes for as long as lag `index` is processed.
    pub unsafe fn set_target(&mut self, index: usize, target: f32, onto_p: *mut f32) {
        assert!(index < N);
        self.onto.0[index] = onto_p;
        self.base.set_target_value(index, target);
    }
    /// # Safety
    /// Every bound destination must still be valid.
    pub unsafe fn process_all(&mut self) {
        self.base.process_all(&mut self.onto);
    }
    /// # Safety
    /// Every bound destination must still be valid.
    pub unsafe fn snap_all_active_to_target(&mut self) {
        self.base.snap_all_active_to_target(&mut self.onto);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Vals([f32; 8], usize);
    impl LagCollectionHandler for Vals {
        fn apply_lag(&mut self, i: usize, v: f32) {
            self.0[i] = v;
        }
        fn lag_completed(&mut self, _i: usize) {
            self.1 += 1;
        }
    }

    #[test]
    fn collection() {
        let mut c = LagCollectionBase::<8>::new();
        c.set_rate_in_milliseconds(10.0, 48000.0, 1.0 / 32.0);
        let mut h = Vals([0.0; 8], 0);
        // first set snaps (first_run)
        c.set_target_value(2, 1.0);
        c.set_target_value(5, 1.0);
        c.process_all(&mut h);
        assert_eq!(h.0[2], 1.0);
        assert_eq!(c.active_count, 0);
        c.set_target_value(2, 0.0);
        c.set_target_value(5, 0.5);
        c.set_target_value(5, 0.5);
        assert_eq!(c.active_count, 2);
        assert_eq!(c.active_indices().collect::<alloc::vec::Vec<_>>(), [5, 2]);
        for _ in 0..100 {
            c.process_all(&mut h);
        }
        assert_eq!(h.0[2], 0.0);
        assert_eq!(h.0[5], 0.5);
        assert_eq!(c.active_count, 0);
        assert_eq!(h.1, 4);

        let mut dest = 0.0f32;
        let mut lc = LagCollection::<4>::default();
        lc.set_rate_in_milliseconds(10.0, 48000.0, 1.0 / 32.0);
        unsafe {
            lc.set_target(1, 0.0, &mut dest);
            lc.process_all();
            lc.set_target(1, 2.0, &mut dest);
            lc.snap_all_active_to_target();
        }
        assert_eq!(dest, 2.0);
    }
}
