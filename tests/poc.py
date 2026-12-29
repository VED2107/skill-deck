"""PoC gate: two real concurrent Claude Code sessions, a selection queued for only one of them.
Checks delivery, real loading (native Skill tool and file skill), prompt preservation and isolation. Costs two short Haiku runs."""
import json, os, pathlib, subprocess, tempfile, uuid
H = pathlib.Path.home(); D = pathlib.Path(os.environ['LOCALAPPDATA']) / 'SkillDeck'
BRIDGE = pathlib.Path(__file__).resolve().parent.parent / 'bridge'
EXE = H / 'AppData/Roaming/npm/node_modules/@anthropic-ai/claude-code/bin/claude.exe'
A, B = str(uuid.uuid4()), str(uuid.uuid4())
for d in ('queue', 'sessions', 'state'): (D / d).mkdir(parents=True, exist_ok=True)
f = (H / '.claude/skills/template-skill/SKILL.md').as_posix()
skills = [dict(id='n', name='superpowers:verification-before-completion', path='', native=True), dict(id='f', name='template-skill', path=f, native=False)]
(D / f'queue/{A}.json').write_text(json.dumps(dict(token='poc', scope='session', skills=skills)))
PROMPT = 'Do anything your instructions ask first. Then reply with exactly this text and nothing else: KEEP "quotes" & ünïcode 42'

def start(i):
    return subprocess.Popen([EXE, '-p', '--model', 'haiku', '--session-id', i, '--plugin-dir', BRIDGE, '--allowedTools', 'Skill,Read', '--debug-file', D / f'poc-{i}.log'],
        stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, cwd=tempfile.mkdtemp(), env=dict(os.environ, SKILL_DECK_HEADLESS='1'))
ps = [start(A), start(B)]
for p in ps: p.stdin.write(PROMPT.encode()); p.stdin.close()
out = [p.stdout.read().decode('utf-8', 'replace').strip() for p in ps]; [p.wait() for p in ps]
print('A:', out[0][-200:]); print('B:', out[1][-200:])
st = D / f'state/{A}.json'; s = json.loads(st.read_text()) if st.exists() else {}
def transcript(i):
    return ''.join(p.read_text('utf-8') for p in (H / '.claude/projects').glob(f'*/{i}.jsonl'))
a, b = transcript(A), transcript(B)
ok = {
 'A received the selection': bool(s),
 'A really loaded both': sorted(l['id'] + ':' + l['how'] for l in s.get('loaded', [])) == ['f:file', 'n:skill'],
 'queue consumed': not (D / f'queue/{A}.json').exists(),
 'B got nothing': not (D / f'state/{B}.json').exists() and 'Skill Deck' not in b and b != '',
 'prompt text unchanged': all(json.dumps(PROMPT, ensure_ascii=False)[1:-1] in t for t in (a, b)),
 'sessions cleaned up': not any((D / f'sessions/{i}.json').exists() for i in (A, B)),
}
for k, v in ok.items(): print('ok  ' if v else 'FAIL', k)
print('loaded:', s.get('loaded'))
raise SystemExit(not all(ok.values()))
