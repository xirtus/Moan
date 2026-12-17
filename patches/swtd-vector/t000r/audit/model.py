"""Run from the patched T000R! checkout."""
from pathlib import Path
import csv, re, subprocess, collections
base='688ca40118a5e5792ed28e2c30239ae4f0704d4a'
audit=Path(__file__).resolve().parent
def upstream(path):
    return subprocess.check_output(['git','show',base+':'+path],text=True)
def toolbar(load):
    header,source=[load('src/PluginEditor.'+ext) for ext in ('h','cpp')]
    height=int(re.search(r'constexpr int H = (\d+)',header)[1])
    names=re.search(r'enum \{ (B_PREV.*?), NB \}',header)[1].split(', ')
    pairs=re.findall(r'\{(\d+), (\d+)\}', re.search(r'X\[NB\]\[2\] = (.*?);',source)[1])
    assert 'return {X[b][0], 7.0f, X[b][1], (float)H - 14.0f};' in source
    assert len(names)==len(pairs)==7
    return 'id\tx\ty\twidth\theight\n'+''.join(f'{n}\t{x}\t7\t{w}\t{height-14}\n' for n,(x,w) in zip(names,pairs))
for side,loader in [('before',upstream),('after',lambda path:Path(path).read_text())]:
    (audit/f'{side}-toolbar.tsv').write_text(toolbar(loader))
for view,count in [('toolbar',7),('model',301),('panel',306),('sound',306),('studio',306),('held',306),('tracks',620)]:
    data=(audit/f'before-{view}.tsv').read_bytes()
    assert data==(audit/f'after-{view}.tsv').read_bytes(),view
    assert len(data.splitlines())==count+int(view!='tracks')
    print(view,count,'matched')
for view,knobs,faders in [('panel',62,11),('sound',158,1),('studio',0,0),('held',0,0)]:
    rows=list(csv.DictReader((audit/f'after-{view}.tsv').open(),delimiter='\t'))
    counts=collections.Counter(row['class'].split('::')[-1] for row in rows)
    for key,n in dict(Knob=200,Fader=11,Btn=65,Display=1,Tab=18).items():
        assert counts[key]==n,(key,counts[key])
    seen=collections.Counter(row['class'].split('::')[-1] for row in rows if row['visible_in_tree']=='1')
    assert (seen['Knob'],seen['Fader'])==(knobs,faders)
tracks=list(csv.reader((audit/'after-tracks.tsv').open(),delimiter='\t'))
assert len({r[5] for r in tracks if r[5].endswith('_pan')})==10
subprocess.run(['git','diff','--exit-code',base,'--','src','dsp','swtd-remote',*[':!src/ui/'+file for file in ('Panel.cpp','Render.cpp','DotFont.h')]],check=True)
def non_paint(source):
    a=source.index('struct Panel::Display')
    b=source.index('    void paint(juce::Graphics &g)',a)
    c=source.index('struct Panel::Studio',b)
    start=source.index('juce::Image Panel::makeBackground')
    end=source.index('void Panel::paint(',start)
    return source[:b]+source[c:start]+source[end:]
panel='src/ui/Panel.cpp'
assert non_paint(upstream(panel))==non_paint(Path(panel).read_text())
font='src/ui/DotFont.h'
old=[re.findall(r'0x[0-9a-fA-F]+',line.split('}')[0]) for line in upstream(font).splitlines() if line.strip().startswith('{0x')]
new=[line for line in Path(font).read_text().splitlines() if line.startswith('    {')]
assert len(new)==len(old)==64
for mask,shape in zip(old,new):
    original={(x,y) for y,m in enumerate(mask) for x in range(5) if int(m,16)&(16>>x)}
    traced={(x+i,y) for a,b,c in re.findall(r'\{(\d+),(\d+),(\d+)\}',shape) for x,y,n in [(int(a),int(b),int(c))] for i in range(n)}
    assert original==traced
for folder in ('src','swtd-remote'):
    for f in Path(folder).rglob('*'):
        if f.suffix in ('.cpp','.h','.hpp'):
            assert not re.search(r'BitmapData|ImageCache|setPixelColour|getPixelColour|ImageFileFormat|PNGImageFormat|JPEGImageFormat|\.png\b|\.jpe?g\b',f.read_text()),f
for side in ('before','after'):
    log=(audit.parent/f'{side}.log').read_text()
    assert all(check in log for check in ['overlap check: passed (0)','studio test: passed','state test: passed'])
print('All 64 scoreboard glyphs match. Source checks and native tests passed.')
