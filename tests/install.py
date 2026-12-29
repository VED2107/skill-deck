"""Installs, updates and removes the built installer in a throwaway home, and checks that nothing of the user's own setup changes.
The Start menu entry of the throwaway home is not used by Windows, but the desktop shortcut and the Settings > Apps entry are real, so run this before installing the app."""
import hashlib, json, os, pathlib, shutil, subprocess, sys, tempfile, time, winreg
SETUP = pathlib.Path(sys.argv[1] if len(sys.argv) > 1 else 'dist/SkillDeckSetup.exe').resolve()
T = pathlib.Path(tempfile.mkdtemp(prefix='skill-deck-install-')); H = T / 'home with space'; D = T / 'data'; EXE = D / 'skill-deck.exe'
(H / '.claude').mkdir(parents=True); (H / 'AppData/Roaming/Microsoft/Windows/Start Menu/Programs').mkdir(parents=True)
real = pathlib.Path.home() / '.claude/settings.json'; digest = lambda p: hashlib.sha256(p.read_bytes()).hexdigest() if p.exists() else None; before = digest(real)
env = os.environ | {'SKILL_DECK_HOME': str(H), 'SKILL_DECK_DATA': str(D), 'SKILL_DECK_INSTANCE': 'install', 'CLAUDE_CONFIG_DIR': str(H / '.claude')}
APPS = r'Software\Microsoft\Windows\CurrentVersion\Uninstall\SkillDeck'
def reg(name):
    try:
        with winreg.OpenKey(winreg.HKEY_CURRENT_USER, APPS) as k: return winreg.QueryValueEx(k, name)[0]
    except OSError: return None
assert reg('DisplayName') is None, 'Skill Deck is installed; remove it first'
ok = []
def check(n, v): ok.append(bool(v)); print('ok  ' if v else 'FAIL', n, flush=True)
def run(exe, *a, e=env): return subprocess.run([str(exe), *a, '--quiet'], env=e, timeout=120).returncode
plugins = lambda: (json.loads((H / '.claude/settings.json').read_text('utf-8')) if (H / '.claude/settings.json').exists() else {}).get('enabledPlugins', {})
desktop = pathlib.Path(subprocess.run(['powershell', '-NoProfile', '-Command', "[Environment]::GetFolderPath('Desktop')"], capture_output=True, text=True).stdout.strip()) / 'Skill Deck.lnk'
bare = env | {'PATH': r'C:\Windows\System32;C:\Windows'}
check('without Claude Code it stops', run(SETUP, e=bare) == 1); check('  and says why', 'Claude Code was not found' in (D / 'setup-error.txt').read_text('utf-8')); check('  and installs nothing', not EXE.exists() and reg('DisplayName') is None)
t = time.time(); check('installs', run(SETUP) == 0); print('     in', round(time.time() - t, 1), 's')
check('program, shortcuts and Apps entry exist', EXE.exists() and desktop.exists() and (H / 'AppData/Roaming/Microsoft/Windows/Start Menu/Programs/Skill Deck.lnk').exists() and reg('DisplayName') == 'Skill Deck')
check('version is shown to Windows', reg('DisplayVersion') and reg('DisplayVersion') in open('Cargo.toml').read()); check('bridge is enabled', plugins().get('skill-deck@skill-deck') is True)
app = subprocess.Popen([str(EXE), '--background'], env=env); time.sleep(1.5); check('runs in the background', app.poll() is None)
(D / 'config.json').write_text('{"favorites":["kept"]}'); check('installs over a running copy', run(SETUP) == 0); time.sleep(.5); check('  which was closed', app.poll() is not None); check('  keeping favorites', 'kept' in (D / 'config.json').read_text())
check('uninstalls', run(EXE, '--uninstall') == 0); time.sleep(3)
check('program, shortcuts and Apps entry are gone', not EXE.exists() and not desktop.exists() and reg('DisplayName') is None); check('bridge is gone', 'skill-deck@skill-deck' not in plugins()); check('favorites stay', [p.name for p in D.iterdir()] == ['config.json'] or print('     left:', [p.name for p in D.iterdir()]))
check('installs again', run(SETUP) == 0); check('removes everything', run(EXE, '--uninstall', '--everything') == 0); time.sleep(3); check('  and leaves no folder', not D.exists() or print('     left:', [p.name for p in D.iterdir()]))
check("the user's own Claude Code settings did not change", digest(real) == before)
shutil.rmtree(T, ignore_errors=True); raise SystemExit(not all(ok))
