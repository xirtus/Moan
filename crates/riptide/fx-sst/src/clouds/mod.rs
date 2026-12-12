// SPDX-License-Identifier: GPL-3.0-or-later
//! Native port of the Mutable Instruments **Clouds** DSP (`eurorack/clouds/dsp/**`) and the
//! stmlib pieces it needs, as Surge builds it for Nimbus (`EURORACK_CLOUDS_IS_CLOUDS`, `TEST`
//! defined, the portable ShyFFT path). Clouds and stmlib are Copyright 2012-2014 Emilie Gillet
//! (Mutable Instruments), MIT licence; see NOTICE.md.
//!
//! All four playback modes (granular, WSOLA stretch, looping delay + pitch shifter, spectral
//! phase vocoder) and all four quality settings (16-bit / mu-law 8-bit, stereo / mono, 32 kHz /
//! 16 kHz via the 2x sample-rate converters) are ported. Memory is the same pair of raw buffers
//! Surge allocates, see [`mem`].
pub mod audio_buffer;
pub mod correlator;
pub mod fx;
pub mod grain;
pub mod granular_processor;
pub mod granular_sample_player;
pub mod looping_sample_player;
pub mod mem;
pub mod parameters;
pub mod pvoc;
pub mod resources;
pub mod sample_rate_converter;
pub mod shy_fft;
pub mod stmlib;
pub mod window;
pub mod wsola_sample_player;
