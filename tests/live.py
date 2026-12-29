"""Applies a selection while a real session is in the middle of a task: Claude must get and load it in that same turn. One short Haiku run."""
import json, os, pathlib, subprocess, tempfile, time, uuid
H = pathlib.Path.home(); D = pathlib.Path(os.environ['LOCALAPPDATA']) / 'SkillDeck'; I = str(uuid.uuid4())
BRIDGE = pathlib.Path(__file__).resolve().parent.parent / 'bridge'
EXE = H / 'AppData/Roaming/npm/node_modules/@anthropic-ai/claude-code/bin/claude.exe'
for d in ('queue', 'sessions', 'state'): (D / d).mkdir(parents=True, exist_ok=True)
p = subprocess.Popen([EXE, '-p', '--model', 'haiku', '--session-id', I, '--plugin-dir', BRIDGE, '--allowedTools', 'Skill,Read,Bash', '--output-format', 'stream-json', '--verbose',
    'Run these four commands one after another, each in its own Bash call, never in parallel: "echo step1", "sleep 3; echo step2", "echo step3", "echo step4". If instructions arrive meanwhile, follow them right away. Then say done.'],
    stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, cwd=tempfile.mkdtemp(), env=dict(os.environ, SKILL_DECK_HEADLESS='1'))
order, applied = [], 0
for line in p.stdout:
    try: m = json.loads(line)
    except ValueError: continue
    for c in (m.get('message') or {}).get('content') or []:
        if isinstance(c, dict) and c.get('type') == 'tool_use':
            order.append(c['name'] + ' ' + str(c['input'].get('command') or c['input'].get('skill') or ''))
            if 'step2' in order[-1] and not applied:
                (D / f'queue/{I}.json').write_text(json.dumps(dict(token='live', scope='session', skills=[dict(id='n', name='superpowers:verification-before-completion', path='', native=True)], focus=[]))); applied = time.time() * 1000
p.wait(); f = D / f'state/{I}.json'; s = json.loads(f.read_text()) if f.exists() else {}
print(*order, sep='\n'); k = [i for i, o in enumerate(order) if o.startswith('Skill')]
ok = {'delivered mid-task': bool(s), 'loaded for real': [l['how'] for l in s.get('loaded', [])] == ['skill'], 'before the task ended': bool(k) and any('step4' in o or 'step3' in o for o in order[k[0]:]), 'queue consumed': not (D / f'queue/{I}.json').exists()}
for n, v in ok.items(): print('ok  ' if v else 'FAIL', n)
if s: print('delivered after', round((s['deliveredAt'] - applied) / 1000, 1), 's')
f.unlink(missing_ok=True); raise SystemExit(not all(ok.values()))
