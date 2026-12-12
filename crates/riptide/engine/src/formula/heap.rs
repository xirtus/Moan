// SPDX-License-Identifier: GPL-3.0-or-later
//! Values, tables and the garbage-collected object heap of the formula interpreter.
//! Everything a formula creates (strings, tables, closures, captured-variable cells) lives in
//! one arena per runtime and is referenced by index, so values are `Copy` and the runtime is
//! `Send`. A mark-and-sweep collection runs between top-level calls.
//! Part of the native replacement for Surge XT's Lua formula LFO (GPL-3.0-or-later,
//! (c) Surge Synth Team).
use alloc::boxed::Box;
use alloc::vec;
use alloc::vec::Vec;

pub type StrId = u32;
pub type TabId = u32;
pub type FnId = u32;
pub type CellId = u32;

#[derive(Clone, Copy, Debug)]
pub enum Value {
    Nil,
    Bool(bool),
    Num(f64),
    Str(StrId),
    Table(TabId),
    Func(FnId),
    Native(u16),
    /// Internal: a frame slot holding a captured local's cell. Never visible to scripts.
    Cell(CellId),
}

impl Value {
    #[inline]
    pub fn truthy(self) -> bool {
        !matches!(self, Value::Nil | Value::Bool(false))
    }
    #[inline]
    pub fn is_nil(self) -> bool {
        matches!(self, Value::Nil)
    }
    /// Lua raw equality.
    #[inline]
    pub fn raw_eq(self, o: Value) -> bool {
        match (self, o) {
            (Value::Nil, Value::Nil) => true,
            (Value::Bool(a), Value::Bool(b)) => a == b,
            (Value::Num(a), Value::Num(b)) => a == b,
            (Value::Str(a), Value::Str(b)) => a == b,
            (Value::Table(a), Value::Table(b)) => a == b,
            (Value::Func(a), Value::Func(b)) => a == b,
            (Value::Native(a), Value::Native(b)) => a == b,
            _ => false,
        }
    }
}

#[inline]
fn mix(x: u64) -> u64 {
    let x = x.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    x ^ (x >> 29)
}

#[inline]
fn key_hash(k: Value) -> u64 {
    match k {
        Value::Bool(b) => mix(b as u64 + 1),
        Value::Num(n) => mix(n.to_bits() ^ 0x5555),
        Value::Str(s) => mix(s as u64 ^ (1 << 40)),
        Value::Table(t) => mix(t as u64 ^ (2 << 40)),
        Value::Func(f) => mix(f as u64 ^ (3 << 40)),
        Value::Native(f) => mix(f as u64 ^ (4 << 40)),
        Value::Nil | Value::Cell(_) => 0,
    }
}

#[inline]
fn key_eq(a: Value, b: Value) -> bool {
    match (a, b) {
        (Value::Num(x), Value::Num(y)) => x.to_bits() == y.to_bits(),
        _ => a.raw_eq(b),
    }
}

/// Open-addressing hash part of a table. A key whose value is nil stays in place as a
/// tombstone so `next` can continue across deletions during traversal.
#[derive(Default, Debug)]
pub struct LMap {
    pub keys: Vec<Value>,
    pub vals: Vec<Value>,
    used: usize,
}

impl LMap {
    fn slot_of(&self, k: Value) -> Option<usize> {
        if self.keys.is_empty() {
            return None;
        }
        let mask = self.keys.len() - 1;
        let mut i = (key_hash(k) as usize) & mask;
        loop {
            let kk = self.keys[i];
            if kk.is_nil() {
                return None;
            }
            if key_eq(kk, k) {
                return Some(i);
            }
            i = (i + 1) & mask;
        }
    }

    #[inline]
    pub fn get(&self, k: Value) -> Value {
        match self.slot_of(k) {
            Some(i) => self.vals[i],
            None => Value::Nil,
        }
    }

    pub fn set(&mut self, k: Value, v: Value) {
        if let Some(i) = self.slot_of(k) {
            self.vals[i] = v;
            return;
        }
        if v.is_nil() {
            return;
        }
        if (self.used + 1) * 4 > self.keys.len() * 3 {
            self.rehash();
        }
        let mask = self.keys.len() - 1;
        let mut i = (key_hash(k) as usize) & mask;
        while !self.keys[i].is_nil() {
            i = (i + 1) & mask;
        }
        self.keys[i] = k;
        self.vals[i] = v;
        self.used += 1;
    }

    fn rehash(&mut self) {
        let live = self.vals.iter().filter(|v| !v.is_nil()).count();
        let mut cap = 4;
        while cap * 3 < (live + 1) * 4 * 2 {
            cap *= 2;
        }
        let old_k = core::mem::replace(&mut self.keys, vec![Value::Nil; cap]);
        let old_v = core::mem::replace(&mut self.vals, vec![Value::Nil; cap]);
        self.used = 0;
        let mask = cap - 1;
        for (k, v) in old_k.into_iter().zip(old_v) {
            if k.is_nil() || v.is_nil() {
                continue;
            }
            let mut i = (key_hash(k) as usize) & mask;
            while !self.keys[i].is_nil() {
                i = (i + 1) & mask;
            }
            self.keys[i] = k;
            self.vals[i] = v;
            self.used += 1;
        }
    }

    /// First live entry at or after slot `from`.
    pub fn next_from(&self, from: usize) -> Option<(usize, Value, Value)> {
        let mut i = from;
        while i < self.keys.len() {
            if !self.keys[i].is_nil() && !self.vals[i].is_nil() {
                return Some((i, self.keys[i], self.vals[i]));
            }
            i += 1;
        }
        None
    }
}

#[derive(Default, Debug)]
pub struct Table {
    /// Array part: keys 1..=arr.len(). The last element is never nil.
    pub arr: Vec<Value>,
    pub map: LMap,
    pub meta: Option<TabId>,
}

/// Integer key in array-index form, if `k` is a number with an integral value >= 1.
#[inline]
fn arr_index(k: Value) -> Option<usize> {
    if let Value::Num(n) = k {
        if n >= 1.0 && n <= 4.0e9 {
            let i = n as usize;
            if i as f64 == n {
                return Some(i);
            }
        }
    }
    None
}

impl Table {
    #[inline]
    pub fn get(&self, k: Value) -> Value {
        if let Some(i) = arr_index(k) {
            if i <= self.arr.len() {
                return self.arr[i - 1];
            }
        }
        match k {
            Value::Nil => Value::Nil,
            Value::Num(n) if n.is_nan() => Value::Nil,
            Value::Num(n) if n == 0.0 => self.map.get(Value::Num(0.0)),
            _ => self.map.get(k),
        }
    }

    #[inline]
    pub fn get_int(&self, i: i64) -> Value {
        if i >= 1 && (i as usize) <= self.arr.len() {
            self.arr[i as usize - 1]
        } else {
            self.map.get(Value::Num(i as f64))
        }
    }

    /// Raw set; the caller has rejected nil / NaN keys.
    pub fn set(&mut self, k: Value, v: Value) {
        if let Some(i) = arr_index(k) {
            let len = self.arr.len();
            if i <= len {
                self.arr[i - 1] = v;
                if i == len && v.is_nil() {
                    while matches!(self.arr.last(), Some(Value::Nil)) {
                        self.arr.pop();
                    }
                }
                return;
            }
            if i == len + 1 {
                if v.is_nil() {
                    self.map.set(k, v);
                    return;
                }
                // the key may have lived in the hash part
                self.map.set(k, Value::Nil);
                self.arr.push(v);
                // migrate following integer keys out of the hash part
                loop {
                    let nk = Value::Num((self.arr.len() + 1) as f64);
                    let nv = self.map.get(nk);
                    if nv.is_nil() {
                        break;
                    }
                    self.map.set(nk, Value::Nil);
                    self.arr.push(nv);
                }
                return;
            }
        }
        let k = match k {
            Value::Num(n) if n == 0.0 => Value::Num(0.0),
            k => k,
        };
        self.map.set(k, v);
    }

    /// Lua `#` (a border).
    pub fn len(&self) -> usize {
        if !self.arr.is_empty() {
            return self.arr.len();
        }
        // array part empty: probe the hash part like Lua's unbound search
        if self.map.get(Value::Num(1.0)).is_nil() {
            return 0;
        }
        let mut n = 1usize;
        while !self.map.get(Value::Num((n + 1) as f64)).is_nil() {
            n += 1;
        }
        n
    }
}

pub struct StrObj {
    pub s: Box<[u8]>,
    hash: u64,
}

pub struct Closure {
    pub chunk: u32,
    pub proto: u32,
    pub upvals: Vec<CellId>,
    pub env: TabId,
}

fn str_hash(s: &[u8]) -> u64 {
    // FNV-1a
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in s {
        h ^= b as u64;
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h
}

/// Hard cap on live heap objects; beyond it scripts get "not enough memory".
pub const MAX_OBJECTS: usize = 2_000_000;

pub struct Heap {
    pub strs: Vec<Option<StrObj>>,
    str_free: Vec<u32>,
    str_buckets: Vec<Vec<u32>>,
    str_count: usize,
    pub tabs: Vec<Option<Table>>,
    tab_free: Vec<u32>,
    pub fns: Vec<Option<Closure>>,
    fn_free: Vec<u32>,
    pub cells: Vec<Option<Value>>,
    cell_free: Vec<u32>,
    /// Objects allocated since the last collection.
    pub allocs: usize,
    /// Objects alive after the last collection.
    pub live: usize,
    pub oom: bool,
}

impl Heap {
    pub fn new() -> Self {
        Heap {
            strs: Vec::new(),
            str_free: Vec::new(),
            str_buckets: vec![Vec::new(); 256],
            str_count: 0,
            tabs: Vec::new(),
            tab_free: Vec::new(),
            fns: Vec::new(),
            fn_free: Vec::new(),
            cells: Vec::new(),
            cell_free: Vec::new(),
            allocs: 0,
            live: 0,
            oom: false,
        }
    }

    #[inline]
    fn count_alloc(&mut self) {
        self.allocs += 1;
        if self.allocs + self.live > MAX_OBJECTS {
            self.oom = true;
        }
    }

    pub fn intern(&mut self, s: &[u8]) -> StrId {
        let h = str_hash(s);
        let nb = self.str_buckets.len();
        let b = (h as usize) & (nb - 1);
        for &id in &self.str_buckets[b] {
            if let Some(o) = &self.strs[id as usize] {
                if o.hash == h && &*o.s == s {
                    return id;
                }
            }
        }
        self.count_alloc();
        let obj = StrObj {
            s: s.into(),
            hash: h,
        };
        let id = match self.str_free.pop() {
            Some(id) => {
                self.strs[id as usize] = Some(obj);
                id
            }
            None => {
                self.strs.push(Some(obj));
                (self.strs.len() - 1) as u32
            }
        };
        self.str_buckets[b].push(id);
        self.str_count += 1;
        if self.str_count > nb * 2 {
            self.grow_buckets();
        }
        id
    }

    fn grow_buckets(&mut self) {
        let nb = self.str_buckets.len() * 4;
        let mut buckets = vec![Vec::new(); nb];
        for (id, o) in self.strs.iter().enumerate() {
            if let Some(o) = o {
                buckets[(o.hash as usize) & (nb - 1)].push(id as u32);
            }
        }
        self.str_buckets = buckets;
    }

    #[inline]
    pub fn str(&self, id: StrId) -> &[u8] {
        match &self.strs[id as usize] {
            Some(o) => &o.s,
            None => b"",
        }
    }

    pub fn new_table(&mut self) -> TabId {
        self.count_alloc();
        match self.tab_free.pop() {
            Some(id) => {
                self.tabs[id as usize] = Some(Table::default());
                id
            }
            None => {
                self.tabs.push(Some(Table::default()));
                (self.tabs.len() - 1) as u32
            }
        }
    }

    #[inline]
    pub fn tab(&self, id: TabId) -> &Table {
        self.tabs[id as usize].as_ref().expect("live table")
    }

    #[inline]
    pub fn tab_mut(&mut self, id: TabId) -> &mut Table {
        self.tabs[id as usize].as_mut().expect("live table")
    }

    pub fn new_closure(&mut self, c: Closure) -> FnId {
        self.count_alloc();
        match self.fn_free.pop() {
            Some(id) => {
                self.fns[id as usize] = Some(c);
                id
            }
            None => {
                self.fns.push(Some(c));
                (self.fns.len() - 1) as u32
            }
        }
    }

    #[inline]
    pub fn closure(&self, id: FnId) -> &Closure {
        self.fns[id as usize].as_ref().expect("live closure")
    }

    pub fn new_cell(&mut self, v: Value) -> CellId {
        self.count_alloc();
        match self.cell_free.pop() {
            Some(id) => {
                self.cells[id as usize] = Some(v);
                id
            }
            None => {
                self.cells.push(Some(v));
                (self.cells.len() - 1) as u32
            }
        }
    }

    #[inline]
    pub fn cell(&self, id: CellId) -> Value {
        self.cells[id as usize].unwrap_or(Value::Nil)
    }

    #[inline]
    pub fn set_cell(&mut self, id: CellId, v: Value) {
        self.cells[id as usize] = Some(v);
    }

    /// Mark-and-sweep from `roots` (plus `pinned_strs`). Only call between top-level calls.
    pub fn collect(&mut self, roots: &[Value], pinned_strs: &[StrId]) {
        let mut sm = vec![false; self.strs.len()];
        let mut tm = vec![false; self.tabs.len()];
        let mut fm = vec![false; self.fns.len()];
        let mut cm = vec![false; self.cells.len()];
        for &s in pinned_strs {
            if let Some(m) = sm.get_mut(s as usize) {
                *m = true;
            }
        }
        let mut work: Vec<Value> = roots.to_vec();
        while let Some(v) = work.pop() {
            match v {
                Value::Str(s) => sm[s as usize] = true,
                Value::Table(t) => {
                    if tm[t as usize] {
                        continue;
                    }
                    tm[t as usize] = true;
                    let tab = self.tab(t);
                    for &x in &tab.arr {
                        if !matches!(
                            x,
                            Value::Nil | Value::Bool(_) | Value::Num(_) | Value::Native(_)
                        ) {
                            work.push(x);
                        }
                    }
                    for (k, x) in tab.map.keys.iter().zip(tab.map.vals.iter()) {
                        if k.is_nil() {
                            continue;
                        }
                        // tombstoned keys are kept alive too (they still occupy their slot)
                        work.push(*k);
                        work.push(*x);
                    }
                    if let Some(m) = tab.meta {
                        work.push(Value::Table(m));
                    }
                }
                Value::Func(f) => {
                    if fm[f as usize] {
                        continue;
                    }
                    fm[f as usize] = true;
                    let c = self.closure(f);
                    for &u in &c.upvals {
                        work.push(Value::Cell(u));
                    }
                    work.push(Value::Table(c.env));
                }
                Value::Cell(c) => {
                    if cm[c as usize] {
                        continue;
                    }
                    cm[c as usize] = true;
                    work.push(self.cell(c));
                }
                _ => {}
            }
        }
        let mut live = 0;
        for (i, m) in sm.iter().enumerate() {
            if *m {
                live += 1;
            } else if let Some(o) = self.strs[i].take() {
                let b = (o.hash as usize) & (self.str_buckets.len() - 1);
                self.str_buckets[b].retain(|&x| x != i as u32);
                self.str_free.push(i as u32);
                self.str_count -= 1;
            }
        }
        for (i, m) in tm.iter().enumerate() {
            if *m {
                live += 1;
            } else if self.tabs[i].take().is_some() {
                self.tab_free.push(i as u32);
            }
        }
        for (i, m) in fm.iter().enumerate() {
            if *m {
                live += 1;
            } else if self.fns[i].take().is_some() {
                self.fn_free.push(i as u32);
            }
        }
        for (i, m) in cm.iter().enumerate() {
            if *m {
                live += 1;
            } else if self.cells[i].take().is_some() {
                self.cell_free.push(i as u32);
            }
        }
        self.live = live;
        self.allocs = 0;
        self.oom = false;
    }
}
