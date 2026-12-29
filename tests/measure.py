"""Time until the window is on screen, and memory, for the built program with the skills of this PC. Close other test copies first."""
import ctypes, os, statistics as st, subprocess, sys, tempfile, time
from ctypes import wintypes as w
EXE = os.path.abspath(sys.argv[1] if len(sys.argv) > 1 else 'target/release/skill-deck.exe')
u = ctypes.WinDLL('user32'); k = ctypes.WinDLL('kernel32'); P = ctypes.WINFUNCTYPE(ctypes.c_bool, w.HWND, w.LPARAM)
class Mem(ctypes.Structure): _fields_ = [('cb', w.DWORD), ('faults', w.DWORD)] + [(n, ctypes.c_size_t) for n in ('peak', 'ws', 'a', 'b', 'c', 'd', 'commit', 'peakcommit', 'private')]
k.OpenProcess.restype = w.HANDLE; k.K32GetProcessMemoryInfo.argtypes = [w.HANDLE, ctypes.POINTER(Mem), w.DWORD]
def window(pid):
    out = []
    def f(h, _):
        p = w.DWORD(); u.GetWindowThreadProcessId(h, ctypes.byref(p))
        if p.value == pid and u.IsWindowVisible(h): out.append(h)
        return True
    u.EnumWindows(P(f), 0); return out
def mem(pid):
    h = k.OpenProcess(0x410, False, pid); m = Mem(cb=ctypes.sizeof(Mem)); k.K32GetProcessMemoryInfo(h, ctypes.byref(m), m.cb); return m.ws / 1e6, m.private / 1e6
def wait(pid, want, limit=10):
    t = time.perf_counter()
    while bool(window(pid)) != want:
        if time.perf_counter() - t > limit: raise SystemExit('no window')
        time.sleep(.002)
D = tempfile.mkdtemp(); open(D + '/config.json', 'w').write('{"hotkey":"Ctrl+Alt+Shift+F11","updates":false}')
env = os.environ | {'SKILL_DECK_DATA': D, 'SKILL_DECK_INSTANCE': 'measure'}; start, again, opened, back = [], [], [], []
for i in range(9):
    t = time.perf_counter(); p = subprocess.Popen([EXE], env=env); wait(p.pid, True); start.append((time.perf_counter() - t) * 1e3); time.sleep(1.2)
    if i == 8: opened = mem(p.pid)
    p.kill(); p.wait(); time.sleep(.3)
p = subprocess.Popen([EXE, '--background'], env=env); time.sleep(2.5); back = mem(p.pid)
for _ in range(9):
    # The hotkey itself, sent to the running copy: 11 is F11.
    for v in (0x11, 0x12, 0x10, 0x7A): u.keybd_event(v, 0, 0, 0)
    t = time.perf_counter()
    for v in (0x7A, 0x10, 0x12, 0x11): u.keybd_event(v, 0, 2, 0)
    wait(p.pid, True); again.append((time.perf_counter() - t) * 1e3); time.sleep(.6)
    for h in window(p.pid): u.PostMessageW(h, 0x10, 0, 0)
    wait(p.pid, False); time.sleep(.3)
p.kill(); f = lambda v: f'median {st.median(v):.0f} ms, slowest {max(v):.0f}'
print('start to window :', f(start[1:]), '| first', round(start[0])); print('shortcut to window :', f(again)); print('memory open :', [round(x, 1) for x in opened], 'background :', [round(x, 1) for x in back], 'MB (working set, private)'); print('program', round(os.path.getsize(EXE) / 1e6, 2), 'MB')
