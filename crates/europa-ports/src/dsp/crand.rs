// SPDX-License-Identifier: GPL-3.0-or-later
//! C library `rand()` emulation, for upstream code whose behaviour depends on it.

/// glibc `random()` (TYPE_3 additive feedback generator) from seed 1.
pub struct GlibcRand {
    r: [i32; 34],
    i: usize,
}

impl GlibcRand {
    pub fn new(seed: i32) -> Self {
        let mut r = [0i32; 34];
        r[0] = seed;
        for i in 1..31 {
            let mut v = ((16807i64 * r[i - 1] as i64) % 2147483647) as i32;
            if v < 0 {
                v += 2147483647;
            }
            r[i] = v;
        }
        for i in 31..34 {
            r[i] = r[i - 31];
        }
        let mut g = GlibcRand { r, i: 0 };
        for _ in 0..310 {
            g.next_raw();
        }
        g
    }
    fn next_raw(&mut self) -> i32 {
        // r[k] = r[k-31] + r[k-3], ring of 34
        let k = self.i;
        let v = self.r[(k + 34 - 31) % 34].wrapping_add(self.r[(k + 34 - 3) % 34]);
        self.r[k] = v;
        self.i = (k + 1) % 34;
        v
    }
    pub fn next(&mut self) -> i32 {
        ((self.next_raw() as u32) >> 1) as i32
    }
}


impl GlibcRand {
    /// libstdc++ `std::random_shuffle(first, last)` using this `rand()`.
    pub fn random_shuffle<T>(&mut self, v: &mut [T]) {
        for i in 1..v.len() {
            let j = self.next() as usize % (i + 1);
            if i != j {
                v.swap(i, j);
            }
        }
    }
}
