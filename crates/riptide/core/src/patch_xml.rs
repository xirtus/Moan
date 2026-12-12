// SPDX-License-Identifier: GPL-3.0-or-later
//! Patch loading: a port of Surge XT `SurgePatch::load_patch` / `SurgePatch::load_xml`
//! (`src/common/SurgePatch.cpp`, incl. `msegFromXMLElement`, `stepSeqFromXmlElement`,
//! `formulaFromXMLElement`, `load_arbitrary_block_storage`), the `.fxp` chunk header from
//! `SurgeSynthesizer::loadPatchByPath` (`SurgeSynthesizerIO.cpp`, `PatchFileHeaderStructs.h`)
//! and the bits of TinyXML (`sst-plugininfra/libs/tinyxml`) whose parsing semantics the loader
//! depends on. Surge XT: Copyright 2018-2026 the Surge Synth Team, 2004-2018 Claes Johanson /
//! Vember Audio, GPL-3.0-or-later.
//!
//! Pipeline (mirrors `SurgeSynthesizer::loadRaw`):
//! 1. [`load_fxp`] / [`load_patch_chunk`]: split the `sub3` chunk into XML, embedded
//!    wavetables and the arbitrary block storage;
//! 2. [`parse_xml`] builds a small DOM ([`XmlElement`]); [`load_xml_element`] runs
//!    `load_xml` on it, starting from [`PatchData::init_default`] (`init_default_values`),
//!    applying every streaming-revision conversion;
//! 3. [`apply_embedded_wavetables`] does the wavetable part of `load_patch`;
//! 4. **the engine** then calls [`update_controls_from_streaming`] with its
//!    [`ModuleStaticsHook`]: Surge's `update_controls(.., from_streaming = true)` spawns each
//!    oscillator / effect to run `init_ctrltypes` + `handleStreamingMismatches`, which needs
//!    the module crates. The hook must, for every osc of both scenes, call the osc crate's
//!    `init_ctrltypes` + `handle_streaming_mismatches(pd.revision, FF_REVISION)`, and for every
//!    non-off fx slot the fx crate's `init_ctrltypes` + `handle_streaming_mismatches`.
//!
//! Attribute values are kept in a typed form ([`AttrVal`]) so the compact preset bank can store
//! numbers in binary and still reproduce TinyXML's `QueryIntAttribute` (`sscanf("%d")`) and
//! `QueryDoubleAttribute` (`stringstream >> double`) results exactly.
//!
//! Port note on Surge's `pdata` union: a streamed value writes one lane and, as in the C++
//! union, the other lane is updated to the same bits (`f32::from_bits` / `to_bits`), so fixes
//! that read the "wrong" lane (e.g. the legacy float-saved pitch-bend range) behave as upstream.
use crate::consts::*;
use crate::ctrltypes::Ct;
use crate::params::{gid, sid, PData, Parameter, ValType};
use crate::patchdata::*;
#[allow(unused_imports)]
use crate::util::*;
use crate::wavetable::{wtflags, WtHeader};
use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

// =============================================================================================
// Errors and results
// =============================================================================================

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PatchError {
    /// Not a `CcnK`/`FPCh` fxp, or the chunk is truncated.
    BadFxp,
    /// The XML header is 4 MB or larger (Surge refuses these).
    TooLarge,
    /// The XML could not be parsed.
    Xml(String),
    /// No `<patch>` root element.
    NoPatch,
}

/// One user-data blob of an effect slot (Surge `FxStorage::user_data`, e.g. convolution IRs).
#[derive(Clone, Debug, PartialEq)]
pub struct FxUserData {
    pub slot: usize,
    pub key: String,
    pub data: Vec<u8>,
}

/// A wavetable snapshot stored in the arbitrary block (`osc_S_O` / `snap_N`).
#[derive(Clone, Debug, PartialEq)]
pub struct OscSnapshot {
    pub scene: usize,
    pub osc: usize,
    pub slot: usize,
    pub n_samples: usize,
    /// `n_tables * n_samples` floats.
    pub frames: Vec<f32>,
}

/// MSEG editor state Surge streams but [`Mseg`] does not carry.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MsegEditorState {
    pub h_snap_default: f32,
    pub v_snap_default: f32,
    pub h_snap: f32,
    pub v_snap: f32,
    pub axis_start: f32,
    pub axis_width: f32,
}
impl Default for MsegEditorState {
    fn default() -> Self {
        // MSEGStorage::defaultHSnapDefault / defaultVSnapDefault
        MsegEditorState {
            h_snap_default: 0.125,
            v_snap_default: 0.25,
            h_snap: 0.0,
            v_snap: 0.0,
            axis_start: -1.0,
            axis_width: -1.0,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct PatchTuning {
    pub stored_in_patch: bool,
    pub scale_contents: String,
    pub mapping_contents: String,
    pub mapping_name: String,
}

/// Everything `load_xml` / `load_patch` read that [`PatchData`] has no field for (yet).
#[derive(Clone, Debug, Default)]
pub struct PatchExtras {
    pub tags: Vec<String>,
    /// `<serialization absSize>` (arbitrary block storage size, revision >= 29).
    pub claimed_abs_size: i32,
    /// `SurgeStorage::TuningApplicationMode` (0 = RETUNE_ALL, 1 = RETUNE_MIDI_ONLY).
    pub tuning_application_mode: i32,
    pub use_sustain_as_modulator_only: bool,
    pub wavetable_display_name: [[String; N_OSCS]; N_SCENES],
    /// Wavetable script source (base64-decoded), nframes, res_base.
    pub wavetable_script: [[String; N_OSCS]; N_SCENES],
    pub wavetable_script_nframes: [[i32; N_OSCS]; N_SCENES],
    pub wavetable_script_res_base: [[i32; N_OSCS]; N_SCENES],
    /// Full osc extra config (Surge holds 64 floats; `PatchData::osc_extra` keeps 16).
    pub osc_extra_full: [[Vec<f32>; N_OSCS]; N_SCENES],
    pub mseg_editor: [[MsegEditorState; N_LFOS]; N_SCENES],
    /// (scene, lfo, index, label) from `<lfobanklabels>`.
    pub lfo_bank_labels: Vec<(usize, usize, usize, String)>,
    pub patch_tuning: PatchTuning,
    /// `unstreamedTempo`: tempo the patch was saved at, -1 if unknown (revision < 23).
    pub tempo_on_save: f32,
    pub fx_user_data: Vec<FxUserData>,
    pub osc_snapshots: Vec<OscSnapshot>,
    /// Raw (zstd-compressed binn) arbitrary block storage as `load_patch` hands it to
    /// `load_arbitrary_block_storage`; empty if none. Decompress and pass to
    /// [`parse_arbitrary_block`] (no zstd in this no_std crate).
    pub arbitrary_block_zstd: Vec<u8>,
}

#[derive(Clone, Debug)]
pub struct LoadedPatch {
    pub data: PatchData,
    pub extras: PatchExtras,
}

/// Engine hook applying oscillator / effect statics (see module docs, step 4).
pub type ModuleStaticsHook = fn(&mut PatchData);

// =============================================================================================
// Minimal XML (TinyXML-compatible enough for patches)
// =============================================================================================

/// A typed attribute value. Numeric attributes are classified so that a binary store can
/// reproduce the TinyXML queries exactly; free-text attributes are always [`AttrVal::Str`].
#[derive(Clone, Debug, PartialEq)]
pub enum AttrVal {
    /// Canonical decimal integer (`-?(0|[1-9][0-9]*)`, not `-0`, fits i32).
    Int(i32),
    /// Plain decimal `-?[0-9]+\.[0-9]+` whose value rounds to a finite f32 and whose integer
    /// part fits i32: `f` = `(float)strtod(s)`, `i` = `sscanf(s, "%d")`.
    Dec { f: f32, i: i32 },
    /// Anything else, verbatim.
    Str(String),
}

impl AttrVal {
    /// Classify a raw attribute string (`string_kind` = free-text attribute).
    pub fn classify(raw: &str, string_kind: bool) -> AttrVal {
        if string_kind {
            return AttrVal::Str(raw.into());
        }
        let b = raw.as_bytes();
        let neg = !b.is_empty() && b[0] == b'-';
        let body = if neg { &b[1..] } else { b };
        // canonical int
        if !body.is_empty()
            && body.iter().all(|c| c.is_ascii_digit())
            && (body.len() == 1 || body[0] != b'0')
            && !(neg && body == b"0")
        {
            if let Ok(v) = raw.parse::<i64>() {
                if v >= i32::MIN as i64 && v <= i32::MAX as i64 {
                    return AttrVal::Int(v as i32);
                }
            }
            return AttrVal::Str(raw.into());
        }
        // plain decimal
        if let Some(dot) = body.iter().position(|&c| c == b'.') {
            let (ip, fp) = (&body[..dot], &body[dot + 1..]);
            if !ip.is_empty()
                && !fp.is_empty()
                && ip.iter().all(|c| c.is_ascii_digit())
                && fp.iter().all(|c| c.is_ascii_digit())
            {
                let ipart: i64 = core::str::from_utf8(ip)
                    .ok()
                    .and_then(|s| s.parse::<i64>().ok())
                    .unwrap_or(i64::MAX);
                if let Ok(d) = raw.parse::<f64>() {
                    let f = d as f32;
                    let ii = if neg { -ipart } else { ipart };
                    if f.is_finite()
                        && ip.len() <= 10
                        && ii >= i32::MIN as i64
                        && ii <= i32::MAX as i64
                    {
                        return AttrVal::Dec { f, i: ii as i32 };
                    }
                }
            }
        }
        AttrVal::Str(raw.into())
    }

    /// TinyXML `QueryIntValue` (`sscanf(value, "%d")`).
    pub fn query_int(&self) -> Option<i32> {
        match self {
            AttrVal::Int(i) => Some(*i),
            AttrVal::Dec { i, .. } => Some(*i),
            AttrVal::Str(s) => sscanf_d(s),
        }
    }
    /// TinyXML `QueryDoubleValue` (`stringstream >> double`). For [`AttrVal::Dec`] this is the
    /// value already rounded to f32: every consumer in `load_xml` converts to float (the one
    /// clamp done in double, step values, commutes with the rounding).
    pub fn query_double(&self) -> Option<f64> {
        match self {
            AttrVal::Int(i) => Some(*i as f64),
            AttrVal::Dec { f, .. } => Some(*f as f64),
            AttrVal::Str(s) => stream_double(s),
        }
    }
    /// TinyXML `QueryBoolAttribute`.
    pub fn query_bool(&self) -> Option<bool> {
        match self {
            AttrVal::Int(1) => Some(true),
            AttrVal::Int(0) => Some(false),
            AttrVal::Str(s) => {
                let l = s.to_ascii_lowercase();
                match l.as_str() {
                    "true" | "yes" | "1" => Some(true),
                    "false" | "no" | "0" => Some(false),
                    _ => None,
                }
            }
            _ => None,
        }
    }
    /// The text of a free-text attribute (numeric kinds are formatted back).
    pub fn as_str(&self) -> String {
        match self {
            AttrVal::Str(s) => s.clone(),
            AttrVal::Int(i) => i.to_string(),
            AttrVal::Dec { f, .. } => format!("{f}"),
        }
    }
}

/// Free-text attributes (read with `Attribute()` as strings by `load_xml`).
pub fn is_string_attr(element: &str, attr: &str) -> bool {
    match attr {
        "name"
        | "category"
        | "comment"
        | "author"
        | "license"
        | "tag"
        | "wavetable_display_name"
        | "wavetable_script"
        | "wavetable_formula"
        | "formula"
        | "label"
        | "m"
        | "mname" => true,
        "v" => element == "label" || element == "patchTuning",
        _ => false,
    }
}

fn is_c_space(c: u8) -> bool {
    matches!(c, b' ' | b'\t' | b'\n' | b'\r' | 0x0b | 0x0c)
}

/// `sscanf(s, "%d", &i) == 1`.
pub fn sscanf_d(s: &str) -> Option<i32> {
    let b = s.as_bytes();
    let mut p = 0;
    while p < b.len() && is_c_space(b[p]) {
        p += 1;
    }
    let mut neg = false;
    if p < b.len() && (b[p] == b'+' || b[p] == b'-') {
        neg = b[p] == b'-';
        p += 1;
    }
    let st = p;
    let mut v: i64 = 0;
    while p < b.len() && b[p].is_ascii_digit() {
        v = (v * 10 + (b[p] - b'0') as i64).min(1 << 40);
        p += 1;
    }
    if p == st {
        return None;
    }
    let v = if neg { -v } else { v };
    Some(v.clamp(i32::MIN as i64, i32::MAX as i64) as i32)
}

/// `std::stringstream(s) >> double` in the classic locale: optional leading whitespace, then
/// the longest decimal floating-point prefix. Fails on no digits or overflow.
pub fn stream_double(s: &str) -> Option<f64> {
    let b = s.as_bytes();
    let mut p = 0;
    while p < b.len() && is_c_space(b[p]) {
        p += 1;
    }
    let st = p;
    if p < b.len() && (b[p] == b'+' || b[p] == b'-') {
        p += 1;
    }
    let mut digits = 0;
    while p < b.len() && b[p].is_ascii_digit() {
        p += 1;
        digits += 1;
    }
    if p < b.len() && b[p] == b'.' {
        p += 1;
        while p < b.len() && b[p].is_ascii_digit() {
            p += 1;
            digits += 1;
        }
    }
    if digits == 0 {
        return None;
    }
    if p < b.len() && (b[p] == b'e' || b[p] == b'E') {
        let mut q = p + 1;
        if q < b.len() && (b[q] == b'+' || b[q] == b'-') {
            q += 1;
        }
        let es = q;
        while q < b.len() && b[q].is_ascii_digit() {
            q += 1;
        }
        if q > es {
            p = q;
        }
    }
    let txt = core::str::from_utf8(&b[st..p]).ok()?;
    let txt = txt.strip_prefix('+').unwrap_or(txt);
    let v: f64 = txt.parse().ok()?;
    if v.is_finite() {
        Some(v)
    } else {
        None
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct XmlElement {
    pub name: String,
    pub attrs: Vec<(String, AttrVal)>,
    pub children: Vec<XmlElement>,
}

impl XmlElement {
    pub fn new(name: &str) -> Self {
        XmlElement {
            name: name.into(),
            attrs: Vec::new(),
            children: Vec::new(),
        }
    }
    pub fn attr(&self, n: &str) -> Option<&AttrVal> {
        self.attrs.iter().find(|(k, _)| k == n).map(|(_, v)| v)
    }
    pub fn int(&self, n: &str) -> Option<i32> {
        self.attr(n).and_then(|a| a.query_int())
    }
    pub fn double(&self, n: &str) -> Option<f64> {
        self.attr(n).and_then(|a| a.query_double())
    }
    pub fn string(&self, n: &str) -> Option<String> {
        self.attr(n).map(|a| a.as_str())
    }
    /// TinyXML `FirstChild(name)` (elements only matter here).
    pub fn first(&self, n: &str) -> Option<&XmlElement> {
        self.children.iter().find(|c| c.name == n)
    }
    pub fn first_idx(&self, n: &str) -> Option<usize> {
        self.children.iter().position(|c| c.name == n)
    }
    /// Children named `n`, in order (`FirstChild(n)` then `NextSibling(n)`).
    pub fn all<'a>(&'a self, n: &'a str) -> impl Iterator<Item = &'a XmlElement> + 'a {
        self.children.iter().filter(move |c| c.name == n)
    }
}

fn decode_text(raw: &[u8]) -> String {
    match core::str::from_utf8(raw) {
        Ok(s) => s.into(),
        // TIXML_ENCODING_LEGACY passes bytes through; treat non-UTF-8 as Latin-1.
        Err(_) => raw.iter().map(|&c| c as char).collect(),
    }
}

fn decode_entities(s: &str) -> String {
    if !s.contains('&') {
        return s.into();
    }
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(p) = rest.find('&') {
        out.push_str(&rest[..p]);
        let r = &rest[p..];
        let ents = [
            ("&amp;", '&'),
            ("&lt;", '<'),
            ("&gt;", '>'),
            ("&quot;", '"'),
            ("&apos;", '\''),
        ];
        if let Some((e, c)) = ents.iter().find(|(e, _)| r.starts_with(e)) {
            out.push(*c);
            rest = &r[e.len()..];
            continue;
        }
        if r.starts_with("&#") {
            if let Some(semi) = r.find(';') {
                let body = &r[2..semi];
                let v = if let Some(h) = body.strip_prefix('x').or_else(|| body.strip_prefix('X')) {
                    u32::from_str_radix(h, 16).ok()
                } else {
                    body.parse::<u32>().ok()
                };
                if let Some(ch) = v.and_then(char::from_u32) {
                    out.push(ch);
                    rest = &r[semi + 1..];
                    continue;
                }
            }
        }
        out.push('&');
        rest = &r[1..];
    }
    out.push_str(rest);
    out
}

struct XmlParser<'a> {
    s: &'a [u8],
    p: usize,
}

impl<'a> XmlParser<'a> {
    fn err(&self, m: &str) -> PatchError {
        PatchError::Xml(format!("{m} at byte {}", self.p))
    }
    fn skip_ws(&mut self) {
        while self.p < self.s.len() && is_c_space(self.s[self.p]) {
            self.p += 1;
        }
    }
    fn starts(&self, t: &[u8]) -> bool {
        self.s[self.p..].starts_with(t)
    }
    fn skip_until(&mut self, t: &[u8]) -> Result<(), PatchError> {
        while self.p < self.s.len() {
            if self.starts(t) {
                self.p += t.len();
                return Ok(());
            }
            self.p += 1;
        }
        Err(self.err("unterminated construct"))
    }
    /// Skip text, comments, declarations; stop at the next element start or end tag.
    fn skip_misc(&mut self) -> Result<(), PatchError> {
        loop {
            while self.p < self.s.len() && self.s[self.p] != b'<' {
                self.p += 1;
            }
            if self.p >= self.s.len() {
                return Ok(());
            }
            if self.starts(b"<!--") {
                self.skip_until(b"-->")?;
            } else if self.starts(b"<![CDATA[") {
                self.skip_until(b"]]>")?;
            } else if self.starts(b"<?") {
                self.skip_until(b"?>")?;
            } else if self.starts(b"<!") {
                self.skip_until(b">")?;
            } else {
                return Ok(());
            }
        }
    }
    fn name(&mut self) -> String {
        let st = self.p;
        while self.p < self.s.len() {
            let c = self.s[self.p];
            if is_c_space(c) || c == b'/' || c == b'>' || c == b'=' {
                break;
            }
            self.p += 1;
        }
        decode_text(&self.s[st..self.p])
    }
    fn element(&mut self, depth: usize) -> Result<XmlElement, PatchError> {
        if depth > 64 {
            return Err(self.err("nesting too deep"));
        }
        // at '<'
        self.p += 1;
        let mut el = XmlElement::new(&self.name());
        if el.name.is_empty() {
            return Err(self.err("empty element name"));
        }
        loop {
            self.skip_ws();
            if self.p >= self.s.len() {
                return Err(self.err("eof in tag"));
            }
            if self.starts(b"/>") {
                self.p += 2;
                return Ok(el);
            }
            if self.s[self.p] == b'>' {
                self.p += 1;
                break;
            }
            let an = self.name();
            if an.is_empty() {
                return Err(self.err("bad attribute"));
            }
            self.skip_ws();
            if self.p >= self.s.len() || self.s[self.p] != b'=' {
                return Err(self.err("attribute without value"));
            }
            self.p += 1;
            self.skip_ws();
            let raw =
                if self.p < self.s.len() && (self.s[self.p] == b'"' || self.s[self.p] == b'\'') {
                    let q = self.s[self.p];
                    self.p += 1;
                    let st = self.p;
                    while self.p < self.s.len() && self.s[self.p] != q {
                        self.p += 1;
                    }
                    if self.p >= self.s.len() {
                        return Err(self.err("unterminated attribute"));
                    }
                    let v = &self.s[st..self.p];
                    self.p += 1;
                    v
                } else {
                    // TinyXML accepts unquoted values up to whitespace or the tag end
                    let st = self.p;
                    while self.p < self.s.len()
                        && !is_c_space(self.s[self.p])
                        && self.s[self.p] != b'>'
                        && !self.starts(b"/>")
                    {
                        self.p += 1;
                    }
                    &self.s[st..self.p]
                };
            let val = decode_entities(&decode_text(raw));
            let kind = is_string_attr(&el.name, &an);
            if el.attr(&an).is_none() {
                el.attrs.push((an, AttrVal::classify(&val, kind)));
            }
        }
        // children
        loop {
            self.skip_misc()?;
            if self.p >= self.s.len() {
                return Err(self.err("eof in element"));
            }
            if self.starts(b"</") {
                self.p += 2;
                let _ = self.name();
                self.skip_ws();
                if self.p < self.s.len() && self.s[self.p] == b'>' {
                    self.p += 1;
                }
                return Ok(el);
            }
            let c = self.element(depth + 1)?;
            el.children.push(c);
        }
    }
}

/// Parse an XML document; returns a synthetic `#document` element holding the top-level
/// elements.
pub fn parse_xml(data: &[u8]) -> Result<XmlElement, PatchError> {
    // TinyXML gets a NUL-terminated copy: anything after a NUL is ignored.
    let end = data.iter().position(|&c| c == 0).unwrap_or(data.len());
    let mut p = XmlParser {
        s: &data[..end],
        p: 0,
    };
    let mut doc = XmlElement::new("#document");
    loop {
        p.skip_misc()?;
        if p.p >= p.s.len() {
            break;
        }
        if p.starts(b"</") {
            return Err(p.err("stray end tag"));
        }
        let e = p.element(0)?;
        doc.children.push(e);
    }
    Ok(doc)
}

// =============================================================================================
// Small helpers from Surge
// =============================================================================================

/// Surge `Surge::Storage::base64_decode` (stops at the first non-base64 char or '=').
pub fn base64_decode(s: &str) -> String {
    fn val(c: u8) -> Option<u8> {
        match c {
            b'A'..=b'Z' => Some(c - b'A'),
            b'a'..=b'z' => Some(c - b'a' + 26),
            b'0'..=b'9' => Some(c - b'0' + 52),
            b'+' => Some(62),
            b'/' => Some(63),
            _ => None,
        }
    }
    let mut out: Vec<u8> = Vec::with_capacity(s.len() * 3 / 4);
    let mut quad = [0u8; 4];
    let mut n = 0;
    for &c in s.as_bytes() {
        if c == b'=' {
            break;
        }
        let Some(v) = val(c) else { break };
        quad[n] = v;
        n += 1;
        if n == 4 {
            out.push((quad[0] << 2) | (quad[1] >> 4));
            out.push((quad[1] << 4) | (quad[2] >> 2));
            out.push((quad[2] << 6) | quad[3]);
            n = 0;
        }
    }
    if n > 1 {
        out.push((quad[0] << 2) | (quad[1] >> 4));
    }
    if n > 2 {
        out.push((quad[1] << 4) | (quad[2] >> 2));
    }
    decode_text(&out)
}

/// `strxcpy(dst, src, CUSTOM_CONTROLLER_LABEL_SIZE)`: at most 19 bytes.
fn label_copy(s: &str) -> String {
    let mut n = s.len().min(19);
    while !s.is_char_boundary(n) {
        n -= 1;
    }
    s[..n].into()
}

/// Surge `modsources`.
pub mod ms {
    pub const ORIGINAL: i32 = 0;
    pub const VELOCITY: i32 = 1;
    pub const KEYTRACK: i32 = 2;
    pub const POLYAFTERTOUCH: i32 = 3;
    pub const AFTERTOUCH: i32 = 4;
    pub const PITCHBEND: i32 = 5;
    pub const MODWHEEL: i32 = 6;
    pub const CTRL1: i32 = 7;
    pub const CTRL7: i32 = 13;
    pub const CTRL8: i32 = 14;
    pub const AMPEG: i32 = 15;
    pub const FILTEREG: i32 = 16;
    pub const LFO1: i32 = 17;
    pub const SLFO1: i32 = 23;
    pub const SLFO6: i32 = 28;
    pub const TIMBRE: i32 = 29;
    pub const RELEASEVELOCITY: i32 = 30;
    pub const BREATH: i32 = 35;
    pub const LOWEST_KEY: i32 = 38;
    pub const HIGHEST_KEY: i32 = 39;
    pub const LATEST_KEY: i32 = 40;
    pub const N_MODSOURCES: i32 = 41;
}

/// Surge `isScenelevel`.
pub fn is_scenelevel(m: i32) -> bool {
    (((m <= ms::CTRL8) || ((ms::SLFO1..=ms::SLFO6).contains(&m)))
        && (m != ms::VELOCITY
            && m != ms::KEYTRACK
            && m != ms::POLYAFTERTOUCH
            && m != ms::RELEASEVELOCITY))
        || ((ms::BREATH..=ms::LATEST_KEY).contains(&m))
}
/// Surge `isModulatorDistinctPerScene`.
pub fn is_modulator_distinct_per_scene(m: i32) -> bool {
    (ms::LFO1..=ms::SLFO6).contains(&m)
        || m == ms::AMPEG
        || m == ms::FILTEREG
        || (ms::LOWEST_KEY..=ms::LATEST_KEY).contains(&m)
}

/// sst-filters `FilterType` ids used by the conversions.
pub mod fut {
    pub const NONE: i32 = 0;
    pub const LP12: i32 = 1;
    pub const LP24: i32 = 2;
    pub const LPMOOG: i32 = 3;
    pub const HP12: i32 = 4;
    pub const HP24: i32 = 5;
    pub const BP12: i32 = 6;
    pub const NOTCH12: i32 = 7;
    pub const COMB_POS: i32 = 8;
    pub const SNH: i32 = 9;
    pub const OBXD_2POLE_LP: i32 = 11;
    pub const OBXD_4POLE: i32 = 12;
    pub const OBXD_2POLE_HP: i32 = 20;
    pub const OBXD_2POLE_N: i32 = 21;
    pub const OBXD_2POLE_BP: i32 = 22;
    pub const BP24: i32 = 23;
    pub const NOTCH24: i32 = 24;
    pub const COMB_NEG: i32 = 25;
    pub const NUM: i32 = 42;
    /// `fut_subcount`.
    pub const SUBCOUNT: [i32; NUM as usize] = [
        0, 3, 3, 4, 3, 3, 5, 2, 2, 0, 6, 2, 5, 5, 5, 4, 12, 12, 12, 12, 2, 2, 2, 3, 2, 2, 0, 12, 8,
        8, 8, 8, 8, 12, 9, 15, 4, 2, 2, 2, 2, 2,
    ];
    /// Pre-revision-15 ids (`fu_type_sv14`) that changed meaning.
    pub const V14_BP12: i32 = 6;
    pub const V14_NOTCH12: i32 = 7;
    pub const V14_COMB: i32 = 8;
    pub const V14_OBXD_2POLE: i32 = 11;
}

/// Surge `convert_v11_reso_to_v12_2P`.
pub fn convert_v11_reso_to_v12_2p(reso: f32) -> f32 {
    let qinv = 1.0f32 - 0.99 * limit_range(1.0 - (1.0 - reso) * (1.0 - reso), 0.0, 1.0);
    1.0 - (1.0 - ((1.0 - qinv) / 1.05)).sqrt()
}
/// Surge `convert_v11_reso_to_v12_4P`.
pub fn convert_v11_reso_to_v12_4p(reso: f32) -> f32 {
    reso * (0.99 / 1.05)
}

/// Surge `Surge::Formula::createInitFormula` text.
pub const INIT_FORMULA: &str = "function init(state)\n    -- This function is called when each Formula modulator is created (voice on, etc.)\n    -- and allows you to adjust the state with pre-calculated values.\n    return state\nend\n\nfunction process(state)\n    -- This is the per-block 'process()' function.\n    -- You must set the output value for the state and return it.\n    -- See the tutorial patches for more info.\n\n    state.output = state.phase * 2 - 1\n\n    return state\nend";
/// `FormulaModulatorStorage::LUA`.
pub const FORMULA_LUA: i32 = 1001;

const OT_SINE: i32 = 1;
const OT_WAVETABLE: i32 = 2;
const OT_WINDOW: i32 = 7;
const OT_TWIST: i32 = 10;
const FXT_RINGMOD: i32 = 13;
/// `WavetableOscillator::wt_unison_voices` / `SAMPLE_PLAY_COUNT`.
const WT_UNISON_VOICES: usize = 6;
const SAMPLE_PLAY_COUNT: i32 = 1;

// =============================================================================================
// Parameter access (Surge `param_ptr` order: globals, scene A, scene B, character)
// =============================================================================================

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ParamRef {
    Global(usize),
    Scene(usize, usize),
    Character,
}

/// Number of entries of Surge's `param_ptr`.
pub const N_PARAM_PTR: usize = gid::COUNT + 2 * sid::COUNT + 1;

pub fn param_ref(i: usize) -> ParamRef {
    if i < gid::COUNT {
        ParamRef::Global(i)
    } else if i < gid::COUNT + sid::COUNT {
        ParamRef::Scene(0, i - gid::COUNT)
    } else if i < gid::COUNT + 2 * sid::COUNT {
        ParamRef::Scene(1, i - gid::COUNT - sid::COUNT)
    } else {
        ParamRef::Character
    }
}

/// Storage names (`get_storage_name`) in `param_ptr` order.
pub fn param_storage_names() -> Vec<String> {
    let pd = PatchData::init_default();
    let mut v: Vec<String> = pd.globals.iter().map(|p| p.full_name.clone()).collect();
    for sc in 0..N_SCENES {
        v.extend(pd.scenes[sc].iter().map(|p| p.full_name.clone()));
    }
    v.push("character".into());
    v
}

fn vt_code(v: ValType) -> i32 {
    match v {
        ValType::Int => 0,
        ValType::Bool => 1,
        ValType::Float => 2,
    }
}

#[inline]
fn set_f(p: &mut Parameter, f: f32) {
    p.val = PData {
        f,
        i: f.to_bits() as i32,
    };
}
#[inline]
fn set_i(p: &mut Parameter, i: i32) {
    p.val = PData {
        f: f32::from_bits(i as u32),
        i,
    };
}

fn can_deactivate(ct: Ct) -> bool {
    matches!(
        ct,
        Ct::percent_deactivatable
            | Ct::percent_bipolar_deactivatable
            | Ct::freq_hpf
            | Ct::freq_audible_deactivatable
            | Ct::freq_audible_deactivatable_hp
            | Ct::freq_audible_deactivatable_lp
            | Ct::lforate_deactivatable
            | Ct::rotarydrive
            | Ct::airwindows_fx
            | Ct::decibel_deactivatable
            | Ct::decibel_narrow_deactivatable
            | Ct::decibel_extra_narrow_deactivatable
            | Ct::envtime_linkable_delay
            | Ct::envtime_deactivatable
            | Ct::tape_drive
            | Ct::tape_speed
            | Ct::wstype
            | Ct::filtertype
            | Ct::amplitude_clipper
            | Ct::modern_trimix
    )
}
fn has_deformoptions(ct: Ct) -> bool {
    matches!(
        ct,
        Ct::freq_hpf
            | Ct::percent_with_string_deform_hook
            | Ct::percent_bipolar_with_string_filter_hook
            | Ct::lfodeform
            | Ct::lfotrigmode
            | Ct::modern_trimix
            | Ct::alias_mask
            | Ct::tape_drive
            | Ct::dly_fb_clippingmodes
            | Ct::noise_color
            | Ct::amplitude_ringmod
            | Ct::bonsai_bass_boost
            | Ct::envtime_deformable
            | Ct::envtime_delay_line_mode
            | Ct::envtime_linkable_delay
            | Ct::filter_feedback
            | Ct::osc_feedback_negative
            | Ct::countedset_percent_extendable_wtdeform
            | Ct::osccount_or_playcount
            | Ct::syncpitch_deformable
    )
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum CtrlGroup {
    Global,
    Lfo,
    Fx,
    Other,
}

fn ctrlgroup(r: ParamRef) -> CtrlGroup {
    match r {
        ParamRef::Global(i) if i >= gid::fx(0) => CtrlGroup::Fx,
        ParamRef::Global(_) => CtrlGroup::Global,
        ParamRef::Scene(_, i) if i >= sid::lfo(0) => CtrlGroup::Lfo,
        // Scene "global" section: octave..ws_drive outside the osc / filter / env blocks that
        // Surge assigns to cg_GLOBAL (volume, pan, width, sends, lowcut, ws_type, ...).
        ParamRef::Scene(_, i)
            if i < sid::osc(0)
                || (sid::POLYMODE..=sid::KEYTRACK_ROOT).contains(&i)
                || (sid::VOLUME..sid::LEVEL_O1).contains(&i)
                || (sid::PBRANGE_UP..=sid::VCA_VELSENSE).contains(&i)
                || (sid::FEEDBACK..=sid::WS_DRIVE).contains(&i) =>
        {
            CtrlGroup::Global
        }
        _ => CtrlGroup::Other,
    }
}

// =============================================================================================
// load_xml
// =============================================================================================

fn new_extras() -> PatchExtras {
    PatchExtras {
        tuning_application_mode: 1,
        wavetable_script_nframes: [[10; N_OSCS]; N_SCENES],
        wavetable_script_res_base: [[5; N_OSCS]; N_SCENES],
        tempo_on_save: -1.0,
        ..Default::default()
    }
}

/// Run `SurgePatch::load_xml` on raw XML bytes (`load_patch` without a `sub3` header).
pub fn load_xml(data: &[u8]) -> Result<LoadedPatch, PatchError> {
    if data.len() >= (1 << 22) {
        return Err(PatchError::TooLarge);
    }
    let doc = parse_xml(data)?;
    let patch = doc.first("patch").ok_or(PatchError::NoPatch)?;
    Ok(load_xml_element(patch))
}

/// `SurgePatch::load_xml` on a parsed `<patch>` element, starting from
/// [`PatchData::init_default`] (`SurgePatch::init_default_values`, as `loadRaw` does).
pub fn load_xml_element(patch: &XmlElement) -> LoadedPatch {
    let mut pd = PatchData::init_default();
    let mut ex = new_extras();
    load_xml_into(&mut pd, &mut ex, patch);
    LoadedPatch {
        data: pd,
        extras: ex,
    }
}

fn load_xml_into(pd: &mut PatchData, ex: &mut PatchExtras, patch: &XmlElement) {
    // clear old modulation routings
    pd.modroutings.clear();
    // Effects aren't respawned until update_controls(): clear types and set params to ct_none
    for s in 0..N_FX_SLOTS {
        let b = gid::fx(s);
        set_i(&mut pd.globals[b], 0);
        for k in 0..N_FX_PARAMS {
            pd.globals[b + 1 + k].set_type(Ct::none);
        }
    }

    let revision = patch.int("revision").unwrap_or(0);
    pd.revision = revision;

    if let Some(meta) = patch.first("meta") {
        // is_preset == false
        if let Some(s) = meta.string("name") {
            pd.meta.name = s;
        }
        if let Some(s) = meta.string("category") {
            pd.meta.category = s;
        }
        if let Some(s) = meta.string("comment") {
            pd.meta.comment = s;
        }
        if let Some(s) = meta.string("author") {
            pd.meta.author = s;
        }
        pd.meta.license = meta.string("license").unwrap_or_default();
        ex.tags.clear();
        if let Some(tags) = meta.first("tags") {
            for t in tags.all("tag") {
                if let Some(n) = t.string("tag") {
                    ex.tags.push(n);
                }
            }
        }
    }

    if let Some(ser) = patch.first("serialization") {
        if let Some(v) = ser.int("absSize") {
            ex.claimed_abs_size = v;
        }
    }

    let Some(parameters) = patch.first("parameters") else {
        return;
    };

    let names = param_storage_names();
    let mut character = Parameter::new(
        "character",
        "character".into(),
        N_PARAM_PTR as i32 - 1,
        -1,
        -1,
        Ct::character,
        false,
    );
    character.val.i = pd.character;

    let mut prev: Option<usize> = None; // index into parameters.children
    for i in 0..N_PARAM_PTR {
        let name = names[i].as_str();
        let kids = &parameters.children;
        let found = if i == 0 {
            parameters.first_idx(name)
        } else {
            let mut f = None;
            if let Some(pi) = prev {
                f = kids[pi + 1..]
                    .iter()
                    .position(|c| c.name == name)
                    .map(|o| o + pi + 1);
            }
            if f.is_none() {
                f = parameters.first_idx(name);
            }
            f
        };
        prev = found;
        let Some(ei) = found else { continue };
        let p = &kids[ei];
        let r = param_ref(i);
        let param: &mut Parameter = match r {
            ParamRef::Global(g) => &mut pd.globals[g],
            ParamRef::Scene(sc, k) => &mut pd.scenes[sc][k],
            ParamRef::Character => &mut character,
        };

        let streamed_type = p.int("type");
        let has_streamed_type = streamed_type.is_some();
        let ty = streamed_type.unwrap_or(vt_code(param.valtype));

        if ty == 2 {
            match p.double("value") {
                Some(d) => set_f(param, d as f32),
                None => set_f(param, param.val_default.f),
            }
        } else {
            match p.int("value") {
                Some(j) => set_i(param, j),
                None => set_i(param, param.val_default.i),
            }
        }

        if p.int("temposync") == Some(1) {
            param.temposync = true;
        }
        let porta = param.ctrltype == Ct::portatime;
        match p.int("porta_const_rate") {
            Some(j) => param.porta_constrate = j == 1,
            None if porta => param.porta_constrate = false,
            None => {}
        }
        match p.int("porta_gliss") {
            Some(j) => param.porta_gliss = j == 1,
            None if porta => param.porta_gliss = false,
            None => {}
        }
        match p.int("porta_retrigger") {
            Some(j) => param.porta_retrigger = j == 1,
            None if porta => param.porta_retrigger = false,
            None => {}
        }
        match p.int("porta_curve") {
            Some(j) => {
                if (-1..=1).contains(&j) {
                    param.porta_curve = j;
                }
            }
            None if porta => param.porta_curve = 0,
            None => {}
        }
        match p.int("deform_type") {
            Some(j) => param.deform_type = j,
            None => {
                if has_deformoptions(param.ctrltype) {
                    // NoiseColorChannels::STEREO and type_1 are both 0
                    param.deform_type = 0;
                }
            }
        }
        match p.int("deactivated") {
            Some(j) => param.deactivated = j == 1,
            None => {
                let cg = ctrlgroup(r);
                let ct = param.ctrltype;
                if can_deactivate(ct) {
                    param.deactivated = !(cg == CtrlGroup::Lfo
                        || (cg == CtrlGroup::Global && ct == Ct::freq_hpf)
                        || ct == Ct::filtertype
                        || ct == Ct::wstype
                        || ct == Ct::amplitude_clipper);
                } else if revision == 16 && cg == CtrlGroup::Fx {
                    param.deactivated = false;
                }
            }
        }
        match p.int("extend_range") {
            Some(j) => param.extend_range = j == 1,
            None => {
                param.extend_range = revision >= 16 && param.ctrltype == Ct::percent_oscdrift;
            }
        }
        if let Some(j) = p.int("absolute") {
            param.absolute = j == 1;
        }

        // modulation routings
        if !has_streamed_type || ty == 2 {
            for mr in p.all("modrouting") {
                let (Some(mut modsource), Some(depth)) = (mr.int("source"), mr.double("depth"))
                else {
                    continue;
                };
                if revision < 9 && modsource > ms::CTRL7 {
                    // make room for ctrl8 in old patches
                    modsource += 1;
                }
                // see GitHub issue #6424
                if revision < 21 && r == ParamRef::Global(gid::VOLUME) {
                    continue;
                }
                let (dest_scene, dest_id, max_dest, mut source_scene) = match r {
                    ParamRef::Scene(sc, k) => {
                        (sc as i32, k as i32, N_SCENE_PARAMS as i32, sc as i32)
                    }
                    ParamRef::Global(g) => (-1, g as i32, N_GLOBAL_PARAMS as i32, 0),
                    ParamRef::Character => (-1, i as i32, N_GLOBAL_PARAMS as i32, 0),
                };
                if dest_scene < 0 {
                    source_scene = mr.int("source_scene").unwrap_or(0);
                    if !is_modulator_distinct_per_scene(modsource) {
                        source_scene = 0;
                    }
                }
                let muted = mr.int("muted").map(|m| m != 0).unwrap_or(false);
                let source_index = mr.int("source_index").unwrap_or(0);
                if modsource <= 0
                    || modsource >= ms::N_MODSOURCES
                    || source_scene < 0
                    || source_scene >= N_SCENES as i32
                    || source_index < 0
                    || dest_id < 0
                    || dest_id >= max_dest
                {
                    continue; // "Dropped an out of range modulation routing"
                }
                pd.modroutings.push(ModRouting {
                    dest_scene: dest_scene as i8,
                    dest_index: dest_id as u16,
                    source: modsource as u16,
                    source_index: source_index as u16,
                    source_scene: source_scene as i8,
                    depth: depth as f32,
                    muted,
                });
            }
        }
    }
    pd.character = character.val.i;

    // is outside range, it must have been saved as float
    if pd.scenes[0][sid::PBRANGE_UP].val.i as u32 & 0xffffff00 != 0 {
        for sc in 0..N_SCENES {
            let u = pd.scenes[sc][sid::PBRANGE_UP].val.f as i32;
            set_i(&mut pd.scenes[sc][sid::PBRANGE_UP], u);
            let d = pd.scenes[sc][sid::PBRANGE_DN].val.f as i32;
            set_i(&mut pd.scenes[sc][sid::PBRANGE_DN], d);
        }
    }

    // Set the default for TAM before 16
    ex.tuning_application_mode = if revision <= 15 { 0 } else { 1 };
    // Default hardclip value
    pd.global_hardclip_mode = 1;
    ex.use_sustain_as_modulator_only = false;
    for sc in 0..N_SCENES {
        pd.scene_config[sc].hardclip_mode = 1;
    }

    if let Some(npc) = patch.first("nonparamconfig") {
        for sc in 0..N_SCENES {
            pd.scene_config[sc].mono_voice_priority = 1; // ALWAYS_LATEST
            if let Some(v) = npc
                .first(&format!("monoVoicePrority_{sc}"))
                .and_then(|e| e.int("v"))
            {
                pd.scene_config[sc].mono_voice_priority = v;
            }
            pd.scene_config[sc].mono_voice_envelope = 0; // RESTART_FROM_ZERO
            if let Some(v) = npc
                .first(&format!("monoVoiceEnvelope_{sc}"))
                .and_then(|e| e.int("v"))
            {
                pd.scene_config[sc].mono_voice_envelope = v;
            }
            pd.scene_config[sc].poly_voice_repeated_key = 0; // NEW_VOICE_EVERY_NOTEON
            if let Some(v) = npc
                .first(&format!("polyVoiceRepeatedKeyMode_{sc}"))
                .and_then(|e| e.int("v"))
            {
                pd.scene_config[sc].poly_voice_repeated_key = v;
            }
        }
        if let Some(v) = npc.first("tuningApplicationMode").and_then(|e| e.int("v")) {
            ex.tuning_application_mode = v;
        }
        if let Some(v) = npc
            .first("detachSustainPedalFromVoicing")
            .and_then(|e| e.attr("v"))
            .and_then(|a| a.query_bool())
        {
            ex.use_sustain_as_modulator_only = v;
        }
        if let Some(hcs) = npc.first("hardclipmodes") {
            // An unknown mode would match no case when clipping and so disable the clipper
            let valid = |m: i32| (1..=3).contains(&m);
            if let Some(v) = hcs.int("global").filter(|&m| valid(m)) {
                pd.global_hardclip_mode = v;
            }
            for sc in 0..N_SCENES {
                if let Some(v) = hcs.int(&format!("sc{sc}")).filter(|&m| valid(m)) {
                    pd.scene_config[sc].hardclip_mode = v;
                }
            }
        }
    }

    apply_revision_fixes(pd, revision);

    // ensure that filter subtype is a valid value
    for sc in 0..N_SCENES {
        for u in 0..N_FILTERUNITS_PER_SCENE {
            let (t, st) = filter_ids(u);
            let s = &mut pd.scenes[sc];
            let mut ft = s[t].val.i;
            if !(0..fut::NUM).contains(&ft) {
                ft = fut::NONE;
                set_i(&mut s[t], ft);
            }
            let sub = limit_range_i(s[st].val.i, 0, 0.max(fut::SUBCOUNT[ft as usize] - 1));
            set_i(&mut s[st], sub);
        }
    }

    // extra osc data handling: blank out the display names
    for sc in 0..N_SCENES {
        for o in 0..N_OSCS {
            ex.wavetable_display_name[sc][o].clear();
            ex.wavetable_script[sc][o].clear();
            ex.wavetable_script_nframes[sc][o] = 10;
            ex.wavetable_script_res_base[sc][o] = 5;
        }
    }
    if let Some(eod) = patch.first("extraoscdata") {
        for lkid in &eod.children {
            let (Some(osa), Some(sca)) = (lkid.attr("osc"), lkid.attr("scene")) else {
                continue;
            };
            // std::atoi
            let sos = sscanf_d(&osa.as_str()).unwrap_or(0);
            let ssc = sscanf_d(&sca.as_str()).unwrap_or(0);
            if !(0..N_SCENES as i32).contains(&ssc) || !(0..N_OSCS as i32).contains(&sos) {
                continue;
            }
            let (sc, o) = (ssc as usize, sos as usize);
            if let Some(n) = lkid.string("wavetable_display_name") {
                ex.wavetable_display_name[sc][o] = n;
            }
            for (sattr, nf, rb) in [
                (
                    "wavetable_script",
                    "wavetable_script_nframes",
                    "wavetable_script_res_base",
                ),
                // TODO: Deprecated, remove later
                (
                    "wavetable_formula",
                    "wavetable_formula_nframes",
                    "wavetable_formula_res_base",
                ),
            ] {
                if let Some(s) = lkid.string(sattr) {
                    ex.wavetable_script[sc][o] = base64_decode(&s);
                    if let Some(v) = lkid.int(nf) {
                        ex.wavetable_script_nframes[sc][o] = v;
                    }
                    if let Some(v) = lkid.int(rb) {
                        ex.wavetable_script_res_base[sc][o] = v;
                    }
                }
            }
            if let Some(ti) = lkid.int("extra_n") {
                let n = limit_range_i(ti, 0, 64) as usize;
                let mut full = ex.osc_extra_full[sc][o].clone();
                if full.len() < 64 {
                    full.resize(64, 0.0);
                }
                for qq in 0..n {
                    full[qq] = lkid
                        .double(&format!("extra_data_{qq}"))
                        .map(|d| d as f32)
                        .unwrap_or(0.0);
                }
                for qq in 0..16 {
                    pd.osc_extra[sc][o][qq] = full[qq];
                }
                pd.osc_extra_n[sc][o] = n as i32;
                ex.osc_extra_full[sc][o] = full;
            }
        }
    }

    // reset stepsequences first
    for sc in 0..N_SCENES {
        for l in 0..N_LFOS {
            let s = &mut pd.stepseq[sc][l];
            s.steps = [0.0; N_STEPSEQSTEPS];
            s.loop_start = 0;
            s.loop_end = 15;
            s.shuffle = 0.0;
        }
    }
    if let Some(ss) = patch.first("stepsequences") {
        for p in ss.all("sequence") {
            if let (Some(sc), Some(l)) = (p.int("scene"), p.int("i")) {
                if (0..=1).contains(&sc) && (0..N_LFOS as i32).contains(&l) {
                    step_seq_from_xml(&mut pd.stepseq[sc as usize][l as usize], p);
                }
            }
        }
    }

    // restore MSEGs
    for sc in 0..N_SCENES {
        for m in 0..N_LFOS {
            pd.msegs[sc][m] = if m >= N_LFOS_VOICE {
                Mseg::init_scene()
            } else {
                Mseg::init_voice()
            };
            pd.formulae[sc][m] = Formula {
                code: INIT_FORMULA.into(),
                interpreter: FORMULA_LUA,
            };
        }
    }
    if let Some(msx) = patch.first("msegs") {
        for p in msx.all("mseg") {
            let sc = p.int("scene").unwrap_or(0);
            let mi = p.int("i").unwrap_or(0);
            if !(0..N_SCENES as i32).contains(&sc) || !(0..N_LFOS as i32).contains(&mi) {
                continue;
            }
            let (sc, mi) = (sc as usize, mi as usize);
            mseg_from_xml(&mut pd.msegs[sc][mi], &mut ex.mseg_editor[sc][mi], p);
        }
    }
    // make sure rev 15 and older patches have the locked endpoints if they were in LFO edit mode
    if revision < 16 {
        for sc in 0..N_SCENES {
            for i in 0..N_LFOS {
                if pd.msegs[sc][i].edit_mode == Mseg::EDIT_LFO {
                    pd.msegs[sc][i].end_point_mode = Mseg::ENDPOINT_LOCKED;
                }
            }
        }
    }

    // Unstream formula mods
    if let Some(fs) = patch.first("formulae") {
        for p in fs.all("formula") {
            let sc = p.int("scene").unwrap_or(0);
            let mi = p.int("i").unwrap_or(0);
            if !(0..N_SCENES as i32).contains(&sc) || !(0..N_LFOS as i32).contains(&mi) {
                continue;
            }
            formula_from_xml(&mut pd.formulae[sc as usize][mi as usize], p);
        }
    }

    // custom controllers: reset (loadRaw) then read
    for c in pd.custom_controllers.iter_mut() {
        c.value = 0.0;
        c.bipolar = false;
    }
    // Reset to UNSCALED then try and read
    pd.lfo_extra_amplitude = [[0; N_LFOS]; N_SCENES];
    if let Some(el) = patch.first("extralfo") {
        for l in el.all("lfo") {
            if let (Some(sc), Some(id), Some(val)) =
                (l.int("scene"), l.int("i"), l.int("extraAmplitude"))
            {
                if sc >= 0 && id >= 0 && (sc as usize) < N_SCENES && (id as usize) < N_LFOS {
                    pd.lfo_extra_amplitude[sc as usize][id as usize] = val;
                }
            }
        }
    }
    if let Some(cc) = patch.first("customcontroller") {
        for p in cc.all("entry") {
            let Some(cont) = p.int("i") else { continue };
            if !(0..N_CUSTOMCONTROLLERS as i32).contains(&cont) {
                continue;
            }
            if let Some(sc) = p.int("scene") {
                if sc != 0 {
                    continue;
                }
            }
            let c = &mut pd.custom_controllers[cont as usize];
            if let Some(j) = p.int("bipolar") {
                c.bipolar = j != 0;
            }
            if let Some(d) = p.double("v") {
                c.value = d as f32;
            }
            if let Some(l) = p.string("label") {
                c.label = label_copy(&l);
            }
        }
    }

    ex.lfo_bank_labels.clear();
    if let Some(lflb) = patch.first("lfobanklabels") {
        for lb in lflb.all("label") {
            if let (Some(l), Some(idx), Some(sc), Some(v)) = (
                lb.int("lfo"),
                lb.int("idx"),
                lb.int("scene"),
                lb.string("v"),
            ) {
                if (0..N_SCENES as i32).contains(&sc)
                    && (0..N_LFOS as i32).contains(&l)
                    && (0..16).contains(&idx)
                {
                    ex.lfo_bank_labels.push((
                        sc as usize,
                        l as usize,
                        idx as usize,
                        label_copy(&v),
                    ));
                }
            }
        }
    }

    ex.patch_tuning = PatchTuning::default();
    if let Some(pt) = patch.first("patchTuning") {
        if let Some(v) = pt.string("v") {
            ex.patch_tuning.stored_in_patch = true;
            ex.patch_tuning.scale_contents = base64_decode(&v);
        }
        if let Some(m) = pt.string("m") {
            ex.patch_tuning.stored_in_patch = true;
            ex.patch_tuning.mapping_contents = base64_decode(&m);
        }
        if ex.patch_tuning.stored_in_patch {
            if let Some(n) = pt.string("mname") {
                ex.patch_tuning.mapping_name = n;
            }
        }
    }

    let d = if revision < 23 {
        -1.0
    } else {
        patch
            .first("tempoOnSave")
            .and_then(|t| t.double("v"))
            .unwrap_or(120.0)
    };
    ex.tempo_on_save = d as f32;

    // dawExtraState is host/editor session state: not part of a preset, not read here.

    // is_preset == false
    if let Some(mw) = patch.first("modwheel") {
        for sc in 0..N_SCENES {
            if let Some(d) = mw.double(&format!("s{sc}")) {
                pd.modwheel[sc] = d as f32;
            }
        }
    }

    pd.correctly_tuned_comb_filter = revision >= 14; // Tune correctly for all releases 18 and later
    if let Some(compat) = patch.first("compatability") {
        if let Some(v) = compat
            .first("correctlyTunedCombFilter")
            .and_then(|c| c.int("v"))
        {
            pd.correctly_tuned_comb_filter = v != 0;
        }
    }
}

fn filter_ids(u: usize) -> (usize, usize) {
    if u == 0 {
        (sid::F1_TYPE, sid::F1_SUBTYPE)
    } else {
        (sid::F2_TYPE, sid::F2_SUBTYPE)
    }
}
fn filter_reso(u: usize) -> usize {
    if u == 0 {
        sid::F1_RESONANCE
    } else {
        sid::F2_RESONANCE
    }
}

fn apply_revision_fixes(pd: &mut PatchData, revision: i32) {
    if revision < 1 {
        for sc in 0..N_SCENES {
            for e in 0..N_EGS {
                let k = sid::env(e) + sid::ENV_A_S;
                let v = limit_range_i(pd.scenes[sc][k].val.i + 1, 0, 2);
                set_i(&mut pd.scenes[sc][k], v);
            }
        }
    }
    if revision < 2 {
        for i in 0..N_LFOS {
            for sc in 0..N_SCENES {
                let b = sid::lfo(i);
                let dec = &pd.scenes[sc][b + sid::LFO_DECAY];
                let v = if dec.val.f == dec.val_max.f { 1.0 } else { 0.0 };
                set_f(&mut pd.scenes[sc][b + sid::LFO_SUSTAIN], v);
            }
        }
    }
    if revision < 3 {
        for sc in 0..N_SCENES {
            for u in 0..N_FILTERUNITS_PER_SCENE {
                let (t, st) = filter_ids(u);
                let s = &mut pd.scenes[sc];
                match s[t].val.i {
                    fut::LPMOOG => set_i(&mut s[st], 3),
                    fut::V14_COMB => set_i(&mut s[st], 1),
                    fut::SNH => {
                        // SNH replaced comb_neg in rev 4
                        set_i(&mut s[t], fut::V14_COMB);
                        set_i(&mut s[st], 3);
                    }
                    _ => {}
                }
            }
        }
    }
    if revision == 3 {
        for sc in 0..N_SCENES {
            for u in 0..N_FILTERUNITS_PER_SCENE {
                let (t, st) = filter_ids(u);
                let s = &mut pd.scenes[sc];
                // misc replaced comb_neg in rev 4
                if s[t].val.i == fut::SNH {
                    set_i(&mut s[t], fut::V14_COMB);
                    let v = s[st].val.i + 2;
                    set_i(&mut s[st], v);
                }
            }
        }
    }
    const FC_STEREO: i32 = 5;
    if revision < 5 {
        for sc in 0..N_SCENES {
            let s = &mut pd.scenes[sc];
            if s[sid::FB_CONFIG].val.i == FC_STEREO {
                set_f(&mut s[sid::PAN], -1.0);
                set_f(&mut s[sid::WIDTH], 1.0);
            }
        }
    }
    if revision < 6 {
        // adjust resonance of older patches to match new range
        for sc in 0..N_SCENES {
            for u in 0..N_FILTERUNITS_PER_SCENE {
                let (t, _) = filter_ids(u);
                let r = filter_reso(u);
                let s = &mut pd.scenes[sc];
                let ty = s[t].val.i;
                if ty == fut::LP12 || ty == fut::HP12 || ty == fut::BP12 {
                    let v = convert_v11_reso_to_v12_2p(s[r].val.f);
                    set_f(&mut s[r], v);
                } else if ty == fut::LP24 || ty == fut::HP24 {
                    let v = convert_v11_reso_to_v12_4p(s[r].val.f);
                    set_f(&mut s[r], v);
                }
            }
        }
    }
    if revision < 8 {
        for sc in 0..N_SCENES {
            for u in 0..N_FILTERUNITS_PER_SCENE {
                let (t, st) = filter_ids(u);
                let s = &mut pd.scenes[sc];
                let ty = s[t].val.i;
                if ty == fut::LP12
                    || ty == fut::HP12
                    || ty == fut::BP12
                    || ty == fut::LP24
                    || ty == fut::HP24
                {
                    // st_Standard / st_Driven
                    set_i(&mut s[st], if revision < 6 { 0 } else { 1 });
                } else if ty == fut::NOTCH12 {
                    set_i(&mut s[st], 1);
                }
            }
            // convert pan2 to width
            let s = &mut pd.scenes[sc];
            if s[sid::FB_CONFIG].val.i == FC_STEREO {
                let pan1 = s[sid::PAN].val.f;
                let pan2 = s[sid::WIDTH].val.f;
                set_f(&mut s[sid::PAN], (pan1 + pan2) * 0.5);
                set_f(&mut s[sid::WIDTH], (pan2 - pan1) * 0.5);
            }
        }
    }
    if revision < 10 {
        pd.character = 0;
    }
    if revision < 15 {
        for sc in 0..N_SCENES {
            // Older patches use Legacy mode
            pd.scene_config[sc].mono_voice_priority = 0; // NOTE_ON_LATEST_RETRIGGER_HIGHEST
                                                         // The Great Filter Remap, GitHub issue #3006
            for u in 0..N_FILTERUNITS_PER_SCENE {
                let (t, st) = filter_ids(u);
                let s = &mut pd.scenes[sc];
                let futy = s[t].val.i;
                let subtype = s[st].val.i;
                match futy {
                    fut::V14_OBXD_2POLE => {
                        let newtype = subtype % 4;
                        let newsub = if subtype < 4 { 0 } else { 1 };
                        set_i(&mut s[st], newsub);
                        let nt = match newtype {
                            0 => Some(fut::OBXD_2POLE_LP),
                            1 => Some(fut::OBXD_2POLE_BP),
                            2 => Some(fut::OBXD_2POLE_HP),
                            3 => Some(fut::OBXD_2POLE_N),
                            _ => None,
                        };
                        if let Some(nt) = nt {
                            set_i(&mut s[t], nt);
                        }
                    }
                    fut::V14_BP12 => {
                        if subtype < 3 {
                            set_i(&mut s[t], fut::BP12);
                            set_i(&mut s[st], subtype);
                        } else if (3..6).contains(&subtype) {
                            set_i(&mut s[t], fut::BP24);
                            set_i(&mut s[st], subtype - 3);
                        }
                    }
                    fut::V14_NOTCH12 => {
                        if subtype < 2 {
                            set_i(&mut s[t], fut::NOTCH12);
                            set_i(&mut s[st], subtype);
                        } else if (2..4).contains(&subtype) {
                            set_i(&mut s[t], fut::NOTCH24);
                            set_i(&mut s[st], subtype - 2);
                        }
                    }
                    fut::V14_COMB => {
                        // subtypes 1 and 2 become positive, subtypes 3 and 4 become negative
                        if subtype == 0 || subtype == 1 {
                            set_i(&mut s[t], fut::COMB_POS);
                            set_i(&mut s[st], subtype);
                        } else if subtype == 2 || subtype == 3 {
                            set_i(&mut s[t], fut::COMB_NEG);
                            set_i(&mut s[st], subtype - 2);
                        }
                    }
                    _ => {} // These types were unchanged
                }
            }
        }
    }
    if revision <= 15 && pd.globals[gid::POLYLIMIT].val.i == 8 {
        set_i(&mut pd.globals[gid::POLYLIMIT], DEFAULT_POLYLIMIT);
    }
    if revision < 20 {
        for sc in 0..N_SCENES {
            pd.scene_config[sc].mono_voice_envelope = 0;
            pd.scene_config[sc].poly_voice_repeated_key = 0;
        }
    }
    if revision <= 21 {
        for sc in 0..N_SCENES {
            pd.scenes[sc][sid::LEVEL_RING12].deform_type = 0;
            pd.scenes[sc][sid::LEVEL_RING23].deform_type = 0;
            pd.scenes[sc][sid::VOLUME].deactivated = false;
        }
    }
    if revision <= 22 {
        for sc in 0..N_SCENES {
            for e in 0..N_EGS {
                pd.scenes[sc][sid::env(e) + sid::ENV_R].deform_type = 0;
            }
        }
    }
    if revision <= 23 {
        for sc in 0..N_SCENES {
            // adds corrected 3 and 4 modes in middle of deform type
            for k in [sid::LEVEL_RING12, sid::LEVEL_RING23] {
                if pd.scenes[sc][k].deform_type > 4 {
                    pd.scenes[sc][k].deform_type += 2;
                }
            }
        }
    }
    if revision <= 25 {
        for sc in 0..N_SCENES {
            for l in 0..N_LFOS {
                let p = &mut pd.scenes[sc][sid::lfo(l) + sid::LFO_MAGNITUDE];
                if p.extend_range {
                    let v = p.val.f * 2.0 - 1.0;
                    set_f(p, v);
                }
            }
        }
    }
    if revision <= 26 {
        for sc in 0..N_SCENES {
            for u in 0..N_FILTERUNITS_PER_SCENE {
                let (t, st) = filter_ids(u);
                let s = &mut pd.scenes[sc];
                if s[t].val.i == fut::OBXD_4POLE && s[st].val.i == 3 {
                    set_i(&mut s[st], 4); // st_obxd4pole_24dB -> broken24dB
                }
                if s[t].val.i == fut::BP12 && s[st].val.i == 2 {
                    set_i(&mut s[st], 4); // st_Clean -> st_bp12_LegacyClean
                }
                if s[t].val.i == fut::BP12 && s[st].val.i == 1 {
                    set_i(&mut s[st], 3); // st_Driven -> st_bp12_LegacyDriven
                }
            }
        }
    }
    if revision <= 27 {
        // Sine Osc adds waveforms
        for sc in 0..N_SCENES {
            for o in 0..N_OSCS {
                let b = sid::osc(o);
                let s = &mut pd.scenes[sc];
                if s[b + sid::OSC_TYPE].val.i == OT_SINE {
                    let shp = s[b + sid::OSC_P0].val.i;
                    if (1..=7).contains(&shp) && shp % 2 == 1 {
                        set_i(&mut s[b + sid::OSC_P0], (shp - 1) / 2 + 28);
                    }
                }
                // adjust tuning by 4.61048 cents, see GitHub issue #8049
                if s[b + sid::OSC_TYPE].val.i == OT_TWIST {
                    let p = &mut s[b + sid::OSC_PITCH];
                    let v = if p.absolute {
                        if p.extend_range {
                            p.val.f * 1.00022222222222222166f32
                        } else {
                            p.val.f * 1.00266666666666666f32
                        }
                    } else if p.extend_range {
                        p.val.f + 0.0038420666666666666f32
                    } else {
                        p.val.f + 0.0461048f32
                    };
                    set_f(p, v);
                }
            }
        }
        for s in 0..N_FX_SLOTS {
            let b = gid::fx(s);
            if pd.globals[b].val.i == FXT_RINGMOD {
                let mut sh = pd.globals[b + 1].val.i;
                if sh == 28 {
                    sh = 33;
                }
                if sh == 1 || sh == 3 || sh == 5 || sh == 7 {
                    sh = (sh - 1) / 2 + 28;
                }
                set_i(&mut pd.globals[b + 1], sh);
            }
        }
    }
}

/// Surge `SurgePatch::formulaFromXMLElement`.
pub fn formula_from_xml(f: &mut Formula, p: &XmlElement) {
    if let Some(b) = p.string("formula") {
        f.code = base64_decode(&b);
    }
    f.interpreter = p.int("interpreter").unwrap_or(FORMULA_LUA);
}

/// Surge `SurgePatch::stepSeqFromXmlElement`.
pub fn step_seq_from_xml(ss: &mut StepSeq, p: &XmlElement) {
    if let Some(d) = p.double("shuffle") {
        ss.shuffle = d as f32;
    }
    // the editor and the loop length arithmetic assume these index a step
    if let Some(j) = p.int("loop_start") {
        ss.loop_start = j.clamp(0, N_STEPSEQSTEPS as i32 - 1);
    }
    if let Some(j) = p.int("loop_end") {
        ss.loop_end = j.clamp(0, N_STEPSEQSTEPS as i32 - 1);
    }
    if let Some(j) = p.int("trigmask") {
        ss.trigmask = j as i64 as u64;
    }
    if let Some(j) = p.int("trigmask_0to15") {
        ss.trigmask &= 0xFFFFFFFFFFFF0000;
        ss.trigmask |= (j & 0xFFFF) as u64;
    }
    if let Some(j) = p.int("trigmask_16to31") {
        ss.trigmask &= 0xFFFFFFFF0000FFFF;
        ss.trigmask |= ((j & 0xFFFF) as u64) << 16;
    }
    if let Some(j) = p.int("trigmask_32to47") {
        ss.trigmask &= 0xFFFF0000FFFFFFFF;
        ss.trigmask |= ((j & 0xFFFF) as u64) << 32;
    }
    for s in 0..N_STEPSEQSTEPS {
        ss.steps[s] = 0.0;
        // clamped as a double, since one past float's range doesn't convert
        if let Some(d) = p.double(&format!("s{s}")) {
            if d.is_finite() {
                ss.steps[s] = d.clamp(-1.0, 1.0) as f32;
            }
        }
    }
}

const MSEG_RATCHET_8: i32 = 21;

/// Surge `SurgePatch::msegFromXMLElement` (snap restored from the element).
pub fn mseg_from_xml(ms: &mut Mseg, ed: &mut MsegEditorState, p: &XmlElement) {
    let mut n_active = p.int("activeSegments").unwrap_or(0);
    ms.end_point_mode = match p.int("endpointMode") {
        Some(v) if (Mseg::ENDPOINT_LOCKED..=Mseg::ENDPOINT_FREE).contains(&v) => v,
        _ => Mseg::ENDPOINT_FREE,
    };
    ms.edit_mode = match p.int("editMode") {
        Some(v) if (Mseg::EDIT_ENVELOPE..=Mseg::EDIT_LFO).contains(&v) => v,
        _ => Mseg::EDIT_ENVELOPE,
    };
    ms.loop_mode = match p.int("loopMode") {
        Some(v) if (Mseg::LOOP_ONESHOT..=Mseg::LOOP_GATED).contains(&v) => v,
        _ => Mseg::LOOP_LOOP,
    };
    ms.loop_start = if let Some(v) = p.int("loopStartPoint") {
        v
    } else if let Some(v) = p.int("loopStart") {
        if v < 0 {
            Mseg::LOOP_POINT_UNSET
        } else {
            v
        }
    } else {
        Mseg::LOOP_POINT_UNSET
    };
    ms.loop_end = if let Some(v) = p.int("loopEndPoint") {
        v
    } else if let Some(v) = p.int("loopEnd") {
        if v < 0 {
            Mseg::LOOP_POINT_UNSET
        } else {
            v
        }
    } else {
        Mseg::LOOP_POINT_UNSET
    };
    let dflt = MsegEditorState::default();
    ed.h_snap_default = p
        .double("hSnapDefault")
        .map(|d| d as f32)
        .unwrap_or(dflt.h_snap_default);
    ed.v_snap_default = p
        .double("vSnapDefault")
        .map(|d| d as f32)
        .unwrap_or(dflt.v_snap_default);
    // RestoreMSEGSnapFromPatch user default is true
    ed.h_snap = p.double("hSnap").map(|d| d as f32).unwrap_or(0.0);
    ed.v_snap = p.double("vSnap").map(|d| d as f32).unwrap_or(0.0);
    ed.axis_start = p.double("axisStart").map(|d| d as f32).unwrap_or(-1.0);
    ed.axis_width = p.double("axisWidth").map(|d| d as f32).unwrap_or(-1.0);

    // Working segment array: unread attributes keep what the storage held (the init MSEG).
    let mut segs: Vec<MsegSegment> = ms.segments.clone();
    let mut idx = 0usize;
    if let Some(sx) = p.first("segments") {
        for seg in sx.all("segment") {
            if idx >= MAX_MSEGS {
                break;
            }
            if segs.len() <= idx {
                segs.push(MsegSegment {
                    use_deform: true,
                    seg_type: Mseg::SEG_LINEAR,
                    ..Default::default()
                });
            }
            let s = &mut segs[idx];
            if let Some(d) = seg.double("duration") {
                s.duration = d as f32;
            }
            if let Some(d) = seg.double("v0") {
                s.v0 = d as f32;
            }
            if let Some(d) = seg.double("cpduration") {
                s.cpduration = d as f32;
            }
            if let Some(d) = seg.double("cpv") {
                s.cpv = d as f32;
            }
            if let Some(d) = seg.double("nv1") {
                s.nv1 = d as f32;
            }
            s.seg_type = match seg.int("type") {
                Some(v) if (Mseg::SEG_LINEAR..=MSEG_RATCHET_8).contains(&v) => v,
                _ => Mseg::SEG_LINEAR,
            };
            s.use_deform = seg.int("useDeform").map(|v| v != 0).unwrap_or(true);
            s.invert_deform = seg.int("invertDeform").map(|v| v != 0).unwrap_or(false);
            s.retrigger_feg = seg.int("retriggerFEG").map(|v| v != 0).unwrap_or(false);
            s.retrigger_aeg = seg.int("retriggerAEG").map(|v| v != 0).unwrap_or(false);
            idx += 1;
        }
    }
    // the count can only cover segments we actually read
    if n_active < 0 || n_active as usize > idx {
        n_active = idx as i32;
    }
    segs.truncate(n_active as usize);
    ms.segments = segs;
}

// =============================================================================================
// load_patch: fxp / sub3 container, embedded wavetables, arbitrary block storage
// =============================================================================================

/// One embedded wavetable from a `sub3` chunk.
#[derive(Clone, Debug, PartialEq)]
pub struct EmbeddedWt {
    pub header: WtHeader,
    /// Sample payload (without the 12-byte header).
    pub data: Vec<u8>,
}

/// The `sub3` container split into its parts.
#[derive(Clone, Debug, Default)]
pub struct Sub3Parts<'a> {
    pub xml: &'a [u8],
    pub wavetables: [[Option<EmbeddedWt>; N_OSCS]; N_SCENES],
    /// Bytes after the wavetables (arbitrary block storage), possibly empty.
    pub tail: &'a [u8],
    /// false if the chunk ended early (Surge returns at that point).
    pub complete: bool,
}

/// Split a `sub3` patch chunk (`patch_header`: tag, xmlsize, wtsize[2][3], all LE).
pub fn split_sub3(chunk: &[u8]) -> Option<Sub3Parts<'_>> {
    if chunk.len() < 32 || &chunk[..4] != b"sub3" {
        return None;
    }
    let rd = |o: usize| {
        u32::from_le_bytes([chunk[o], chunk[o + 1], chunk[o + 2], chunk[o + 3]]) as usize
    };
    let xmlsize = rd(4);
    // xmlsize comes from the file; keep dr inside the buffer
    if xmlsize > chunk.len() - 32 {
        return None;
    }
    let mut parts = Sub3Parts {
        xml: &chunk[32..32 + xmlsize],
        complete: true,
        ..Default::default()
    };
    let mut dr = 32 + xmlsize;
    'outer: for sc in 0..N_SCENES {
        for o in 0..N_OSCS {
            let wts = rd(8 + (sc * N_OSCS + o) * 4);
            if wts == 0 {
                continue;
            }
            if dr + 12 > chunk.len() {
                parts.complete = false;
                break 'outer;
            }
            let wh = WtHeader::from_bytes(&chunk[dr..]).unwrap();
            let bytes = wh.data_bytes();
            if bytes > chunk.len() - dr - 12 {
                parts.complete = false;
                break 'outer;
            }
            parts.wavetables[sc][o] = Some(EmbeddedWt {
                header: wh,
                data: chunk[dr + 12..dr + 12 + bytes].to_vec(),
            });
            dr += wts;
            if dr > chunk.len() {
                dr = chunk.len();
            }
        }
    }
    parts.tail = if parts.complete {
        &chunk[dr.min(chunk.len())..]
    } else {
        &[]
    };
    Some(parts)
}

/// The wavetable half of `SurgePatch::load_patch`: attach embedded tables to the oscillators
/// and apply the revision <= 30 sample-mode compatibility fixes.
pub fn apply_embedded_wavetables(
    lp: &mut LoadedPatch,
    wts: &[[Option<EmbeddedWt>; N_OSCS]; N_SCENES],
) {
    let rev = lp.data.revision;
    for sc in 0..N_SCENES {
        for o in 0..N_OSCS {
            let Some(w) = &wts[sc][o] else { continue };
            let mut header = w.header;
            // load_patch never checks the tag (saved patches carry zeros): normalize it
            header.tag = *b"vawt";
            let valid = header.n_samples > 0
                && header.n_samples as usize <= crate::wavetable::MAX_WTABLE_SIZE
                && header.n_tables as usize <= crate::wavetable::MAX_SUBTABLES;
            let name = &mut lp.extras.wavetable_display_name[sc][o];
            if name.is_empty() {
                *name = if valid && header.flags as i32 & wtflags::IS_SAMPLE != 0 {
                    "(Patch Sample)".into()
                } else {
                    "(Patch Wavetable)".into()
                };
            }
            let b = sid::osc(o);
            let ot = lp.data.scenes[sc][b + sid::OSC_TYPE].val.i;
            if valid
                && rev <= 30
                && ot == OT_WAVETABLE
                && header.flags as i32 & wtflags::IS_SAMPLE != 0
            {
                let p = &mut lp.data.scenes[sc][b + sid::OSC_P0 + WT_UNISON_VOICES];
                p.deform_type = SAMPLE_PLAY_COUNT;
                if p.val.i >= 7 {
                    header.flags |= wtflags::LOOP_SAMPLE as u16;
                }
            }
            // These sounded as wavetables, because the Window oscillator ignored the flag
            if valid
                && rev <= 30
                && ot == OT_WINDOW
                && header.flags as i32 & wtflags::IS_SAMPLE != 0
            {
                header.flags &= !((wtflags::IS_SAMPLE | wtflags::LOOP_SAMPLE) as u16);
            }
            lp.data.wavetables[sc][o] = Some(PatchWavetable::Embedded {
                name: name.clone(),
                header,
                data: w.data.clone(),
            });
        }
    }
}

/// `SurgePatch::load_patch` on a patch chunk (a `sub3` container or bare XML).
pub fn load_patch_chunk(chunk: &[u8]) -> Result<LoadedPatch, PatchError> {
    if chunk.len() <= 4 {
        return Err(PatchError::BadFxp);
    }
    if &chunk[..4] == b"sub3" {
        let parts = split_sub3(chunk).ok_or(PatchError::BadFxp)?;
        let mut lp = load_xml(parts.xml)?;
        apply_embedded_wavetables(&mut lp, &parts.wavetables);
        if !parts.tail.is_empty() {
            if lp.data.revision <= 28 {
                lp.extras.arbitrary_block_zstd = parts.tail.to_vec();
            } else if parts.tail.len() >= lp.extras.claimed_abs_size.max(0) as usize {
                // Started putting the size in the xml so that we could tack more on to the end.
                lp.extras.arbitrary_block_zstd =
                    parts.tail[..lp.extras.claimed_abs_size.max(0) as usize].to_vec();
            }
        }
        Ok(lp)
    } else {
        load_xml(chunk)
    }
}

/// The `fxChunkSetCustom` header of a `.fxp` file (`CcnK` / `FPCh`, big-endian fields).
pub fn fxp_chunk(data: &[u8]) -> Result<&[u8], PatchError> {
    if data.len() < 60
        || &data[0..4] != b"CcnK"
        || &data[8..12] != b"FPCh"
        || &data[16..20] != b"cjs3"
    {
        return Err(PatchError::BadFxp);
    }
    let cs = u32::from_be_bytes([data[56], data[57], data[58], data[59]]) as usize;
    // a short read just yields less data (Surge perrors and continues)
    Ok(&data[60..(60 + cs).min(data.len())])
}

/// Load a `.fxp` patch file (Surge `loadPatchByPath` + `loadRaw` minus `update_controls`).
pub fn load_fxp(data: &[u8]) -> Result<LoadedPatch, PatchError> {
    load_patch_chunk(fxp_chunk(data)?)
}

/// Decode the (zstd-decompressed) arbitrary block storage: a binn object with `fxN` objects of
/// blobs (effect user data) and `osc_S_O` objects of `snap_N` frame lists.
pub fn parse_arbitrary_block(binn: &[u8]) -> (Vec<FxUserData>, Vec<OscSnapshot>) {
    let mut fxd = Vec::new();
    let mut snaps = Vec::new();
    let Some(root) = binn_read(binn, 0) else {
        return (fxd, snaps);
    };
    let BinnVal::Object(entries) = root.0 else {
        return (fxd, snaps);
    };
    for (key, v) in entries {
        let BinnVal::Object(inner) = v else { continue };
        if let Some(id) = key.strip_prefix("fx").and_then(|s| {
            if s.bytes().all(|c| c.is_ascii_digit()) && !s.is_empty() {
                s.parse::<usize>().ok()
            } else {
                None
            }
        }) {
            if id >= N_FX_SLOTS {
                continue;
            }
            for (k, d) in inner {
                if let BinnVal::Blob(b) = d {
                    fxd.push(FxUserData {
                        slot: id,
                        key: k,
                        data: b,
                    });
                }
            }
        } else if let Some(rest) = key.strip_prefix("osc_") {
            let mut it = rest.split('_');
            let (Some(a), Some(b), None) = (it.next(), it.next(), it.next()) else {
                continue;
            };
            let (Ok(sc), Ok(o)) = (a.parse::<usize>(), b.parse::<usize>()) else {
                continue;
            };
            if sc >= N_SCENES || o >= N_OSCS {
                continue;
            }
            for slot in 0..2 {
                let want = format!("snap_{slot}");
                let Some((_, BinnVal::List(frames))) = inner.iter().find(|(k, _)| *k == want)
                else {
                    continue;
                };
                let nt = frames.len();
                if nt == 0 || nt > crate::wavetable::MAX_SUBTABLES {
                    continue;
                }
                let BinnVal::Blob(first) = &frames[0] else {
                    continue;
                };
                let ns = first.len() / 4;
                if ns == 0 || ns > crate::wavetable::MAX_WTABLE_SIZE {
                    continue;
                }
                let mut out = Vec::with_capacity(nt * ns);
                let mut ok = true;
                for f in frames {
                    match f {
                        BinnVal::Blob(b) if b.len() == ns * 4 => out.extend(
                            b.chunks_exact(4)
                                .map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]])),
                        ),
                        _ => {
                            ok = false;
                            break;
                        }
                    }
                }
                if ok {
                    snaps.push(OscSnapshot {
                        scene: sc,
                        osc: o,
                        slot,
                        n_samples: ns,
                        frames: out,
                    });
                }
            }
        }
    }
    (fxd, snaps)
}

enum BinnVal {
    Object(Vec<(String, BinnVal)>),
    List(Vec<BinnVal>),
    Blob(Vec<u8>),
    Other,
}

fn binn_varint(b: &[u8], p: &mut usize) -> Option<usize> {
    let c = *b.get(*p)?;
    if c & 0x80 != 0 {
        let v = u32::from_be_bytes([
            b.get(*p)? & 0x7f,
            *b.get(*p + 1)?,
            *b.get(*p + 2)?,
            *b.get(*p + 3)?,
        ]);
        *p += 4;
        Some(v as usize)
    } else {
        *p += 1;
        Some(c as usize)
    }
}

/// Minimal reader for the binn format (object / list / blob; other values skipped).
fn binn_read(b: &[u8], mut p: usize) -> Option<(BinnVal, usize)> {
    let t = *b.get(p)?;
    p += 1;
    let storage = t & 0xE0;
    match storage {
        0x00 => Some((BinnVal::Other, p)),
        0x20 => Some((BinnVal::Other, p + 1)),
        0x40 => Some((BinnVal::Other, p + 2)),
        0x60 => Some((BinnVal::Other, p + 4)),
        0x80 => Some((BinnVal::Other, p + 8)),
        0xA0 => {
            // string: size + bytes + NUL
            let n = binn_varint(b, &mut p)?;
            Some((BinnVal::Other, p + n + 1))
        }
        0xC0 => {
            // blob: 4-byte BE size
            let n = u32::from_be_bytes([*b.get(p)?, *b.get(p + 1)?, *b.get(p + 2)?, *b.get(p + 3)?])
                as usize;
            p += 4;
            let d = b.get(p..p + n)?.to_vec();
            Some((BinnVal::Blob(d), p + n))
        }
        0xE0 => {
            let start = p - 1;
            let size = binn_varint(b, &mut p)?;
            let count = binn_varint(b, &mut p)?;
            let end = start + size;
            match t {
                0xE0 => {
                    let mut v = Vec::new();
                    for _ in 0..count {
                        let (x, np) = binn_read(b, p)?;
                        v.push(x);
                        p = np;
                    }
                    Some((BinnVal::List(v), end))
                }
                0xE1 => {
                    // map: int keys
                    let mut v = Vec::new();
                    for _ in 0..count {
                        let k = i32::from_be_bytes([
                            *b.get(p)?,
                            *b.get(p + 1)?,
                            *b.get(p + 2)?,
                            *b.get(p + 3)?,
                        ]);
                        p += 4;
                        let (x, np) = binn_read(b, p)?;
                        v.push((k.to_string(), x));
                        p = np;
                    }
                    Some((BinnVal::Object(v), end))
                }
                _ => {
                    let mut v = Vec::new();
                    for _ in 0..count {
                        let kl = *b.get(p)? as usize;
                        p += 1;
                        let k = decode_text(b.get(p..p + kl)?);
                        p += kl;
                        let (x, np) = binn_read(b, p)?;
                        v.push((k, x));
                        p = np;
                    }
                    Some((BinnVal::Object(v), end))
                }
            }
        }
        _ => None,
    }
}

// =============================================================================================
// FX presets (FxPresetAndClipboardManager.cpp) and modulator presets (ModulatorPresetManager.cpp)
// =============================================================================================

/// A single-effect preset (`.srgfx`, Surge `FxUserPreset::Preset`).
#[derive(Clone, Debug, PartialEq)]
pub struct FxPreset {
    pub name: String,
    pub fx_type: i32,
    pub streaming_version: i32,
    pub p: [f32; N_FX_PARAMS],
    pub temposync: [bool; N_FX_PARAMS],
    pub extend_range: [bool; N_FX_PARAMS],
    pub deactivated: [bool; N_FX_PARAMS],
    /// -1 = not stored.
    pub deform_type: [i32; N_FX_PARAMS],
    /// Convolution IR file name (user data), if any.
    pub filename: Option<String>,
}

/// Parse a `<single-fx>` document element (`doPresetRescan` + `readFromXMLSnapshot`).
/// `ff_revision` is the streaming version assumed when the file does not say.
pub fn parse_fx_preset(root: &XmlElement, ff_revision: i32) -> Option<FxPreset> {
    if root.name != "single-fx" {
        return None;
    }
    let s = root.first("snapshot")?;
    let fx_type = s.int("type")?;
    let name = s.string("name")?;
    let mut fp = FxPreset {
        name,
        fx_type,
        streaming_version: root.int("streaming_version").unwrap_or(ff_revision),
        p: [0.0; N_FX_PARAMS],
        temposync: [false; N_FX_PARAMS],
        extend_range: [false; N_FX_PARAMS],
        deactivated: [false; N_FX_PARAMS],
        deform_type: [-1; N_FX_PARAMS],
        filename: s.string("filename"),
    };
    for i in 0..N_FX_PARAMS {
        if let Some(d) = s.double(&format!("p{i}")) {
            fp.p[i] = d as f32;
        }
        let flag = |suf: &str| {
            s.double(&format!("p{i}_{suf}"))
                .map(|d| d != 0.0)
                .unwrap_or(false)
        };
        fp.temposync[i] = flag("temposync");
        fp.extend_range[i] = flag("extend_range");
        fp.deactivated[i] = flag("deactivated");
        if let Some(d) = s.double(&format!("p{i}_deform_type")) {
            fp.deform_type[i] = d as i32;
        }
    }
    Some(fp)
}

/// The LFO parameter names a modulator preset uses (internal names without `lfoN_`).
pub const LFO_PRESET_PARAM_NAMES: [&str; 13] = [
    "shape",
    "rate",
    "phase",
    "magnitude",
    "deform",
    "trigmode",
    "unipolar",
    "delay",
    "attack",
    "hold",
    "decay",
    "sustain",
    "release",
];

/// `<lfo shape>` of a modulator preset document (`None` if it is not one).
pub fn modulator_preset_shape(root: &XmlElement) -> Option<i32> {
    if root.name != "lfo" {
        return None;
    }
    root.int("shape")
}

const LT_STEPSEQ: i32 = 7;
const LT_MSEG: i32 = 8;
const LT_FORMULA: i32 = 9;

/// Surge `ModulatorPreset::loadPresetFrom`: load a `.modpreset` `<lfo>` element into LFO
/// `lfo` of `scene`. Returns false (and changes nothing) if it has no usable shape; like
/// Surge, a missing `<params>` stops after the shape and label.
pub fn apply_modulator_preset(
    pd: &mut PatchData,
    ex: &mut PatchExtras,
    scene: usize,
    lfo: usize,
    root: &XmlElement,
) -> bool {
    let Some(shape) = modulator_preset_shape(root) else {
        return false;
    };
    if scene >= N_SCENES || lfo >= N_LFOS {
        return false;
    }
    let b = sid::lfo(lfo);
    set_i(&mut pd.scenes[scene][b + sid::LFO_SHAPE], shape);
    ex.lfo_bank_labels
        .retain(|&(s, l, i, _)| !(s == scene && l == lfo && i == 0));
    if let Some(n) = root.string("name") {
        if !n.is_empty() {
            ex.lfo_bank_labels.push((scene, lfo, 0, label_copy(&n)));
        }
    }
    let Some(params) = root.first("params") else {
        return true;
    };
    for (k, nm) in LFO_PRESET_PARAM_NAMES.iter().enumerate().skip(1) {
        let Some(vn) = params.first(nm) else { continue };
        let p = &mut pd.scenes[scene][b + k];
        if p.valtype == ValType::Float {
            if let Some(v) = vn.double("v") {
                set_f(p, v as f32);
            }
        } else if let Some(q) = vn.int("i") {
            set_i(p, q);
        }
        p.temposync = vn.int("temposync").map(|q| q != 0).unwrap_or(false);
        p.deform_type = vn.int("deform_type").unwrap_or(0);
        // set_extend_range has no side effects for the LFO ctrltypes
        p.extend_range = vn.int("extend_range").map(|q| q != 0).unwrap_or(false);
        if let Some(q) = vn.int("deactivated") {
            if can_deactivate(p.ctrltype) {
                p.deactivated = q != 0;
            }
        }
    }
    match shape {
        LT_MSEG => {
            if let Some(m) = root.first("mseg") {
                mseg_from_xml(
                    &mut pd.msegs[scene][lfo],
                    &mut ex.mseg_editor[scene][lfo],
                    m,
                );
            }
        }
        LT_STEPSEQ => {
            if let Some(m) = root.first("sequence") {
                step_seq_from_xml(&mut pd.stepseq[scene][lfo], m);
            }
        }
        LT_FORMULA => {
            if let Some(m) = root.first("formula") {
                formula_from_xml(&mut pd.formulae[scene][lfo], m);
            }
        }
        _ => {}
    }
    if let Some(xn) = root.first("indexNames") {
        for nn in xn.all("name") {
            if let (Some(na), Some(ni)) = (nn.string("name"), nn.int("index")) {
                if (0..16).contains(&ni) {
                    let ni = ni as usize;
                    ex.lfo_bank_labels
                        .retain(|&(s, l, i, _)| !(s == scene && l == lfo && i == ni));
                    ex.lfo_bank_labels.push((scene, lfo, ni, label_copy(&na)));
                }
            }
        }
    }
    true
}

// =============================================================================================
// update_controls(from_streaming = true)
// =============================================================================================

/// Surge `Parameter::sanitizeStreamedValue`.
pub fn sanitize_streamed_value(p: &mut Parameter) {
    if p.ctrltype == Ct::none {
        return;
    }
    match p.valtype {
        ValType::Int => {
            let v = p
                .val
                .i
                .clamp(p.val_min.i.min(p.val_max.i), p.val_max.i.max(p.val_min.i));
            set_i(p, v);
        }
        ValType::Bool => {
            // the streamed int lands in val.i, and any byte but 0 or 1 is not a bool
            let raw = (p.val.i as u32 & 0xff) as u8;
            if raw > 1 {
                set_i(p, (p.val.i & !0xff) | 1);
            }
        }
        ValType::Float => {
            if !p.val.f.is_finite() {
                set_f(p, p.val_default.f);
            }
        }
    }
}

/// The streaming part of Surge `SurgePatch::update_controls(false, nullptr, true)`, run by the
/// engine after loading: pre-sanitize osc / fx types, reset osc params to `ct_none`, run the
/// module statics `hook` (osc `init_ctrltypes` + `handle_streaming_mismatches` for all six
/// oscillators, fx `init_ctrltypes` + `handle_streaming_mismatches` for every non-off slot),
/// then sanitize every parameter.
pub fn update_controls_from_streaming(pd: &mut PatchData, hook: Option<ModuleStaticsHook>) {
    for sc in 0..N_SCENES {
        for o in 0..N_OSCS {
            sanitize_streamed_value(&mut pd.scenes[sc][sid::osc(o) + sid::OSC_TYPE]);
        }
    }
    for s in 0..N_FX_SLOTS {
        sanitize_streamed_value(&mut pd.globals[gid::fx(s)]);
    }
    for sc in 0..N_SCENES {
        for o in 0..N_OSCS {
            for i in 0..N_OSC_PARAMS {
                pd.scenes[sc][sid::osc(o) + sid::OSC_P0 + i].set_type(Ct::none);
            }
        }
    }
    if let Some(h) = hook {
        h(pd);
    }
    for p in pd.globals.iter_mut() {
        sanitize_streamed_value(p);
    }
    for sc in 0..N_SCENES {
        for p in pd.scenes[sc].iter_mut() {
            sanitize_streamed_value(p);
        }
    }
    pd.character = pd.character.clamp(0, 2);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn attr_classify_and_query() {
        assert_eq!(AttrVal::classify("12", false), AttrVal::Int(12));
        assert_eq!(AttrVal::classify("-0", false), AttrVal::Str("-0".into()));
        assert_eq!(AttrVal::classify("007", false), AttrVal::Str("007".into()));
        let d = AttrVal::classify("-0.47142899036407", false);
        assert_eq!(
            d,
            AttrVal::Dec {
                f: -0.47142899036407f64 as f32,
                i: 0
            }
        );
        assert_eq!(AttrVal::classify("3.9", false).query_int(), Some(3));
        assert_eq!(AttrVal::Str(" 1e3x".into()).query_double(), Some(1000.0));
        assert_eq!(AttrVal::Str("abc".into()).query_int(), None);
        assert_eq!(AttrVal::Str(" -12z".into()).query_int(), Some(-12));
        assert_eq!(AttrVal::Str("nan".into()).query_double(), None);
        assert_eq!(base64_decode("aGVsbG8="), "hello");
    }

    #[test]
    fn minimal_patch() {
        let xml = br#"<?xml version="1.0" encoding="UTF-8" standalone="yes" ?><patch revision="5"><meta name="T &amp; X" category="c" comment="" author="me"><tags><tag tag="a"/></tags></meta><parameters><volume type="2" value="-3.5"><modrouting source="7" depth="0.25" /></volume><a_filter1_type type="0" value="1"/><a_filter1_resonance type="2" value="0.5"/><a_pbrange_up type="2" value="12.0"/><b_pbrange_up type="0" value="5"/></parameters><stepsequences><sequence scene="0" i="1" s0="0.5" s3="2" loop_end="7" trigmask="-1"/></stepsequences><customcontroller><entry i="1" bipolar="1" v="0.25" label="A very long label indeed"/></customcontroller></patch>"#;
        let lp = load_xml(xml).unwrap();
        let pd = &lp.data;
        assert_eq!(pd.revision, 5);
        assert_eq!(pd.meta.name, "T & X");
        assert_eq!(lp.extras.tags, vec![String::from("a")]);
        assert_eq!(pd.globals[gid::VOLUME].val.f, -3.5);
        assert_eq!(
            pd.modroutings.len(),
            0,
            "volume routings dropped below rev 21"
        );
        // rev < 6 reso conversion then rev < 8 subtype standard
        assert!(
            (pd.scenes[0][sid::F1_RESONANCE].val.f - convert_v11_reso_to_v12_2p(0.5)).abs() < 1e-7
        );
        assert_eq!(pd.scenes[0][sid::F1_SUBTYPE].val.i, 0);
        // float-saved pitch bend range is converted
        assert_eq!(pd.scenes[0][sid::PBRANGE_UP].val.i, 12);
        assert_eq!(
            pd.scenes[1][sid::PBRANGE_UP].val.i,
            0,
            "B not streamed: (int)val.f of the union, as upstream"
        );
        assert_eq!(pd.stepseq[0][1].steps[0], 0.5);
        assert_eq!(pd.stepseq[0][1].steps[3], 1.0);
        assert_eq!(pd.stepseq[0][1].loop_end, 7);
        assert_eq!(pd.stepseq[0][1].trigmask, u64::MAX);
        assert_eq!(pd.custom_controllers[1].label.len(), 19);
        assert!(pd.custom_controllers[1].bipolar);
        assert_eq!(pd.character, 0);
        assert!(!pd.correctly_tuned_comb_filter);
        assert_eq!(pd.formulae[0][0].code, INIT_FORMULA);
    }
}
