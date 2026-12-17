"""Run inside the pinned source checkout with full upstream Git history."""
from pathlib import Path
import csv
import re
import subprocess

root = Path(__file__).resolve().parent
old = '64d0814cb7eefb3f9c11550bee0f724ebaa871e8'
new = 'd26274d38dcdde639ec9ee830be31a80f852d12e'

def panel(ref):
    text = subprocess.check_output(['git', 'show', ref + ':src/ui/Panel.cpp'], text=True)
    table = text.split('const Ctl CONTROLS[] = {')[1].split('};')[0]
    rows = re.findall(r'\{(P_\w+), ([^,]+), (\d+), (C_\w+)\}', table)
    if 'add<Knob>(proc.param(P_VOLUME)' in text:
        rows.append(('P_VOLUME','separate','separate','C_WHITE'))
    return {r[0]:r[1:] for r in rows}

a, b = panel(old), panel(new)
assert not a.keys()-b.keys()
assert b.keys()-a.keys() == {'P_DJ_FILTER','P_HH_PITCH'}
assert subprocess.check_output(['git','show',old+':docs/panel.png']) == (root/'catalog-0.1.0.png').read_bytes()
with (root/'panel-model.tsv').open('w') as out:
    print('symbol','old_column','old_row','old_kind','new_column','new_row','new_kind',sep='\t',file=out)
    for name in b:
        print(name,*a.get(name,('','','')),*b[name],sep='\t',file=out)
src = Path('src/PluginEditor.cpp').read_text().split('static const float X[NB][2] = ')[1].split(';')[0]
kinds = Path('src/PluginEditor.h').read_text().split('enum { B_PREV, ')[1].split(', NB')[0]
boxes = re.findall(r'\{(\d+), (\d+)\}',src)
names = ['B_PREV'] + kinds.split(', ')
assert len(names)==len(boxes)==10
with (root/'bar-model.tsv').open('w') as out:
    print('slot','x','y','width','height',sep='\t',file=out)
    for name,(x,w) in zip(names,boxes):
        print(name,x,7,w,46-14,sep='\t',file=out)
for view in ['panel','shift','studio','strip']:
    assert (root/('before-'+view+'.tsv')).read_bytes()==(root/('after-'+view+'.tsv')).read_bytes()
    with (root/('after-'+view+'.tsv')).open() as f:
        rows = list(csv.DictReader(f,delimiter='\t'))
    assert len(rows) == (66 if view=='strip' else 145)
    if view in ['panel','shift']:
        controls = [r for r in rows if r['parameter_id']]
        assert len(controls)==len(b)==71
        assert len({r['parameter_id'] for r in controls})==71
        assert all(r['visible_in_tree']=='1' for r in controls)
        assert sum(r['parameter_id'].startswith('pan_') for r in controls)==(10 if view=='shift' else 0)
        assert sum(r['class']=='hkui::Panel::Knob' for r in controls)==60
    print(view,len(rows),'matched')
