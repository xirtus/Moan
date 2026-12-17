// SPDX-License-Identifier: GPL-3.0-or-later
//! Reader for Odin 2 `.odin` patches (JUCE binary `ValueTree`), panic-free on malformed input.
//!
//! A patch is a root node with `PARAM` children (`id`, `value`: the automatable parameters, in
//! their real units) and the property nodes `osc`, `fx`, `lfo`, `misc`, `mod` and `draw`.

use alloc::string::String;
use alloc::vec::Vec;

#[derive(Clone, Debug, PartialEq)]
pub enum Var {
    Num(f64),
    Str(String),
    Other,
}

impl Var {
    pub fn num(&self) -> Option<f64> {
        match self {
            Var::Num(n) => Some(*n),
            // Older Odin patches store many numbers as strings ("1.0"); JUCE's var converts them.
            Var::Str(t) => t.trim().parse::<f64>().ok(),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct OdinPatch {
    /// `PARAM` id/value pairs, in file order.
    pub params: Vec<(String, f32)>,
    /// Property nodes (`osc`, `fx`, `lfo`, `misc`, `mod`, `draw`), each with its properties.
    pub nodes: Vec<(String, Vec<(String, Var)>)>,
}

impl OdinPatch {
    pub fn node(&self, name: &str) -> Option<&[(String, Var)]> {
        self.nodes.iter().find(|n| n.0 == name).map(|n| n.1.as_slice())
    }
    pub fn prop(&self, node: &str, key: &str) -> Option<&Var> {
        self.node(node)?.iter().find(|p| p.0 == key).map(|p| &p.1)
    }
    pub fn param(&self, id: &str) -> Option<f32> {
        self.params.iter().find(|p| p.0 == id).map(|p| p.1)
    }
    pub fn name(&self) -> Option<&str> {
        match self.prop("misc", "patch_name")? {
            Var::Str(s) => Some(s.as_str()),
            _ => None,
        }
    }
}

struct Cursor<'a> {
    b: &'a [u8],
    i: usize,
}

impl<'a> Cursor<'a> {
    fn u8(&mut self) -> Option<u8> {
        let v = *self.b.get(self.i)?;
        self.i += 1;
        Some(v)
    }
    /// JUCE `readCompressedInt`.
    fn cint(&mut self) -> Option<i64> {
        let n = self.u8()?;
        let neg = n & 0x80 != 0;
        let n = (n & 0x7f) as usize;
        if n > 4 {
            return None;
        }
        let mut v: i64 = 0;
        for k in 0..n {
            v |= (self.u8()? as i64) << (8 * k);
        }
        Some(if neg { -v } else { v })
    }
    fn cstr(&mut self) -> Option<&'a str> {
        let start = self.i;
        let end = start + self.b.get(start..)?.iter().position(|&c| c == 0)?;
        self.i = end + 1;
        core::str::from_utf8(&self.b[start..end]).ok()
    }
    fn bytes(&mut self, n: usize) -> Option<&'a [u8]> {
        let s = self.b.get(self.i..self.i.checked_add(n)?)?;
        self.i += n;
        Some(s)
    }
}

fn read_var(c: &mut Cursor) -> Option<Var> {
    let size = c.cint()?;
    if size < 0 {
        return None;
    }
    let d = c.bytes(size as usize)?;
    let (&t, rest) = d.split_first()?;
    Some(match t {
        1 => Var::Num(i32::from_le_bytes(rest.get(..4)?.try_into().ok()?) as f64),
        2 => Var::Num(1.0),
        3 => Var::Num(0.0),
        4 => Var::Num(f64::from_le_bytes(rest.get(..8)?.try_into().ok()?)),
        5 => {
            let s = rest.split(|&b| b == 0).next().unwrap_or(&[]);
            Var::Str(String::from(core::str::from_utf8(s).ok()?))
        }
        6 => Var::Num(i64::from_le_bytes(rest.get(..8)?.try_into().ok()?) as f64),
        _ => Var::Other,
    })
}

fn read_node(c: &mut Cursor, out: &mut OdinPatch, depth: usize) -> Option<()> {
    if depth > 8 {
        return None;
    }
    let name = c.cstr()?;
    let n = c.cint()?;
    if !(0..=100_000).contains(&n) {
        return None;
    }
    let mut props = Vec::with_capacity(n as usize);
    for _ in 0..n {
        let k = c.cstr()?;
        props.push((String::from(k), read_var(c)?));
    }
    if name == "PARAM" {
        let id = props.iter().find(|p| p.0 == "id").and_then(|p| match &p.1 {
            Var::Str(s) => Some(s.clone()),
            _ => None,
        });
        let val = props.iter().find(|p| p.0 == "value").and_then(|p| p.1.num());
        if let (Some(id), Some(v)) = (id, val) {
            out.params.push((id, v as f32));
        }
    } else if depth > 0 {
        out.nodes.push((String::from(name), props));
    }
    let children = c.cint()?;
    if !(0..=100_000).contains(&children) {
        return None;
    }
    for _ in 0..children {
        read_node(c, out, depth + 1)?;
    }
    Some(())
}

/// Parse a `.odin` file.
pub fn parse(bytes: &[u8]) -> Option<OdinPatch> {
    let mut c = Cursor { b: bytes, i: 0 };
    let mut out = OdinPatch::default();
    read_node(&mut c, &mut out, 0)?;
    Some(out)
}

#[cfg(feature = "symp")]
impl OdinPatch {
    /// Encode the flat Odin ValueTree stored in a portable .odin patch.
    pub(crate) fn to_bytes(&self) -> Vec<u8> {
        fn count(out: &mut Vec<u8>, value: usize) {
            let bytes = (value as u32).to_le_bytes();
            let len = bytes.iter().rposition(|byte| *byte != 0).map_or(0, |i| i + 1);
            out.push(len as u8);
            out.extend_from_slice(&bytes[..len]);
        }
        fn text(out: &mut Vec<u8>, value: &str) {
            out.extend(value.bytes().filter(|byte| *byte != 0));
            out.push(0);
        }
        fn number(out: &mut Vec<u8>, value: f64) {
            count(out, 9);
            out.push(4); // JUCE var double
            out.extend_from_slice(&value.to_le_bytes());
        }
        fn string(out: &mut Vec<u8>, value: &str) {
            count(out, 2 + value.bytes().filter(|byte| *byte != 0).count());
            out.push(5); // JUCE var string
            text(out, value);
        }
        let mut bytes = Vec::new();
        text(&mut bytes, "Odin");
        count(&mut bytes, 0);
        count(&mut bytes, self.params.len() + self.nodes.len());
        for (id, value) in &self.params {
            text(&mut bytes, "PARAM");
            count(&mut bytes, 2);
            text(&mut bytes, "id");
            string(&mut bytes, id);
            text(&mut bytes, "value");
            number(&mut bytes, f64::from(*value));
            count(&mut bytes, 0);
        }
        for (node, properties) in &self.nodes {
            text(&mut bytes, node);
            count(&mut bytes, properties.iter().filter(|(_, v)| *v != Var::Other).count());
            for (key, value) in properties {
                match value {
                    Var::Num(n) => {
                        text(&mut bytes, key);
                        number(&mut bytes, *n);
                    }
                    Var::Str(s) => {
                        text(&mut bytes, key);
                        string(&mut bytes, s);
                    }
                    Var::Other => {}
                }
            }
            count(&mut bytes, 0);
        }
        bytes
    }
}
