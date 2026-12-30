"""A real interactive Claude Code session in its own console, as in an IDE, takes messages and a stop from the app's files. Needs pywinpty; uses a little of your plan.
remote.py <skill-deck.exe> <trusted folder>"""
import json, os, pathlib, shutil, sys, tempfile, threading, time, uuid
import winpty
exe, cwd = sys.argv[1], sys.argv[2]; H = pathlib.Path.home(); BRIDGE = pathlib.Path(__file__).resolve().parent.parent / 'bridge'
CLAUDE = H / 'AppData/Roaming/npm/node_modules/@anthropic-ai/claude-code/bin/claude.exe'
D = pathlib.Path(tempfile.mkdtemp(prefix='skill-deck-remote-')); shutil.copy(exe, D / 'skill-deck.exe'); I = str(uuid.uuid4()); (D / 'say').mkdir()
env = {k: v for k, v in os.environ.items() if not k.startswith(('CLAUDE', 'SKILL_DECK'))} | {'SKILL_DECK_DATA': str(D), 'TERM': 'xterm-256color'}
p = winpty.PtyProcess.spawn([str(CLAUDE), '--model', 'haiku', '--session-id', I, '--plugin-dir', str(BRIDGE), '--allowedTools', 'Read'], cwd=cwd, env=env, dimensions=(40, 120)); seen = ['']
def pump():
    while True:
        try: seen[0] += p.read(65536)
        except (EOFError, OSError): return
threading.Thread(target=pump, daemon=True).start()
def until(f, s=40):
    end = time.time() + s
    while time.time() < end:
        try:
            if v := f(): return v
        except (OSError, ValueError, StopIteration): pass
        time.sleep(.15)
bad = 0
def check(n, v):
    global bad; bad += not v; print('ok  ' if v else 'FAIL', n, flush=True)
def say(**k): (D / f'say/{I}.json').write_text(json.dumps({'at': int(time.time() * 1000), **k}), 'utf-8')
log = lambda: next((H / '.claude/projects').glob(f'*/{I}.jsonl')).read_text('utf-8', 'replace')
status = lambda: json.loads((D / f'sessions/{I}.json').read_text('utf-8'))
answers = lambda: [c['text'] for l in log().splitlines() if '"type":"assistant"' in l for c in (json.loads(l).get('message') or {}).get('content') or [] if isinstance(c, dict) and c.get('type') == 'text']
try:
    if until(lambda: 'rust' in seen[0] and 'folder' in seen[0] or (D / f'sessions/{I}.json').exists(), 20) and not (D / f'sessions/{I}.json').exists(): time.sleep(.5); p.write('\x1b[B'); time.sleep(.3); p.write('\r')
    check('the session reports that it takes messages', until(lambda: status().get('remote')))
    say(text='Reply with exactly: PINEAPPLE'); t = time.time()
    check('a message from the app is answered', until(lambda: any('PINEAPPLE' in a for a in answers()))); print(f'     {time.time() - t:.1f} s')
    until(lambda: status()['status'] == 'idle', 15)
    say(text='Write the numbers from 1 to 900, one per line, nothing else.')
    check('the session works', until(lambda: status()['status'] == 'busy', 20)); time.sleep(3); say(stop=True); t = time.time()
    check('stop ends the turn', until(lambda: status()['status'] == 'idle', 12)); print(f'     {time.time() - t:.1f} s'); check('it did not finish', not any('\n899' in a for a in answers()))
    say(text='Reply with exactly: OLD', at=1); time.sleep(3); check('an old request is dropped', not (D / f'say/{I}.json').exists() and not any('OLD' in a for a in answers()))
    say(text='Reply with exactly: MANGO'); check('it still listens afterwards', until(lambda: any('MANGO' in a for a in answers())))
finally:
    p.terminate(force=True)
if bad: print(seen[0][-1500:])
sys.exit(bad)
