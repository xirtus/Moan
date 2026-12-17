"""Check model and component inventories from the pinned HERZRASEN checkout."""
from pathlib import Path
from collections import Counter
import csv, re

root = Path(__file__).resolve().parent
src = Path('src/PluginEditor.cpp').read_text().split('static const float X[NB][2] = ')[1].split(';')[0]
kinds = Path('src/PluginEditor.h').read_text().split('enum { B_PREV, ')[1].split(', NB')[0]
boxes = re.findall(r'\{(\d+), (\d+)\}',src)
names = ['B_PREV'] + kinds.split(', ')
assert len(names)==len(boxes)==10
with (root/'bar-model.tsv').open('w') as out:
    print('slot','x','y','width','height',sep='\t',file=out)
    for name,(x,w) in zip(names,boxes):
        print(name,x,7,w,46-14,sep='\t',file=out)
for view in ['panel','studio','edit','model']:
    assert (root/('before-'+view+'.tsv')).read_bytes()==(root/('after-'+view+'.tsv')).read_bytes()
    with (root/('after-'+view+'.tsv')).open() as f:
        rows = list(csv.DictReader(f,delimiter='\t'))
    if view == 'model':
        counts = Counter(r['view'] for r in rows)
        assert counts==dict(Panel=1728,Held=1728,Studio=84,Edit=1140)
        for state in ['Panel','Held']:
            assert len({(r['track'], r['group'], r['slot']) for r in rows if r['view']==state})==12*18*8
    else:
        assert len(rows)==94
        classes=Counter(r['class'] for r in rows)
        for name,n in [('Knob',3),('Encoder',8),('Pad',12),('StepKey',16),('Key',44),('Display',1)]:
            assert classes['hzui::Panel::'+name]==n
        for name in ['Panel','Studio','Edit']:
            item=next(r for r in rows if r['class']=='hzui::'+name)
            assert item['visible_in_tree']==str(int(name.lower()==view))
    print(view,len(rows),'matched')
for name in ['before','after']:
    log=(root.parent/(name+'.log')).read_text()
    assert 'state round trip: passed' in log and 'overlap check: passed (0)' in log and 'closed: passed' in log
for path in [Path('CMakeLists.txt'), *Path('src').rglob('*.cpp'), *Path('src').rglob('*.h')]:
    assert not re.search(r'(BitmapData|ImageCache|\.png|\.jpe?g|PNGImageFormat|JPEGImageFormat|getPixelColour|setPixelColour)',path.read_text(),re.I),path
print('State, overlaps, close and source scan passed.')
