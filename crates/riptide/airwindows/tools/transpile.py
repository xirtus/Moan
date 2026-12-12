#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Mechanical C++ -> Rust translator for the Airwindows algorithms Surge XT ships.

It reads clang's typed JSON AST (`-Xclang -ast-dump=json -Xclang -ast-dump-filter=<Name>`) of
`<Name>.cpp` + `<Name>Proc.cpp` from `libs/airwindows/src` and emits `src/algos/<name>.rs`.
Because clang makes every implicit conversion explicit, the generated Rust keeps the exact C++
arithmetic (types, promotions, evaluation order). `long double` is treated as `double`, which is
what it is on arm64 macOS (where the reference outputs are produced) and on MSVC.

Usage: transpile.py <ast_dir> <surge_airwindows_src_dir> <out_dir> [Name ...]
"""
import json, os, re, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from overrides import OVERRIDES

DEC = json.JSONDecoder()

def load(path):
    s = open(path).read()
    i = 0
    out = []
    while i < len(s):
        while i < len(s) and s[i] in ' \n\r\t':
            i += 1
        if i >= len(s):
            break
        if s[i] != '{':
            j = s.find('\n', i)
            i = len(s) if j < 0 else j + 1
            continue
        o, i = DEC.raw_decode(s, i)
        out.append(o)
    return out

class Unsupported(Exception):
    pass

RUST_KW = {'as', 'break', 'const', 'continue', 'crate', 'else', 'enum', 'extern', 'false', 'fn', 'for',
           'if', 'impl', 'in', 'let', 'loop', 'match', 'mod', 'move', 'mut', 'pub', 'ref', 'return',
           'self', 'Self', 'static', 'struct', 'super', 'trait', 'true', 'type', 'unsafe', 'use',
           'where', 'while', 'async', 'await', 'dyn', 'abstract', 'become', 'box', 'do', 'final',
           'macro', 'override', 'priv', 'typeof', 'unsized', 'virtual', 'yield', 'try', 'gen'}

def ident(n):
    if n in RUST_KW:
        return n + '_'
    return n

SCALARS = {
    'double': 'f64', 'long double': 'f64', 'float': 'f32', 'int': 'i32', 'unsigned int': 'u32',
    'long': 'i64', 'unsigned long': 'u64', 'long long': 'i64', 'unsigned long long': 'u64',
    'bool': 'bool', 'short': 'i16', 'unsigned short': 'u16', 'char': 'i8', 'unsigned char': 'u8',
    'size_t': 'usize', 'int32_t': 'i32', 'uint32_t': 'u32', 'VstInt32': 'i32', 'int64_t': 'i64',
    'uint64_t': 'u64', 'unsigned': 'u32', 'signed char': 'i8',
}

def qt(t):
    """C type string of a clang type object (desugared)."""
    if t is None:
        return None
    s = t.get('desugaredQualType', t.get('qualType'))
    return s

def norm(s):
    s = s.replace('const ', '').replace('volatile ', '').strip()
    s = s.replace('std::', '')
    return s

def rty(s):
    s = norm(s)
    if s in SCALARS:
        return SCALARS[s]
    m = re.match(r'^(.*?)\s*\[(\d+)\]$', s)
    if m:
        return ('arr', rty(m.group(1)), int(m.group(2)))
    raise Unsupported('type ' + s)

def is_float(t):
    return t in ('f32', 'f64')

def is_int(t):
    return t in ('i8', 'u8', 'i16', 'u16', 'i32', 'u32', 'i64', 'u64', 'usize')

def is_unsigned(t):
    return t in ('u8', 'u16', 'u32', 'u64', 'usize')

def zero(t):
    if t == 'bool':
        return 'false'
    if is_float(t):
        return '0.0'
    return '0'

ARRAY_INLINE_MAX = 256

MATH1 = {'fabs': 'fabs', 'sin': 'sin', 'cos': 'cos', 'tan': 'tan', 'asin': 'asin', 'acos': 'acos',
         'atan': 'atan', 'sqrt': 'sqrt', 'floor': 'floor', 'ceil': 'ceil', 'log': 'log',
         'log10': 'log10', 'exp': 'exp', 'cbrt': 'cbrt', 'round': 'round', 'tanh': 'tanh',
         'sinh': 'sinh', 'cosh': 'cosh', 'fabsl': 'fabs', 'sinl': 'sin', 'exp2': 'exp2', 'log2': 'log2'}
MATH2 = {'pow': 'pow', 'fmin': 'fmin', 'fmax': 'fmax', 'atan2': 'atan2', 'fmod': 'fmod'}

SKIP_METHODS = {'getChunk', 'setChunk', 'canDo', 'getEffectName', 'getPlugCategory', 'getProductString',
                'getVendorString', 'getVendorVersion', 'setProgramName', 'getProgramName',
                'processDoubleReplacing'}

TRAIT_METHODS = {
    'processReplacing', 'getParameter', 'setParameter', 'getParameterName', 'getParameterLabel',
    'getParameterDisplay', 'parseParameterValueFromString', 'isParameterBipolar',
    'isParameterIntegral', 'parameterIntegralUpperBound', 'getIntegralDisplayForValue',
}

IGNORED_CALLS = {'insert', 'setNumInputs', 'setNumOutputs', 'setUniqueID', 'canProcessReplacing',
                 'canDoubleReplacing', 'programsAreChunks'}

BASE_FIELDS = {'sr': ('self.base.sr', 'f64'), 'displayPrecision': ('self.base.display_precision', 'i32'),
               'paramCount': ('self.base.param_count', 'i32'),
               'denormBeforeProcess': ('self.base.denorm_before_process', 'bool')}


class Ctx:
    def __init__(self, tr, params):
        self.tr = tr
        self.params = params  # id -> (name, kind) ; kind: 'val','ref','str','mutstr','inputs','outputs'
        self.locals = {}      # id -> info dict
        self.ptrs = {}        # local pointer var id -> buffer name
        self.brk = []         # stack of ('loop', None) or ('sw', label)
        self.swn = 0


class Translator:
    def __init__(self, name, objs, srcdir):
        self.name = name
        self.objs = objs
        self.srcdir = srcdir
        self.enum_vals = {}
        self.consts = {}
        self.fields = {}       # id -> (name, rty, ctype)
        self.field_order = []
        self.cls = None
        self.cls_name = None
        self.methods = []      # (name, decl)
        self.ctor = None
        self.free_fns = []
        self.global_arrays = []
        self.field_inits = {}
        self.static_fields = []
        self.method_names = set()
        self.helper_methods = set()
        self.src_cache = {}
        self.cur_file = None

    # ---------------------------------------------------------------- collection
    def collect(self):
        for ns in self.objs:
            if ns.get('kind') != 'NamespaceDecl':
                continue
            for d in ns.get('inner', []):
                k = d.get('kind')
                if k == 'EnumDecl':
                    self.collect_enum(d)
                elif False:
                    v = 0
                    for e in d.get('inner', []):
                        if e.get('kind') != 'EnumConstantDecl':
                            continue
                        if e.get('inner'):
                            ce = e['inner'][0]
                            if 'value' in ce:
                                v = int(ce['value'])
                            else:
                                v = int(self.const_eval(ce))
                        self.enum_vals[e['id']] = v
                        self.consts[e['name']] = v
                        v += 1
                elif k == 'VarDecl' and '[' in qt(d['type']):
                    self.global_arrays.append(d)
                elif k == 'VarDecl':
                    if d.get('inner'):
                        try:
                            self.consts[d['id']] = int(self.const_eval(d['inner'][0]))
                        except Exception:
                            pass
                elif k == 'CXXRecordDecl' and d.get('tagUsed') == 'class' and d.get('completeDefinition'):
                    self.cls = d
                    self.cls_name = d['name']
                    for f in d.get('inner', []):
                        if f.get('kind') == 'FieldDecl':
                            ct = qt(f['type'])
                            if 'set<' in ct or 'string' in ct or ct.startswith('char[') or 'lambda' in ct:
                                continue
                            self.fields[f['id']] = (f['name'], rty(ct), ct)
                            self.field_order.append(f['id'])
                            if f.get('hasInClassInitializer') or f.get('inner'):
                                self.field_inits[f['id']] = f['inner'][0]
                        elif f.get('kind') == 'CXXMethodDecl' and self.has_body(f):
                            # methods defined inline in the class body
                            self.method_names.add(f['name'])
                            if f['name'] not in SKIP_METHODS:
                                self.methods.append(f)
                        elif f.get('kind') == 'CXXMethodDecl':
                            self.method_names.add(f['name'])
                        elif f.get('kind') == 'EnumDecl':
                            self.collect_enum(f)
                elif k == 'CXXMethodDecl' and self.has_body(d):
                    if d['name'] in SKIP_METHODS:
                        continue
                    self.methods.append(d)
                elif k == 'CXXConstructorDecl' and self.has_body(d):
                    self.ctor = d
                elif k == 'FunctionDecl' and self.has_body(d):
                    self.free_fns.append(d)
        if self.cls is None:
            raise Unsupported('no class')

    def collect_enum(self, d):
        v = 0
        for e in d.get('inner', []):
            if e.get('kind') != 'EnumConstantDecl':
                continue
            if e.get('inner'):
                ce = e['inner'][0]
                if 'value' in ce:
                    v = int(ce['value'])
                else:
                    v = int(self.const_eval(ce))
            self.enum_vals[e['id']] = v
            self.consts[e['name']] = v
            v += 1

    def has_body(self, d):
        return any(c.get('kind') == 'CompoundStmt' for c in d.get('inner', []))

    def body(self, d):
        for c in d.get('inner', []):
            if c.get('kind') == 'CompoundStmt':
                return c
        return None

    def const_eval(self, n):
        k = n['kind']
        if k == 'IntegerLiteral':
            return int(n['value'])
        if k in ('ImplicitCastExpr', 'ParenExpr', 'ConstantExpr', 'CStyleCastExpr'):
            if k == 'ConstantExpr' and 'value' in n:
                return int(n['value'])
            return self.const_eval(n['inner'][0])
        if k == 'CharacterLiteral':
            return int(n['value'])
        if k == 'DeclRefExpr':
            rd = n['referencedDecl']
            if rd['id'] in self.enum_vals:
                return self.enum_vals[rd['id']]
            if rd['id'] in self.consts:
                return self.consts[rd['id']]
        if k == 'BinaryOperator':
            a = self.const_eval(n['inner'][0]); b = self.const_eval(n['inner'][1])
            return eval(f'({a}) {n["opcode"]} ({b})'.replace('/', '//'))
        raise Unsupported('const_eval ' + k)

    # ---------------------------------------------------------------- source text helper
    def src_text(self, n):
        """Spelling of a literal token, if it's written directly in an airwindows source file."""
        r = n.get('range', {}).get('begin', {})
        if 'spellingLoc' in r or 'expansionLoc' in r:
            return None
        f = r.get('file')
        if f:
            self.cur_file = f
        off = r.get('offset'); tl = r.get('tokLen')
        if off is None or tl is None or self.cur_file is None:
            return None
        if self.cur_file not in self.src_cache:
            self.src_cache[self.cur_file] = open(self.cur_file, 'rb').read()
        return self.src_cache[self.cur_file][off:off + tl].decode()

    def track_files(self, n):
        # keep cur_file in sync in document order (clang elides repeated file names)
        for key in ('loc',):
            l = n.get(key, {})
            if 'file' in l:
                self.cur_file = l['file']
        r = n.get('range', {})
        for be in ('begin', 'end'):
            b = r.get(be, {})
            if 'file' in b:
                self.cur_file = b['file']
            for sub in ('spellingLoc', 'expansionLoc'):
                if sub in b and 'file' in b[sub]:
                    self.cur_file_macro = b[sub]['file']

    # ---------------------------------------------------------------- expressions
    def ty(self, n):
        return rty(qt(n['type']))

    def cast(self, s, src, dst):
        if src == dst:
            return s
        if dst == 'bool':
            if is_float(src):
                return f'({s} != 0.0)'
            return f'({s} != 0)'
        if src == 'bool':
            if is_float(dst):
                return f'(({s}) as i32 as {dst})'
            return f'(({s}) as {dst})'
        return f'(({s}) as {dst})'

    def lit_float(self, n, t):
        # clang prints the literal's value with round-trip precision for its type
        v = n['value']
        if v.startswith('.'):
            v = '0' + v
        if v.endswith('.'):
            v = v + '0'
        if 'e' in v.lower() and '.' not in v.split('e')[0].split('E')[0]:
            pass
        return f'{v}_{t}'

    def expr(self, n, cx):
        """Returns (rust_expr, rust_type)."""
        self.track_files(n)
        k = n['kind']
        m = getattr(self, 'e_' + k, None)
        if m is None:
            raise Unsupported('expr ' + k)
        return m(n, cx)

    def e_ParenExpr(self, n, cx):
        s, t = self.expr(n['inner'][0], cx)
        return f'({s})', t

    def e_ConstantExpr(self, n, cx):
        return self.expr(n['inner'][0], cx)

    def e_ExprWithCleanups(self, n, cx):
        return self.expr(n['inner'][0], cx)

    def e_MaterializeTemporaryExpr(self, n, cx):
        return self.expr(n['inner'][0], cx)

    def e_IntegerLiteral(self, n, cx):
        t = self.ty(n)
        return f'{n["value"]}_{t}' if t != 'i32' else str(n['value']), t

    def e_CharacterLiteral(self, n, cx):
        return f'{n["value"]}_i8', 'i8'

    def e_CXXBoolLiteralExpr(self, n, cx):
        return ('true' if n['value'] else 'false'), 'bool'

    def e_FloatingLiteral(self, n, cx):
        t = self.ty(n)
        return self.lit_float(n, t), t

    def e_StringLiteral(self, n, cx):
        return n['value'], 'str'

    def e_ImplicitCastExpr(self, n, cx):
        ck = n['castKind']
        inner = n['inner'][0]
        if ck in ('LValueToRValue', 'NoOp', 'ArrayToPointerDecay', 'FunctionToPointerDecay',
                  'UncheckedDerivedToBase', 'BuiltinFnToFnPtr'):
            return self.expr(inner, cx)
        s, st = self.expr(inner, cx)
        dt = rty(qt(n['type']))
        if ck in ('IntegralToFloating', 'FloatingToIntegral', 'FloatingCast', 'IntegralCast',
                  'IntegralToBoolean', 'FloatingToBoolean', 'BooleanToSignedIntegral'):
            return self.cast(s, st, dt), dt
        raise Unsupported('implicit cast ' + ck)

    def e_CStyleCastExpr(self, n, cx):
        ck = n['castKind']
        if ck in ('NoOp', 'LValueToRValue'):
            return self.expr(n['inner'][0], cx)
        s, st = self.expr(n['inner'][0], cx)
        if ck == 'ToVoid':
            return s, 'void'
        dt = rty(qt(n['type']))
        return self.cast(s, st, dt), dt

    e_CXXFunctionalCastExpr = e_CStyleCastExpr
    e_CXXStaticCastExpr = e_CStyleCastExpr

    def e_DeclRefExpr(self, n, cx):
        rd = n['referencedDecl']
        i = rd['id']
        if i in self.enum_vals:
            return str(self.enum_vals[i]), 'i32'
        if i in cx.params:
            name, kind, t = cx.params[i]
            if kind == 'ref':
                return f'(*{name})', t
            return name, t
        if i in cx.locals:
            info = cx.locals[i]
            return info['name'], info['t']
        if i in self.consts:
            return str(self.consts[i]), 'i32'
        for g in self.global_arrays:
            if g['id'] == i:
                return ident(g['name']), rty(qt(g['type']))
        raise Unsupported('declref ' + rd.get('name', '?') + ' ' + rd.get('kind', ''))

    def e_MemberExpr(self, n, cx):
        mid = n.get('referencedMemberDecl')
        if mid in self.fields:
            name, t, _ = self.fields[mid]
            return f'self.{ident(name)}', t
        if n['name'] in BASE_FIELDS:
            return BASE_FIELDS[n['name']]
        raise Unsupported('member ' + n['name'])

    def index_of(self, n, cx):
        s, t = self.expr(n, cx)
        if re.fullmatch(r'\d+', s):
            return s
        return f'({s}) as usize'

    def e_ArraySubscriptExpr(self, n, cx):
        base, idx = n['inner']
        # inputs[0] / outputs[1]
        b0 = strip(base)
        if b0['kind'] == 'DeclRefExpr' and b0['referencedDecl']['id'] in cx.params:
            name, kind, t = cx.params[b0['referencedDecl']['id']]
            if kind in ('inputs', 'outputs'):
                iv = self.tr_const(idx)
                return f'{name}{iv}', 'ptr'
        if b0['kind'] == 'ArraySubscriptExpr':
            bb = strip(b0['inner'][0])
            if bb['kind'] == 'DeclRefExpr' and bb['referencedDecl']['id'] in cx.params:
                name, kind, t = cx.params[bb['referencedDecl']['id']]
                if kind in ('inputs', 'outputs'):
                    iv = self.tr_const(b0['inner'][1])
                    return f'{name}{iv}[{self.index_of(idx, cx)}]', 'f32'
        if b0['kind'] == 'DeclRefExpr' and b0['referencedDecl']['id'] in cx.ptrs:
            buf = cx.ptrs[b0['referencedDecl']['id']]
            pv = cx.locals[b0['referencedDecl']['id']]['name']
            return f'{buf}[{pv} + {self.index_of(idx, cx)}]', 'f32'
        bs, bt = self.expr(base, cx)
        if not isinstance(bt, tuple):
            raise Unsupported('subscript of ' + str(bt))
        return f'{bs}[{self.index_of(idx, cx)}]', bt[1]

    def tr_const(self, n):
        return self.const_eval(n)

    def e_UnaryOperator(self, n, cx):
        op = n['opcode']
        a = n['inner'][0]
        if op in ('++', '--'):
            s, t = self.expr(a, cx)
            if t == 'ptr':
                raise Unsupported('ptr incdec in expr')
            one = '1.0' if is_float(t) else '1'
            o = '+' if op == '++' else '-'
            if is_int(t):
                upd = f'{s} = {s}.wrapping_{"add" if o == "+" else "sub"}({one});'
            else:
                upd = f'{s} {o}= {one};'
            if n.get('isPostfix'):
                return f'{{ let __t = {s}; {upd} __t }}', t
            return f'{{ {upd} {s} }}', t
        if op == '*':
            a0 = strip(a)
            if a0['kind'] == 'DeclRefExpr' and a0['referencedDecl']['id'] in cx.ptrs:
                buf = cx.ptrs[a0['referencedDecl']['id']]
                pv = cx.locals[a0['referencedDecl']['id']]['name']
                return f'{buf}[{pv}]', 'f32'
            if a0['kind'] == 'ArraySubscriptExpr':
                s, t = self.expr(a, cx)
                if t == 'ptr':
                    return f'{s}[0]', 'f32'
            if a0['kind'] == 'CStyleCastExpr' and a0['castKind'] == 'BitCast':
                tgt = strip(a0['inner'][0])
                if tgt['kind'] == 'UnaryOperator' and tgt['opcode'] == '&':
                    vs, vt = self.expr(tgt['inner'][0], cx)
                    pt = rty(norm(qt(a0['type'])).rstrip('*').strip())
                    # type pun: read the first (low, little-endian) word of the object
                    return f'(({vs}).to_bits() as {pt})', pt
            raise Unsupported('deref')
        if op == '&':
            s, t = self.expr(a, cx)
            return f'&mut {s}', ('ref', t)
        s, t = self.expr(a, cx)
        if op == '-':
            if is_int(t) and not re.fullmatch(r'\d+(_\w+)?', s):
                return f'({s}).wrapping_neg()', t
            return f'(-{s})', t
        if op == '+':
            return s, t
        if op == '!':
            return f'(!{s})', 'bool'
        if op == '~':
            return f'(!{s})', t
        raise Unsupported('unop ' + op)

    def e_BinaryOperator(self, n, cx):
        op = n['opcode']
        a, b = n['inner']
        if op == '=':
            ls, lt = self.expr(a, cx)
            rs, rt_ = self.expr(b, cx)
            return f'{{ let __t = {rs}; {ls} = __t; __t }}', lt
        if op == ',':
            raise Unsupported('comma')
        ls, lt = self.expr(a, cx)
        rs, rt_ = self.expr(b, cx)
        t = rty(qt(n['type']))
        if op in ('&&', '||'):
            return f'({ls} {op} {rs})', 'bool'
        if op in ('<', '>', '<=', '>=', '==', '!='):
            return f'({ls} {op} {rs})', 'bool'
        if op in ('+', '-', '*') and is_int(t):
            # C wraps in practice (signed overflow is UB but e.g. `rand()*-2147483647` relies on it)
            fn = {'+': 'wrapping_add', '-': 'wrapping_sub', '*': 'wrapping_mul'}[op]
            if re.fullmatch(r'\(?-?\d+\)?', ls):
                ls = ls.strip('()') + '_' + t
            return f'({ls}).{fn}({rs})', t
        if op in ('<<', '>>'):
            return f'({ls} {op} {rs})', t
        return f'({ls} {op} {rs})', t

    def e_CompoundAssignOperator(self, n, cx):
        s = self.s_compound(n, cx)
        a = n['inner'][0]
        ls, lt = self.expr(a, cx)
        return f'{{ {s} {ls} }}', lt

    def e_ConditionalOperator(self, n, cx):
        c, a, b = n['inner']
        cs, _ = self.expr(c, cx)
        as_, at = self.expr(a, cx)
        bs, bt = self.expr(b, cx)
        return f'(if {cs} {{ {as_} }} else {{ {bs} }})', at

    def e_CallExpr(self, n, cx):
        callee = strip(n['inner'][0])
        args = n['inner'][1:]
        if callee['kind'] != 'DeclRefExpr':
            raise Unsupported('callee ' + callee['kind'])
        fname = callee['referencedDecl']['name']
        rt_ = qt(n['type'])
        if fname in MATH1 or fname in MATH2:
            t = rty(rt_)
            ss = []
            for a in args:
                s, st = self.expr(a, cx)
                ss.append(self.cast(s, st, t))
            base = MATH1.get(fname) or MATH2.get(fname)
            if t == 'f32':
                base += 'f'
            elif t == 'i32' and fname == 'abs':
                return f'({ss[0]}).wrapping_abs()', t
            return f'{base}({", ".join(ss)})', t
        if fname == 'abs':
            t = rty(rt_)
            s, st = self.expr(args[0], cx)
            if is_int(t):
                return f'({s}).wrapping_abs()', t
            return f'fabs({self.cast(s, st, t)})', t
        if fname in ('frexpf', 'frexp'):
            s, st = self.expr(args[0], cx)
            p, pt = self.expr(args[1], cx)
            t = 'f32' if fname == 'frexpf' else 'f64'
            return f'{fname}({self.cast(s, st, t)}, {p})', t
        if fname == 'rand':
            return 'self.base.rand()', 'i32'
        if fname == 'atof':
            s, st = self.expr(args[0], cx)
            return f'atof({s})', 'f64'
        if fname == 'strcmp':
            a0, _ = self.expr(args[0], cx); a1, _ = self.expr(args[1], cx)
            return f'strcmp({a0}, {a1})', 'i32'
        if fname == 'strcat':
            a0, _ = self.expr(args[0], cx); a1, _ = self.expr(args[1], cx)
            return f'{a0}.push_str({a1})', 'void'
        if fname == 'strncpy':
            a0, _ = self.expr(args[0], cx); a1, _ = self.expr(args[1], cx)
            return f'vst_strncpy({a0}, {a1})', 'void'
        # free function in namespace
        for f in self.free_fns:
            if f['name'] == fname:
                ss = []
                ptypes = [rty(qt(p['type'])) for p in f.get('inner', []) if p.get('kind') == 'ParmVarDecl']
                for a, pt in zip(args, ptypes):
                    s, st = self.expr(a, cx)
                    ss.append(self.cast(s, st, pt))
                return f'{ident(fname)}({", ".join(ss)})', rty(qt(n['type'])) if qt(n['type']) != 'void' else 'void'
        raise Unsupported('call ' + fname)

    def e_CXXMemberCallExpr(self, n, cx):
        me = n['inner'][0]
        name = me['name']
        args = n['inner'][1:]
        if name == 'getSampleRate':
            return 'self.base.sr', 'f64'
        if name == 'airwindowsSurgeDisplayPrecision':
            return 'self.base.display_precision', 'i32'
        if name in ('float2string', 'dB2string', 'int2string', 'vst_strncpy'):
            ss = []
            for a in args[:2]:
                s, st = self.expr(a, cx)
                ss.append((s, st))
            if name == 'vst_strncpy':
                return f'vst_strncpy({ss[0][0]}, {ss[1][0]})', 'void'
            v = ss[0][0]
            if name in ('float2string', 'dB2string'):
                v = self.cast(ss[0][0], ss[0][1], 'f32')
            if name == 'int2string':
                v = self.cast(ss[0][0], ss[0][1], 'i32')
            return f'self.base.{name.lower()}({v}, {ss[1][0]})', 'void'
        if name == 'string2dB':
            a0, _ = self.expr(args[0], cx); a1, a1t = self.expr(args[1], cx)
            return f'string2db({a0}, {self.cast(a1, a1t, "f32")})', 'f32'
        # own method
        decl = None
        for m in self.methods:
            if m['name'] == name:
                decl = m
        if decl is None:
            raise Unsupported('member call ' + name)
        ptypes = [rty(qt(p['type'])) for p in decl.get('inner', []) if p.get('kind') == 'ParmVarDecl']
        ss = []
        for a, pt in zip(args, ptypes):
            s, st = self.expr(a, cx)
            ss.append(self.cast(s, st, pt))
        rtq = qt(n['type'])
        return f'self.{snake_method(name)}({", ".join(ss)})', (rty(rtq) if rtq != 'void' else 'void')

    def e_CXXThrowExpr(self, n, cx):
        return '()', 'void'

    # ---------------------------------------------------------------- statements
    def stmt(self, n, cx, ind):
        self.track_files(n)
        k = n['kind']
        p = '    ' * ind
        if k == 'CompoundStmt':
            out = [p + '{']
            for c in n.get('inner', []):
                out += self.stmt(c, cx, ind + 1)
            out.append(p + '}')
            return out
        if k == 'DeclStmt':
            out = []
            for d in n['inner']:
                out += self.vardecl(d, cx, ind)
            return out
        if k == 'IfStmt':
            inner = n['inner']
            cond = inner[0]
            then = inner[1]
            els = inner[2] if n.get('hasElse') else None
            cs, ct_ = self.expr(cond, cx)
            out = [p + f'if {cs} {{']
            out += self.block_body(then, cx, ind + 1)
            if els is not None:
                if els['kind'] == 'IfStmt':
                    sub = self.stmt(els, cx, ind)
                    out.append(p + '} else ' + sub[0].strip())
                    out += sub[1:]
                    return out
                out.append(p + '} else {')
                out += self.block_body(els, cx, ind + 1)
            out.append(p + '}')
            return out
        if k == 'WhileStmt':
            cond, body = n['inner'][0], n['inner'][-1]
            cs, _ = self.expr(cond, cx)
            cx.brk.append(('loop', None))
            out = [p + f'while {cs} {{'] + self.block_body(body, cx, ind + 1) + [p + '}']
            cx.brk.pop()
            return out
        if k == 'ForStmt':
            init, _cv, cond, inc, body = n['inner']
            out = [p + '{']
            if init and init.get('kind'):
                out += self.stmt(init, cx, ind + 1)
            cs = self.expr(cond, cx)[0] if cond and cond.get('kind') else 'true'
            cx.brk.append(('loop', None))
            out.append(p + f'    while {cs} {{')
            out += self.block_body(body, cx, ind + 2)
            if inc and inc.get('kind'):
                out += self.stmt(inc, cx, ind + 2)
            out.append(p + '    }')
            out.append(p + '}')
            cx.brk.pop()
            if 'ContinueStmt' in json.dumps(body):
                raise Unsupported('continue in for')
            return out
        if k == 'BreakStmt':
            kind, label = cx.brk[-1]
            if kind == 'sw':
                return [p + f"break '{label};"]
            return [p + 'break;']
        if k == 'ReturnStmt':
            if n.get('inner'):
                s, t = self.expr(n['inner'][0], cx)
                if cx.ret == 'void':
                    return [p + f'{s}; return;']
                return [p + f'return {self.cast(s, t, cx.ret)};']
            return [p + 'return;']
        if k == 'SwitchStmt':
            return self.switch(n, cx, ind)
        if k == 'NullStmt':
            return []
        # expression statement
        return [p + l for l in self.expr_stmt(n, cx)]

    def block_body(self, n, cx, ind):
        if n['kind'] == 'CompoundStmt':
            out = []
            for c in n.get('inner', []):
                out += self.stmt(c, cx, ind)
            return out
        return self.stmt(n, cx, ind)

    def expr_stmt(self, n, cx):
        k = n['kind']
        n0 = n
        while n0['kind'] in ('ExprWithCleanups', 'ParenExpr'):
            n0 = n0['inner'][0]
        k = n0['kind']
        if k == 'BinaryOperator' and n0['opcode'] == '=':
            a, b = n0['inner']
            a0 = strip(a)
            if a0['kind'] == 'ArraySubscriptExpr':
                bb = strip(a0['inner'][0])
                if bb['kind'] == 'DeclRefExpr' and bb['referencedDecl']['id'] in cx.params and \
                        cx.params[bb['referencedDecl']['id']][2] == 'str':
                    return [f'{cx.params[bb["referencedDecl"]["id"]][0]}.clear();']
            # chained assignment / ptr assign
            ls, lt = self.expr(a, cx)
            rs, rt_ = self.expr(b, cx)
            return [f'{ls} = {rs};']
        if k == 'BinaryOperator' and n0['opcode'] == ',':
            return self.expr_stmt(n0['inner'][0], cx) + self.expr_stmt(n0['inner'][1], cx)
        if k == 'CompoundAssignOperator':
            return [self.s_compound(n0, cx)]
        if k == 'UnaryOperator' and n0['opcode'] in ('++', '--'):
            a = n0['inner'][0]
            a0 = strip(a)
            if a0['kind'] == 'DeclRefExpr' and a0['referencedDecl']['id'] in cx.ptrs:
                pv = cx.locals[a0['referencedDecl']['id']]['name']
                return [f'{pv} {"+" if n0["opcode"] == "++" else "-"}= 1;']
            s, t = self.expr(a, cx)
            one = '1.0' if is_float(t) else '1'
            if is_int(t):
                return [f'{s} = {s}.wrapping_{"add" if n0["opcode"] == "++" else "sub"}({one});']
            return [f'{s} {"+" if n0["opcode"] == "++" else "-"}= {one};']
        if k == 'UnaryOperator' and n0['opcode'] == '*':
            # `*in1++;` idiom: deref with ignored value
            inner = strip(n0['inner'][0])
            if inner['kind'] == 'UnaryOperator' and inner['opcode'] in ('++', '--'):
                return self.expr_stmt(inner, cx)
        if k == 'CXXThrowExpr':
            return ['{}']
        if k == 'CXXMemberCallExpr':
            me = n0['inner'][0]
            if me['name'] in IGNORED_CALLS:
                return []
            if me['name'] == 'vst_strncpy':
                tgt = strip(n0['inner'][1])
                if tgt['kind'] == 'MemberExpr':
                    return []
        s, t = self.expr(n0, cx)
        if t == 'void':
            return [s + ';']
        return [f'let _ = {s};']

    def s_compound(self, n, cx):
        op = n['opcode'][:-1]
        a, b = n['inner']
        a0 = strip(a)
        if a0['kind'] == 'DeclRefExpr' and a0['referencedDecl']['id'] in cx.ptrs:
            pv = cx.locals[a0['referencedDecl']['id']]['name']
            rs, rt_ = self.expr(b, cx)
            return f'{pv} {op}= ({rs}) as usize;'
        ls, lt = self.expr(a, cx)
        rs, rt_ = self.expr(b, cx)
        ct_ = rty(n['computeResultType']['desugaredQualType'] if 'desugaredQualType' in n['computeResultType'] else n['computeResultType']['qualType'])
        clt = rty(qt(n['computeLHSType']))
        if ct_ == lt and clt == lt:
            if is_int(lt) and op in ('+', '-', '*'):
                fn = {'+': 'wrapping_add', '-': 'wrapping_sub', '*': 'wrapping_mul'}[op]
                return f'{ls} = ({ls}).{fn}({rs});'
            return f'{ls} {op}= {rs};'
        lhs_c = self.cast(ls, lt, clt)
        return f'{ls} = {self.cast(f"({lhs_c} {op} {rs})", ct_, lt)};'

    def vardecl(self, d, cx, ind):
        p = '    ' * ind
        if d['kind'] != 'VarDecl':
            raise Unsupported('decl ' + d['kind'])
        ct = qt(d['type'])
        name = ident(d['name'])
        # avoid shadowing issues: unique names are not needed in rust (shadowing is fine)
        init = d.get('inner', [None])[0] if d.get('inner') else None
        if norm(ct).endswith('*'):
            # pointer to input/output buffers
            if init is None:
                raise Unsupported('ptr without init')
            s, t = self.expr(init, cx)
            if t != 'ptr':
                raise Unsupported('ptr init ' + str(t))
            cx.locals[d['id']] = {'name': name, 't': 'usize'}
            cx.ptrs[d['id']] = s
            return [p + f'let mut {name}: usize = 0;']
        t = rty(ct)
        if d.get('storageClass') == 'static':
            # function-local static: upstream shares it process-wide; we keep it per instance
            fname = f'static_{name}'
            init_s = zero(t)
            if init is not None:
                es, et = self.expr(init, Ctx(self, {}))
                init_s = self.cast(es, et, t)
            self.static_fields.append((fname, t, init_s))
            cx.locals[d['id']] = {'name': f'self.{fname}', 't': t}
            return []
        cx.locals[d['id']] = {'name': name, 't': t}
        if isinstance(t, tuple):
            if init is not None:
                if init['kind'] == 'InitListExpr':
                    vals = []
                    for e in init.get('inner', []):
                        s, st = self.expr(e, cx)
                        vals.append(self.cast(s, st, t[1]))
                    if 'array_filler' in init:
                        vals += [zero(t[1])] * (t[2] - len(vals))
                    if len(vals) < t[2]:
                        vals += [zero(t[1])] * (t[2] - len(vals))
                    return [p + f'let mut {name}: [{t[1]}; {t[2]}] = [{", ".join(vals)}];']
                raise Unsupported('array init')
            return [p + f'let mut {name}: [{t[1]}; {t[2]}] = [{zero(t[1])}; {t[2]}];']
        if init is None:
            return [p + f'let mut {name}: {t} = {zero(t)};']
        s, st = self.expr(init, cx)
        return [p + f'let mut {name}: {t} = {self.cast(s, st, t)};']

    def switch(self, n, cx, ind):
        p = '    ' * ind
        cond, body = n['inner'][0], n['inner'][-1]
        cs, ct_ = self.expr(cond, cx)
        cx.swn += 1
        label = f'sw{cx.swn}'
        # flatten into groups: (values list or None for default, [stmts])
        groups = []

        def add_case(c):
            k = c['kind']
            if k == 'CaseStmt':
                v = self.const_eval(c['inner'][0])
                groups.append([[v], []])
                sub = c['inner'][-1]
                add_case(sub)
            elif k == 'DefaultStmt':
                groups.append([None, []])
                add_case(c['inner'][0])
            else:
                if not groups:
                    raise Unsupported('stmt before case')
                groups[-1][1].append(c)
        items = body['inner'] if body['kind'] == 'CompoundStmt' else [body]
        for c in items:
            add_case(c)
        # merge empty fallthrough labels into next group
        merged = []
        pend = []
        for vals, stmts in groups:
            if vals is None:
                cur = None
            else:
                cur = vals
            if not stmts:
                pend.append(cur)
                continue
            allv = pend + [cur]
            pend = []
            if any(v is None for v in allv):
                merged.append([None, stmts, [x for v in allv if v is not None for x in v]])
            else:
                merged.append([[x for v in allv for x in v], stmts, None])
        if pend:
            merged.append([None if any(v is None for v in pend) else [x for v in pend if v for x in v], [], None])

        def terminates(stmts):
            if not stmts:
                return False
            last = stmts[-1]
            return last['kind'] in ('BreakStmt', 'ReturnStmt') or (
                last['kind'] == 'ExprWithCleanups' and False) or (
                last['kind'] == 'CXXThrowExpr')
        fallthrough = any(not terminates(g[1]) for g in merged[:-1])
        cx.brk.append(('sw', label))
        out = [p + f"'{label}: {{", p + f'    let __sw = {cs};']
        if not fallthrough:
            out.append(p + '    match __sw {')
            has_default = False
            for vals, stmts, _ in merged:
                if vals is None:
                    has_default = True
                    pat = '_'
                else:
                    pat = ' | '.join(str(v) for v in vals)
                out.append(p + f'        {pat} => {{')
                for s in stmts:
                    out += self.stmt(s, cx, ind + 3)
                out.append(p + '        }')
            if not has_default:
                out.append(p + '        _ => {}')
            out.append(p + '    }')
        else:
            allvals = [v for g in merged if g[0] for v in g[0]]
            out.append(p + '    let mut __ft = false;')
            out.append(p + f'    let __any = matches!(__sw, {" | ".join(str(v) for v in allvals) or "_"});')
            for vals, stmts, _ in merged:
                if vals is None:
                    c = '__ft || !__any'
                else:
                    c = '__ft || matches!(__sw, ' + ' | '.join(str(v) for v in vals) + ')'
                out.append(p + f'    if {c} {{')
                out.append(p + '        __ft = true;')
                for s in stmts:
                    out += self.stmt(s, cx, ind + 2)
                out.append(p + '    }')
        out.append(p + '}')
        cx.brk.pop()
        return out

    # ---------------------------------------------------------------- functions
    def fn_params(self, d, method):
        params = {}
        sig = []
        for prm in d.get('inner', []):
            if prm.get('kind') != 'ParmVarDecl':
                continue
            ct = qt(prm['type'])
            nm = ident(prm.get('name', '_'))
            c = norm(ct)
            if c in ('float **',):
                kind = 'inputs' if nm == 'inputs' else 'outputs'
                params[prm['id']] = (nm, kind, 'ptrptr')
                continue
            if ct.startswith('const char'):
                params[prm['id']] = (nm, 'val', 'str')
                sig.append(f'{nm}: &str')
            elif c == 'char *':
                params[prm['id']] = (nm, 'val', 'str')
                sig.append(f'{nm}: &mut String')
            elif False:
                params[prm['id']] = (nm, 'val', 'str')
                sig.append(f'{nm}: &str')
            elif c.endswith('&'):
                t = rty(c[:-1].strip())
                params[prm['id']] = (nm, 'ref', t)
                sig.append(f'{nm}: &mut {t}')
            else:
                t = rty(c)
                params[prm['id']] = (nm, 'val', t)
                sig.append(f'mut {nm}: {t}')
        return params, sig

    def gen_fn(self, d, method, ind):
        name = d['name']
        if (self.name, name) in OVERRIDES:
            return OVERRIDES[(self.name, name)].strip('\n').split('\n')
        params, sig = self.fn_params(d, method)
        rq = qt(d['type'])
        ret = rq.split('(')[0].strip()
        ret = 'void' if ret == 'void' else rty(ret)
        cx = Ctx(self, params)
        cx.ret = ret
        p = '    ' * ind
        if name == 'processReplacing':
            hdr = (p + 'fn process_replacing(&mut self, inputs: [&[f32]; 2], outputs: [&mut [f32]; 2], '
                   'mut sampleFrames: i32) {')
            pre = [p + '    let [inputs0, inputs1] = inputs;', p + '    let [outputs0, outputs1] = outputs;']
            # rename params to the destructured buffers
            for k_, v in list(params.items()):
                if v[1] in ('inputs', 'outputs'):
                    params[k_] = (v[1], v[1], v[2])
        else:
            rs = '' if ret == 'void' else f' -> {ret}'
            if method:
                hdr = p + f'fn {snake_method(name)}(&mut self{"".join(", " + s for s in sig)}){rs} {{'
            else:
                hdr = p + f'fn {ident(name)}({", ".join(sig)}){rs} {{'
            pre = []
        body = self.body(d)
        lines = [hdr] + pre
        for c in body.get('inner', []):
            lines += self.stmt(c, cx, ind + 1)
        lines.append(p + '}')
        return lines

    def gen(self):
        self.collect()
        cn = self.cls_name
        out = []
        files = f'{self.name}.h, {self.name}.cpp, {self.name}Proc.cpp'
        out.append('// SPDX-License-Identifier: GPL-3.0-or-later')
        out.append(f'//! Airwindows {self.name}: port of `libs/airwindows/src/{{{files}}}` as shipped in Surge XT.')
        out.append('//! Airwindows is Copyright (c) Chris Johnson (MIT licence, see NOTICE.md); the Surge')
        out.append('//! adaptation is Copyright the Surge Synth Team (GPL-3.0-or-later).')
        out.append('//! Mechanically translated from the clang AST by `tools/transpile.py`: same arithmetic,')
        out.append('//! same evaluation order, `long double` as `f64`. Do not hand-edit; regenerate instead.')
        out.append('#![allow(clippy::all, unused_parens, unused_mut, unused_variables, unused_assignments, unused_braces,')
        out.append('    non_snake_case, unreachable_code, dead_code, unused_labels, non_upper_case_globals, unused_imports)]')
        out.append('use crate::base::*;')
        out.append('use alloc::string::String;')
        out.append('use alloc::vec;')
        out.append('use alloc::vec::Vec;')
        out.append('use alloc::boxed::Box;')
        out.append('')
        for g in self.global_arrays:
            t = rty(qt(g['type']))
            cx = Ctx(self, {})
            vals = []
            for e in g['inner'][0].get('inner', []):
                es, et = self.expr(e, cx)
                vals.append(self.cast(es, et, t[1]))
            vals += [zero(t[1])] * (t[2] - len(vals))
            out.append(f'static {ident(g["name"])}: [{t[1]}; {t[2]}] = [{", ".join(vals)}];')
            out.append('')
        for f in self.free_fns:
            out += self.gen_fn(f, False, 0)
            out.append('')
        nparams = self.consts.get('kNumParameters')
        if nparams is None:
            raise Unsupported('no kNumParameters')
        out.append(f'pub const NUM_PARAMETERS: usize = {nparams};')
        out.append('')
        ctor_lines = self.gen_fn(dict(self.ctor, name='construct', type={'qualType': 'void ()'}), True, 1)
        meth_lines = []
        for m in self.methods:
            if m['name'] in TRAIT_METHODS:
                continue
            meth_lines.append('')
            meth_lines += self.gen_fn(m, True, 1)
        trait_lines = []
        for m in self.methods:
            if m['name'] not in TRAIT_METHODS:
                continue
            trait_lines.append('')
            trait_lines += self.gen_fn(m, True, 1)
        out.append(f'pub struct {cn} {{')
        out.append('    pub base: AwBase,')
        for fid in self.field_order:
            nm, t, _ = self.fields[fid]
            if isinstance(t, tuple):
                if t[2] <= ARRAY_INLINE_MAX:
                    out.append(f'    {ident(nm)}: [{t[1]}; {t[2]}],')
                else:
                    out.append(f'    {ident(nm)}: Vec<{t[1]}>,')
            else:
                out.append(f'    {ident(nm)}: {t},')
        for fname, t, _ in self.static_fields:
            out.append(f'    {fname}: {t},')
        out.append('}')
        out.append('')
        out.append(f'impl {cn} {{')
        out.append('    pub fn new() -> Box<Self> {')
        out.append(f'        let mut s = Box::new({cn} {{')
        out.append(f'            base: AwBase::new({nparams}),')
        for fid in self.field_order:
            nm, t, _ = self.fields[fid]
            if isinstance(t, tuple):
                if t[2] <= ARRAY_INLINE_MAX:
                    out.append(f'            {ident(nm)}: [{zero(t[1])}; {t[2]}],')
                else:
                    out.append(f'            {ident(nm)}: vec![{zero(t[1])}; {t[2]}],')
            elif fid in self.field_inits:
                es, et = self.expr(self.field_inits[fid], Ctx(self, {}))
                out.append(f'            {ident(nm)}: {self.cast(es, et, t)},')
            else:
                out.append(f'            {ident(nm)}: {zero(t)},')
        for fname, t, init_s in self.static_fields:
            out.append(f'            {fname}: {init_s},')
        out.append('        });')
        out.append('        s.construct(0);')
        out.append('        s')
        out.append('    }')
        out.append('')
        out += ctor_lines
        out += meth_lines
        out.append('}')
        out.append('')
        out.append(f'impl AirWin for {cn} {{')
        out.append('    fn base(&self) -> &AwBase { &self.base }')
        out.append('    fn base_mut(&mut self) -> &mut AwBase { &mut self.base }')
        out += trait_lines
        out.append('}')
        return '\n'.join(out) + '\n'


def strip(n):
    while n['kind'] in ('ImplicitCastExpr', 'ParenExpr', 'ExprWithCleanups', 'MaterializeTemporaryExpr') and \
            (n['kind'] != 'ImplicitCastExpr' or n['castKind'] in ('LValueToRValue', 'NoOp', 'ArrayToPointerDecay',
                                                             'FunctionToPointerDecay')):
        n = n['inner'][0]
    return n


def snake_method(n):
    s = re.sub(r'(?<!^)(?=[A-Z])', '_', n).lower()
    return {'get_parameter_display': 'get_parameter_display'}.get(s, ident(s))


def snake(n):
    return re.sub(r'(?<=[a-z0-9])(?=[A-Z])', '_', n).lower()


def main():
    astdir, srcdir, outdir = sys.argv[1:4]
    names = sys.argv[4:]
    if not names:
        names = sorted(f[:-5] for f in os.listdir(astdir) if f.endswith('.json'))
    fails = []
    for nm in names:
        try:
            tr = Translator(nm, load(os.path.join(astdir, nm + '.json')), srcdir)
            code = tr.gen()
            open(os.path.join(outdir, snake(nm) + '.rs'), 'w').write(code)
            print('ok', nm, tr.cls_name)
        except Unsupported as e:
            fails.append((nm, str(e)))
            print('FAIL', nm, e)
    print(len(fails), 'failures')


if __name__ == '__main__':
    main()
