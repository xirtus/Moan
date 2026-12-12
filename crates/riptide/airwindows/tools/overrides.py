# SPDX-License-Identifier: GPL-3.0-or-later
"""Hand translations for the few methods that use C++ library features (std::string, lambdas)
the mechanical translator does not handle. Keyed by (algorithm, method)."""

OVERRIDES = {
    ('Fracture', 'getParameterDisplay'): '''
    fn get_parameter_display(&mut self, mut index: i32, text: &mut String, mut extVal: f32, mut isExternal: bool) {
        match index {
            0 => {
                // let's not show 12.04 dB but clamp it at 12.00 dB just for display
                let mut v: f32 = (((if isExternal { extVal } else { self.A }) as f64) * 4.0) as f32;
                if (v as f64) > 3.983 {
                    v = 3.983_f64 as f32;
                }
                self.base.db2string(v, text);
            }
            1 => {
                // upstream reads the live value B here, not EXTV(B)
                let txt = alloc::format!("{}x", floor(1.0_f64 + ((self.B as f64) * 3.999)) as i32);
                vst_strncpy(text, &txt);
            }
            2 => self.base.db2string(if isExternal { extVal } else { self.C }, text),
            3 => self.base.float2string(if isExternal { extVal } else { self.D }, text),
            _ => {}
        }
    }''',
    ('Fracture', 'getIntegralDisplayForValue'): '''
    fn get_integral_display_for_value(&mut self, mut index: i32, mut value: f32, text: &mut String) {
        let txt = alloc::format!("{}x", floor(1.0_f64 + ((value as f64) * 3.999)) as i32);
        vst_strncpy(text, &txt);
    }''',
    ('VoiceOfTheStarship', 'getParameterDisplay'): '''
    fn get_parameter_display(&mut self, mut index: i32, text: &mut String, mut extVal: f32, mut isExternal: bool) {
        match index {
            0 => self.base.float2string((((if isExternal { extVal } else { self.A }) as f64) * 100.0) as f32, text),
            1 => {
                let ty = floor(1.0_f64 + (((if isExternal { extVal } else { self.B }) as f64) * 16.0)) as i32;
                let txt = alloc::format!("Type {}", ty);
                vst_strncpy(text, &txt);
            }
            _ => {}
        }
    }''',
    ('VoiceOfTheStarship', 'getIntegralDisplayForValue'): '''
    fn get_integral_display_for_value(&mut self, mut index: i32, mut value: f32, text: &mut String) {
        let ty = floor(1.0_f64 + ((value as f64) * 16.0)) as i32;
        let txt = alloc::format!("Type {}", ty);
        vst_strncpy(text, &txt);
    }''',
    ('Pafnuty', 'getParameterDisplay'): '''
    fn get_parameter_display(&mut self, mut index: i32, text: &mut String, mut extVal: f32, mut isExternal: bool) {
        // upstream: auto f2s = [this](auto f, auto t, auto l) { float2string(f * 100, t, l); };
        let v = match index {
            0 => self.A, 1 => self.B, 2 => self.C, 3 => self.D, 4 => self.E, 5 => self.F,
            6 => self.G, 7 => self.H, 8 => self.I, 9 => self.J, 10 => self.M,
            _ => return,
        };
        let v = if isExternal { extVal } else { v };
        let f: f64 = ((v as f64) * 2.0) - 1.0;
        self.base.float2string((f * 100.0) as f32, text);
    }''',
}
