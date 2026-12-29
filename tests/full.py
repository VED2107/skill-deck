"""The whole chain: the installed app's window drives a real interactive Claude Code session. Needs pywinpty and pyte; uses a little of your plan.
Every change goes through the window's own buttons. The saved default model is put back afterwards."""
import json, os, pathlib, re, subprocess, sys, threading, time
import pyte, winpty
HERE = pathlib.Path(__file__).resolve().parent; H = pathlib.Path.home(); D = pathlib.Path(os.environ['LOCALAPPDATA']) / 'SkillDeck'
CWD = sys.argv[1]; SHOT = sys.argv[2] if len(sys.argv) > 2 else str(HERE); SETTINGS = H / '.claude/settings.json'; before = SETTINGS.read_bytes()
EXE = H / 'AppData/Roaming/npm/node_modules/@anthropic-ai/claude-code/bin/claude.exe'
env = {k: v for k, v in os.environ.items() if not k.startswith(('CLAUDE', 'SKILL_DECK'))} | {'TERM': 'xterm-256color'}
scr = pyte.Screen(140, 45); feed = pyte.ByteStream(scr); old = set((D / 'sessions').glob('*.json')) if D.exists() else set()
p = winpty.PtyProcess.spawn([str(EXE), '--model', 'haiku', '--allowedTools', 'Bash,Skill,Read,mcp__skill-deck__codebase_map'], cwd=CWD, env=env, dimensions=(45, 140))
def pump():
    while True:
        try: d = p.read(65536)
        except (EOFError, OSError): return
        feed.feed(d.encode('utf-8', 'replace'))
threading.Thread(target=pump, daemon=True).start()
text = lambda: '\n'.join(x.rstrip() for x in scr.display if x.strip())
def until(f, s=40):
    end = time.time() + s
    while time.time() < end:
        try:
            v = f()
            if v: return v
        except (OSError, ValueError, KeyError): pass
        time.sleep(.2)
ok = {}
def check(name, v): ok[name] = bool(v); print('ok  ' if v else 'FAIL', name, flush=True)
def say(t): p.write(t); time.sleep(.6); p.write('\r')
def ui(*steps):
    pid = until(lambda: next((l.split(',')[1].strip('"') for l in subprocess.run(['tasklist', '/fi', 'imagename eq skill-deck.exe', '/fo', 'csv', '/nh'], capture_output=True, text=True).stdout.splitlines() if 'skill-deck' in l), None), 10)
    return subprocess.run(['powershell', '-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', str(HERE / 'window.ps1'), pid, *steps], capture_output=True, text=True).stdout.strip()
app = None
try:
    if until(lambda: 'Trust this folder?' in text() or re.search(r'^\W*❯', text(), re.M), 30) and 'Trust this folder?' in text(): p.write('\x1b[B'); time.sleep(.3); p.write('\r')
    new = until(lambda: set((D / 'sessions').glob('*.json')) - old); check('session connects by itself', new)
    f = new.pop(); I = f.stem; s = json.loads(f.read_text('utf-8')); check('session lists its models', len(s['models']) > 3); print('    ', s['model'], s['models'])
    # 1. /deck opens the window on this session
    say('/deck'); w = until(lambda: (r := ui('size')) and 'x' in r and r, 15); check('/deck opens the window', w)
    # 2. Model
    if int(w.split('x')[0]) < 900: ui('press:Open the full deck', 'wait:900')
    print(ui('press:Model ', 'wait:300', f'shot:{SHOT}/models.png', 'press:Use Sonnet', 'wait:300'))
    check('model switches while idle', until(lambda: json.loads(f.read_text('utf-8'))['model'] == 'sonnet', 8)); ui('press:Model ', 'wait:300', 'press:Use Haiku'); until(lambda: json.loads(f.read_text('utf-8'))['model'] == 'haiku', 8)
    ses = lambda: json.loads(f.read_text('utf-8'))
    print(ui('press:Effort ', 'wait:300', f'shot:{SHOT}/effort.png', 'press:Use effort High', 'wait:300')); check('effort is set while idle', until(lambda: ses().get('picked') == 'high' and ses()['effort'] == 'high', 8))
    # 3. Apply while Claude is working
    say('Run "sleep 9; echo one", then "echo two", then "echo three", each in its own Bash call, one after another. Follow instructions that arrive meanwhile right away. Then say FINISHED.')
    until(lambda: json.loads(f.read_text('utf-8'))['status'] == 'busy', 10); time.sleep(3)
    print(ui('type:verification-before-completion', 'wait:900', 'press:Select skill', 'wait:300', 'press:Apply the selection', 'wait:400', f'shot:{SHOT}/applied.png')); t = time.time()
    st = until(lambda: (v := json.loads((D / f'state/{I}.json').read_text('utf-8')))['skills'] and v, 40); check('selection reaches Claude mid-task', st)
    if st: print('     after', round(st['deliveredAt'] / 1000 - t, 1), 's;', st['skills'][0]['name'])
    check('Claude really loads it', until(lambda: json.loads((D / f'state/{I}.json').read_text('utf-8'))['loaded'], 40))
    until(lambda: json.loads(f.read_text('utf-8'))['status'] == 'idle', 60); time.sleep(1.5); ui('wait:600', f'shot:{SHOT}/loaded.png')
    check('effort holds through the work', ses()['effort'] == 'high'); say('/effort low'); time.sleep(2)
    # 4. Focus from the map, with the next prompt
    print(ui('press:Codebase', 'wait:3500', 'press:Add file to focus', 'wait:300', 'press:Apply the selection', 'wait:400', f'shot:{SHOT}/focus.png'))
    q = json.loads((D / f'queue/{I}.json').read_text('utf-8')); check('focus is queued for the idle session', q['focus']); print('    ', q['focus'])
    say('Use the codebase_map tool once with an empty query, then answer with one line: which path did the user mark as the focus?')
    log = lambda: ''.join(x.read_text('utf-8') for x in (H / '.claude/projects').glob(f'*/{I}.jsonl'))
    until(lambda: json.loads(f.read_text('utf-8'))['status'] == 'busy', 10); until(lambda: json.loads(f.read_text('utf-8'))['status'] == 'idle', 60)
    rows = [json.loads(l) for l in log().splitlines()]; last = ''.join(c.get('text', '') for r in rows[-12:] if r.get('type') == 'assistant' for c in r['message']['content'])
    check('Claude sees the focus', pathlib.PurePath(q['focus'][0]).name in last); check('Claude uses the map', 'mcp__skill-deck__codebase_map' in log() and 'Most imported' in log()); print('    ', last[-160:])
    check('a later /effort in Claude Code wins', 'picked' not in ses() and ses()['effort'] == 'low'); print('    ', {k: v for k, v in ses().items() if 'effort' in k or k == 'picked'}, 'efforts in the transcript:', sorted({str(r.get('effort') or r.get('message', {}).get('effort')) for r in rows if r.get('type') == 'assistant'}))
    say('/exit'); until(lambda: not f.exists(), 15); check('closed session leaves the list', not f.exists())
finally:
    SETTINGS.write_bytes(before)
    if p.isalive(): p.terminate(force=True)
print(sum(ok.values()), 'of', len(ok)); raise SystemExit(not all(ok.values()))
