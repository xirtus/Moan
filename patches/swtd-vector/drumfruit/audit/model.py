"""Run from the pinned full checkout after collecting native captures."""
from pathlib import Path
import csv, re, subprocess
root = Path(__file__).resolve().parent
old = 'b2a2c875a43303240ab8728ce0d689164df119f7'
new = '637b305275c090a3e71c1ffeb1285fcaf0feed92'

def knobs(ref):
    text = subprocess.check_output(['git', 'show', ref + ':src/ui/Panel.cpp'], text=True)
    return re.findall(r'knob\((P_\w+), ([0-9]+), ([0-9]+)', text)

assert knobs(old)==knobs(new)
assert len(knobs(new))==32
assert subprocess.check_output(['git','show',old+':docs/panel.png']) == (root/'catalog-1.5.0.png').read_bytes()
src = Path('src/PluginEditor.cpp').read_text().split('static const float X[NB][2] = ')[1].split(';')[0]
kinds = Path('src/PluginEditor.h').read_text().split('enum { B_PREV, ')[1].split(', NB')[0]
boxes = re.findall(r'\{(\d+), (\d+)\}',src)
names = ['B_PREV'] + kinds.split(', ')
assert len(names)==len(boxes)==8
with (root/'bar-model.tsv').open('w') as out:
    print('slot','x','y','width','height',sep='\t',file=out)
    for name,(x,w) in zip(names,boxes):
        print(name,x,7,w,46-14,sep='\t',file=out)
for view in ['panel','dark','vibe','studio','strip']:
    assert (root/('before-'+view+'.tsv')).read_bytes()==(root/('after-'+view+'.tsv')).read_bytes()
    with (root/('after-'+view+'.tsv')).open() as f:
        rows = list(csv.DictReader(f,delimiter='\t'))
    assert len(rows) == (36 if view=='strip' else 123)
    if view in ['panel','dark','vibe']:
        controls = [r for r in rows if r['parameter_id']]
        assert len(controls)==40
        assert len({r['parameter_id'] for r in controls})==40
        assert all(r['visible_in_tree']=='1' for r in controls)
        assert sum(r['class']=='dfui::Panel::Knob' for r in controls)==40
        assert sum(float(r['alpha'])<1 for r in controls)==(0 if view=='vibe' else 12)
        assert sum(r['class']=='dfui::Panel::Pad' for r in rows)==8
        assert sum(r['class']=='dfui::Panel::Btn' for r in rows)==44
    if view=='panel':
        repeat = next(r for r in rows if r['class']=='dfui::Panel::Strip')
        with (root/'repeat-model.tsv').open('w') as out:
            print('zone','x','y','width','height',sep='\t',file=out)
            width = int(repeat['width'])//4
            for i in range(4):
                print(i,int(repeat['x'])+i*width,repeat['y'],width,repeat['height'],sep='\t',file=out)
    print(view,len(rows),'matched')
assert (root.parent/'before.log').read_bytes()==(root.parent/'after.log').read_bytes()
print('Upstream snapshot harness logs match, including the known MIX failure.')
