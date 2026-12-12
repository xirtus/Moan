// SPDX-License-Identifier: GPL-3.0-or-later
//! Generated from Valley `TerrorformWavetableROM.hpp` (GPL-3.0-or-later, Dale Johnson).
//! The 64 factory wavetable banks as little-endian f32 data (data/glacier_rom/*.bin).

#[repr(C, align(4))]
struct Aligned<T: ?Sized>(T);

macro_rules! rom { ($f:literal) => {{ static A: &Aligned<[u8]> = &Aligned(*include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/data/glacier_rom/", $f))); &A.0 }}; }

pub struct RomBank { pub name: &'static str, pub num_waves: i32, pub wave_len: i32, bytes: &'static [u8] }

impl RomBank {
    #[inline]
    pub fn data(&self) -> &'static [f32] {
        let b = self.bytes;
        // SAFETY: 4-byte aligned static data, length is a multiple of 4.
        unsafe { core::slice::from_raw_parts(b.as_ptr() as *const f32, b.len() / 4) }
    }
}

#[cfg(not(target_endian = "little"))]
compile_error!("Glacier ROM tables are little-endian f32");

pub static ROM: [RomBank; 64] = [
    RomBank { name: "BASIC", num_waves: 256, wave_len: 1024, bytes: rom!("BASIC.bin") },
    RomBank { name: "OPAL", num_waves: 8, wave_len: 4096, bytes: rom!("OPAL.bin") },
    RomBank { name: "TEE EKS", num_waves: 8, wave_len: 8192, bytes: rom!("TEE_EKS.bin") },
    RomBank { name: "SAW PHASE", num_waves: 256, wave_len: 256, bytes: rom!("SAW_PHASE.bin") },
    RomBank { name: "SAW GAP1", num_waves: 64, wave_len: 1024, bytes: rom!("SAW_GAP1.bin") },
    RomBank { name: "SAW GAP2", num_waves: 128, wave_len: 1024, bytes: rom!("SAW_GAP2.bin") },
    RomBank { name: "PWM", num_waves: 64, wave_len: 1024, bytes: rom!("PWM.bin") },
    RomBank { name: "BI PULSE", num_waves: 64, wave_len: 1024, bytes: rom!("BI_PULSE.bin") },
    RomBank { name: "RESO SAW", num_waves: 8, wave_len: 512, bytes: rom!("RESO_SAW.bin") },
    RomBank { name: "RESO SQR", num_waves: 8, wave_len: 512, bytes: rom!("RESO_SQR.bin") },
    RomBank { name: "SINE HARM", num_waves: 16, wave_len: 8192, bytes: rom!("SINE_HARM.bin") },
    RomBank { name: "AM HARM", num_waves: 64, wave_len: 8192, bytes: rom!("AM_HARM.bin") },
    RomBank { name: "SWEEPHARM", num_waves: 124, wave_len: 2048, bytes: rom!("SWEEPHARM.bin") },
    RomBank { name: "XFADE", num_waves: 8, wave_len: 1024, bytes: rom!("XFADE.bin") },
    RomBank { name: "CHIRP", num_waves: 8, wave_len: 512, bytes: rom!("CHIRP.bin") },
    RomBank { name: "ADD SINE", num_waves: 16, wave_len: 8192, bytes: rom!("ADD_SINE.bin") },
    RomBank { name: "ADD SAW", num_waves: 16, wave_len: 8192, bytes: rom!("ADD_SAW.bin") },
    RomBank { name: "ADD SQR", num_waves: 16, wave_len: 8192, bytes: rom!("ADD_SQR.bin") },
    RomBank { name: "ADD BANK1", num_waves: 8, wave_len: 8192, bytes: rom!("ADD_BANK1.bin") },
    RomBank { name: "ADD BANK2", num_waves: 8, wave_len: 1024, bytes: rom!("ADD_BANK2.bin") },
    RomBank { name: "ADD BANK3", num_waves: 8, wave_len: 1024, bytes: rom!("ADD_BANK3.bin") },
    RomBank { name: "ADD BANK4", num_waves: 8, wave_len: 1024, bytes: rom!("ADD_BANK4.bin") },
    RomBank { name: "FOLD SINE", num_waves: 30, wave_len: 1024, bytes: rom!("FOLD_SINE.bin") },
    RomBank { name: "TWO OP RAND", num_waves: 8, wave_len: 1024, bytes: rom!("TWO_OP_RAND.bin") },
    RomBank { name: "TWO OPFM1", num_waves: 128, wave_len: 1024, bytes: rom!("TWO_OPFM1.bin") },
    RomBank { name: "TWO OPFM2", num_waves: 128, wave_len: 1024, bytes: rom!("TWO_OPFM2.bin") },
    RomBank { name: "FM1", num_waves: 128, wave_len: 1024, bytes: rom!("FM1.bin") },
    RomBank { name: "FM2", num_waves: 128, wave_len: 1024, bytes: rom!("FM2.bin") },
    RomBank { name: "FM3", num_waves: 128, wave_len: 1024, bytes: rom!("FM3.bin") },
    RomBank { name: "FM4", num_waves: 128, wave_len: 1024, bytes: rom!("FM4.bin") },
    RomBank { name: "OBOE", num_waves: 13, wave_len: 600, bytes: rom!("OBOE.bin") },
    RomBank { name: "ALTOSAX", num_waves: 8, wave_len: 600, bytes: rom!("ALTOSAX.bin") },
    RomBank { name: "REED", num_waves: 8, wave_len: 1024, bytes: rom!("REED.bin") },
    RomBank { name: "CELLO 1", num_waves: 8, wave_len: 600, bytes: rom!("CELLO_1.bin") },
    RomBank { name: "CELLO 2", num_waves: 8, wave_len: 600, bytes: rom!("CELLO_2.bin") },
    RomBank { name: "VIOLIN", num_waves: 14, wave_len: 600, bytes: rom!("VIOLIN.bin") },
    RomBank { name: "PIANO", num_waves: 30, wave_len: 600, bytes: rom!("PIANO.bin") },
    RomBank { name: "EBASS", num_waves: 8, wave_len: 1024, bytes: rom!("EBASS.bin") },
    RomBank { name: "PLUCK", num_waves: 9, wave_len: 600, bytes: rom!("PLUCK.bin") },
    RomBank { name: "THEREMIN", num_waves: 8, wave_len: 600, bytes: rom!("THEREMIN.bin") },
    RomBank { name: "OVERTONE1", num_waves: 8, wave_len: 600, bytes: rom!("OVERTONE1.bin") },
    RomBank { name: "OVERTONE2", num_waves: 8, wave_len: 600, bytes: rom!("OVERTONE2.bin") },
    RomBank { name: "VOICE 1", num_waves: 8, wave_len: 600, bytes: rom!("VOICE_1.bin") },
    RomBank { name: "VOICE 2", num_waves: 8, wave_len: 600, bytes: rom!("VOICE_2.bin") },
    RomBank { name: "VOICE 3", num_waves: 8, wave_len: 600, bytes: rom!("VOICE_3.bin") },
    RomBank { name: "VOICE 4", num_waves: 8, wave_len: 600, bytes: rom!("VOICE_4.bin") },
    RomBank { name: "VOICE 5", num_waves: 8, wave_len: 600, bytes: rom!("VOICE_5.bin") },
    RomBank { name: "VOICE 6", num_waves: 8, wave_len: 512, bytes: rom!("VOICE_6.bin") },
    RomBank { name: "VOX MACH", num_waves: 8, wave_len: 1024, bytes: rom!("VOX_MACH.bin") },
    RomBank { name: "SYMMETRY", num_waves: 14, wave_len: 600, bytes: rom!("SYMMETRY.bin") },
    RomBank { name: "CHIP 1", num_waves: 8, wave_len: 600, bytes: rom!("CHIP_1.bin") },
    RomBank { name: "CHIP 2", num_waves: 8, wave_len: 600, bytes: rom!("CHIP_2.bin") },
    RomBank { name: "BITCRUSH1", num_waves: 8, wave_len: 600, bytes: rom!("BITCRUSH1.bin") },
    RomBank { name: "BITCRUSH2", num_waves: 8, wave_len: 600, bytes: rom!("BITCRUSH2.bin") },
    RomBank { name: "VIDEOGAME", num_waves: 8, wave_len: 600, bytes: rom!("VIDEOGAME.bin") },
    RomBank { name: "LINEAR", num_waves: 8, wave_len: 600, bytes: rom!("LINEAR.bin") },
    RomBank { name: "DISTORT", num_waves: 8, wave_len: 600, bytes: rom!("DISTORT.bin") },
    RomBank { name: "GRIT", num_waves: 8, wave_len: 1024, bytes: rom!("GRIT.bin") },
    RomBank { name: "GMTRY 1", num_waves: 64, wave_len: 512, bytes: rom!("GMTRY_1.bin") },
    RomBank { name: "GMTRY 2", num_waves: 8, wave_len: 512, bytes: rom!("GMTRY_2.bin") },
    RomBank { name: "GMTRY 3", num_waves: 8, wave_len: 1024, bytes: rom!("GMTRY_3.bin") },
    RomBank { name: "PLAITS 1", num_waves: 8, wave_len: 512, bytes: rom!("PLAITS_1.bin") },
    RomBank { name: "PLAITS 2", num_waves: 8, wave_len: 512, bytes: rom!("PLAITS_2.bin") },
    RomBank { name: "PLAITS 3", num_waves: 8, wave_len: 512, bytes: rom!("PLAITS_3.bin") },
];
