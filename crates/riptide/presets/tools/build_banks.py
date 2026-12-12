#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Build the SYMP Riptide preset / wavetable banks from a Surge XT checkout.

Run once; the output in ../data/ is committed. Needs Python >= 3.14 (for compression.zstd)
and numpy:

    python3.14 tools/build_banks.py [--surge ~/Projects/_refs/surge] [--float-bits 16]

Inputs (Surge XT, GPL-3.0-or-later, see ../LICENSES.md for the per-folder decisions):
  resources/data/patches_factory, patches_3rdparty   (*.fxp)
  resources/data/wavetables, wavetables_3rdparty     (*.wt, *.wav, *.wtscript)
  resources/surge-shared/windows.wt                  (Window oscillator windows)

Outputs:
  data/patches.bin   patch index + patch DOMs (delta-coded against a baseline)
  data/wt_N.bin      wavetable blob store, split into chunks of at most ~24 MB

The patch XML is not interpreted here: it is reduced to the subset of the DOM that Surge's
`SurgePatch::load_xml` reads, with attribute values classified exactly like
`symp_riptide_core::patch_xml::AttrVal::classify`, so the Rust decoder rebuilds an identical
DOM and runs the same loader. The XML tokenizer below mirrors `patch_xml::parse_xml`.
Format documentation: ../src/lib.rs.
"""
import argparse
import hashlib
import zlib
import math
import os
import struct
import sys
from compression import zstd

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
DATA = os.path.join(HERE, '..', 'data')

# Folders included (see LICENSES.md). Every third-party folder present in Surge XT is
# redistributable as part of a GPL-3 product, so the lists are "all"; keep an explicit
# exclusion set for future decisions.
EXCLUDE_PATCH_FOLDERS = set()
EXCLUDE_WT_FOLDERS = set()

WT_CHUNK_LIMIT = 24 * 1024 * 1024

# ------------------------------------------------------------------------------------------
# XML (port of patch_xml::parse_xml)
# ------------------------------------------------------------------------------------------

SPACE = b' \t\n\r\x0b\x0c'


def decode_text(raw):
    try:
        return raw.decode('utf-8')
    except UnicodeDecodeError:
        return raw.decode('latin-1')


ENTS = [('&amp;', '&'), ('&lt;', '<'), ('&gt;', '>'), ('&quot;', '"'), ('&apos;', "'")]


def decode_entities(s):
    if '&' not in s:
        return s
    out = []
    rest = s
    while True:
        p = rest.find('&')
        if p < 0:
            break
        out.append(rest[:p])
        r = rest[p:]
        hit = False
        for e, c in ENTS:
            if r.startswith(e):
                out.append(c)
                rest = r[len(e):]
                hit = True
                break
        if hit:
            continue
        if r.startswith('&#'):
            semi = r.find(';')
            if semi >= 0:
                body = r[2:semi]
                v = None
                try:
                    if body[:1] in ('x', 'X'):
                        v = int(body[1:], 16) if body[1:] and all(c in '0123456789abcdefABCDEF' for c in body[1:]) else None
                    else:
                        v = int(body) if body and all(c in '0123456789' for c in body) else None
                except ValueError:
                    v = None
                if v is not None and v <= 0x10FFFF and not (0xD800 <= v <= 0xDFFF):
                    out.append(chr(v))
                    rest = r[semi + 1:]
                    continue
        out.append('&')
        rest = r[1:]
    out.append(rest)
    return ''.join(out)


def is_string_attr(element, attr):
    if attr in ('name', 'category', 'comment', 'author', 'license', 'tag', 'wavetable_display_name',
                'wavetable_script', 'wavetable_formula', 'formula', 'label', 'm', 'mname'):
        return True
    if attr == 'v':
        return element in ('label', 'patchTuning')
    return False


def f32_of(d):
    try:
        b = struct.pack('<f', d)
    except OverflowError:
        return None
    f = struct.unpack('<f', b)[0]
    if math.isinf(f) or math.isnan(f):
        return None
    return f


def classify(raw, string_kind):
    """Port of AttrVal::classify. Returns ('i', int) | ('d', f32, int) | ('s', str)."""
    if string_kind:
        return ('s', raw)
    neg = raw[:1] == '-'
    body = raw[1:] if neg else raw
    if body and all('0' <= c <= '9' for c in body) and (len(body) == 1 or body[0] != '0') and not (neg and body == '0'):
        v = int(raw)
        if -2**31 <= v <= 2**31 - 1:
            return ('i', v)
        return ('s', raw)
    dot = body.find('.')
    if dot >= 0:
        ip, fp = body[:dot], body[dot + 1:]
        if ip and fp and all('0' <= c <= '9' for c in ip) and all('0' <= c <= '9' for c in fp):
            ipart = int(ip) if len(ip) <= 18 else 2**63 - 1
            d = float(raw)
            f = f32_of(d)
            ii = -ipart if neg else ipart
            if f is not None and len(ip) <= 10 and -2**31 <= ii <= 2**31 - 1:
                return ('d', f, ii)
    return ('s', raw)


class El:
    __slots__ = ('name', 'attrs', 'children')

    def __init__(self, name):
        self.name = name
        self.attrs = []
        self.children = []

    def attr(self, n):
        for k, v in self.attrs:
            if k == n:
                return v
        return None


class XmlError(Exception):
    pass


class Parser:
    def __init__(self, s):
        self.s = s
        self.p = 0

    def skip_ws(self):
        s, n = self.s, len(self.s)
        while self.p < n and s[self.p] in SPACE:
            self.p += 1

    def starts(self, t):
        return self.s.startswith(t, self.p)

    def skip_until(self, t):
        q = self.s.find(t, self.p)
        if q < 0:
            raise XmlError('unterminated')
        self.p = q + len(t)

    def skip_misc(self):
        while True:
            q = self.s.find(b'<', self.p)
            if q < 0:
                self.p = len(self.s)
                return
            self.p = q
            if self.starts(b'<!--'):
                self.skip_until(b'-->')
            elif self.starts(b'<![CDATA['):
                self.skip_until(b']]>')
            elif self.starts(b'<?'):
                self.skip_until(b'?>')
            elif self.starts(b'<!'):
                self.skip_until(b'>')
            else:
                return

    def name(self):
        st = self.p
        s, n = self.s, len(self.s)
        while self.p < n:
            c = s[self.p]
            if c in SPACE or c in b'/>=':
                break
            self.p += 1
        return decode_text(s[st:self.p])

    def element(self, depth):
        if depth > 64:
            raise XmlError('deep')
        s, n = self.s, len(self.s)
        self.p += 1
        el = El(self.name())
        if not el.name:
            raise XmlError('empty name')
        while True:
            self.skip_ws()
            if self.p >= n:
                raise XmlError('eof in tag')
            if self.starts(b'/>'):
                self.p += 2
                return el
            if s[self.p] == ord('>'):
                self.p += 1
                break
            an = self.name()
            if not an:
                raise XmlError('bad attr')
            self.skip_ws()
            if self.p >= n or s[self.p] != ord('='):
                raise XmlError('attr without value')
            self.p += 1
            self.skip_ws()
            if self.p < n and s[self.p] in b'"\'':
                q = s[self.p]
                self.p += 1
                st = self.p
                e = s.find(bytes([q]), st)
                if e < 0:
                    raise XmlError('unterminated attr')
                raw = s[st:e]
                self.p = e + 1
            else:
                st = self.p
                while self.p < n and s[self.p] not in SPACE and s[self.p] != ord('>') and not self.starts(b'/>'):
                    self.p += 1
                raw = s[st:self.p]
            val = decode_entities(decode_text(raw))
            if el.attr(an) is None:
                el.attrs.append((an, classify(val, is_string_attr(el.name, an))))
        while True:
            self.skip_misc()
            if self.p >= n:
                raise XmlError('eof in element')
            if self.starts(b'</'):
                self.p += 2
                self.name()
                self.skip_ws()
                if self.p < n and s[self.p] == ord('>'):
                    self.p += 1
                return el
            el.children.append(self.element(depth + 1))


def parse_xml(data):
    nul = data.find(b'\0')
    if nul >= 0:
        data = data[:nul]
    p = Parser(data)
    doc = El('#document')
    while True:
        p.skip_misc()
        if p.p >= len(p.s):
            break
        if p.starts(b'</'):
            raise XmlError('stray end tag')
        doc.children.append(p.element(0))
    return doc


# ------------------------------------------------------------------------------------------
# fxp / sub3 (port of patch_xml::fxp_chunk / split_sub3)
# ------------------------------------------------------------------------------------------

def fxp_chunk(d):
    if len(d) < 60 or d[0:4] != b'CcnK' or d[8:12] != b'FPCh' or d[16:20] != b'cjs3':
        raise ValueError('bad fxp')
    cs = struct.unpack('>I', d[56:60])[0]
    return d[60:60 + cs]


def wt_data_bytes(ns, nt, flags):
    return (2 if flags & 4 else 4) * nt * ns


def split_sub3(c):
    if len(c) < 32 or c[:4] != b'sub3':
        return None
    xs = struct.unpack('<I', c[4:8])[0]
    if xs > len(c) - 32:
        return None
    sizes = struct.unpack('<6I', c[8:32])
    wts = [None] * 6
    dr = 32 + xs
    complete = True
    for k in range(6):
        if sizes[k] == 0:
            continue
        if dr + 12 > len(c):
            complete = False
            break
        ns, nt, fl = struct.unpack('<IHH', c[dr + 4:dr + 12])
        b = wt_data_bytes(ns, nt, fl)
        if b > len(c) - dr - 12:
            complete = False
            break
        wts[k] = ((ns, nt, fl), c[dr + 12:dr + 12 + b])
        dr = min(dr + sizes[k], len(c))
    tail = c[dr:] if complete else b''
    return c[32:32 + xs], wts, tail


# ------------------------------------------------------------------------------------------
# WAV wavetables (port of wavetable::decode_wav)
# ------------------------------------------------------------------------------------------

def decode_wav(d, frame_size_if_absent=-1):
    if len(d) < 12 or d[0:4] != b'RIFF' or d[8:12] != b'WAVE':
        raise ValueError('not wav')
    fmt = None
    has = dict(smpl=False, clm=False, cue=False, srge=False, srgo=False)
    clm_len = smpl_len = cue_len = srge_len = 0
    wav = None
    datasamples = 0
    metadata = ''
    pos = 12
    while True:
        if pos + 8 > len(d):
            break
        ct = d[pos:pos + 4]
        cs = struct.unpack('<I', d[pos + 4:pos + 8])[0]
        pos += 8
        if cs % 2 == 1:
            cs += 1
        if cs >= 2**31:
            break
        if pos + cs > len(d):
            if ct == b'data' and pos + cs - 1 == len(d):
                pass
            else:
                break
        chunk = d[pos:min(pos + cs, len(d))]
        pos += cs
        if ct == b'fmt ':
            if cs < 16:
                raise ValueError('fmt')
            af, nch = struct.unpack('<HH', chunk[0:4])
            bps = struct.unpack('<H', chunk[14:16])[0]
            fmt = (af, nch, bps)
            if not (((af == 1 and bps == 16) or (af == 3 and bps == 32)) and nch > 0):
                raise ValueError('format %r' % (fmt,))
        elif ct == b'clm ':
            if cs >= 7 and chunk[3:7] == b'2048':
                has['clm'] = True
                clm_len = 2048
        elif ct == b'uhWT':
            has['clm'] = True
            clm_len = 2048
        elif ct in (b'srge', b'srgo'):
            if cs >= 8:
                has['srge' if ct == b'srge' else 'srgo'] = True
                srge_len = struct.unpack('<i', chunk[4:8])[0]
        elif ct == b'cue ':
            ncues = struct.unpack('<i', chunk[0:4])[0] if cs >= 4 else 0
            inchunk = (cs - 4) // 24 if cs >= 4 else 0
            if ncues < 0 or ncues > inchunk:
                ncues = inchunk
            starts = [struct.unpack('<i', chunk[4 + i * 24 + 20:4 + i * 24 + 24])[0] for i in range(ncues)]
            dd = -1
            regular = True
            for i in range(1, len(starts)):
                if dd == -1:
                    dd = starts[i] - starts[i - 1]
                elif dd != starts[i] - starts[i - 1]:
                    regular = False
            if regular:
                has['cue'] = True
                cue_len = dd
        elif ct == b'data':
            if fmt is None:
                raise ValueError('data before fmt')
            datasamples = cs * 8 // fmt[2] // fmt[1]
            wav = chunk
        elif ct == b'wtmd':
            e = chunk.find(b'\0')
            metadata = decode_text(chunk[:e if e >= 0 else len(chunk)])
        elif ct == b'smpl':
            if cs < 36:
                continue
            nloops = struct.unpack('<I', chunk[28:32])[0]
            if nloops == 0:
                has['smpl'] = True
                smpl_len = 2048
            if nloops >= 1 and cs >= 60:
                ld = struct.unpack('<6I', chunk[36:60])
                has['smpl'] = True
                smpl_len = ((ld[3] - ld[2] + 1) & 0xffffffff)
                if smpl_len >= 2**31:
                    smpl_len -= 2**32
                if smpl_len == 0:
                    smpl_len = 2048
    if fmt is None:
        raise ValueError('no fmt')
    loop_data = has['smpl'] or has['clm'] or has['srge']
    if has['clm']:
        loop_len = clm_len
    elif has['cue']:
        loop_len = cue_len
    elif has['srge']:
        loop_len = srge_len
    elif has['smpl']:
        loop_len = smpl_len
    else:
        loop_len = -1
    full_range = False
    if loop_len == -1 and frame_size_if_absent > 0:
        loop_len = frame_size_if_absent
        loop_data = True
        full_range = True
    if loop_len == 0:
        raise ValueError('bad loop data')
    loop_count = int(datasamples / loop_len) if loop_len else 0
    flags = 1
    sh = 0
    if loop_data:
        flags = 0
        shifts = {4096: 12, 2048: 11, 1024: 10, 512: 9, 256: 8, 128: 7, 64: 6, 32: 5, 16: 4, 8: 3, 4: 2, 2: 1}
        if loop_len in shifts:
            sh = shifts[loop_len]
        else:
            flags = 1
    if loop_len != -1 and (sh == 0 or loop_count < 1):
        raise ValueError('bad loop data')
    n_samples = 1 << sh
    sample_length = min(datasamples, 4096 * 512)
    n_tables = min(512, sample_length >> sh)
    if flags & 1:
        ws = 1024
        if has['srgo']:
            ws = srge_len
        while ws * 4 > sample_length and ws > 8:
            ws //= 2
        n_samples = ws
        n_tables = min(512 - 3, sample_length // max(ws, 1))
    af, nch, bps = fmt
    if af == 1 and bps == 16:
        flags |= 4
    if full_range and flags & 4:
        flags |= 8
    if wav is None:
        raise ValueError('no data')
    b = bps // 8
    if nch == 1:
        mono = bytes(wav)
    else:
        a = np.frombuffer(wav[:len(wav) // (b * nch) * b * nch], dtype=np.uint8).reshape(-1, nch * b)[:, :b]
        mono = a[:datasamples].tobytes()
        mono += b'\0' * (datasamples * b - len(mono))
    return (n_samples, n_tables, flags), mono, bool(flags & 1), metadata


# ------------------------------------------------------------------------------------------
# Binary helpers
# ------------------------------------------------------------------------------------------

def uvar(n):
    assert n >= 0
    out = bytearray()
    while True:
        b = n & 0x7f
        n >>= 7
        if n:
            out.append(b | 0x80)
        else:
            out.append(b)
            return bytes(out)


def svar(n):
    return uvar((n << 1) if n >= 0 else ((-n << 1) - 1))


def bstr(s):
    b = s.encode('utf-8') if isinstance(s, str) else s
    return uvar(len(b)) + b


# ------------------------------------------------------------------------------------------
# Wavetable codec: per-block predictor + Rice coding (decoder: src/lib.rs `decode_samples`)
# ------------------------------------------------------------------------------------------

BLOCK = 256
ESC_Q = 32
ESC_BITS = 48
N_PRED = 6


def residuals(x, n):
    """Residuals of every predictor over the int64 stream x (frame length n): (N_PRED, len).
    Predictors (x[j] = 0 for j < 0): 0 none, 1 x[i-1], 2 2x[i-1]-x[i-2],
    3 3x[i-1]-3x[i-2]+x[i-3], 4 x[i-n], 5 x[i-n]+x[i-1]-x[i-n-1]."""
    def sh(a, k):
        if k >= len(a):
            return np.zeros_like(a)
        return np.concatenate([np.zeros(k, dtype=a.dtype), a[:-k]])
    x1, x2, x3 = sh(x, 1), sh(x, 2), sh(x, 3)
    xn, xn1 = sh(x, n), sh(x, n + 1)
    preds = [np.zeros_like(x), x1, 2 * x1 - x2, 3 * x1 - 3 * x2 + x3, xn, xn + x1 - xn1]
    return np.stack([x - p for p in preds])


def zigzag(r):
    return np.where(r >= 0, r << 1, ((-r) << 1) - 1).astype(np.uint64)


def pack_fields(vals, widths):
    """MSB-first concatenation of (value, width<=64) fields."""
    widths = widths.astype(np.int64)
    total = int(widths.sum())
    ends = np.cumsum(widths)
    starts = ends - widths
    bits = np.zeros(total + 7, dtype=np.uint8)
    for j in range(64):
        m = widths > j
        if not m.any():
            break
        pos = starts[m] + widths[m] - 1 - j
        bits[pos] = ((vals[m] >> np.uint64(j)) & np.uint64(1)).astype(np.uint8)
    return np.packbits(bits[:(total + 7) // 8 * 8]).tobytes()


def encode_samples(vals, n):
    """Per 256-value block: u8 header (pred << 5 | k), then per value a Rice code: q ones,
    a zero, k low bits; q >= ESC_Q is coded as ESC_Q ones + a 48-bit raw value."""
    N = len(vals)
    if N == 0:
        return b''
    zz = zigzag(residuals(vals, n))
    assert int(zz.max()) < (1 << ESC_BITS)
    nb = (N + BLOCK - 1) // BLOCK
    pad = nb * BLOCK - N
    zp = np.concatenate([zz, np.zeros((N_PRED, pad), dtype=np.uint64)], axis=1).reshape(N_PRED, nb, BLOCK)
    mean = zp.astype(np.float64).mean(axis=2)
    k0 = np.floor(np.log2(np.maximum(mean, 1.0))).astype(np.int64)
    best_cost = None
    for dk in (-2, -1, 0, 1):
        k = np.clip(k0 + dk, 0, 31)
        q = zp >> k[:, :, None].astype(np.uint64)
        cost = np.where(q >= ESC_Q, ESC_Q + ESC_BITS, q.astype(np.int64) + 1 + k[:, :, None]).sum(axis=2)
        if best_cost is None:
            best_cost, best_k = cost, k
        else:
            better = cost < best_cost
            best_cost = np.where(better, cost, best_cost)
            best_k = np.where(better, k, best_k)
    pi = np.argmin(best_cost, axis=0)
    kk = best_k[pi, np.arange(nb)]
    blk = np.arange(N) // BLOCK
    v = zz[pi[blk], np.arange(N)]
    k = kk[blk].astype(np.uint64)
    q = v >> k
    esc = q >= ESC_Q
    qq = np.minimum(q, ESC_Q).astype(np.uint64)
    one = np.uint64(1)
    main_w = np.where(esc, ESC_Q, qq.astype(np.int64) + 1 + k.astype(np.int64))
    main_v = np.where(esc, (one << np.uint64(ESC_Q)) - one,
                      (((one << qq) - one) << (k + one)) | (v & ((one << k) - one)))
    ext_w = np.where(esc, ESC_BITS, 0)
    ext_v = np.where(esc, v, np.uint64(0))
    F = nb + 2 * N
    vals_f = np.zeros(F, dtype=np.uint64)
    wid_f = np.zeros(F, dtype=np.int64)
    hidx = np.arange(nb) * (2 * BLOCK + 1)
    vals_f[hidx] = (pi.astype(np.uint64) << np.uint64(5)) | kk.astype(np.uint64)
    wid_f[hidx] = 8
    midx = blk + 2 * np.arange(N) + 1
    vals_f[midx] = main_v
    wid_f[midx] = main_w
    vals_f[midx + 1] = ext_v
    wid_f[midx + 1] = ext_w
    return pack_fields(vals_f, wid_f)


def decode_samples_py(b, N, n):
    """Reference decoder (tests only)."""
    bits = np.unpackbits(np.frombuffer(b, dtype=np.uint8))
    p = 0
    out = np.zeros(N, dtype=np.int64)

    def rd(w):
        nonlocal p
        v = 0
        for _ in range(w):
            v = (v << 1) | int(bits[p])
            p += 1
        return v
    pred = k = 0
    for i in range(N):
        if i % BLOCK == 0:
            h = rd(8)
            pred, k = h >> 5, h & 31
        q = 0
        while q < ESC_Q and bits[p]:
            q += 1
            p += 1
        if q == ESC_Q:
            u = rd(ESC_BITS)
        else:
            p += 1
            u = (q << k) | rd(k)
        r = (u >> 1) if not (u & 1) else -((u + 1) >> 1)
        g = lambda j: int(out[j]) if j >= 0 else 0
        pr = [0, g(i - 1), 2 * g(i - 1) - g(i - 2), 3 * g(i - 1) - 3 * g(i - 2) + g(i - 3), g(i - n),
              g(i - n) + g(i - 1) - g(i - n - 1)][pred]
        out[i] = pr + r
    return out


CODEC_RAW, CODEC_RICE, CODEC_REF = 0, 1, 2


def blob_ints(header, data, float_bits):
    """(fb, int64 values) for a table, or None if it must be stored raw. i16 tables are their
    samples (fb = 0); f32 tables are quantized as trunc(f * 2^fb), computed in f32."""
    ns, nt, fl = header
    is16 = bool(fl & 4)
    need = ns * nt * (2 if is16 else 4)
    data = bytes(data[:need]) + b'\0' * max(0, need - len(data))
    if is16:
        return 0, np.frombuffer(data, dtype='<i2').astype(np.int64), data
    f = np.frombuffer(data, dtype='<f4')
    scale = np.float32(2.0 ** float_bits)
    if not np.all(np.isfinite(f)) or np.max(np.abs(f), initial=0) * scale >= 2.0 ** 30:
        return None, None, data
    return float_bits, np.trunc((f * scale).astype(np.float32)).astype(np.int64), data


def encode_wt_blob(header, data, float_bits, ref=None):
    """Blob: u8 codec, u8 float_bits, u32 n_samples, u16 n_tables, u16 flags, u32 nvals,
    u32 payload_len, payload. RICE payload: encode_samples(ints, n_samples). REF payload:
    uvar ref blob id, i8 shift, then encode_samples(ints - (ref_ints <<|>> shift)) where the
    reference is zero past its end. Values: i16 tables are the ints; f32 tables are ints / 2^fb."""
    ns, nt, fl = header
    nvals = ns * nt
    fb, v, data = blob_ints(header, data, float_bits)
    n = max(1, ns)
    if v is None:
        codec, fb, payload = CODEC_RAW, 0, data
    else:
        codec, payload = CODEC_RICE, encode_samples(v, n)
        if ref is not None:
            rid, rv, sh = ref
            r = np.zeros(len(v), dtype=np.int64)
            m = min(len(v), len(rv))
            r[:m] = (rv[:m] << sh) if sh >= 0 else (rv[:m] >> -sh)
            p2 = uvar(rid) + struct.pack('<b', sh) + encode_samples(v - r, n)
            if len(p2) < len(payload):
                codec, payload = CODEC_REF, p2
    return struct.pack('<BBIHHII', codec, fb or 0, ns, nt, fl, nvals, len(payload)) + payload


# ------------------------------------------------------------------------------------------
# DOM encoding
# ------------------------------------------------------------------------------------------

class Strings:
    def __init__(self):
        self.ids = {}
        self.list = []

    def id(self, s):
        if s not in self.ids:
            self.ids[s] = len(self.list)
            self.list.append(s)
        return self.ids[s]


def enc_val(v):
    if v[0] == 'i':
        return b'\0' + svar(v[1])
    if v[0] == 'd':
        f, i = v[1], v[2]
        fb = struct.pack('<f', f)
        if int(math.trunc(f)) == i:
            return b'\1' + fb
        return b'\2' + fb + svar(i)
    return b'\3' + bstr(v[1])


def enc_el(el, S):
    out = [uvar(S.id(el.name)), uvar(len(el.attrs))]
    for k, v in el.attrs:
        out.append(uvar(S.id(k)))
        out.append(enc_val(v))
    out.append(uvar(len(el.children)))
    for c in el.children:
        out.append(enc_el(c, S))
    return b''.join(out)


def vkey(v):
    # compare decimals by their f32 bits: -0.0 == 0.0 in Python but not in the DOM
    return ('d', struct.pack('<f', v[1]), v[2]) if v[0] == 'd' else v


def el_key(el):
    return (el.name, tuple((k, vkey(v)) for k, v in el.attrs), tuple(el_key(c) for c in el.children))


# Elements of <patch> that SurgePatch::load_xml reads (everything else is dropped).
READ_CHILDREN = {'meta', 'serialization', 'parameters', 'nonparamconfig', 'extraoscdata',
                 'stepsequences', 'msegs', 'formulae', 'extralfo', 'customcontroller',
                 'lfobanklabels', 'patchTuning', 'tempoOnSave', 'modwheel', 'compatability'}


def param_storage_names():
    # Port of patch_xml::param_storage_names / params.rs build order.
    v = ['volume_FX%d' % (i + 1) for i in range(4)]
    v += ['volume', 'scene_active', 'scenemode', 'splitkey', 'fx_disable', 'polylimit', 'fx_bypass']
    for s in range(16):
        v.append('fx%d_type' % (s + 1))
        v += ['fx%d_p%d' % (s + 1, p) for p in range(12)]
    for sc in 'ab':
        v += [sc + '_octave', sc + '_pitch', sc + '_portamento']
        for o in range(1, 4):
            v += ['%s_osc%d_type' % (sc, o), '%s_osc%d_octave' % (sc, o), '%s_osc%d_pitch' % (sc, o)]
            v += ['%s_osc%d_param%d' % (sc, o, i) for i in range(7)]
            v += ['%s_osc%d_keytrack' % (sc, o), '%s_osc%d_retrigger' % (sc, o)]
        v += [sc + x for x in ('_polymode', '_fm_switch', '_fm_depth', '_drift', '_noisecol', '_ktrkroot',
                               '_volume', '_pan', '_pan2', '_send_fx_1', '_send_fx_2', '_send_fx_3', '_send_fx_4')]
        for t in ('o1', 'o2', 'o3', 'ring12', 'ring23', 'noise'):
            v += ['%s_%s_%s' % (sc, k, t) for k in ('level', 'mute', 'solo', 'route')]
        v += [sc + x for x in ('_level_pfg', '_pbrange_up', '_pbrange_dn', '_vca_level', '_vca_velsense',
                               '_feedback', '_fb_config', '_f_balance', '_lowcut', '_ws_type', '_ws_drive')]
        for f in (1, 2):
            v += ['%s_filter%d_type' % (sc, f), '%s_filter%d_subtype' % (sc, f), '%s_filter%d_cutoff' % (sc, f)]
            if f == 2:
                v.append(sc + '_f2_cf_is_offset')
            v.append('%s_filter%d_resonance' % (sc, f))
            if f == 2:
                v.append(sc + '_f2_link_resonance')
            v += ['%s_filter%d_envmod' % (sc, f), '%s_filter%d_keytrack' % (sc, f)]
        for e in (1, 2):
            v += ['%s_env%d_%s' % (sc, e, k) for k in
                  ('attack', 'attack_shape', 'decay', 'decay_shape', 'sustain', 'release', 'release_shape', 'mode')]
        for l in range(12):
            v += ['%s_lfo%d_%s' % (sc, l, k) for k in
                  ('shape', 'rate', 'phase', 'magnitude', 'deform', 'trigmode', 'unipolar', 'delay', 'attack',
                   'hold', 'decay', 'sustain', 'release')]
    v.append('character')
    assert len(v) == 219 + 2 * 273 + 1, len(v)
    return v


def only_value_differs(a, b):
    if a.name != b.name or a.children or b.children or len(a.attrs) != len(b.attrs):
        return False
    for (ka, va), (kb, vb) in zip(a.attrs, b.attrs):
        if ka != kb:
            return False
        if ka != 'value' and vkey(va) != vkey(vb):
            return False
    return True


def enc_params(params, base, base_pos, S):
    """Op stream: 0 RUN n | 1 SKIP n | 2 LIT_VALUE val | 3 LIT_ADV el | 4 LIT_NOADV el."""
    ops = []
    j = 0
    run = 0
    bkeys = [el_key(b) for b in base]

    def flush():
        nonlocal run
        if run:
            ops.append(b'\0' + uvar(run))
            run = 0
    for c in params.children:
        k = el_key(c)
        if j < len(base) and k == bkeys[j]:
            run += 1
            j += 1
            continue
        if not (j < len(base) and base[j].name == c.name):
            pos = [p for p in base_pos.get(c.name, []) if p > j]
            if pos:
                flush()
                ops.append(b'\1' + uvar(pos[0] - j))
                j = pos[0]
                if k == bkeys[j]:
                    run += 1
                    j += 1
                    continue
        flush()
        if j < len(base) and base[j].name == c.name:
            if only_value_differs(c, base[j]):
                ops.append(b'\2' + enc_val(c.attr('value')))
            else:
                ops.append(b'\3' + enc_el(c, S))
            j += 1
        else:
            ops.append(b'\4' + enc_el(c, S))
    flush()
    return uvar(len(ops)) + b''.join(ops)


# ------------------------------------------------------------------------------------------
# Main
# ------------------------------------------------------------------------------------------

def walk(root, exts):
    out = []
    for dp, dn, fn in os.walk(root):
        dn.sort()
        for f in sorted(fn):
            if os.path.splitext(f)[1].lower() in exts:
                out.append(os.path.join(dp, f))
    return out


class BlobStore:
    """Deduplicated wavetable blobs. Tables that are near-copies of an earlier table (old
    versions of library tables embedded in patches) are coded as a delta against it."""

    def __init__(self, float_bits):
        self.ids = {}
        self.blobs = []
        self.float_bits = float_bits
        self.raw_bytes = 0
        self.by_ns = {}
        self.n_ref = 0

    def find_ref(self, ns, v):
        best = None
        for rid, rv in self.by_ns.get(ns, []):
            m = min(len(v), len(rv))
            if m < len(v) // 2:
                continue
            for sh in (0, 1, -1):
                r = (rv[:m] << sh) if sh >= 0 else (rv[:m] >> -sh)
                err = float(np.mean(np.abs(v[:m] - r)))
                if best is None or err < best[0]:
                    best = (err, rid, rv, sh)
        if best is None or best[0] > 64:
            return None
        return best[1], best[2], best[3]

    def add(self, header, data, allow_ref=False):
        h = hashlib.sha256(struct.pack('<IHH', *header) + bytes(data)).digest()
        if h not in self.ids:
            fb, v, _ = blob_ints(header, data, self.float_bits)
            ref = self.find_ref(header[0], v) if (allow_ref and v is not None) else None
            self.ids[h] = len(self.blobs)
            blob = encode_wt_blob(header, data, self.float_bits, ref)
            self.n_ref += blob[0] == CODEC_REF
            self.blobs.append(blob)
            self.raw_bytes += 12 + len(data)
            if v is not None and not allow_ref:
                # i16 and f32 tables share the 15/16-bit integer domain when fb is 14..16
                self.by_ns.setdefault(header[0], []).append((self.ids[h], v.astype(np.int32).astype(np.int64)))
        return self.ids[h]


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument('--surge', default=os.path.expanduser('~/Projects/_refs/surge'))
    ap.add_argument('--float-bits', type=int, default=14)
    ap.add_argument('--limit', type=int, default=0, help='debug: max patches')
    a = ap.parse_args()
    res = os.path.join(a.surge, 'resources', 'data')
    S = Strings()
    blobs = BlobStore(a.float_bits)

    # ---------------- wavetable library ----------------
    wt_entries = []  # (category, name, third_party, blob or -1, append_silence, metadata, script)
    win = open(os.path.join(a.surge, 'resources', 'surge-shared', 'windows.wt'), 'rb').read()
    ns, nt, fl = struct.unpack('<IHH', win[4:12])
    windows_blob = blobs.add((ns, nt, fl), win[12:12 + wt_data_bytes(ns, nt, fl)])
    for top, third in (('wavetables', False), ('wavetables_3rdparty', True)):
        root = os.path.join(res, top)
        for path in walk(root, {'.wt', '.wav', '.wtscript'}):
            rel = os.path.relpath(path, root)
            parts = rel.split(os.sep)
            if parts[0] in (EXCLUDE_WT_FOLDERS if third else set()):
                continue
            cat = '/'.join(parts[:-1])
            name, ext = os.path.splitext(parts[-1])
            d = open(path, 'rb').read()
            ext = ext.lower()
            if ext == '.wtscript':
                wt_entries.append((cat, name, third, -1, False, '', decode_text(d)))
                continue
            if ext == '.wt':
                if d[:4] != b'vawt':
                    print('skip (bad tag)', rel)
                    continue
                ns, nt, fl = struct.unpack('<IHH', d[4:12])
                if not (0 < ns <= 4096 and nt <= 512):
                    print('skip (too large)', rel)
                    continue
                body = d[12:]
                need = wt_data_bytes(ns, nt, fl)
                md = ''
                if fl & 0x10 and len(body) > need:
                    m = body[need:]
                    e = m.find(b'\0')
                    md = decode_text(m[:e if e >= 0 else len(m)])
                bid = blobs.add((ns, nt, fl), body[:need])
                wt_entries.append((cat, name, third, bid, False, md, ''))
            else:
                try:
                    hdr, mono, app, md = decode_wav(d)
                except ValueError as e:
                    print('skip wav', rel, e)
                    continue
                bid = blobs.add(hdr, mono)
                wt_entries.append((cat, name, third, bid, app, md, ''))
    print('wavetables:', len(wt_entries), 'blobs so far', len(blobs.blobs))

    # ---------------- patches ----------------
    names = param_storage_names()
    patches = []  # (stem, folder, root El, wts, binn)
    folders = []
    folder_ids = {}
    for top, label in (('patches_factory', 'Factory'), ('patches_3rdparty', 'Third Party')):
        root = os.path.join(res, top)
        for path in walk(root, {'.fxp'}):
            rel = os.path.relpath(path, root)
            parts = rel.split(os.sep)
            if top == 'patches_3rdparty' and parts[0] in EXCLUDE_PATCH_FOLDERS:
                continue
            folder = label + '/' + '/'.join(parts[:-1])
            if folder not in folder_ids:
                folder_ids[folder] = len(folders)
                folders.append(folder)
            d = open(path, 'rb').read()
            chunk = fxp_chunk(d)
            sp = split_sub3(chunk)
            if sp is None:
                xml, wts, tail = chunk, [None] * 6, b''
            else:
                xml, wts, tail = sp
            if len(xml) >= 1 << 22:
                print('skip (xml too large)', rel)
                continue
            doc = parse_xml(xml)
            proot = next((c for c in doc.children if c.name == 'patch'), None)
            if proot is None:
                print('skip (no patch)', rel)
                continue
            proot.children = [c for c in proot.children if c.name in READ_CHILDREN]
            # arbitrary block storage, as load_patch slices it
            rev = proot.attr('revision')
            revi = rev[2] if rev and rev[0] == 'd' else (rev[1] if rev and rev[0] == 'i' else 0)
            binn = b''
            if tail:
                ser = next((c for c in proot.children if c.name == 'serialization'), None)
                absz = ser.attr('absSize') if ser else None
                absz = absz[1] if absz and absz[0] == 'i' else 0
                blk = tail if revi <= 28 else (tail[:absz] if len(tail) >= absz else b'')
                if blk:
                    try:
                        binn = zstd.decompress(blk)
                    except Exception as e:
                        print('arbitrary block not decodable', rel, e)
            stem = os.path.splitext(parts[-1])[0]
            patches.append((stem, folder_ids[folder], proot, wts, binn))
            if a.limit and len(patches) >= a.limit:
                break
    print('patches:', len(patches))

    # baseline <parameters>: most common element per param name
    from collections import Counter, defaultdict
    cnt = defaultdict(Counter)
    exemplar = {}
    for _, _, proot, _, _ in patches:
        pr = next((c for c in proot.children if c.name == 'parameters'), None)
        if pr is None:
            continue
        for c in pr.children:
            k = el_key(c)
            cnt[c.name][k] += 1
            exemplar.setdefault(k, c)
    base = []
    for nm in names:
        if cnt[nm]:
            base.append(exemplar[cnt[nm].most_common(1)[0][0]])
    base_pos = defaultdict(list)
    for i, b in enumerate(base):
        base_pos[b.name].append(i)

    shared = {}
    shared_list = []
    aux = {}
    aux_list = []
    recs = []
    for stem, fid, proot, wts, binn in patches:
        out = [uvar(S.id(proot.name)), uvar(len(proot.attrs))]
        for k, v in proot.attrs:
            out.append(uvar(S.id(k)))
            out.append(enc_val(v))
        out.append(uvar(len(proot.children)))
        for c in proot.children:
            if c.name == 'parameters':
                out.append(b'\2' + uvar(S.id(c.name)) + uvar(len(c.attrs)))
                for k, v in c.attrs:
                    out.append(uvar(S.id(k)) + enc_val(v))
                out.append(enc_params(c, base, base_pos, S))
            elif c.name == 'meta':
                out.append(b'\0' + enc_el(c, S))
            else:
                e = enc_el(c, S)
                if e not in shared:
                    shared[e] = len(shared_list)
                    shared_list.append(e)
                out.append(b'\1' + uvar(shared[e]))
        for w in wts:
            out.append(uvar(0 if w is None else blobs.add(*w, allow_ref=True) + 1))
        if binn:
            if binn not in aux:
                aux[binn] = len(aux_list)
                aux_list.append(binn)
            out.append(uvar(aux[binn] + 1))
        else:
            out.append(uvar(0))
        rec = b''.join(out)
        meta = next((c for c in proot.children if c.name == 'meta'), None)

        def ms(n):
            v = meta.attr(n) if meta else None
            return v[1] if v and v[0] == 's' else ''
        recs.append(bstr(stem) + uvar(fid) + bstr(ms('category')) + bstr(ms('author')) + uvar(len(rec)) + rec)

    # ---------------- write patches.bin ----------------
    sh = uvar(len(shared_list)) + b''.join(uvar(len(e)) + e for e in shared_list)
    pr = uvar(len(recs)) + b''.join(recs)
    base_b = uvar(len(base)) + b''.join(enc_el(b, S) for b in base)
    # emitted last so it holds every string used above
    strings = uvar(len(S.list)) + b''.join(bstr(s) for s in S.list)
    fold = uvar(len(folders)) + b''.join(bstr(s) for s in folders)
    core = strings + fold + base_b + sh + pr
    zc = zlib.compress(core, 9)
    out = [b'RTPB', struct.pack('<IIII', 1, len(core), len(zc), len(aux_list)), zc]
    for e in aux_list:
        z = zlib.compress(e, 9)
        out.append(struct.pack('<II', len(e), len(z)) + z)
    out = b''.join(out)
    os.makedirs(DATA, exist_ok=True)
    open(os.path.join(DATA, 'patches.bin'), 'wb').write(out)
    print('patches.bin', len(out), 'bytes; core', len(core), '->', len(zc), '; shared', len(shared_list),
          '; aux', len(aux_list), sum(map(len, aux_list)))

    # ---------------- FX and modulator presets ----------------
    XS = Strings()
    xrecs = []
    counts = {}
    for top, kind, ext, rootname in (('fx_presets', 0, '.srgfx', 'single-fx'), ('modulator_presets', 1, '.modpreset', 'lfo')):
        root = os.path.join(res, top)
        for path in walk(root, {ext}):
            rel = os.path.relpath(path, root)
            parts = rel.split(os.sep)
            try:
                doc = parse_xml(open(path, 'rb').read())
            except XmlError as e:
                print('skip preset', rel, e)
                continue
            el = next((c for c in doc.children if c.name == rootname), None)
            if el is None:
                print('skip preset (no root)', rel)
                continue
            xrecs.append(bytes([kind]) + bstr('/'.join(parts[:-1])) + bstr(os.path.splitext(parts[-1])[0]) + enc_el(el, XS))
            counts[top] = counts.get(top, 0) + 1
    xcore = uvar(len(XS.list)) + b''.join(bstr(x) for x in XS.list) + uvar(len(xrecs)) + b''.join(xrecs)
    xz = zlib.compress(xcore, 9)
    xout = b'RTPX' + struct.pack('<III', 1, len(xcore), len(xz)) + xz
    open(os.path.join(DATA, 'module_presets.bin'), 'wb').write(xout)
    print('module_presets.bin', len(xout), counts)

    # ---------------- write wavetable chunks ----------------
    for f in os.listdir(DATA):
        if f.startswith('wt_') and f.endswith('.bin'):
            os.remove(os.path.join(DATA, f))
    # library index lives in wt_0.bin's header: entries then blob locations
    chunks = [[]]
    sizes = [0]
    loc = []
    for b in blobs.blobs:
        if sizes[-1] + len(b) > WT_CHUNK_LIMIT and chunks[-1]:
            chunks.append([])
            sizes.append(0)
        loc.append((len(chunks) - 1, sizes[-1], len(b)))
        chunks[-1].append(b)
        sizes[-1] += len(b)
    idx = [b'RTWI', struct.pack('<I', 1), uvar(len(chunks)), uvar(len(loc))]
    for c, o, l in loc:
        idx.append(uvar(c) + uvar(o) + uvar(l))
    idx.append(uvar(windows_blob))
    idx.append(uvar(len(wt_entries)))
    for cat, name, third, bid, app, md, script in wt_entries:
        idx.append(bstr(cat) + bstr(name) + bytes([int(third) | (int(app) << 1)]) + uvar(bid + 1) + bstr(md) + bstr(script))
    open(os.path.join(DATA, 'wt_index.bin'), 'wb').write(b''.join(idx))
    total = len(b''.join(idx))
    for i, c in enumerate(chunks):
        data = b'RTWC' + b''.join(c)
        open(os.path.join(DATA, 'wt_%d.bin' % i), 'wb').write(data)
        total += len(data)
    with open(os.path.join(HERE, '..', 'src', 'bank_files.rs'), 'w') as f:
        f.write('// SPDX-License-Identifier: GPL-3.0-or-later\n// Generated by tools/build_banks.py: the bank files in data/.\n')
        f.write('pub static PATCHES: &[u8] = include_bytes!("../data/patches.bin");\n')
        f.write('pub static MODULE_PRESETS: &[u8] = include_bytes!("../data/module_presets.bin");\n')
        f.write('pub static WT_INDEX: &[u8] = include_bytes!("../data/wt_index.bin");\n')
        f.write('pub static WT_CHUNKS: [&[u8]; %d] = [\n' % len(chunks))
        for i in range(len(chunks)):
            f.write('    include_bytes!("../data/wt_%d.bin"),\n' % i)
        f.write('];\n')
    print('reference-coded blobs', blobs.n_ref)
    print('wavetable blobs', len(blobs.blobs), 'raw', blobs.raw_bytes, 'stored', total, 'chunks', len(chunks))
    print('TOTAL bank bytes', total + len(out) + len(xout))


if __name__ == '__main__':
    main()
