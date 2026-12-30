"""Real Claude Code sessions, headless, with the codebase map off and on, on the same questions about a repository. Uses a little of your plan.
map.py <exe> <repository> <questions.json> [model] [runs]   questions: [{"q": "...", "files": ["path that must be named", ...]}]"""
import concurrent.futures, json, os, pathlib, shutil, subprocess, sys, tempfile, uuid
H = pathlib.Path.home(); HERE = pathlib.Path(__file__).resolve().parent
exe, repo, asked = sys.argv[1], pathlib.Path(sys.argv[2]).resolve(), json.load(open(sys.argv[3], encoding='utf-8'))
model, runs = (sys.argv[4] if len(sys.argv) > 4 else 'haiku'), int(sys.argv[5]) if len(sys.argv) > 5 else 1
CLAUDE = H / 'AppData/Roaming/npm/node_modules/@anthropic-ai/claude-code/bin/claude.exe'
data = {}
for how in ('off', 'first'):
    d = data[how] = pathlib.Path(tempfile.mkdtemp(prefix=f'skill-deck-{how}-')); shutil.copy(exe, d / 'skill-deck.exe'); (d / 'codebase.json').write_text(json.dumps({'all': how}))
    for x in ('queue', 'sessions', 'state', 'activity', 'listing', 'context', 'touched', 'graphs'): (d / x).mkdir()
def one(how, k, n):
    i = str(uuid.uuid4()); d = data[how]
    env = {k: v for k, v in os.environ.items() if not k.startswith('CLAUDE')} | {'SKILL_DECK_HEADLESS': '1', 'SKILL_DECK_DATA': str(d)}
    p = subprocess.run([CLAUDE, '-p', '--model', model, '--session-id', i, '--plugin-dir', HERE.parent / 'bridge', '--allowedTools', 'Read,Grep,Glob,mcp__skill-deck__codebase_map', '--disallowedTools', 'Bash,PowerShell,Edit,Write,Agent,WebFetch,WebSearch' + (',mcp__skill-deck__codebase_map' if how == 'off' else ''),
        '--output-format', 'stream-json', '--verbose', asked[k]['q'] + ' Answer with the file paths and the function names, at most five lines.'], stdin=subprocess.DEVNULL, capture_output=True, cwd=repo, env=env, timeout=170)
    tools, end = [], {}
    for line in p.stdout.decode('utf-8', 'replace').splitlines():
        try: m = json.loads(line)
        except ValueError: continue
        if m.get('type') == 'result': end = m
        for c in (m.get('message') or {}).get('content') or []:
            if isinstance(c, dict) and c.get('type') == 'tool_use': tools.append(c['name'].replace('mcp__skill-deck__', ''))
    u = end.get('usage', {}); text = (end.get('result') or '').replace('\\', '/')
    act = d / f'activity/{i}.json'
    return dict(how=how, k=k, tools=tools, right=sum(f in text for f in asked[k]['files']) / len(asked[k]['files']), sent=u.get('input_tokens', 0) + u.get('cache_creation_input_tokens', 0) + u.get('cache_read_input_tokens', 0), fresh=u.get('input_tokens', 0) + u.get('cache_creation_input_tokens', 0), out=u.get('output_tokens', 0), cost=end.get('total_cost_usd', 0), s=end.get('duration_ms', 0) / 1000, events=json.loads(act.read_text('utf-8')) if act.exists() else [], err=p.stderr.decode('utf-8', 'replace')[-300:] if not end else '')
# Four at a time, always two of each kind, so both kinds meet the same load.
jobs = [(how, k, n) for n in range(runs) for k in range(len(asked)) for how in ('off', 'first')]
with concurrent.futures.ThreadPoolExecutor(4) as pool: rows = list(pool.map(lambda j: one(*j), jobs))
for r in rows: print(f"{r['how']:5} {asked[r['k']]['q'][:58]:58} {r['right']*100:4.0f}% right  {len(r['tools'])} calls {r['sent']:7} sent {r['out']:5} out ${r['cost']:.4f} {r['s']:5.1f}s  {' '.join(r['tools'])[:70]} {r['err']}")
total = lambda how, f: sum(r[f] for r in rows if r['how'] == how) / max(1, sum(r['how'] == how for r in rows))
for how in ('off', 'first'): print(f"{how:5} right {total(how,'right')*100:.0f}%  sent {total(how,'sent'):.0f}  new input {total(how,'fresh'):.0f}  out {total(how,'out'):.0f}  ${total(how,'cost'):.4f}  {total(how,'s'):.1f}s  calls {sum(len(r['tools']) for r in rows if r['how']==how)/max(1,len(rows)/2):.1f}")
ev = [e for r in rows if r['how'] == 'first' for e in r['events']]
print('events:', {k: sum(e['kind'] == k for e in ev) for k in sorted({e['kind'] for e in ev})}); print('hints:', [(e.get('state'), round(e.get('ms', 0), 1), e.get('tokens'), len(e.get('files') or [])) for e in ev if e['kind'] == 'hint'])
json.dump(rows, open(pathlib.Path(tempfile.gettempdir()) / 'skill-deck-map.json', 'w'), indent=1)
for d in data.values(): shutil.rmtree(d, ignore_errors=True)
