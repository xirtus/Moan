"""Copy Cardinal's bundled patches (GPL-3.0-or-later, shipped in the Cardinal repo) that load
fully in Loop Rack into dist/patches and write dist/presets.json."""
import json, os, shutil, subprocess, sys
card, dist = sys.argv[1], sys.argv[2]
pd = os.path.join(card, 'patches')
groups = [('Cardinal examples', 'examples'), ('Cardinal minis', 'mini'), ('Templates', 'templates'), ('Welcome', '.')]
load = os.path.join(os.path.dirname(__file__), '../../../target/release/examples/vcvload')
out = []
for g, sub in groups:
    d = os.path.join(pd, sub)
    for f in sorted(os.listdir(d)):
        if not f.endswith('.vcv'):
            continue
        p = os.path.join(d, f)
        r = subprocess.run([load, p], capture_output=True, text=True).stdout
        if 'missing 0 ' not in r:
            print('skip (missing modules):', f)
            continue
        stem = f[:-4]
        if '_-_' in stem:
            author, name = stem.split('_-_', 1)
        else:
            author, name = 'Cardinal', stem
        name = name.replace('_', ' ').replace('-', ' ').strip()
        name = name[0].upper() + name[1:]
        dst = (sub.replace('.', 'welcome') + '_' + f).replace(' ', '_')[:-4] + '.json'  # .vcv here is plain JSON
        shutil.copy(p, os.path.join(dist, 'patches', dst))
        out.append({'name': name, 'author': author, 'group': g, 'file': dst})
# Lead with patches that make sound straight away.
first = ['DRMR_-_Etherpad.vcv', 'nooneknowspeter_-_Velour.vcv']
out.sort(key=lambda p: (p['group'] != 'Cardinal examples', not any(p['file'].endswith(x) for x in first)))
json.dump(out, open(os.path.join(dist, 'presets.json'), 'w'), indent=1)
print(len(out), 'presets')
