// SPDX-License-Identifier: GPL-3.0-or-later
//! Prints a response table for every type/subtype (run with --ignored --nocapture).
mod common;
use common::*;
use symp_riptide_filters::FilterType;

#[test]
#[ignore]
fn print_response_table() {
    let sr = 48000.0;
    let fc = 1760.0;
    for ty in FilterType::ALL {
        if ty == FilterType::None {
            continue;
        }
        for sub in 0..ty.subtype_count().max(1) {
            let mut row = format!("{:>3} {:<28} s{:<2}", ty as i32, ty.name(), sub);
            for reso in [0.0f32, 0.9] {
                for m in [0.125f32, 0.5, 1.0, 2.0, 8.0] {
                    row += &format!(" {:7.1}", gain_db(ty, sub, sr, fc, reso, fc * m, 0.05));
                }
                row += " |";
            }
            println!("{row}");
        }
    }
}
