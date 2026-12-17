"""Authoring only: uv run --with fonttools scripts/symp_panels.py.
The checked-in SVGs contain all static ink, panel components, and control anchors.
Font outlines keep the silkscreen independent of host fonts and DPI.
"""
from fontTools.ttLib import TTFont
from fontTools.pens.svgPathPen import SVGPathPen
from pathlib import Path
from math import sin,cos,pi
from html import escape
import os

root=Path(__file__).resolve().parents[1]
assets=root/'crates/moan-studio/assets'
fonts=Path(os.environ.get('SYMP_FONTS','/System/Library/Fonts/Supplemental'))
faces=[TTFont(fonts/(name+'.ttf')) for name in ['Arial Narrow Bold','Arial Black','Courier New Bold']]
ink='#f2ede2'
ivory='#dfd1ba'
orange='#ff922c'
black='#111113'
defs=[]
parts=[]
overlay=[]
glyphs=set()
def rect(x,y,w,h,col,r=0,stroke='none',sw=1):
    parts.append(f'<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="{r}" fill="{col}" stroke="{stroke}" stroke-width="{sw}"/>')
def circle(x,y,r,col):
    parts.append(f'<circle cx="{x}" cy="{y}" r="{r}" fill="{col}"/>')
def path(d,col,sw=1,fill='none'):
    parts.append(f'<path d="{d}" stroke="{col}" stroke-width="{sw}" fill="{fill}"/>')
def mark(kind,i,x,y,r=15):
    parts.append(f'<g data-kind="{kind}" data-index="{i}" data-x="{x}" data-y="{y}" data-r="{r}"/>')
def txt(x,y,s,size=15,col=ink,style=0,width=None,align='middle',out=parts):
    f=faces[style];em=f['head'].unitsPerEm
    letters=[];a=0
    for ch in s:
        name=f.getBestCmap()[ord(ch)]
        ref=f'g{style}_{ord(ch)}'
        if ref not in glyphs:
            pen=SVGPathPen(f.getGlyphSet())
            f.getGlyphSet()[name].draw(pen)
            defs.append(f'<path id="{ref}" d="{pen.getCommands()}"/>')
            glyphs.add(ref)
        letters.append(f'<use xlink:href="#{ref}" x="{a}"/>')
        a+=f['hmtx'][name][0]+(32 if style==0 else -50 if style==1 else 0)
    h=size/em;w=width/a if width else h
    x-=w*a/2 if align=='middle' else 0
    slant='skewX(-19)' if style==1 else ''
    out.append(f'<g aria-label="{escape(s)}" fill="{col}" transform="translate({x:.2f} {y+size*.35:.2f}) {slant} scale({w:.6f} {-h:.6f})">{"".join(letters)}</g>')
def use(name,x,y,k=1,out=parts):
    out.append(f'<use xlink:href="#{name}" transform="translate({x} {y}) scale({k})"/>')
def gradient(id,colors,rad=False):
    tag='radialGradient' if rad else 'linearGradient'
    attr='cx=".38" cy=".25" r=".78"' if rad else 'x2="0" y2="1"'
    stops=''.join(f'<stop offset="{v}" stop-color="#{col}"/>' for v,col in colors)
    defs.append(f'<{tag} id="{id}" {attr}>{stops}</{tag}>')
def start(name,h,base,edge,cheeks=False):
    global model,height
    model=name;height=h
    parts.clear();overlay.clear();glyphs.clear();defs.clear()
    gradient('panel',[(0,'88827c'),(.009,'4a4948'),(.02,base),(.42,edge),(.96,base),(.995,'0d0d0f'),(1,'55504c')])
    gradient('cap',[(0,'bebdb7'),(.06,'726f69'),(.22,'555451'),(.61,'343331'),(.96,'171718'),(1,'625e5a')])
    gradient('rim',[(0,'ede1ca'),(.1,'696561'),(.28,'262625'),(.64,'161617'),(.93,'050506'),(1,'504f50')])
    gradient('button',[(0,'adacab'),(.16,'555455'),(.75,'3b3a3b'),(.88,'242425'),(1,'111112')])
    gradient('bolt',[(0,'ffffff'),(.27,'b7b3ac'),(.72,'232323'),(.91,'100f0e'),(1,'827a72')],True)
    gradient('red',[(0,'ffffff'),(.18,'ffefe5'),(.52,'ff4320'),(.82,'cd1009'),(1,'460603')],True)
    gradient('ruby',[(0,'ff8175'),(.04,'af3930'),(.21,'7f1e1b'),(.89,'540504'),(1,'a72318')])
    defs.append('''<radialGradient id="shadow"><stop offset=".48" stop-opacity=".94"/><stop offset=".76" stop-opacity=".51"/><stop offset="1" stop-opacity="0"/></radialGradient>
    <radialGradient id="fire"><stop stop-color="#ff2c14" stop-opacity=".84"/><stop offset="1" stop-color="#ff1800" stop-opacity="0"/></radialGradient>
    <linearGradient id="glaze" x2="0" y2="1"><stop stop-color="white" stop-opacity=".66"/><stop offset=".13" stop-color="#000" stop-opacity=".19"/><stop offset=".7" stop-opacity="0"/><stop offset=".86" stop-color="#fff" stop-opacity=".19"/><stop offset="1" stop-opacity=".64"/></linearGradient>
    <pattern id="dots" width="3" height="3" patternUnits="userSpaceOnUse"><path d="M0 3V0H3" stroke="#000" stroke-opacity=".26" fill="none"/></pattern>
    <g id="screw"><circle cy="3" r="15" fill="url(#shadow)"/><circle r="9" fill="url(#bolt)" stroke="#080706"/><path d="M-6 0H6M0 -6V6" transform="rotate(-24)" stroke="black" stroke-width="3"/></g>
    <g id="lamp"><circle r="13" fill="url(#fire)"/><circle r="6" fill="url(#red)"/></g>
    <g id="off"><circle r="8" fill="#0b0908" stroke="#55504b"/><circle r="5" fill="#440e09"/><circle cx="-1.7" cy="-2" r="1.5" fill="#985851"/></g>''')
    parts.append('<g id="knob">')
    circle(4,9,31,'url(#shadow)');circle(0,2,20,'#050506');circle(0,0,19,'url(#rim)')
    for i in range(32):
        parts.append(f'<path d="M0 -18V-14" stroke="#080808" stroke-width="1.6" transform="rotate({i*11.25})"/>')
    circle(0,-1,15.8,'url(#cap)')
    for i in range(72):
        a=i*pi/36
        path(f'M0 -1l{15*cos(a):.2f} {15*sin(a):.2f}',f'rgba(255,251,231,{.16*abs(cos(a+.82))**12:.3f})',1.36)
    parts.append('</g>')
    defs.append(''.join(parts));parts.clear()
    rect(0,0,1448,h,'#090909',9)
    off=33 if cheeks else 2
    if cheeks:
        for x in [2,1416]:
            rect(x,3,30,h-6,'url(#ruby)',6)
            for j in range(2,30,3):path(f'M{x+j} 8v{h-16}','#50100e',.72)
    rect(off,3,1448-2*off,h-6,'url(#panel)',9,'#5d5955',1.5)
    path(f'M{off+8} 5H{1440-off}','#c5bfb4',1.1)
    for x in (off+19,1429-off):
        for y in [23,h-24]:use('screw',x,y)
def finish():
    svg=f'<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="1448" height="{height}" viewBox="0 0 1448 {height}">\n<defs>\n'+'\n'.join(defs)+'</defs>\n'+'\n'.join(parts)+'\n<g id="preview">\n'+'\n'.join(overlay)+'</g>\n</svg>'
    (assets/f'symp-{model}.svg').write_text(svg)
def led(x,y,on=True):
    use('off',x,y)
    if on:use('lamp',x,y,out=overlay)
def frame(x,y,w,h,title='',light=False,col=ink):
    gap=len(title)*9+17+(18 if light else 0) if title else 0
    path(f'M{x+gap} {y}H{x+w-9}q9 0 9 9v{h-18}q0 9-9 9H{x+9}q-9 0-9-9V{y+9}q0-9 9-9',col,1.35)
    if title:
        if light:led(x+18,y,True);use('lamp',x+18,y)
        txt(x+(34 if light else 14),y,title,17,col,0,len(title)*8.25,'start')
def knob(i,x,y,label,r=19,color=None,kind='param',norm=.5):
    mark(kind,i,x,y,r)
    k=r/19
    for j in range(31):
        a=(.75+j*.05)*pi
        v=r+4;u=v+(6 if j%5==0 else 2.7)*min(1.3,k)
        path(f'M{x+v*cos(a):.1f} {y+v*sin(a):.1f}L{x+u*cos(a):.1f} {y+u*sin(a):.1f}',ink,1.65 if j%5==0 else 1)
    use('knob',x,y,k)
    if color:
        circle(x,y-k,r*.77,color);circle(x,y-k,r*.77,'url(#glaze)')
    if label:txt(x,y+r+19,label,13.5)
    a=(.75+1.5*norm)*pi
    overlay.append(f'<path d="M{x} {y}l{r*cos(a):.1f} {r*sin(a):.1f}" stroke="#fff" stroke-width="2"/>')
def button(x,y,w,h,color,label=''):
    rect(x-w/2-3,y-h/2-2,w+6,h+8,'#0c0a09',5,'#474240')
    rect(x-w/2,y-h/2,w,h,color,4)
    rect(x-w/2,y-h/2,w,h,'url(#glaze)',4)
    path(f'M{x-w/2+3} {y+h/2-4}v{-h+9}q0-3 3-3h{w-11}','#ffffff',.6)
    if label:txt(x,y,label,14,black)
def switch(kind,i,x,y,title,on=False):
    mark(kind,i,x,y);led(x,y,on)
    rect(x+13,y-8,18,17,'url(#button)',3,'#080808',2)
    txt(x+35,y,title,13.5,ink,0,min(len(title)*7.0,43 if kind=='view' else 55),'start')
def screen(x,y,w,h,green=False):
    rect(x,y,w,h,'url(#rim)',8,'#080808',2)
    rect(x+17,y+13,w-34,h-26,'#0b0c0a',6,'#665752',1)
    rect(x+24,y+21,w-48,h-42,'#83d68b' if green else '#490509',3)
    rect(x+24,y+21,w-48,h-42,'url(#dots)',3)
    for xx in (x+10,x+w-10):
        for yy in (y+11,y+h-11):use('screw',xx,yy,.63)
    mark('lcd',int(green),x+w/2,y+h/2,w/2-30)
    for n,title in enumerate(['A01  E.Piano 1','ALG 05   FB 4'] if green else ['A01 HyperSaw Trance','Mode LP24   2600Hz']):
        txt(x+33,y+h/2-15+n*30,title,22,'#15301a' if green else '#ff6555',2,w-72,'start',overlay)
def virus():
    start('virusv',390,'353535','202022',True)
    txt(62,56,'SYMP',44,ivory,1,142,'start')
    txt(63,96,'VIRUS-V',32,ivory,1,134,'start')
    for j,(x,ids) in enumerate([(237,[12,13,14,15]),(584,[16,17,0,18])]):
        frame(x,22,338 if not j else 408,102,'OSC '+str(j+1),True)
        for k,i in enumerate(ids):
            xx=x+57+77*k
            knob(i,xx,69,['WAVE','SEMI','DETUNE','PW'][k])
            if k==0:
                for n,d in enumerate(['v-6h6v6h6','l4-6 4 6 4-6','l6-6v6l6-6']):path(f'M{xx-44} {51+n*14}'+d,ink)
            else:txt(xx-24,93,'-24' if k==1 else '-50' if i==14 else '0',10);txt(xx+24,93,'+24' if k==1 else '+50' if i==14 else '10',10)
    mark('toggle',19,955,78);led(955,61);txt(955,41,'SYNC',14);button(955,92,18,16,'#555457')
    frame(1004,22,378,102,'MIXER')
    for x,i,t in [(1108,20,'OSC 1'),(1226,21,'OSC 2'),(1340,2,'SUB')]:
        knob(i,x,69,t);txt(x-25,94,'0',10);txt(x+25,94,'10',10)
    knob(1,89,324,'FM AMT',16);knob(7,165,324,'SPREAD',16)
    frame(54,148,83,142,'PATCH');frame(147,148,63,142,'PART')
    for j,t in enumerate(['INIT','COPY','PASTE','UNDO']):
        mark('patch',j,70,174+j*30);button(72,174+j*30,17,16,'#575759')
        txt(105,174+j*30,t,12)
        mark('part',j,165,174+j*30);led(165,174+j*30,j==0);txt(190,174+j*30,str(j+1),16)
    for j,x in enumerate([220,390]):
        frame(x,143,161,113,'LFO '+str(j+1),True)
        knob(22+j*2,x+44,192,'RATE');knob(23+j*2,x+116,192,'AMOUNT')
        path(f'M{x+17} 159l8-4 8 8 8-8 8 4',ink)
    screen(563,146,350,106)
    frame(926,143,458,119,'FILTER',True)
    for j,t in enumerate(['LP24','LP12','BP12','HP12']):switch('filter',[0,2,8,5][j],946,182+j*21,t,j==0)
    txt(970,162,'TYPE',13);knob(3,1097,201,'CUTOFF',34)
    for j,t in enumerate(['30','75','200','500','1k','3k','7k','18k']):
        a=(.75+j*1.5/7)*pi;txt(1097+58*cos(a),201+51*sin(a),t,11)
    for j,t in enumerate(['RESO','ENV','KEY']):knob([4,6,30][j],1204+73*j,199,t)
    for j,x in enumerate([220,480]):
        frame(x,278,250,92,['ENV 1 (AMP)','ENV 2 (FILTER)'][j],True)
        for k in range(4):knob((8 if j==0 else 26)+k,x+36+k*59,316,'ADSR'[k],15)
    frame(743,278,368,92,'MOD MATRIX',True)
    for j in range(2):
        y=306+39*j
        mark('toggle',37+j,790,y);button(790,y,22,17,'#525255')
        txt(761,y,str(j+1));txt(851,y,'LFO '+str(j+1))
        txt(903,y,'>',17);txt(970,y,['PITCH','CUTOFF'][j])
        for x,w in [(812,79),(917,107)]:rect(x,y-12,w,24,'none',3,'#888686')
        knob(31+j,1062,y,'',12)
    frame(1125,278,257,92,'FX',True)
    for j,t in enumerate(['CHORUS','PHASER','DELAY','REVERB']):switch('fx',j,1147,298+j*18,t,j==0)
    knob(33,1275,318,'MIX',16);knob(34,1353,318,'TIME',16)
    mark('toggle',36,696,278);rect(665,270,45,16,'#262627');txt(689,278,'SPLIT',12);led(717,278,False)
    finish()
def drums():
    start('drums808',378,'383636','212021')
    txt(46,44,'SYMP',42,ivory,1,124,'start');txt(43,88,'RHYTHM 808',36,orange,1,251,'start')
    rect(43,110,261,3,orange);rect(244,31,1162,10,orange,5)
    txt(118,134,'TEMPO',17);knob(0,118,229,'',48,kind='tempo')
    for j,t in enumerate([40,60,80,100,120,140,160,180,200]):
        a=(.75+j*.1875)*pi;txt(118+78*cos(a),229+72*sin(a),str(t),14)
    frame(209,121,94,141,'EDIT');frame(209,280,94,78,'PART')
    for j,title in enumerate(['SHIFT','COPY','PASTE','CLEAR']):switch('edit',j,223,147+30*j,title)
    for j in range(3):switch('bank',j,223,296+23*j,'ABC'[j],j==0)
    for j,title in enumerate(['AC','BD','SD','LT','MT','HT','RS','CP','CB','CY','OH','CH']):
        x=362+j*81.5
        path(f'M{x-41} 51V228',orange,1.55)
        mark('lane',j,x,61);txt(x,61,title,17);led(x-26,60,j==1)
        knob(j,x,98,'LEVEL',18,['#e5cfac','#d43b24','#d43b24','#fa8021','#fa8021','#fa8021','#f6c521','#f6c521','#f6c521','#e5cfac','#e5cfac','#e5cfac'][j],'level')
        txt(x-21,122,'0',10);txt(x+22,122,'10',10)
        knob([10,0,3,23,24,25,26,27,28,8,7,29][j],x,182,'DRIVE' if j==0 else 'TUNE' if j<6 else 'DECAY',17,kind='voice')
        txt(x-22,205,'-',12);txt(x+22,205,'+',12)
    path('M1299 51V228',orange,1.5);txt(1360,63,'VOLUME',16);led(1360,94);use('lamp',1360,94);knob(11,1360,157,'',33)
    frame(320,245,1091,117,'',False,orange)
    for j in range(16):
        x=365+66.65*j
        mark('step',j,x,321);txt(x,262,str(j+1),15);led(x,282,j%4==0)
        button(x,321,51,50,['#df3923','#fb841c','#ffd126','#ffebc7'][j//4])
        path(f'M{x-14} 304h28','#553522',1.5)
        if j and j%4==0:path(f'M{x-33} 255v94',orange,1.4)
    finish()
def hexa():
    start('hexafm',305,'51362b','31221d')
    txt(47,45,'SYMP',43,ivory,1,133,'start');txt(47,86,'HEXAFM',31,ivory,1,137,'start')
    screen(229,28,292,103,True)
    frame(535,28,462,104,'ALGORITHM')
    for j in range(6):
        x=572+77*j
        mark('algorithm',j,x,83)
        txt(x,115,f'{j+1:02}',14,out=overlay)
        for k in range(6):
            xx=x-18+(k%3)*17;yy=60+(k//3)*25
            overlay.append(f'<rect x="{xx}" y="{yy}" width="10" height="10" fill="none" stroke="#eee1ce" stroke-width="2"/>')
    frame(1009,28,292,104,'OPERATOR SELECT')
    for j in range(6):
        x=1042+45*j;mark('operator',j,x,79);button(x,79,36,32,'#65bfc0',str(j+1))
    frame(1315,28,93,243,'EDIT')
    for j,t in enumerate(['FREQ','ENV','LEVEL','LFO']):
        y=64+j*54;mark('page',j,1362,y);button(1362,y,73,32,['#6bbbbb','#b7a4c8','#b7a4c8','#c38782'][j],t)
    frame(37,120,104,153,'VOICE')
    for j,t in enumerate(['VOICE','PERFORM','UTILITY','EDIT']):switch('view',j,55,151+34*j,t,j==0)
    frame(152,148,888,124,'OPERATORS',True)
    for j in range(6):
        x=191+145*j
        if j:path(f'M{x-33} 159v98','#ce9760')
        mark('enable',j,x,169);led(x,169);txt(x+36,169,'OP '+str(j+1))
        knob(j,x+6,210,'RATIO',17,kind='ratio');knob(j,x+75,210,'LEVEL',17,kind='output')
    frame(1054,163,248,109,'DATA')
    for j in range(31):path(f'M{1095+j*5.4} 190v{15 if j%5==0 else 8}','#c9b59f')
    rect(1093,210,168,17,'#0c0908',4,'#7a6554')
    mark('slider',0,1177,219,84)
    for j,x in enumerate([1075,1279]):mark('adjust',j,x,218);txt(x,218,'<>'[j],21)
    overlay.append('<rect x="1152" y="201" width="50" height="34" fill="url(#button)"/><path d="M1177 202v31" stroke="#fff" stroke-width="3"/>')
    finish()
virus();drums();hexa()
