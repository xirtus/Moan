//! Zero-dependency pure-Rust neural-physical vocal engine (`CausalWavehaxV15` +
//! `LiveVoiceMapperV15` + `MVX1` FP16 binary loader + zero-alloc `1024`-pt Real FFT / COLA OLA).
//!
//! Strictly causal (`5.0 ms` = `240` samples at `48 kHz`, `0` future frames) with **zero**
//! external ML dependencies and **zero** real-time heap allocations after model load.

pub mod fft1024;
pub mod live_mapper;
pub mod mvx1;
pub mod wavehax;

pub use fft1024::{ColaOla1024, Fft1024, HOP, N_BINS, N_FFT};
pub use live_mapper::{LiveMapperConfig, LiveMidiVoiceV15, LiveVoiceMapperV15, SINGER_ARCHETYPES};
pub use mvx1::{Mvx1Error, Mvx1File, Mvx1Header, Mvx1TensorMeta, Mvx1Writer, f16_to_f32, f32_to_f16};
pub use wavehax::{CausalWavehaxConfig, CausalWavehaxV15};

#[cfg(test)]
mod rt_alloc_tests {
    use super::*;
    use std::alloc::{GlobalAlloc, Layout, System};
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};

    static WATCH_LOCK: Mutex<()> = Mutex::new(());
    static WATCHED_TID: AtomicU64 = AtomicU64::new(0);
    static ALLOC_COUNT: AtomicUsize = AtomicUsize::new(0);
    static ALLOC_BYTES: AtomicUsize = AtomicUsize::new(0);
    static DEALLOC_COUNT: AtomicUsize = AtomicUsize::new(0);
    static NEXT_TID: AtomicU64 = AtomicU64::new(1);

    thread_local! {
        static MY_TID: u64 = NEXT_TID.fetch_add(1, Ordering::Relaxed);
    }

    struct ThreadCountingAlloc;

    #[global_allocator]
    static GLOBAL_ALLOC: ThreadCountingAlloc = ThreadCountingAlloc;

    #[inline]
    fn current_tid_no_alloc() -> u64 {
        MY_TID.try_with(|&id| id).unwrap_or(0)
    }

    unsafe impl GlobalAlloc for ThreadCountingAlloc {
        unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
            let watched = WATCHED_TID.load(Ordering::Relaxed);
            if watched != 0 && current_tid_no_alloc() == watched {
                ALLOC_COUNT.fetch_add(1, Ordering::Relaxed);
                ALLOC_BYTES.fetch_add(layout.size(), Ordering::Relaxed);
            }
            // SAFETY: delegates directly to System allocator.
            unsafe { System.alloc(layout) }
        }

        unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
            let watched = WATCHED_TID.load(Ordering::Relaxed);
            if watched != 0 && current_tid_no_alloc() == watched {
                DEALLOC_COUNT.fetch_add(1, Ordering::Relaxed);
            }
            // SAFETY: delegates directly to System allocator.
            unsafe { System.dealloc(ptr, layout) }
        }

        unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
            let watched = WATCHED_TID.load(Ordering::Relaxed);
            if watched != 0 && current_tid_no_alloc() == watched {
                ALLOC_COUNT.fetch_add(1, Ordering::Relaxed);
                ALLOC_BYTES.fetch_add(new_size, Ordering::Relaxed);
            }
            // SAFETY: delegates directly to System allocator.
            unsafe { System.realloc(ptr, layout, new_size) }
        }
    }

    fn count_thread_allocs<F: FnOnce()>(f: F) -> (usize, usize, usize) {
        let _guard = WATCH_LOCK.lock().unwrap();
        // Ensure TLS is initialized BEFORE enabling allocation tracking!
        let tid = MY_TID.with(|&id| id);
        ALLOC_COUNT.store(0, Ordering::SeqCst);
        ALLOC_BYTES.store(0, Ordering::SeqCst);
        DEALLOC_COUNT.store(0, Ordering::SeqCst);
        WATCHED_TID.store(tid, Ordering::SeqCst);

        f();

        WATCHED_TID.store(0, Ordering::SeqCst);
        (
            ALLOC_COUNT.load(Ordering::SeqCst),
            ALLOC_BYTES.load(Ordering::SeqCst),
            DEALLOC_COUNT.load(Ordering::SeqCst),
        )
    }

    #[test]
    fn wavehax_and_mapper_zero_rt_allocations() {
        let voc_bytes = CausalWavehaxV15::synthetic_v15_mvx1(101).unwrap();
        let map_bytes = LiveVoiceMapperV15::synthetic_v15_mvx1(202).unwrap();

        let mut vocoder = CausalWavehaxV15::from_mvx1_bytes(&voc_bytes).unwrap();
        let mut mapper = LiveVoiceMapperV15::from_mvx1_bytes(&map_bytes).unwrap();
        let mut live_voice = LiveMidiVoiceV15::new(
            LiveVoiceMapperV15::from_mvx1_bytes(&map_bytes).unwrap(),
            CausalWavehaxV15::from_mvx1_bytes(&voc_bytes).unwrap(),
        );

        let ctrl = [0.25f32, 1.0, 0.75, 0.2, 0.5, 0.4, 0.6, 0.3];
        let mut feat_55 = [0.0f32; 55];
        let mut out_240 = [0.0f32; HOP];
        let h_re = [0.1f32; N_BINS];
        let h_im = [0.0f32; N_BINS];
        let n_re = [0.05f32; N_BINS];
        let n_im = [-0.05f32; N_BINS];
        let mut block_128 = [0.0f32; 128];

        live_voice.set_singer(2);
        live_voice.set_vowel(0.3, 0.7);
        live_voice.set_expression(0.8, 0.15, 0.6);
        live_voice.note_on(64, 0.9);

        let (allocs, bytes, deallocs) = count_thread_allocs(|| {
            for frame in 0..20 {
                mapper.predict_frame(frame % 8, &ctrl, &mut feat_55);
                vocoder.process_frame(&feat_55, &mut out_240);
                vocoder.process_frame_with_priors(
                    &feat_55,
                    &h_re,
                    &h_im,
                    &n_re,
                    &n_im,
                    &mut out_240,
                );
            }
            for step in 0..16 {
                if step == 10 {
                    live_voice.note_on(69, 0.85);
                }
                if step == 14 {
                    live_voice.note_off(69);
                }
                live_voice.process_block(&mut block_128);
            }
        });

        assert_eq!(
            (allocs, bytes, deallocs),
            (0, 0, 0),
            "RT path performed heap activity: allocs={allocs}, bytes={bytes}, deallocs={deallocs}"
        );
        assert!(block_128.iter().all(|s| s.is_finite()));
    }
}
