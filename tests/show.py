"""What Claude can see and do under each choice, in real headless sessions. Uses a little of your plan.   show.py <skill-deck.exe> <repository>"""
import concurrent.futures, json, os, pathlib, shutil, subprocess, sys, tempfile, uuid
exe, repo = sys.argv[1], sys.argv[2]; H = pathlib.Path.home(); BRIDGE = pathlib.Path(__file__).resolve().parent.parent / 'bridge'
CLAUDE = H / 'AppData/Roaming/npm/node_modules/@anthropic-ai/claude-code/bin/claude.exe'
before = (H / '.claude/settings.json').read_bytes()
def go(show, mode, ask, tools='Skill,Read,Grep,Glob,mcp__skill-deck__codebase_map'):
    d = pathlib.Path(tempfile.mkdtemp(prefix='skill-deck-show-')); shutil.copy(exe, d / 'skill-deck.exe'); i = str(uuid.uuid4()); (d / 'queue').mkdir()
    (d / 'codebase.json').write_text(json.dumps({'all': mode}))
    if show: (d / f'queue/{i}.json').write_text(json.dumps({'token': 't', 'scope': 'session', 'skills': [{'id': 'emil-design-eng', 'name': 'emil-design-eng', 'path': '', 'native': True}], 'focus': [], 'show': show}))
    env = {k: v for k, v in os.environ.items() if not k.startswith('CLAUDE')} | {'SKILL_DECK_HEADLESS': '1', 'SKILL_DECK_DATA': str(d)}
    p = subprocess.run([str(CLAUDE), '-p', '--model', 'haiku', '--session-id', i, '--plugin-dir', str(BRIDGE), '--allowedTools', tools, '--disallowedTools', 'Bash,PowerShell,Edit,Write,Agent', '--output-format', 'stream-json', '--verbose', ask], stdin=subprocess.DEVNULL, capture_output=True, cwd=repo, env=env, timeout=120)
    text = p.stdout.decode('utf-8', 'replace'); read = lambda f: json.loads((d / f'{f}/{i}.json').read_text('utf-8')) if (d / f'{f}/{i}.json').exists() else {}
    return text, read('listing'), read('activity'), read('context')
bad = 0
def check(n, v, why=''):
    global bad; bad += not v; print('ok  ' if v else 'FAIL', n, why, flush=True)
with concurrent.futures.ThreadPoolExecutor(3) as pool:
    a = pool.submit(go, 'isolated', 'off', 'Call the Skill tool with skill "caveman" and report in one line whether it was refused.')
    b = pool.submit(go, 'focused', 'off', 'Reply with ok.')
    c = pool.submit(go, None, 'strict', 'Your first tool call must be Grep with pattern "function" and head_limit 2. Then say in one line what happened.')
    (t1, l1, _, x1), (t2, l2, _, _), (t3, _, e3, _) = a.result(), b.result(), c.result()
check('selected only: one skill is listed', l1.get('kept') == 1 and l1['after'] < l1['before'] / 5, l1)
check('selected only: another skill is refused', '"is_error":true' in t1.replace(' ', ''))
check('selected first: the rest keep their names', l2.get('kept') == 1 and l2.get('shortened', 0) > 20 and l2['after'] < l2['before'], l2)
check('the map must be asked before a search', 'codebase_map' in t3 and '"is_error":true' in t3.replace(' ', ''), [e['kind'] for e in e3])
check('Claude Code reports what fills the context', bool(x1), list(x1)[:6])
check("the user's settings did not change", (H / '.claude/settings.json').read_bytes() == before)
sys.exit(bad)
