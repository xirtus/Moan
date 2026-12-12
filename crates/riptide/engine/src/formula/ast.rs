// SPDX-License-Identifier: GPL-3.0-or-later
//! Resolved syntax tree for formula programs. Locals are resolved to frame slots and upvalues
//! to closure cells at parse time, so evaluation never looks names up by string except for
//! globals (which, as in Lua, live in the function environment table).
//! Part of the native replacement for Surge XT's Lua formula LFO (GPL-3.0-or-later,
//! (c) Surge Synth Team).
use alloc::boxed::Box;
use alloc::vec::Vec;

/// Index into the chunk's string constant table.
pub type K = u32;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum BinOp {
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    Pow,
    Concat,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum UnOp {
    Neg,
    Not,
    Len,
}

#[derive(Debug)]
pub enum Expr {
    Nil,
    True,
    False,
    Num(f64),
    Str(K),
    Vararg,
    Local(u16),
    Upval(u16),
    Global(K),
    Index(Box<Expr>, Box<Expr>),
    /// `a.name` (constant string key).
    Field(Box<Expr>, K),
    Call(Box<Expr>, Vec<Expr>),
    /// `obj:name(args)`
    Method(Box<Expr>, K, Vec<Expr>),
    Function(u32),
    Bin(BinOp, Box<Expr>, Box<Expr>),
    And(Box<Expr>, Box<Expr>),
    Or(Box<Expr>, Box<Expr>),
    Un(UnOp, Box<Expr>),
    Table(Vec<TItem>),
    /// Parenthesised expression: truncates multiple results to one.
    Paren(Box<Expr>),
}

impl Expr {
    pub fn is_multi(&self) -> bool {
        matches!(self, Expr::Call(..) | Expr::Method(..) | Expr::Vararg)
    }
}

#[derive(Debug)]
pub enum TItem {
    Pos(Expr),
    Named(K, Expr),
    Keyed(Expr, Expr),
}

#[derive(Debug)]
pub struct Stmt {
    pub line: u32,
    pub kind: StmtKind,
}

pub type Block = Vec<Stmt>;

#[derive(Debug)]
pub enum StmtKind {
    Local {
        slots: Vec<u16>,
        exprs: Vec<Expr>,
    },
    LocalFunction {
        slot: u16,
        proto: u32,
    },
    Assign {
        targets: Vec<Expr>,
        exprs: Vec<Expr>,
    },
    Call(Expr),
    Do(Block),
    While(Expr, Block),
    Repeat(Block, Expr),
    If(Vec<(Expr, Block)>, Option<Block>),
    NumFor {
        slot: u16,
        start: Expr,
        limit: Expr,
        step: Option<Expr>,
        body: Block,
    },
    GenFor {
        slots: Vec<u16>,
        exprs: Vec<Expr>,
        body: Block,
    },
    Return(Vec<Expr>),
    Break,
}

#[derive(Clone, Copy, Debug)]
pub enum UpvalDesc {
    /// Captures the enclosing function's local slot (which holds a cell).
    ParentLocal(u16),
    /// Re-captures one of the enclosing function's upvalues.
    ParentUpval(u16),
}

#[derive(Debug)]
pub struct Proto {
    pub nparams: u16,
    pub is_vararg: bool,
    pub nslots: u16,
    /// Per slot: captured by an inner closure (so the slot holds a cell).
    pub captured: Vec<bool>,
    /// Per slot: name (string constant) for error messages.
    pub local_names: Vec<K>,
    pub upvals: Vec<UpvalDesc>,
    pub upval_names: Vec<K>,
    pub body: Block,
}

/// A parsed chunk. Proto 0 is the main chunk.
#[derive(Debug)]
pub struct ChunkAst {
    pub protos: Vec<Proto>,
    pub strings: Vec<Vec<u8>>,
    pub name: &'static str,
}
