// SPDX-License-Identifier: GPL-3.0-or-later
//! Recursive-descent parser for the Lua 5.1 subset formula modulators use (operator priorities
//! follow `lparser.c`). Produces a [`ChunkAst`] with locals and upvalues already resolved.
//! Part of the native replacement for Surge XT's Lua formula LFO (GPL-3.0-or-later,
//! (c) Surge Synth Team).
use super::ast::*;
use super::lexer::{Lexer, Tok};
use alloc::boxed::Box;
use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

const MAX_DEPTH: u32 = 160;

struct FuncState {
    nparams: u16,
    is_vararg: bool,
    captured: Vec<bool>,
    local_names: Vec<K>,
    active: Vec<(String, u16)>,
    upvals: Vec<UpvalDesc>,
    upval_strs: Vec<String>,
    upval_names: Vec<K>,
    loop_depth: u32,
}

impl FuncState {
    fn new() -> Self {
        FuncState {
            nparams: 0,
            is_vararg: false,
            captured: Vec::new(),
            local_names: Vec::new(),
            active: Vec::new(),
            upvals: Vec::new(),
            upval_strs: Vec::new(),
            upval_names: Vec::new(),
            loop_depth: 0,
        }
    }
}

enum Res {
    Local(u16),
    Upval(u16),
}

pub struct Parser<'a> {
    lex: Lexer<'a>,
    tok: Tok,
    line: u32,
    ahead: Option<(Tok, u32)>,
    funcs: Vec<FuncState>,
    protos: Vec<Option<Proto>>,
    strings: Vec<Vec<u8>>,
    strmap: BTreeMap<Vec<u8>, K>,
    depth: u32,
}

fn tok_text(t: &Tok) -> String {
    match t {
        Tok::Name(n) => n.clone(),
        Tok::Str(s) => String::from_utf8_lossy(s).into_owned(),
        Tok::Num(n) => format!("{}", n),
        Tok::Eof => String::from("<eof>"),
        other => String::from(match other {
            Tok::And => "and",
            Tok::Break => "break",
            Tok::Do => "do",
            Tok::Else => "else",
            Tok::Elseif => "elseif",
            Tok::End => "end",
            Tok::False => "false",
            Tok::For => "for",
            Tok::Function => "function",
            Tok::Goto => "goto",
            Tok::If => "if",
            Tok::In => "in",
            Tok::Local => "local",
            Tok::Nil => "nil",
            Tok::Not => "not",
            Tok::Or => "or",
            Tok::Repeat => "repeat",
            Tok::Return => "return",
            Tok::Then => "then",
            Tok::True => "true",
            Tok::Until => "until",
            Tok::While => "while",
            Tok::Plus => "+",
            Tok::Minus => "-",
            Tok::Star => "*",
            Tok::Slash => "/",
            Tok::Percent => "%",
            Tok::Caret => "^",
            Tok::Hash => "#",
            Tok::Eq => "==",
            Tok::Ne => "~=",
            Tok::Le => "<=",
            Tok::Ge => ">=",
            Tok::Lt => "<",
            Tok::Gt => ">",
            Tok::Assign => "=",
            Tok::LParen => "(",
            Tok::RParen => ")",
            Tok::LBrace => "{",
            Tok::RBrace => "}",
            Tok::LBracket => "[",
            Tok::RBracket => "]",
            Tok::DColon => "::",
            Tok::Semi => ";",
            Tok::Colon => ":",
            Tok::Comma => ",",
            Tok::Dot => ".",
            Tok::Concat => "..",
            Tok::Dots => "...",
            _ => "?",
        }),
    }
}

/// Parse `src` into a chunk. `name` is used for error positions (`[string "name"]:line:`).
pub fn parse(src: &str, name: &'static str) -> Result<ChunkAst, String> {
    let mut p = Parser {
        lex: Lexer::new(src),
        tok: Tok::Eof,
        line: 1,
        ahead: None,
        funcs: Vec::new(),
        protos: vec![None],
        strings: Vec::new(),
        strmap: BTreeMap::new(),
        depth: 0,
    };
    p.advance().map_err(|e| rename(e, name))?;
    let r = p.main_chunk();
    match r {
        Ok(main) => {
            p.protos[0] = Some(main);
            let protos = p
                .protos
                .into_iter()
                .map(|x| x.expect("all protos finished"))
                .collect();
            Ok(ChunkAst {
                protos,
                strings: p.strings,
                name,
            })
        }
        Err(e) => Err(rename(e, name)),
    }
}

fn rename(e: String, name: &str) -> String {
    if name == "lua-script" {
        e
    } else {
        e.replacen("\"lua-script\"", &format!("\"{}\"", name), 1)
    }
}

impl<'a> Parser<'a> {
    fn advance(&mut self) -> Result<(), String> {
        if let Some((t, l)) = self.ahead.take() {
            self.tok = t;
            self.line = l;
        } else {
            self.tok = self.lex.next_token()?;
            self.line = self.lex.line;
        }
        Ok(())
    }

    fn peek_ahead(&mut self) -> Result<&Tok, String> {
        if self.ahead.is_none() {
            let t = self.lex.next_token()?;
            self.ahead = Some((t, self.lex.line));
        }
        Ok(&self.ahead.as_ref().expect("lookahead").0)
    }

    fn err<T>(&self, msg: &str) -> Result<T, String> {
        Err(format!(
            "[string \"lua-script\"]:{}: {} near '{}'",
            self.line,
            msg,
            tok_text(&self.tok)
        ))
    }

    fn check(&self, t: &Tok) -> bool {
        core::mem::discriminant(&self.tok) == core::mem::discriminant(t)
    }

    fn expect(&mut self, t: Tok, what: &str) -> Result<(), String> {
        if self.check(&t) {
            self.advance()
        } else {
            self.err(&format!("'{}' expected", what))
        }
    }

    fn expect_match(&mut self, t: Tok, what: &str, open: &str, line: u32) -> Result<(), String> {
        if self.check(&t) {
            self.advance()
        } else if line == self.line {
            self.err(&format!("'{}' expected", what))
        } else {
            self.err(&format!(
                "'{}' expected (to close '{}' at line {})",
                what, open, line
            ))
        }
    }

    fn name(&mut self) -> Result<String, String> {
        if let Tok::Name(n) = &self.tok {
            let n = n.clone();
            self.advance()?;
            Ok(n)
        } else {
            self.err("<name> expected")
        }
    }

    fn k(&mut self, s: &[u8]) -> K {
        if let Some(&k) = self.strmap.get(s) {
            return k;
        }
        let k = self.strings.len() as K;
        self.strings.push(s.to_vec());
        self.strmap.insert(s.to_vec(), k);
        k
    }

    fn enter(&mut self) -> Result<(), String> {
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            return self.err("chunk has too many syntax levels");
        }
        Ok(())
    }

    fn leave(&mut self) {
        self.depth -= 1;
    }

    fn fs(&mut self) -> &mut FuncState {
        self.funcs.last_mut().expect("function state")
    }

    fn declare_local(&mut self, name: &str) -> Result<u16, String> {
        let k = self.k(name.as_bytes());
        let fs = self.funcs.last_mut().expect("function state");
        if fs.captured.len() >= 60000 {
            return Err(format!(
                "[string \"lua-script\"]:{}: too many local variables",
                self.line
            ));
        }
        let slot = fs.captured.len() as u16;
        fs.captured.push(false);
        fs.local_names.push(k);
        Ok(slot)
    }

    fn activate(&mut self, name: String, slot: u16) {
        self.fs().active.push((name, slot));
    }

    fn resolve_in(&mut self, level: usize, name: &str) -> Option<Res> {
        {
            let fs = &self.funcs[level];
            if let Some((_, s)) = fs.active.iter().rev().find(|(n, _)| n == name) {
                return Some(Res::Local(*s));
            }
            if let Some(i) = fs.upval_strs.iter().position(|n| n == name) {
                return Some(Res::Upval(i as u16));
            }
        }
        if level == 0 {
            return None;
        }
        let desc = match self.resolve_in(level - 1, name)? {
            Res::Local(s) => {
                self.funcs[level - 1].captured[s as usize] = true;
                UpvalDesc::ParentLocal(s)
            }
            Res::Upval(i) => UpvalDesc::ParentUpval(i),
        };
        let k = self.k(name.as_bytes());
        let fs = &mut self.funcs[level];
        fs.upvals.push(desc);
        fs.upval_strs.push(String::from(name));
        fs.upval_names.push(k);
        Some(Res::Upval((fs.upvals.len() - 1) as u16))
    }

    fn resolve_name(&mut self, name: &str) -> Expr {
        let level = self.funcs.len() - 1;
        match self.resolve_in(level, name) {
            Some(Res::Local(s)) => Expr::Local(s),
            Some(Res::Upval(i)) => Expr::Upval(i),
            None => Expr::Global(self.k(name.as_bytes())),
        }
    }

    fn finish_func(&mut self, body: Block) -> Proto {
        let fs = self.funcs.pop().expect("function state");
        Proto {
            nparams: fs.nparams,
            is_vararg: fs.is_vararg,
            nslots: fs.captured.len() as u16,
            captured: fs.captured,
            local_names: fs.local_names,
            upvals: fs.upvals,
            upval_names: fs.upval_names,
            body,
        }
    }

    fn main_chunk(&mut self) -> Result<Proto, String> {
        let mut fs = FuncState::new();
        fs.is_vararg = true;
        self.funcs.push(fs);
        let body = self.block()?;
        if !self.check(&Tok::Eof) {
            return self.err("'<eof>' expected");
        }
        Ok(self.finish_func(body))
    }

    fn block_follow(&self) -> bool {
        matches!(
            self.tok,
            Tok::Eof | Tok::End | Tok::Else | Tok::Elseif | Tok::Until
        )
    }

    /// Parses statements until a block terminator, inside a new scope.
    fn block(&mut self) -> Result<Block, String> {
        let mark = self.fs().active.len();
        let b = self.block_noscope();
        self.fs().active.truncate(mark);
        b
    }

    fn block_noscope(&mut self) -> Result<Block, String> {
        self.enter()?;
        let mut out = Vec::new();
        while !self.block_follow() {
            if self.check(&Tok::Return) {
                let line = self.line;
                self.advance()?;
                let exprs = if self.block_follow() || self.check(&Tok::Semi) {
                    Vec::new()
                } else {
                    self.explist()?
                };
                if self.check(&Tok::Semi) {
                    self.advance()?;
                }
                if !self.block_follow() {
                    return self.err("'<eof>' expected");
                }
                out.push(Stmt {
                    line,
                    kind: StmtKind::Return(exprs),
                });
                break;
            }
            if let Some(s) = self.statement()? {
                out.push(s);
            }
        }
        self.leave();
        Ok(out)
    }

    fn statement(&mut self) -> Result<Option<Stmt>, String> {
        let line = self.line;
        let kind = match self.tok.clone() {
            Tok::Semi => {
                self.advance()?;
                return Ok(None);
            }
            Tok::If => self.if_stat(line)?,
            Tok::While => {
                self.advance()?;
                let cond = self.expr()?;
                self.expect(Tok::Do, "do")?;
                self.fs().loop_depth += 1;
                let body = self.block()?;
                self.fs().loop_depth -= 1;
                self.expect_match(Tok::End, "end", "while", line)?;
                StmtKind::While(cond, body)
            }
            Tok::Do => {
                self.advance()?;
                let body = self.block()?;
                self.expect_match(Tok::End, "end", "do", line)?;
                StmtKind::Do(body)
            }
            Tok::For => self.for_stat(line)?,
            Tok::Repeat => {
                self.advance()?;
                self.fs().loop_depth += 1;
                let mark = self.fs().active.len();
                let body = self.block_noscope()?;
                self.expect_match(Tok::Until, "until", "repeat", line)?;
                let cond = self.expr()?;
                self.fs().active.truncate(mark);
                self.fs().loop_depth -= 1;
                StmtKind::Repeat(body, cond)
            }
            Tok::Function => {
                self.advance()?;
                let n = self.name()?;
                let mut target = self.resolve_name(&n);
                let mut is_method = false;
                loop {
                    if self.check(&Tok::Dot) {
                        self.advance()?;
                        let f = self.name()?;
                        target = Expr::Field(Box::new(target), self.k(f.as_bytes()));
                    } else if self.check(&Tok::Colon) {
                        self.advance()?;
                        let f = self.name()?;
                        target = Expr::Field(Box::new(target), self.k(f.as_bytes()));
                        is_method = true;
                        break;
                    } else {
                        break;
                    }
                }
                let proto = self.func_body(is_method, line)?;
                StmtKind::Assign {
                    targets: vec![target],
                    exprs: vec![Expr::Function(proto)],
                }
            }
            Tok::Local => {
                self.advance()?;
                if self.check(&Tok::Function) {
                    self.advance()?;
                    let n = self.name()?;
                    let slot = self.declare_local(&n)?;
                    self.activate(n, slot);
                    let proto = self.func_body(false, line)?;
                    StmtKind::LocalFunction { slot, proto }
                } else {
                    let mut names = vec![self.name()?];
                    while self.check(&Tok::Comma) {
                        self.advance()?;
                        names.push(self.name()?);
                    }
                    let exprs = if self.check(&Tok::Assign) {
                        self.advance()?;
                        self.explist()?
                    } else {
                        Vec::new()
                    };
                    let mut slots = Vec::with_capacity(names.len());
                    for n in &names {
                        slots.push(self.declare_local(n)?);
                    }
                    for (n, s) in names.into_iter().zip(slots.iter()) {
                        self.activate(n, *s);
                    }
                    StmtKind::Local { slots, exprs }
                }
            }
            Tok::Break => {
                self.advance()?;
                if self.fs().loop_depth == 0 {
                    return Err(format!(
                        "[string \"lua-script\"]:{}: no loop to break",
                        line
                    ));
                }
                StmtKind::Break
            }
            Tok::Goto | Tok::DColon => return self.err("goto and labels are not supported"),
            _ => self.expr_stat()?,
        };
        Ok(Some(Stmt { line, kind }))
    }

    fn if_stat(&mut self, line: u32) -> Result<StmtKind, String> {
        self.advance()?;
        let mut arms = Vec::new();
        let cond = self.expr()?;
        self.expect(Tok::Then, "then")?;
        let b = self.block()?;
        arms.push((cond, b));
        let mut els = None;
        loop {
            if self.check(&Tok::Elseif) {
                self.advance()?;
                let c = self.expr()?;
                self.expect(Tok::Then, "then")?;
                let b = self.block()?;
                arms.push((c, b));
            } else if self.check(&Tok::Else) {
                self.advance()?;
                els = Some(self.block()?);
                self.expect_match(Tok::End, "end", "if", line)?;
                break;
            } else {
                self.expect_match(Tok::End, "end", "if", line)?;
                break;
            }
        }
        Ok(StmtKind::If(arms, els))
    }

    fn for_stat(&mut self, line: u32) -> Result<StmtKind, String> {
        self.advance()?;
        let n1 = self.name()?;
        if self.check(&Tok::Assign) {
            self.advance()?;
            let start = self.expr()?;
            self.expect(Tok::Comma, ",")?;
            let limit = self.expr()?;
            let step = if self.check(&Tok::Comma) {
                self.advance()?;
                Some(self.expr()?)
            } else {
                None
            };
            self.expect(Tok::Do, "do")?;
            let mark = self.fs().active.len();
            let slot = self.declare_local(&n1)?;
            self.activate(n1, slot);
            self.fs().loop_depth += 1;
            let body = self.block()?;
            self.fs().loop_depth -= 1;
            self.fs().active.truncate(mark);
            self.expect_match(Tok::End, "end", "for", line)?;
            Ok(StmtKind::NumFor {
                slot,
                start,
                limit,
                step,
                body,
            })
        } else if self.check(&Tok::Comma) || self.check(&Tok::In) {
            let mut names = vec![n1];
            while self.check(&Tok::Comma) {
                self.advance()?;
                names.push(self.name()?);
            }
            self.expect(Tok::In, "in")?;
            let exprs = self.explist()?;
            self.expect(Tok::Do, "do")?;
            let mark = self.fs().active.len();
            let mut slots = Vec::new();
            for n in names {
                let s = self.declare_local(&n)?;
                self.activate(n, s);
                slots.push(s);
            }
            self.fs().loop_depth += 1;
            let body = self.block()?;
            self.fs().loop_depth -= 1;
            self.fs().active.truncate(mark);
            self.expect_match(Tok::End, "end", "for", line)?;
            Ok(StmtKind::GenFor { slots, exprs, body })
        } else {
            self.err("'=' or 'in' expected")
        }
    }

    fn func_body(&mut self, is_method: bool, line: u32) -> Result<u32, String> {
        self.enter()?;
        self.funcs.push(FuncState::new());
        if is_method {
            let s = self.declare_local("self")?;
            self.activate(String::from("self"), s);
            self.fs().nparams += 1;
        }
        self.expect(Tok::LParen, "(")?;
        if !self.check(&Tok::RParen) {
            loop {
                if self.check(&Tok::Dots) {
                    self.advance()?;
                    self.fs().is_vararg = true;
                    break;
                }
                let n = self.name()?;
                let s = self.declare_local(&n)?;
                self.activate(n, s);
                self.fs().nparams += 1;
                if self.check(&Tok::Comma) {
                    self.advance()?;
                } else {
                    break;
                }
            }
        }
        self.expect(Tok::RParen, ")")?;
        let body = self.block()?;
        self.expect_match(Tok::End, "end", "function", line)?;
        let proto = self.finish_func(body);
        let idx = self.protos.len() as u32;
        self.protos.push(Some(proto));
        self.leave();
        Ok(idx)
    }

    fn expr_stat(&mut self) -> Result<StmtKind, String> {
        let e = self.suffixed_expr()?;
        if self.check(&Tok::Assign) || self.check(&Tok::Comma) {
            let mut targets = vec![e];
            while self.check(&Tok::Comma) {
                self.advance()?;
                targets.push(self.suffixed_expr()?);
            }
            self.expect(Tok::Assign, "=")?;
            let exprs = self.explist()?;
            for t in &targets {
                if !matches!(
                    t,
                    Expr::Local(_)
                        | Expr::Upval(_)
                        | Expr::Global(_)
                        | Expr::Index(..)
                        | Expr::Field(..)
                ) {
                    return self.err("syntax error");
                }
            }
            Ok(StmtKind::Assign { targets, exprs })
        } else {
            if !matches!(e, Expr::Call(..) | Expr::Method(..)) {
                return self.err("syntax error");
            }
            Ok(StmtKind::Call(e))
        }
    }

    fn explist(&mut self) -> Result<Vec<Expr>, String> {
        let mut v = vec![self.expr()?];
        while self.check(&Tok::Comma) {
            self.advance()?;
            v.push(self.expr()?);
        }
        Ok(v)
    }

    fn primary_expr(&mut self) -> Result<Expr, String> {
        match self.tok.clone() {
            Tok::Name(n) => {
                self.advance()?;
                Ok(self.resolve_name(&n))
            }
            Tok::LParen => {
                let line = self.line;
                self.advance()?;
                let e = self.expr()?;
                self.expect_match(Tok::RParen, ")", "(", line)?;
                Ok(Expr::Paren(Box::new(e)))
            }
            _ => self.err("unexpected symbol"),
        }
    }

    fn suffixed_expr(&mut self) -> Result<Expr, String> {
        self.enter()?;
        let mut e = self.primary_expr()?;
        loop {
            match self.tok.clone() {
                Tok::Dot => {
                    self.advance()?;
                    let n = self.name()?;
                    e = Expr::Field(Box::new(e), self.k(n.as_bytes()));
                }
                Tok::LBracket => {
                    self.advance()?;
                    let k = self.expr()?;
                    self.expect(Tok::RBracket, "]")?;
                    e = match k {
                        Expr::Str(s) => Expr::Field(Box::new(e), s),
                        k => Expr::Index(Box::new(e), Box::new(k)),
                    };
                }
                Tok::Colon => {
                    self.advance()?;
                    let n = self.name()?;
                    let k = self.k(n.as_bytes());
                    let args = self.call_args()?;
                    e = Expr::Method(Box::new(e), k, args);
                }
                Tok::LParen | Tok::Str(_) | Tok::LBrace => {
                    let args = self.call_args()?;
                    e = Expr::Call(Box::new(e), args);
                }
                _ => break,
            }
        }
        self.leave();
        Ok(e)
    }

    fn call_args(&mut self) -> Result<Vec<Expr>, String> {
        match self.tok.clone() {
            Tok::Str(s) => {
                self.advance()?;
                Ok(vec![Expr::Str(self.k(&s))])
            }
            Tok::LBrace => Ok(vec![self.table_cons()?]),
            Tok::LParen => {
                let line = self.line;
                self.advance()?;
                let args = if self.check(&Tok::RParen) {
                    Vec::new()
                } else {
                    self.explist()?
                };
                self.expect_match(Tok::RParen, ")", "(", line)?;
                Ok(args)
            }
            _ => self.err("function arguments expected"),
        }
    }

    fn table_cons(&mut self) -> Result<Expr, String> {
        let line = self.line;
        self.expect(Tok::LBrace, "{")?;
        let mut items = Vec::new();
        while !self.check(&Tok::RBrace) {
            match self.tok.clone() {
                Tok::Name(n) => {
                    if matches!(self.peek_ahead()?, Tok::Assign) {
                        self.advance()?;
                        self.advance()?;
                        let v = self.expr()?;
                        items.push(TItem::Named(self.k(n.as_bytes()), v));
                    } else {
                        items.push(TItem::Pos(self.expr()?));
                    }
                }
                Tok::LBracket => {
                    self.advance()?;
                    let k = self.expr()?;
                    self.expect(Tok::RBracket, "]")?;
                    self.expect(Tok::Assign, "=")?;
                    let v = self.expr()?;
                    items.push(match k {
                        Expr::Str(s) => TItem::Named(s, v),
                        k => TItem::Keyed(k, v),
                    });
                }
                _ => items.push(TItem::Pos(self.expr()?)),
            }
            if self.check(&Tok::Comma) || self.check(&Tok::Semi) {
                self.advance()?;
            } else {
                break;
            }
        }
        self.expect_match(Tok::RBrace, "}", "{", line)?;
        Ok(Expr::Table(items))
    }

    fn simple_expr(&mut self) -> Result<Expr, String> {
        let e = match self.tok.clone() {
            Tok::Num(n) => Expr::Num(n),
            Tok::Str(s) => Expr::Str(self.k(&s)),
            Tok::Nil => Expr::Nil,
            Tok::True => Expr::True,
            Tok::False => Expr::False,
            Tok::Dots => {
                if !self.fs().is_vararg {
                    return self.err("cannot use '...' outside a vararg function");
                }
                Expr::Vararg
            }
            Tok::LBrace => return self.table_cons(),
            Tok::Function => {
                let line = self.line;
                self.advance()?;
                return Ok(Expr::Function(self.func_body(false, line)?));
            }
            _ => return self.suffixed_expr(),
        };
        self.advance()?;
        Ok(e)
    }

    pub fn expr(&mut self) -> Result<Expr, String> {
        self.subexpr(0)
    }

    fn binop(&self) -> Option<(BinOpK, u8, u8)> {
        // (op, left priority, right priority) as in lparser.c
        Some(match self.tok {
            Tok::Plus => (BinOpK::B(BinOp::Add), 6, 6),
            Tok::Minus => (BinOpK::B(BinOp::Sub), 6, 6),
            Tok::Star => (BinOpK::B(BinOp::Mul), 7, 7),
            Tok::Slash => (BinOpK::B(BinOp::Div), 7, 7),
            Tok::Percent => (BinOpK::B(BinOp::Mod), 7, 7),
            Tok::Caret => (BinOpK::B(BinOp::Pow), 10, 9),
            Tok::Concat => (BinOpK::B(BinOp::Concat), 5, 4),
            Tok::Eq => (BinOpK::B(BinOp::Eq), 3, 3),
            Tok::Ne => (BinOpK::B(BinOp::Ne), 3, 3),
            Tok::Lt => (BinOpK::B(BinOp::Lt), 3, 3),
            Tok::Le => (BinOpK::B(BinOp::Le), 3, 3),
            Tok::Gt => (BinOpK::B(BinOp::Gt), 3, 3),
            Tok::Ge => (BinOpK::B(BinOp::Ge), 3, 3),
            Tok::And => (BinOpK::And, 2, 2),
            Tok::Or => (BinOpK::Or, 1, 1),
            _ => return None,
        })
    }

    fn subexpr(&mut self, limit: u8) -> Result<Expr, String> {
        self.enter()?;
        let mut e = match self.tok {
            Tok::Not | Tok::Minus | Tok::Hash => {
                let op = match self.tok {
                    Tok::Not => UnOp::Not,
                    Tok::Minus => UnOp::Neg,
                    _ => UnOp::Len,
                };
                self.advance()?;
                let operand = self.subexpr(8)?;
                match (op, operand) {
                    (UnOp::Neg, Expr::Num(n)) => Expr::Num(-n),
                    (op, operand) => Expr::Un(op, Box::new(operand)),
                }
            }
            _ => self.simple_expr()?,
        };
        while let Some((op, lp, rp)) = self.binop() {
            if lp <= limit {
                break;
            }
            self.advance()?;
            let rhs = self.subexpr(rp)?;
            e = match op {
                BinOpK::And => Expr::And(Box::new(e), Box::new(rhs)),
                BinOpK::Or => Expr::Or(Box::new(e), Box::new(rhs)),
                BinOpK::B(b) => Expr::Bin(b, Box::new(e), Box::new(rhs)),
            };
        }
        self.leave();
        Ok(e)
    }
}

#[derive(Clone, Copy)]
enum BinOpK {
    B(BinOp),
    And,
    Or,
}
