"""Writes THIRD-PARTY-NOTICES.txt: the licence texts of every crate built into the program. Run it when dependencies change."""
import json, pathlib, subprocess
T = 'x86_64-pc-windows-msvc'
tree = subprocess.run(['cargo', 'tree', '--locked', '--target', T, '-e', 'normal', '--prefix', 'none', '-f', '{p}'], capture_output=True, text=True, check=True).stdout
used = {tuple(l.split()[:2]) for l in tree.splitlines() if l.strip()}
meta = json.loads(subprocess.run(['cargo', 'metadata', '--locked', '--format-version', '1', '--filter-platform', T], capture_output=True, text=True, encoding='utf-8', check=True).stdout)
texts, listing, missing = {}, [], []
for p in sorted(meta['packages'], key=lambda p: p['name']):
    if (p['name'], 'v' + p['version']) not in used or p['name'] == 'skill-deck': continue
    listing.append(f"{p['name']} {p['version']}  {p['license'] or 'see text'}  {p['repository'] or ''}")
    files = [f for f in pathlib.Path(p['manifest_path']).parent.iterdir() if f.is_file() and f.name.upper().startswith(('LICENSE', 'LICENCE', 'NOTICE', 'COPYING', 'COPYRIGHT', 'UNLICENSE'))]
    if not files: missing.append(p['name'])
    for f in files: texts.setdefault(f.read_text('utf-8', 'replace').replace('\r\n', '\n').strip(), []).append(f"{p['name']} {p['version']}")
out = 'Skill Deck contains the open source packages below. Their licence texts follow the list.\nSkill Deck itself is under the MIT licence.\n\n' + '\n'.join(listing) + '\n'
for t, who in texts.items(): out += '\n' + '=' * 100 + '\n' + ', '.join(who) + '\n\n' + t + '\n'
pathlib.Path('THIRD-PARTY-NOTICES.txt').write_text(out, 'utf-8', newline='\n')
print(len(listing), 'packages,', len(texts), 'texts,', len(out) // 1024, 'KB; without a text in the package:', missing)
