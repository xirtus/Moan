import math, sys
B64 = open(sys.argv[1]).read().strip()
OUT = sys.argv[2]
import base64; WASMB64 = base64.b64encode(open(sys.argv[3],"rb").read()).decode()
W, H = 1600, 1000
o = []
def a(s): o.append(s)

RAIN = ["#ff3d7f", "#ff9a3d", "#ffe45c", "#4dffb0", "#3fc9ff", "#8b6bff"]

def rad(deg): return math.radians(deg - 90)
def pt(cx, cy, r, deg): return cx + r*math.cos(rad(deg)), cy + r*math.sin(rad(deg))
def arc(cx, cy, r, d0, d1):
    x0, y0 = pt(cx, cy, r, d0); x1, y1 = pt(cx, cy, r, d1)
    large = 1 if (d1 - d0) > 180 else 0
    return f"M{x0:.2f},{y0:.2f} A{r},{r} 0 {large} 1 {x1:.2f},{y1:.2f}"

def label(x, y, t, size=11, fill="#c9d6e3", w=600, anchor="middle", ls=1.6, op=1):
    a(f'<text x="{x}" y="{y}" font-size="{size}" font-weight="{w}" fill="{fill}" text-anchor="{anchor}" letter-spacing="{ls}" opacity="{op}">{t}</text>')

kid = [0]
def knob(cx, cy, r, val, lab=None, value=None, accent=None):
    kid[0] += 1; k = kid[0]
    d0, d1 = -135, 135
    dv = d0 + (d1 - d0) * val
    stops = "".join(f'<stop offset="{i/(len(RAIN)-1):.2f}" stop-color="{c}"/>' for i, c in enumerate(RAIN))
    a(f'<linearGradient id="kg{k}" gradientUnits="userSpaceOnUse" x1="{cx-r*1.3}" y1="{cy+r}" x2="{cx+r*1.3}" y2="{cy-r}">{stops}</linearGradient>')
    # recess + drop shadow
    a(f'<circle cx="{cx}" cy="{cy+r*0.12}" r="{r*1.42}" fill="url(#recess)"/>')
    a(f'<circle cx="{cx}" cy="{cy}" r="{r*1.36}" fill="none" stroke="#05080c" stroke-width="{r*0.08}" opacity=".7"/>')
    # value ring
    a(f'<path d="{arc(cx,cy,r*1.24,d0,d1)}" stroke="#0b1118" stroke-width="{max(3,r*0.11):.1f}" fill="none" stroke-linecap="round"/>')
    if val > 0.005:
        a(f'<path d="{arc(cx,cy,r*1.24,d0,dv)}" stroke="url(#kg{k})" stroke-width="{max(3,r*0.11):.1f}" fill="none" stroke-linecap="round" filter="url(#glow)"/>')
        a(f'<path d="{arc(cx,cy,r*1.24,d0,dv)}" stroke="#fff" stroke-opacity=".55" stroke-width="{max(1,r*0.03):.1f}" fill="none" stroke-linecap="round"/>')
    # shadow under knob
    a(f'<ellipse cx="{cx+r*0.12}" cy="{cy+r*0.28}" rx="{r*1.05}" ry="{r*1.0}" fill="#000" opacity=".55" filter="url(#soft)"/>')
    # knurled skirt
    a(f'<circle cx="{cx}" cy="{cy}" r="{r}" fill="url(#skirt)"/>')
    n = int(r * 2.2)
    ticks = []
    for i in range(n):
        x0, y0 = pt(cx, cy, r*0.84, i*360/n); x1, y1 = pt(cx, cy, r*0.995, i*360/n)
        ticks.append(f"M{x0:.1f},{y0:.1f}L{x1:.1f},{y1:.1f}")
    a(f'<path d="{"".join(ticks)}" stroke="#000" stroke-opacity=".55" stroke-width="{max(.6,r*0.035):.2f}"/>')
    a(f'<circle cx="{cx}" cy="{cy}" r="{r}" fill="url(#skirtshine)"/>')
    # cap
    a(f'<circle cx="{cx}" cy="{cy}" r="{r*0.78}" fill="url(#cap)" stroke="#0a0d11" stroke-width="{r*0.03:.2f}"/>')
    for i in range(1, 7):
        a(f'<circle cx="{cx}" cy="{cy}" r="{r*0.78*i/7:.2f}" fill="none" stroke="#fff" stroke-opacity=".035" stroke-width=".8"/>')
    a(f'<ellipse cx="{cx-r*0.22}" cy="{cy-r*0.3}" rx="{r*0.42}" ry="{r*0.22}" fill="#fff" opacity=".09" transform="rotate(-30 {cx-r*0.22} {cy-r*0.3})"/>')
    # pointer
    x0, y0 = pt(cx, cy, r*0.25, dv); x1, y1 = pt(cx, cy, r*0.72, dv)
    a(f'<path d="M{x0:.1f},{y0:.1f}L{x1:.1f},{y1:.1f}" stroke="{accent or "#f4fbff"}" stroke-width="{max(2,r*0.085):.1f}" stroke-linecap="round" filter="url(#glowsm)"/>')
    if lab:
        label(cx, cy + r*1.42 + 15, lab, size=11 if r < 30 else 12.5)
    if value:
        label(cx, cy + r*1.42 + 30, value, size=10.5, fill="#7fe3ff", w=500, ls=0.6, op=.9)

def fader(x, ytop, h, val, lab=None, led="#4dffb0"):
    a(f'<rect x="{x-5}" y="{ytop}" width="10" height="{h}" rx="5" fill="#04070a" stroke="#1d2731" stroke-width="1"/>')
    for i in range(11):
        yy = ytop + 6 + (h-12)*i/10
        a(f'<line x1="{x-22}" x2="{x-13}" y1="{yy:.1f}" y2="{yy:.1f}" stroke="#5c6b7a" stroke-width="{1.4 if i%5==0 else .8}" opacity=".7"/>')
    yv = ytop + h - h*val
    a(f'<rect x="{x-1.5}" y="{yv:.1f}" width="3" height="{ytop+h-yv:.1f}" fill="{led}" opacity=".85" filter="url(#glowsm)"/>')
    a(f'<rect x="{x-17}" y="{yv-11+4:.1f}" width="34" height="24" rx="4" fill="#000" opacity=".5" filter="url(#soft)"/>')
    a(f'<rect x="{x-17}" y="{yv-12:.1f}" width="34" height="24" rx="4" fill="url(#fadercap)" stroke="#06090c" stroke-width="1"/>')
    for i in range(4):
        a(f'<line x1="{x-13}" x2="{x+13}" y1="{yv-7+i*3.6:.1f}" y2="{yv-7+i*3.6:.1f}" stroke="#000" stroke-opacity=".35" stroke-width=".8"/>')
    a(f'<rect x="{x-12}" y="{yv-1.2:.1f}" width="24" height="2.4" rx="1.2" fill="{led}" filter="url(#glowsm)"/>')
    if lab:
        label(x, ytop + h + 22, lab, size=12)

def wave_glyph(kind, x, y, w, h):
    pts = []
    if kind == "saw":
        return f"M{x},{y+h} L{x+w*0.5},{y} L{x+w*0.5},{y+h} L{x+w},{y}"
    if kind == "sq":
        return f"M{x},{y+h} L{x},{y} L{x+w*.5},{y} L{x+w*.5},{y+h} L{x+w},{y+h} L{x+w},{y}"
    if kind == "pulse":
        return f"M{x},{y+h} L{x},{y} L{x+w*.2},{y} L{x+w*.2},{y+h} L{x+w*.6},{y+h} L{x+w*.6},{y} L{x+w*.8},{y} L{x+w*.8},{y+h}"
    if kind == "tri":
        return f"M{x},{y+h} L{x+w*.25},{y} L{x+w*.75},{y+h} L{x+w},{y}"
    if kind == "noise":
        import random
        random.seed(3)
        s = f"M{x},{y+h/2}"
        for i in range(1, 13):
            s += f" L{x+w*i/12:.1f},{y+random.random()*h:.1f}"
        return s
    if kind == "rand":
        return f"M{x},{y+h*.6} L{x+w*.25},{y+h*.6} L{x+w*.25},{y} L{x+w*.5},{y} L{x+w*.5},{y+h} L{x+w*.75},{y+h} L{x+w*.75},{y+h*.3} L{x+w},{y+h*.3}"
    if kind == "sync":
        return f"M{x},{y+h} L{x+w*.3},{y} L{x+w*.3},{y+h} L{x+w*.6},{y+h*.1} L{x+w*.6},{y+h} L{x+w},{y}"
    if kind == "sync2":
        return f"M{x},{y+h} L{x+w*.45},{y} L{x+w*.45},{y+h} L{x+w*.7},{y+h*.35} L{x+w*.7},{y+h} L{x+w},{y+h*.4}"
    if kind == "xmod":
        s = f"M{x},{y+h/2}"
        for i in range(1, 41):
            t = i/40
            s += f" L{x+w*t:.1f},{y+h/2 - h/2*math.sin(2*math.pi*(2*t + .6*math.sin(2*math.pi*2*t))):.1f}"
        return s
    if kind == "off":
        return f"M{x},{y+h/2} L{x+w},{y+h/2}"
    return ""

def selector(x, y, kinds, active, bw=34, bh=26):
    for i, kd in enumerate(kinds):
        bx = x + i*(bw+4)
        on = i == active
        a(f'<rect x="{bx}" y="{y+2}" width="{bw}" height="{bh}" rx="5" fill="#000" opacity=".5" filter="url(#soft)"/>')
        a(f'<rect x="{bx}" y="{y}" width="{bw}" height="{bh}" rx="5" fill="{"url(#btnon)" if on else "url(#btn)"}" stroke="{"#5fd8ff" if on else "#0a0f14"}" stroke-opacity="{.8 if on else 1}"/>')
        if kd.startswith("T:"):
            label(bx+bw/2, y+bh/2+4, kd[2:], size=11, fill="#eafaff" if on else "#7d8c9b", w=600, ls=.4)
        else:
            d = wave_glyph(kd, bx+8, y+7, bw-16, bh-14)
            a(f'<path d="{d}" fill="none" stroke="{("#7fe3ff" if kd=="off" else "url(#rainH)") if on else "#7d8c9b"}" stroke-width="{2 if on else 1.5}" stroke-linejoin="round" {"filter=\"url(#glowsm)\"" if on and kd!="off" else ""}/>')

def led_button(x, y, w, h, text, on, color="#4dffb0"):
    a(f'<rect x="{x}" y="{y+3}" width="{w}" height="{h}" rx="7" fill="#000" opacity=".55" filter="url(#soft)"/>')
    a(f'<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="7" fill="url(#btn)" stroke="#0a0f14"/>')
    a(f'<circle cx="{x+14}" cy="{y+h/2}" r="4" fill="{color if on else "#1b252e"}" {"filter=\"url(#glow)\"" if on else ""}/>')
    label(x+w/2+7, y+h/2+4.5, text, size=12, fill="#e8f3fb" if on else "#8796a5", ls=1.2)

def section(x, y, w, h, title):
    a(f'<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="14" fill="url(#well)" stroke="#000" stroke-opacity=".6"/>')
    a(f'<rect x="{x+.5}" y="{y+.5}" width="{w-1}" height="{h-1}" rx="14" fill="none" stroke="#fff" stroke-opacity=".05"/>')
    a(f'<line x1="{x+16}" x2="{x+w-16}" y1="{y+30}" y2="{y+30}" stroke="url(#rainH)" stroke-opacity=".35"/>')
    label(x+18, y+21, title, size=12, fill="#e6f1fa", w=700, anchor="start", ls=3)


# ================= late-80s hi-fi, interactive =================
INK = "#c3c6ca"; VFD = "#6ff5e4"; AMB = "#ffb44a"
def label(x, y, t, size=11, fill=None, w=600, anchor="middle", ls=1.6, op=1, extra=""):
    f = fill or INK
    if f in ("#c9d6e3", "#e6f1fa", "#8fa3b5", "#6f8496", "#e8f3fb", "#8796a5", "#eafaff", "#7d8c9b"): f = INK
    a(f'<text x="{x}" y="{y}" font-size="{size}" font-weight="{w}" fill="{f}" text-anchor="{anchor}" letter-spacing="{ls}" opacity="{op}" {extra}>{t}</text>')
def vlabel(x, y, t, size=11, fill=VFD, anchor="middle", ls=2, w=500, extra=""):
    a(f'<text x="{x}" y="{y}" font-size="{size}" font-weight="{w}" fill="{fill}" text-anchor="{anchor}" letter-spacing="{ls}" filter="url(#vfdglow)" {extra}>{t}</text>')

def knob(cx, cy, r, p, lab=None, show_value=False):
    d0, d1 = -135, 135
    a(f'<g class="knob" data-p="{p}" data-cx="{cx}" data-cy="{cy}" data-r="{r}">')
    a(f'<circle cx="{cx}" cy="{cy}" r="{r*1.45}" fill="#000" opacity="0"/>')  # hit area
    for i in range(11):
        dd = d0 + (d1-d0)*i/10
        x0, y0 = pt(cx, cy, r*1.18, dd); x1, y1 = pt(cx, cy, r*(1.32 if i % 5 == 0 else 1.25), dd)
        a(f'<path d="M{x0:.1f},{y0:.1f}L{x1:.1f},{y1:.1f}" stroke="{INK}" stroke-width="{1.4 if i%5==0 else .9}"/>')
    a(f'<ellipse cx="{cx+r*.06}" cy="{cy+r*.2}" rx="{r*1.04}" ry="{r*1.02}" fill="#000" opacity=".45" filter="url(#soft)"/>')
    a(f'<circle cx="{cx}" cy="{cy}" r="{r*1.05}" fill="#0c0d0e"/>')
    a(f'<circle cx="{cx}" cy="{cy}" r="{r}" fill="url(#skirt)"/>')
    n = int(r * 3)
    t = []
    for i in range(n):
        x0, y0 = pt(cx, cy, r*0.9, i*360/n); x1, y1 = pt(cx, cy, r*0.995, i*360/n)
        t.append(f"M{x0:.1f},{y0:.1f}L{x1:.1f},{y1:.1f}")
    a(f'<g class="rot" transform="rotate(0 {cx} {cy})"><path d="{"".join(t)}" stroke="#000" stroke-opacity=".35" stroke-width="{max(.5,r*0.025):.2f}"/></g>')
    a(f'<circle cx="{cx}" cy="{cy}" r="{r*0.88}" fill="url(#cap)"/>')
    for i in range(1, 12):
        a(f'<circle cx="{cx}" cy="{cy}" r="{r*0.88*i/12:.2f}" fill="none" stroke="#fff" stroke-opacity="{.05 if i%2 else .02}" stroke-width=".7"/>')
    a(f'<path d="M{cx-r*.88},{cy} A{r*.88},{r*.88} 0 0 1 {cx+r*.88},{cy}" fill="none" stroke="#fff" stroke-opacity=".12" stroke-width="1"/>')
    a(f'<circle cx="{cx}" cy="{cy}" r="{r*0.88}" fill="url(#spec)"/>')
    a(f'<g class="rot" transform="rotate(0 {cx} {cy})">')
    if r >= 40:
        a(f'<circle cx="{cx}" cy="{cy-r*0.7:.1f}" r="{r*0.07:.1f}" fill="#ff3b2f" filter="url(#glowsm)"/>')
    else:
        a(f'<path d="M{cx},{cy-r*0.35:.1f}L{cx},{cy-r*0.85:.1f}" stroke="#e9ecef" stroke-width="{max(1.6,r*0.07):.1f}" stroke-linecap="round"/>')
    a('</g>')
    if r >= 40:
        a(f'<circle cx="{cx}" cy="{cy}" r="{r*0.42}" fill="none" stroke="#000" stroke-opacity=".18" stroke-width="2"/>')
    a('</g>')
    if lab:
        label(cx, cy + r*1.32 + 15, lab, size=10.5 if r < 30 else 12, w=600)
    if show_value:
        label(cx, cy + r*1.32 + 29, "", size=10, fill="#878b90", w=500, ls=.6, extra=f'class="kv" data-p="{p}"')

def fader(x, ytop, h, p, lab=None):
    a(f'<g class="fader" data-p="{p}" data-top="{ytop}" data-h="{h}">')
    a(f'<rect x="{x-22}" y="{ytop-12}" width="44" height="{h+24}" fill="#000" opacity="0"/>')
    a(f'<rect x="{x-4}" y="{ytop}" width="8" height="{h}" rx="1.5" fill="#0b0c0e" stroke="#fff" stroke-opacity=".12" stroke-width=".8"/>')
    for i in range(11):
        yy = ytop + 6 + (h-12)*i/10
        a(f'<line x1="{x-20}" x2="{x-12}" y1="{yy:.1f}" y2="{yy:.1f}" stroke="{INK}" stroke-width="{1.3 if i%5==0 else .8}"/>')
        a(f'<line x1="{x+12}" x2="{x+20}" y1="{yy:.1f}" y2="{yy:.1f}" stroke="{INK}" stroke-width="{1.3 if i%5==0 else .8}"/>')
    yv = ytop + h
    a(f'<g class="cap" transform="translate(0 0)">')
    a(f'<rect x="{x-15}" y="{yv-8:.1f}" width="30" height="22" rx="2" fill="#000" opacity=".5" filter="url(#soft)"/>')
    a(f'<rect x="{x-15}" y="{yv-11:.1f}" width="30" height="22" rx="2" fill="url(#fadercap)" stroke="#2a2d31" stroke-width=".8"/>')
    a(f'<rect x="{x-15}" y="{yv-1:.1f}" width="30" height="2" fill="#e9ecef"/>')
    a('</g></g>')
    if lab:
        label(x, ytop + h + 22, lab, size=11)

def selector(x, y, kinds, p, values=None, bw=34, bh=26):
    values = values or list(range(len(kinds)))
    for i, kd in enumerate(kinds):
        bx = x + i*(bw+4)
        v = values[i]
        a(f'<g class="btn" data-p="{p}" data-v="{v}">')
        a(f'<circle class="led" data-on="{AMB}" data-off="#3b2c1c" cx="{bx+bw/2}" cy="{y-5}" r="2.6" fill="#3b2c1c"/>')
        a(f'<rect x="{bx}" y="{y+2}" width="{bw}" height="{bh-4}" rx="2" fill="#000" opacity=".45" filter="url(#soft)"/>')
        a(f'<rect class="face" x="{bx}" y="{y}" width="{bw}" height="{bh-4}" rx="2" fill="url(#btn)" stroke="#0e0f10" stroke-width=".8"/>')
        a(f'<rect x="{bx+1}" y="{y+1}" width="{bw-2}" height="1.2" fill="#fff" opacity=".12"/>')
        if kd.startswith("T:"):
            label(bx+bw/2, y+bh/2+2, kd[2:], size=10.5, w=600, ls=.4)
        else:
            d = wave_glyph(kd, bx+9, y+6, bw-18, bh-16)
            a(f'<path d="{d}" fill="none" stroke="{INK}" stroke-width="1.4" stroke-linejoin="round"/>')
        a('</g>')

def led_button(x, y, w, h, text, p=None, v=None, color="#57ff8a", bid=None):
    attrs = f'data-p="{p}" data-v="{v}"' if p is not None else ""
    ida = f'id="{bid}"' if bid else ""
    a(f'<g class="btn" {attrs} {ida}>')
    a(f'<circle class="led" data-on="{color}" data-off="#22302a" cx="{x+w/2}" cy="{y-6}" r="2.8" fill="#22302a"/>')
    a(f'<rect x="{x}" y="{y+3}" width="{w}" height="{h-6}" rx="2" fill="#000" opacity=".5" filter="url(#soft)"/>')
    a(f'<rect class="face" x="{x}" y="{y}" width="{w}" height="{h-6}" rx="2" fill="url(#btn)" stroke="#0e0f10" stroke-width=".8"/>')
    a(f'<rect x="{x+1}" y="{y+1}" width="{w-2}" height="1.2" fill="#fff" opacity=".12"/>')
    label(x+w/2, y+(h-6)/2+4, text, size=11, ls=1.4)
    a('</g>')

def section(x, y, w, h, title):
    a(f'<rect x="{x}" y="{y}" width="{w}" height="{h}" fill="none" stroke="#000" stroke-opacity=".6" stroke-width="1"/>')
    a(f'<rect x="{x+1}" y="{y+1}" width="{w}" height="{h}" fill="none" stroke="#fff" stroke-opacity=".07" stroke-width="1"/>')
    a(f'<rect x="{x+w/2 - len(title)*5.6 - 12}" y="{y-8}" width="{len(title)*11.2+24}" height="16" fill="url(#chassisflat)"/>')
    label(x+w/2, y+5, title, size=11.5, w=700, ls=3.2)
# ---------------------------------------------------------------- document
rs = "".join(f'<stop offset="{i/(len(RAIN)-1):.2f}" stop-color="{c}"/>' for i, c in enumerate(RAIN))
a(f'''<!DOCTYPE html><html><head><meta charset="utf-8"><style>
@font-face{{font-family:Geist;src:url(data:font/woff2;base64,{B64}) format("woff2");font-weight:100 900}}
html,body{{margin:0;background:#06080b;height:100%;overflow:hidden}} body{{display:flex;align-items:center;justify-content:center}} svg{{display:block;font-family:Geist,sans-serif;width:100vw;height:100vh;user-select:none;-webkit-user-select:none}} .knob,.fader,.btn,.key{{cursor:pointer}} .knob{{cursor:ns-resize}} #start{{position:fixed;left:50%;bottom:18px;transform:translateX(-50%);font:600 12px Geist,sans-serif;letter-spacing:2px;color:#6ff5e4;background:#0a0c0dcc;padding:8px 16px;border:1px solid #2a2d30;border-radius:3px;text-transform:uppercase;pointer-events:none}}
</style></head><body>
<svg id="panel" preserveAspectRatio="xMidYMid meet" width="{W}" height="{H}" viewBox="0 0 {W} {H}" xmlns="http://www.w3.org/2000/svg">
<defs>
<linearGradient id="rainH" x1="0" x2="1">{rs}</linearGradient><linearGradient id="rainW" gradientUnits="userSpaceOnUse" x1="112" x2="1228" y1="0" y2="0">{rs}</linearGradient>
<radialGradient id="room" cx=".5" cy=".35" r=".8"><stop offset="0" stop-color="#2a2622"/><stop offset="1" stop-color="#0a0908"/></radialGradient><linearGradient id="chassisflat" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#282a2d"/><stop offset="1" stop-color="#26282a"/></linearGradient><filter id="vfdglow" x="-20%" y="-50%" width="140%" height="200%"><feGaussianBlur stdDeviation="1.4" result="b"/><feMerge><feMergeNode in="b"/><feMergeNode in="b"/><feMergeNode in="SourceGraphic"/></feMerge></filter><pattern id="mesh" width="4" height="4" patternUnits="userSpaceOnUse"><rect width="4" height="4" fill="none"/><path d="M0,0H4M0,0V4" stroke="#000" stroke-opacity=".55" stroke-width=".8"/></pattern><radialGradient id="spec" cx=".5" cy=".5" r=".5"><stop offset=".55" stop-color="#fff" stop-opacity="0"/><stop offset="1" stop-color="#000" stop-opacity=".22"/></radialGradient>
<linearGradient id="chassis" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#3a3c3f"/><stop offset=".04" stop-color="#2a2c2f"/><stop offset=".6" stop-color="#232527"/><stop offset="1" stop-color="#1b1c1e"/></linearGradient>
<pattern id="brush" width="400" height="3" patternUnits="userSpaceOnUse"><rect width="400" height="3" fill="none"/><line x1="0" x2="400" y1="1" y2="1" stroke="#fff" stroke-opacity=".035"/><line x1="0" x2="260" y1="2.5" y2="2.5" stroke="#000" stroke-opacity=".18"/></pattern>
<linearGradient id="cheek" x1="0" x2="1"><stop offset="0" stop-color="#0d0e0f"/><stop offset=".35" stop-color="#26282a"/><stop offset=".55" stop-color="#34363a"/><stop offset=".8" stop-color="#1c1d1f"/><stop offset="1" stop-color="#0a0b0c"/></linearGradient><pattern id="grain" width="34" height="90" patternUnits="userSpaceOnUse"><path d="M3,0 C6,30 2,60 5,90 M11,0 C14,25 9,55 13,90 M19,0 C17,35 22,60 18,90 M27,0 C30,30 25,70 29,90" stroke="#000" stroke-opacity="0" fill="none" stroke-width="1.1"/></pattern>
<linearGradient id="well" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#0d131a"/><stop offset="1" stop-color="#111922"/></linearGradient>
<radialGradient id="recess" cx=".5" cy=".45" r=".5"><stop offset=".7" stop-color="#05080b"/><stop offset="1" stop-color="#05080b" stop-opacity="0"/></radialGradient>
<radialGradient id="skirt" cx=".4" cy=".3" r=".8"><stop offset="0" stop-color="#3d4043"/><stop offset=".6" stop-color="#1c1e20"/><stop offset="1" stop-color="#0b0c0d"/></radialGradient>
<linearGradient id="skirtshine" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#fff" stop-opacity=".18"/><stop offset=".45" stop-color="#fff" stop-opacity="0"/><stop offset="1" stop-color="#000" stop-opacity=".3"/></linearGradient>
<linearGradient id="cap" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#4a4d51"/><stop offset=".3" stop-color="#2e3033"/><stop offset=".5" stop-color="#45484c"/><stop offset=".72" stop-color="#26282b"/><stop offset="1" stop-color="#383b3e"/></linearGradient>
<linearGradient id="fadercap" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#4b4e52"/><stop offset=".48" stop-color="#2a2c2f"/><stop offset=".52" stop-color="#1a1b1d"/><stop offset="1" stop-color="#2c2e31"/></linearGradient>
<linearGradient id="btnon" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#46494d"/><stop offset="1" stop-color="#2c2e31"/></linearGradient><linearGradient id="btn" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#3a3d40"/><stop offset="1" stop-color="#222427"/></linearGradient>
<linearGradient id="btnon" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#14465a"/><stop offset="1" stop-color="#0b2230"/></linearGradient>
<linearGradient id="glass" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#05110f"/><stop offset=".5" stop-color="#030a09"/><stop offset="1" stop-color="#061412"/></linearGradient>
<linearGradient id="glare" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#fff" stop-opacity=".09"/><stop offset=".35" stop-color="#fff" stop-opacity="0"/></linearGradient>
<linearGradient id="white" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#cfd5da"/><stop offset=".12" stop-color="#f4f6f7"/><stop offset=".9" stop-color="#e9edf0"/><stop offset="1" stop-color="#b9c1c8"/></linearGradient>
<linearGradient id="black" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#05070a"/><stop offset=".8" stop-color="#1b2229"/><stop offset=".86" stop-color="#3a444e"/><stop offset="1" stop-color="#0c1014"/></linearGradient>
<linearGradient id="wheel" x1="0" y1="0" x2="1" y2="0"><stop offset="0" stop-color="#0b0f13"/><stop offset=".5" stop-color="#3a444e"/><stop offset="1" stop-color="#0b0f13"/></linearGradient>
<filter id="glow" x="-50%" y="-50%" width="200%" height="200%"><feGaussianBlur stdDeviation="3.2" result="b"/><feMerge><feMergeNode in="b"/><feMergeNode in="SourceGraphic"/></feMerge></filter>
<filter id="glowsm" x="-50%" y="-50%" width="200%" height="200%"><feGaussianBlur stdDeviation="1.6" result="b"/><feMerge><feMergeNode in="b"/><feMergeNode in="SourceGraphic"/></feMerge></filter>
<filter id="bloom" x="-10%" y="-60%" width="120%" height="220%"><feGaussianBlur stdDeviation="9"/></filter>
<filter id="soft"><feGaussianBlur stdDeviation="3"/></filter>
</defs>
<rect width="{W}" height="{H}" fill="url(#room)"/>
<ellipse cx="800" cy="975" rx="760" ry="22" fill="#000" opacity=".8" filter="url(#bloom)"/>
''')
# chassis
a('<rect x="58" y="28" width="1484" height="940" rx="22" fill="url(#chassis)"/>')
a('<rect x="58" y="28" width="1484" height="940" rx="22" fill="url(#brush)"/>')
a('<rect x="58.5" y="28.5" width="1483" height="939" rx="22" fill="none" stroke="#fff" stroke-opacity=".07"/>')
for cx in (24, 1542):
    a(f'<rect x="{cx}" y="20" width="34" height="956" rx="12" fill="url(#cheek)"/>')
    a(f'<rect x="{cx+.5}" y="20.5" width="33" height="955" rx="12" fill="none" stroke="#fff" stroke-opacity=".15"/>')

# header
a('<rect x="58" y="28" width="1484" height="4" fill="#fff" opacity=".08"/>')
label(92, 64, "HALCYON", size=24, w=700, anchor="start", ls=9)
label(92, 86, "DIGITAL CONTROLLED POLYPHONIC SYNTHESIZER  ·  DS-6", size=9.5, w=500, anchor="start", ls=2.6, fill="#9a9ea3")
label(470, 62, "SYMP", size=12, w=800, anchor="start", ls=5)
a('<rect x="556" y="42" width="440" height="56" rx="3" fill="#121416"/>')
a('<g id="pdisp" style="cursor:pointer">')
a('<rect x="562" y="47" width="428" height="46" rx="2" fill="url(#glass)"/>')
vlabel(580, 79, "A-01", size=19, w=500, anchor="start", ls=2, extra='id="pnum"')
vlabel(650, 79, "HALCYON PAD", size=19, w=400, anchor="start", ls=3.5, extra='id="pname"')
vlabel(970, 63, "POLY", size=9, fill=AMB, anchor="end", ls=2, extra='id="vmode"')
vlabel(970, 84, "CH 1", size=9, fill=AMB, anchor="end", ls=2, extra='id="midich"')
a('<rect x="562" y="47" width="428" height="46" rx="2" fill="url(#mesh)" opacity=".5"/>')
a('<rect x="562" y="47" width="428" height="46" rx="2" fill="url(#glare)"/>')
a('<rect id="pprev" x="562" y="47" width="70" height="46" fill="#000" opacity="0"/>')
a('<rect id="pnext" x="632" y="47" width="358" height="46" fill="#000" opacity="0"/>')
a('</g>')
led_button(1030, 58, 110, 40, "POLY", 44, 0)
led_button(1150, 58, 120, 40, "UNISON", 44, 1)
led_button(1280, 58, 100, 40, "SOLO", 44, 2)
led_button(1390, 58, 120, 40, "LOAD", color=AMB, bid="load")

# hero display
X0, Y0, DW, DH = 92, 116, 1416, 210
a(f'<rect x="{X0-8}" y="{Y0-8}" width="{DW+16}" height="{DH+16}" rx="4" fill="#141618"/>')
a(f'<rect x="{X0}" y="{Y0}" width="{DW}" height="{DH}" rx="3" fill="url(#glass)"/>')
for i in range(1, 16):
    a(f'<line x1="{X0+DW*i/16:.1f}" x2="{X0+DW*i/16:.1f}" y1="{Y0+8}" y2="{Y0+DH-8}" stroke="#6ff5e4" stroke-opacity=".06"/>')
for i in range(1, 6):
    a(f'<line x1="{X0+8}" x2="{X0+DW-8}" y1="{Y0+DH*i/6:.1f}" y2="{Y0+DH*i/6:.1f}" stroke="#6ff5e4" stroke-opacity=".06"/>')
a('<g id="waves">')
for k in (1, 2):
    a(f'<path id="w{k}g" stroke="url(#rainW)" stroke-width="2" fill="none" opacity=".28" filter="url(#glowsm)"/>')
    a(f'<path id="w{k}b" stroke="url(#rainW)" stroke-width="10" fill="none" opacity=".35" filter="url(#bloom)"/>')
    a(f'<path id="w{k}" stroke="url(#rainW)" stroke-width="3" fill="none" filter="url(#glow)"/>')
    a(f'<path id="w{k}c" stroke="#fff" stroke-width="1" fill="none" opacity=".75"/>')
a('</g>')
vlabel(X0+22, Y0+26, "DCO 1", size=10.5, anchor="start", ls=3)
vlabel(X0+22, Y0+114, "DCO 2", size=10.5, fill="#8cffb4", anchor="start", ls=3, extra='id="d2lbl"')
vlabel(X0+DW-22, Y0+26, "CHORUS  II", size=10.5, fill=AMB, anchor="end", ls=3, extra='id="chlbl"')
for v in range(6):
    for sgi in range(10):
        col = "#ff5a4a" if sgi >= 8 else (AMB if sgi >= 6 else VFD)
        a(f'<rect class="seg" id="m{v}_{sgi}" x="{X0+DW-226+sgi*20}" y="{Y0+58+v*18:.1f}" width="16" height="11" fill="{col}" opacity=".1"/>')
vlabel(X0+DW-226, Y0+DH-22, "VOICE  1  -  6", size=9.5, anchor="start", ls=3)
vlabel(X0+DW-226, Y0+48, "", size=9.5, fill=AMB, anchor="start", ls=2, extra='id="status"')
a(f'<line x1="{X0+DW-250}" x2="{X0+DW-250}" y1="{Y0+16}" y2="{Y0+DH-16}" stroke="#6ff5e4" stroke-opacity=".12"/>')
a(f'<rect x="{X0}" y="{Y0}" width="{DW}" height="{DH}" rx="3" fill="url(#mesh)" opacity=".45" pointer-events="none"/>')
a(f'<rect x="{X0}" y="{Y0}" width="{DW}" height="{DH}" rx="3" fill="url(#glare)" pointer-events="none"/>')

# control deck
SY, SH = 346, 356
section(92, SY, 236, SH, "DCO 1")
selector(112, SY+48, ["T:16", "T:8", "T:4", "T:2"], 0, bw=44)
selector(112, SY+84, ["noise", "sq", "pulse", "saw"], 1, bw=44)
knob(162, SY+186, 34, 2, "TUNE", True)
knob(126, SY+290, 20, 3, "LFO")
knob(200, SY+290, 20, 4, "ENV")
knob(276, SY+186, 20, 12, "DYN")

section(340, SY, 236, SH, "DCO 2")
selector(360, SY+48, ["T:16", "T:8", "T:4", "T:2"], 5, bw=44)
selector(360, SY+84, ["noise", "sq", "pulse", "saw"], 6, bw=44)
selector(360, SY+120, ["off", "sync", "sync2", "xmod"], 7, bw=44)
knob(410, SY+196, 28, 8, "TUNE", True)
knob(514, SY+196, 28, 9, "FINE", True)
knob(374, SY+306, 18, 10, "LFO")
knob(452, SY+306, 18, 11, "ENV")
knob(530, SY+306, 18, 13, "MODE", True)

section(588, SY, 176, SH, "MIX")
fader(634, SY+50, 190, 14, "DCO 1")
fader(718, SY+50, 190, 15, "DCO 2")
knob(634, SY+318, 14, 16, None); label(658, SY+322, "ENV", size=10, anchor="start", ls=2)
knob(718, SY+318, 14, 18, None); label(742, SY+322, "", size=10, anchor="start", ls=1, extra='class="kv" data-p="18"')

section(776, SY, 318, SH, "FILTER")
knob(890, SY+152, 64, 20, "CUTOFF", True)
knob(1026, SY+110, 32, 21, "RES", True)
knob(1026, SY+222, 24, 23, "ENV")
knob(822, SY+300, 17, 24, "KEY")
knob(888, SY+300, 17, 22, "LFO")
knob(954, SY+300, 17, 25, "DYN")
selector(990, SY+288, ["T:0", "T:1", "T:2", "T:3"], 19, bw=21, bh=22)
label(1036, SY+336, "HPF", size=11)

section(1106, SY, 410, SH, "ENVELOPES")
label(1206, SY+52, "ENV 1", size=10.5, w=700, ls=3)
label(1416, SY+52, "ENV 2", size=10.5, w=700, ls=3)
a(f'<path id="env1shape" d="" stroke="#c3c6ca" stroke-width="1.4" fill="none"/>')
a(f'<path id="env2shape" d="" stroke="#c3c6ca" stroke-width="1.4" fill="none"/>')
for i, (lab, p) in enumerate([("A", 34), ("D", 35), ("S", 36), ("R", 37)]):
    fader(1146 + i*42, SY+108, 182, p, lab)
for i, (lab, p) in enumerate([("A", 39), ("D", 40), ("S", 41), ("R", 42)]):
    fader(1352 + i*42, SY+108, 182, p, lab)
a(f'<line x1="1312" x2="1312" y1="{SY+50}" y2="{SY+SH-20}" stroke="#000" stroke-opacity=".3"/><line x1="1313" x2="1313" y1="{SY+50}" y2="{SY+SH-20}" stroke="#fff" stroke-opacity=".05"/>')

LY = 714
section(92, LY, 236, 84, "LFO")
selector(108, LY+42, ["rand", "sq", "tri"], 31, bw=36, bh=26)
knob(256, LY+52, 18, 33, None)
knob(300, LY+52, 14, 32, None)
label(300, LY+20, "DELAY", size=10, ls=2)
label(250, LY+20, "RATE", size=10, ls=2)
section(340, LY, 236, 84, "CHORUS")
led_button(360, LY+40, 60, 32, "OFF", 30, 0, AMB)
led_button(428, LY+40, 60, 32, "I", 30, 1, AMB)
led_button(496, LY+40, 60, 32, "II", 30, 2, AMB)
section(1106, LY, 410, 84, "AMP")
led_button(1124, LY+40, 82, 32, "GATE", 29, 0)
led_button(1214, LY+40, 82, 32, "ENV 2", 29, 1)
knob(1356, LY+50, 18, 27, None)
label(1384, LY+56, "LEVEL", size=10, anchor="start", ls=2)
knob(1462, LY+50, 18, 48, None)
label(1462, LY+20, "VOL", size=10, ls=2)
section(588, LY, 506, 84, "PERFORM")
knob(640, LY+52, 18, 45, None); label(668, LY+57, "GLIDE", size=10, anchor="start", ls=2)
knob(770, LY+52, 18, 47, None); label(798, LY+57, "DETUNE", size=10, anchor="start", ls=2)
knob(910, LY+52, 18, 49, None); label(938, LY+57, "TOUCH VIB", size=10, anchor="start", ls=2)
knob(1040, LY+52, 14, 46, None); label(1040, LY+20, "BEND", size=10, ls=2)

# keyboard
KY, KH = 812, 140
a(f'<rect x="92" y="{KY-6}" width="1424" height="{KH+12}" rx="2" fill="#141618"/>')
for i, (wx, wid) in enumerate([(116, "bend"), (168, "mod")]):
    a(f'<g id="{wid}wheel" style="cursor:ns-resize">')
    a(f'<rect x="{wx}" y="{KY+10}" width="34" height="{KH-20}" rx="8" fill="#020305" stroke="#1d2731"/>')
    a(f'<rect x="{wx+5}" y="{KY+16}" width="24" height="{KH-32}" rx="6" fill="url(#wheel)"/>')
    for j in range(14):
        yy = KY+20 + j*(KH-40)/13
        a(f'<line x1="{wx+6}" x2="{wx+28}" y1="{yy:.1f}" y2="{yy:.1f}" stroke="#000" stroke-opacity=".45"/>')
    a(f'<rect id="{wid}ind" x="{wx+5}" y="0" width="24" height="4" fill="#d9dcdf" filter="url(#glowsm)"/>')
    a('</g>')
KX0, KX1 = 222, 1508
whites = 36
ww = (KX1-KX0)/whites
WHITE_STEPS = [0, 2, 4, 5, 7, 9, 11]
BASE = 36
a('<g id="keys">')
for i in range(whites):
    x = KX0 + i*ww
    note = BASE + 12*(i//7) + WHITE_STEPS[i % 7]
    a(f'<g class="key" data-note="{note}"><rect x="{x+.6:.1f}" y="{KY}" width="{ww-1.2:.1f}" height="{KH}" rx="3" fill="url(#white)"/>')
    a(f'<rect class="lit" x="{x+.6:.1f}" y="{KY}" width="{ww-1.2:.1f}" height="{KH}" rx="3" fill="#6ff5e4" opacity="0"/>')
    a(f'<rect class="lit2" x="{x+4:.1f}" y="{KY+KH-10}" width="{ww-8:.1f}" height="3" rx="1.5" fill="#6ff5e4" opacity="0" filter="url(#glow)"/></g>')
for i in range(whites):
    if i % 7 in (0, 1, 3, 4, 5) and i < whites-1:
        x = KX0 + (i+1)*ww - ww*0.31
        note = BASE + 12*(i//7) + WHITE_STEPS[i % 7] + 1
        a(f'<rect x="{x+1:.1f}" y="{KY+2}" width="{ww*0.62:.1f}" height="{KH*0.6+4:.1f}" rx="3" fill="#000" opacity=".5" filter="url(#soft)" pointer-events="none"/>')
        a(f'<g class="key" data-note="{note}"><rect x="{x:.1f}" y="{KY}" width="{ww*0.62:.1f}" height="{KH*0.6:.1f}" rx="3" fill="url(#black)"/>')
        a(f'<rect class="lit" x="{x:.1f}" y="{KY}" width="{ww*0.62:.1f}" height="{KH*0.6:.1f}" rx="3" fill="#6ff5e4" opacity="0"/>')
        a(f'<rect class="lit2" x="{x+3:.1f}" y="{KY+KH*0.6-8:.1f}" width="{ww*0.62-6:.1f}" height="2.5" rx="1.2" fill="#6ff5e4" opacity="0" filter="url(#glow)"/></g>')
a('</g>')
a(f'<rect x="{KX0}" y="{KY}" width="{KX1-KX0}" height="8" fill="#000" opacity=".55" pointer-events="none"/>')
a('</svg>')
a('<input type="file" id="file" accept=".syx,.SYX" multiple style="display:none">')
a('<div id="start">Click or press a key to start audio</div>')
a('<script>const WASM_B64="' + WASMB64 + '";</script>')
a('<script>' + open(sys.argv[4]).read() + '</script>')
a('</body></html>')
open(OUT, "w").write("".join(o))
