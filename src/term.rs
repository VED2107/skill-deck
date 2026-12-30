//! Terminals inside the window: Claude Code sessions and plain shells, each a real Windows console (ConPTY).
//! They belong to the program and not to the window, so closing the window does not end them.
//! Nothing here types on its own: input comes from the user's keys, mouse and paste only.
use crate::ui::{AMBER, IVORY, MONO, MUTED, ORANGE, RAISED, SHEET};
use alacritty_terminal::event::{Event as Vt, EventListener, WindowSize};
use alacritty_terminal::event_loop::{EventLoop, EventLoopSender, Msg};
use alacritty_terminal::grid::{Dimensions, Scroll};
use alacritty_terminal::index::{Column, Line, Point as Cell, Side};
use alacritty_terminal::selection::{Selection, SelectionType};
use alacritty_terminal::sync::FairMutex;
use alacritty_terminal::term::{Config, Osc52, Term, TermMode, cell::Flags};
use alacritty_terminal::tty;
use alacritty_terminal::vte::ansi::{Color, CursorShape, NamedColor, Rgb};
use gpui::{
    App, Bounds, ClipboardItem, Context, ElementInputHandler, EntityInputHandler, FocusHandle, Focusable, Font, FontStyle, FontWeight, Global, KeyBinding, KeyDownEvent, Keystroke, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, NoAction, Pixels, Point, Role,
    ScrollEvent, TextRun, UTF16Selection, UnderlineStyle, StrikethroughStyle, Window, actions, canvas, div, fill, font, point, prelude::*, px, rgb, rgba, size,
};
use std::{borrow::Cow, cell::Cell as Slot, collections::HashMap, ops::Range, path::PathBuf, rc::Rc, sync::{Arc, LazyLock, Mutex, mpsc}};

const TEXT: f32 = 13.;
const ROW: f32 = 18.;
const HISTORY: usize = 10_000;

actions!(terminal, [Copy, Paste]);
pub fn bind(cx: &mut App) {
    let c = Some("Terminal");
    cx.bind_keys([KeyBinding::new("ctrl-shift-c", Copy, c), KeyBinding::new("ctrl-shift-v", Paste, c), KeyBinding::new("ctrl-v", Paste, c), KeyBinding::new("shift-insert", Paste, c)]);
    // The window's own shortcuts step aside, so the program in the terminal gets these keys.
    cx.bind_keys(["up", "down", "pageup", "pagedown", "enter", "ctrl-enter", "escape", "tab", "shift-tab", "ctrl-d", "ctrl-s", "ctrl-e", "ctrl-m", "ctrl-g", "ctrl-j", "ctrl-k", "ctrl-backspace", "alt-left", "alt-right", "ctrl-,"].map(|k| KeyBinding::new(k, NoAction {}, c)));
}

/// What runs in a terminal, which decides what closing it means.
#[derive(Clone, PartialEq, Debug)]
pub enum Runs { /** Our own Claude Code session: closing ends it, and it can be resumed. */ Claude, /** A background session shown here: closing only lets go of it. */ Attached, Shell }

pub struct Tab {
    pub id: usize, pub title: String, pub named: bool, pub runs: Runs, pub pid: u32,
    /// Exit code, once the program ended.
    pub ended: Option<Option<i32>>,
    term: Arc<FairMutex<Term<Proxy>>>, tx: EventLoopSender, size: (u16, u16),
}
#[derive(Default)]
pub struct Tabs { pub all: Vec<Tab>, next: usize }
impl Global for Tabs {}

static NEWS: LazyLock<(mpsc::Sender<(usize, Vt)>, Mutex<Option<mpsc::Receiver<(usize, Vt)>>>)> = LazyLock::new(|| { let (a, b) = mpsc::channel(); (a, Mutex::new(Some(b))) });
#[derive(Clone)]
pub struct Proxy(usize);
impl EventListener for Proxy { fn send_event(&self, e: Vt) { let _ = NEWS.0.send((self.0, e)); } }

struct Grid { cols: usize, rows: usize }
impl Dimensions for Grid { fn total_lines(&self) -> usize { self.rows } fn screen_lines(&self) -> usize { self.rows } fn columns(&self) -> usize { self.cols } }

impl Tab {
    pub fn alive(&self) -> bool { self.ended.is_none() }
    fn send(&self, b: impl Into<Cow<'static, [u8]>>) { let b = b.into(); if self.alive() && !b.is_empty() { let _ = self.tx.send(Msg::Input(b)); } }
    fn resize(&mut self, cols: u16, rows: u16, cell: Pixels) {
        if self.size == (cols, rows) || cols < 2 || rows < 1 { return; }
        self.size = (cols, rows);
        self.term.lock().resize(Grid { cols: cols as usize, rows: rows as usize });
        let _ = self.tx.send(Msg::Resize(WindowSize { num_lines: rows, num_cols: cols, cell_width: f32::from(cell) as u16, cell_height: ROW as u16 }));
    }
    #[cfg(test)]
    fn text(&self) -> String { let t = self.term.lock(); t.bounds_to_string(Cell::new(Line(0), Column(0)), Cell::new(t.bottommost_line(), t.last_column())) }
}

/// Start a program in a new terminal. Arguments go to it as they are; no shell reads them.
pub fn open(cx: &mut App, title: &str, runs: Runs, program: PathBuf, args: Vec<String>, cwd: PathBuf, env: HashMap<String, String>) -> std::io::Result<usize> {
    let id = { let t = cx.default_global::<Tabs>(); t.next += 1; t.next };
    let tab = start(id, title, runs, program, args, cwd, env)?;
    cx.global_mut::<Tabs>().all.push(tab);
    Ok(id)
}
fn start(id: usize, title: &str, runs: Runs, program: PathBuf, args: Vec<String>, cwd: PathBuf, mut env: HashMap<String, String>) -> std::io::Result<Tab> {
    let size = (100u16, 30u16);
    env.insert("TERM".into(), "xterm-256color".into());
    env.insert("COLORTERM".into(), "truecolor".into());
    let o = tty::Options { shell: Some(tty::Shell::new(program.to_string_lossy().into_owned(), args)), working_directory: Some(cwd), drain_on_exit: true, env, escape_args: true };
    let pty = tty::new(&o, WindowSize { num_lines: size.1, num_cols: size.0, cell_width: 8, cell_height: ROW as u16 }, id as u64)?;
    let pid = pty.child_watcher().pid().map_or(0, |p| p.get());
    // Programs may not read or write the clipboard through escape codes.
    let config = Config { scrolling_history: HISTORY, osc52: Osc52::Disabled, ..Default::default() };
    let term = Arc::new(FairMutex::new(Term::new(config, &Grid { cols: size.0 as usize, rows: size.1 as usize }, Proxy(id))));
    let work = EventLoop::new(term.clone(), Proxy(id), pty, true, false)?;
    let tx = work.channel();
    work.spawn();
    Ok(Tab { id, title: title.into(), named: !title.is_empty(), runs, pid, ended: None, term, tx, size })
}
/// End what runs in a terminal and forget it.
pub fn close(id: usize, cx: &mut App) { cx.default_global::<Tabs>().all.retain(|t| { if t.id == id { let _ = t.tx.send(Msg::Shutdown); } t.id != id }); }

/// Runs for as long as the program does: passes on what the terminals report. It sleeps until there is something.
pub fn listen(cx: &mut App) {
    let Some(rx) = NEWS.1.lock().unwrap().take() else { return };
    cx.default_global::<Tabs>();
    let rx = Arc::new(Mutex::new(rx));
    cx.spawn(async move |cx| loop {
        let r = rx.clone();
        let Ok(batch) = cx.background_spawn(async move {
            let r = r.lock().unwrap();
            let first = r.recv()?;
            // A screen is drawn in many small writes. Take what arrives within half a frame as one change.
            std::thread::sleep(std::time::Duration::from_millis(7));
            Ok::<_, mpsc::RecvError>(std::iter::once(first).chain(r.try_iter()).collect::<Vec<_>>())
        }).await else { return };
        cx.update(|cx| {
            cx.global_mut::<Tabs>().hear(batch);
            cx.refresh_windows();
        });
    }).detach();
}
impl Tabs {
    fn hear(&mut self, batch: Vec<(usize, Vt)>) {
        for (id, e) in batch {
            let Some(t) = self.all.iter_mut().find(|t| t.id == id) else { continue };
            match e {
                Vt::PtyWrite(s) => t.send(s.into_bytes()),
                Vt::ColorRequest(i, f) => t.send(f(Rgb::from(indexed(i))).into_bytes()),
                Vt::TextAreaSizeRequest(f) => t.send(f(WindowSize { num_lines: t.size.1, num_cols: t.size.0, cell_width: 8, cell_height: ROW as u16 }).into_bytes()),
                // A title is text from a program: one line, and not long.
                Vt::Title(s) if !t.named => t.title = { let s: String = s.chars().filter(|c| !c.is_control()).take(300).collect(); let s = match s.strip_suffix(".exe") { Some(p) => p.rsplit(['\\', '/']).next().unwrap_or(p).to_string(), None => s }; s.chars().take(60).collect() },
                Vt::ChildExit(s) => t.ended = Some(s.code()),
                Vt::Exit => t.ended = t.ended.or(Some(None)),
                _ => {}
            }
        }
    }
}

// ---- Colours: the sixteen names in this program's warm tones, the rest as the standard says ----

const NAMED: [u32; 16] = [0x2a2622, 0xe5735a, 0x9fb56a, 0xe8a548, 0x7fa3c4, 0xc08fb0, 0x7fb5a8, 0xc9c0b1, 0x6f675c, 0xf08d76, 0xb7cd82, 0xf3bd6c, 0x9bbcd9, 0xd5a8c7, 0x9accc0, 0xf3ecdf];
struct Hex(u32);
fn indexed(i: usize) -> Hex {
    Hex(match i {
        0..16 => NAMED[i],
        16..232 => { let i = i as u32 - 16; let v = |x: u32| if x == 0 { 0 } else { 55 + x * 40 }; v(i / 36) << 16 | v(i / 6 % 6) << 8 | v(i % 6) }
        232..=255 => { let g = 8 + (i as u32 - 232) * 10; g << 16 | g << 8 | g }
        257 => SHEET, 256 => IVORY,
        _ => IVORY,
    })
}
impl From<Hex> for Rgb { fn from(h: Hex) -> Rgb { Rgb { r: (h.0 >> 16) as u8, g: (h.0 >> 8) as u8, b: h.0 as u8 } } }
fn color(c: Color, set: &alacritty_terminal::term::color::Colors, bold: bool) -> u32 {
    let of = |c: Rgb| (c.r as u32) << 16 | (c.g as u32) << 8 | c.b as u32;
    match c {
        Color::Spec(c) => of(c),
        Color::Indexed(i) => set[i as usize].map_or(indexed(i as usize).0, of),
        Color::Named(n) => { let n = if bold && (n as usize) < 8 { n.to_bright() } else { n }; if let Some(c) = set[n] { return of(c); } match n { NamedColor::Foreground | NamedColor::BrightForeground => IVORY, NamedColor::Background => SHEET, NamedColor::DimForeground => MUTED, NamedColor::Cursor => AMBER, n if (n as usize) < 16 => NAMED[n as usize], _ => MUTED } }
    }
}

// ---- Keys ----

/// What a key means to a program in a terminal. `None` for plain text, which arrives through Windows' own text input.
fn bytes(k: &Keystroke, mode: TermMode) -> Option<Vec<u8>> {
    let m = &k.modifiers;
    if m.platform { return None; }
    // AltGr is Ctrl with Alt, and writes a character.
    if m.control && m.alt && k.key_char.is_some() { return None; }
    let n = 1 + m.shift as u8 + 2 * m.alt as u8 + 4 * m.control as u8;
    let app = mode.contains(TermMode::APP_CURSOR);
    let csi = |c: char| Some(if n > 1 { format!("\x1b[1;{n}{c}") } else if app { format!("\x1bO{c}") } else { format!("\x1b[{c}") }.into_bytes());
    let tilde = |d: u8| Some(if n > 1 { format!("\x1b[{d};{n}~") } else { format!("\x1b[{d}~") }.into_bytes());
    let alt = |b: &[u8]| Some(if m.alt { [b"\x1b", b].concat() } else { b.to_vec() });
    match k.key.as_str() {
        "enter" if m.shift || m.control => Some(b"\x1b\r".to_vec()), // a new line in Claude Code
        "enter" => alt(b"\r"), "escape" => Some(b"\x1b".to_vec()), "tab" if m.shift => Some(b"\x1b[Z".to_vec()), "tab" => Some(b"\t".to_vec()),
        "backspace" if m.control => Some(b"\x17".to_vec()), "backspace" => alt(b"\x7f"), "space" if m.control => Some(vec![0]),
        "up" => csi('A'), "down" => csi('B'), "right" => csi('C'), "left" => csi('D'), "home" => csi('H'), "end" => csi('F'),
        "insert" => tilde(2), "delete" => tilde(3), "pageup" => tilde(5), "pagedown" => tilde(6),
        "f1" => Some(b"\x1bOP".to_vec()), "f2" => Some(b"\x1bOQ".to_vec()), "f3" => Some(b"\x1bOR".to_vec()), "f4" => Some(b"\x1bOS".to_vec()),
        "f5" => tilde(15), "f6" => tilde(17), "f7" => tilde(18), "f8" => tilde(19), "f9" => tilde(20), "f10" => tilde(21), "f11" => tilde(23), "f12" => tilde(24),
        s if m.control && s.len() == 1 => { let c = s.as_bytes()[0]; let b = match c { b'a'..=b'z' => c - b'a' + 1, b'[' => 27, b'\\' => 28, b']' => 29, b'^' | b'6' => 30, b'_' | b'-' | b'/' => 31, _ => return None }; alt(&[b]) }
        s if m.alt && s.len() == 1 => Some(format!("\x1b{}", if m.shift { s.to_uppercase() } else { s.into() }).into_bytes()),
        _ => None,
    }
}
/// Pasted text as it may be sent. Escape codes and other control characters are taken out: they could press keys.
fn clean(s: &str, bracketed: bool) -> Vec<u8> {
    let s: String = s.replace("\r\n", "\n").replace('\r', "\n").chars().filter(|c| !c.is_control() || matches!(c, '\n' | '\t')).collect();
    if bracketed { format!("\x1b[200~{s}\x1b[201~").into_bytes() } else { s.replace('\n', "\r").into_bytes() }
}

// ---- The view of one terminal ----

pub struct TermView { pub tab: usize, focus: FocusHandle, bounds: Rc<Slot<Bounds<Pixels>>>, cell: Pixels, marked: String, /** Text of several lines waits here until the user agrees, when the program would run each line. */ held: Option<String>, drag: bool, wheel: f32 }
impl Focusable for TermView { fn focus_handle(&self, _: &App) -> FocusHandle { self.focus.clone() } }

impl TermView {
    pub fn new(tab: usize, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let ts = window.text_system();
        let cell = ts.ch_advance(ts.resolve_font(&font(*MONO)), px(TEXT)).unwrap_or(px(7.6));
        TermView { tab, focus: cx.focus_handle(), bounds: Rc::default(), cell, marked: String::new(), held: None, drag: false, wheel: 0. }
    }
    fn with<R>(&self, cx: &App, f: impl FnOnce(&Tab) -> R) -> Option<R> { cx.try_global::<Tabs>()?.all.iter().find(|t| t.id == self.tab).map(f) }
    fn mode(&self, cx: &App) -> TermMode { self.with(cx, |t| *t.term.lock().mode()).unwrap_or(TermMode::NONE) }
    /// Send what the user typed, and go back to the last line and drop the selection, as every terminal does.
    fn typed(&self, b: Vec<u8>, cx: &App) { self.with(cx, |t| { { let mut g = t.term.lock(); g.scroll_display(Scroll::Bottom); g.selection = None; } t.send(b); }); }
    fn cell_at(&self, p: Point<Pixels>, cx: &App) -> Option<(Cell, Side, (usize, usize))> {
        let b = self.bounds.get();
        self.with(cx, |t| {
            let g = t.term.lock();
            let (x, y) = (f32::from(p.x - b.origin.x) / f32::from(self.cell), f32::from(p.y - b.origin.y) / ROW);
            let (c, r) = ((x.max(0.) as usize).min(g.columns() - 1), (y.max(0.) as usize).min(g.screen_lines() - 1));
            (Cell::new(Line(r as i32 - g.grid().display_offset() as i32), Column(c)), if x.fract() > 0.5 { Side::Right } else { Side::Left }, (c, r))
        })
    }
    /// Tell the program about the mouse, if it asked. Shift keeps the mouse for selecting.
    fn report(&self, button: u8, at: Point<Pixels>, up: bool, shift: bool, cx: &App) -> bool {
        let m = self.mode(cx);
        if shift || !m.intersects(TermMode::MOUSE_MODE) || !m.contains(TermMode::SGR_MOUSE) { return false; }
        if let Some((_, _, (c, r))) = self.cell_at(at, cx) { self.with(cx, |t| t.send(format!("\x1b[<{button};{};{}{}", c + 1, r + 1, if up { 'm' } else { 'M' }).into_bytes())); }
        true
    }
    fn copy(&mut self, cx: &mut Context<Self>) -> bool {
        let s = self.with(cx, |t| { let mut g = t.term.lock(); let s = g.selection_to_string(); g.selection = None; s }).flatten().filter(|s| !s.is_empty());
        let any = s.is_some();
        if let Some(s) = s { cx.write_to_clipboard(ClipboardItem::new_string(s)); cx.notify(); }
        any
    }
    fn paste(&mut self, cx: &mut Context<Self>) {
        let Some(s) = cx.read_from_clipboard().and_then(|c| c.text()) else { return };
        let safe = self.mode(cx).contains(TermMode::BRACKETED_PASTE);
        if !safe && s.trim_end().contains('\n') { self.held = Some(s); return cx.notify(); }
        self.typed(clean(&s, safe), cx);
    }
    fn key(&mut self, e: &KeyDownEvent, cx: &mut Context<Self>) {
        let k = &e.keystroke;
        if k.modifiers.control && !k.modifiers.shift && !k.modifiers.alt && k.key == "c" && self.copy(cx) { return cx.stop_propagation(); }
        if k.modifiers.shift && matches!(k.key.as_str(), "pageup" | "pagedown") && !self.mode(cx).contains(TermMode::ALT_SCREEN) { let up = k.key == "pageup"; self.with(cx, |t| t.term.lock().scroll_display(if up { Scroll::PageUp } else { Scroll::PageDown })); cx.stop_propagation(); return cx.notify(); }
        if let Some(b) = bytes(k, self.mode(cx)) { self.typed(b, cx); cx.stop_propagation(); }
    }
}

/// Text that Windows composes: ordinary keys, dead keys, AltGr and input methods.
impl EntityInputHandler for TermView {
    fn text_for_range(&mut self, _: Range<usize>, _: &mut Option<Range<usize>>, _: &mut Window, _: &mut Context<Self>) -> Option<String> { None }
    fn selected_text_range(&mut self, _: bool, _: &mut Window, _: &mut Context<Self>) -> Option<UTF16Selection> { Some(UTF16Selection { range: 0..0, reversed: false }) }
    fn set_selected_text_range(&mut self, _: Range<usize>, _: &mut Window, _: &mut Context<Self>) {}
    fn text_length_utf16(&mut self, _: &mut Window, _: &mut Context<Self>) -> Option<usize> { Some(0) }
    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> { (!self.marked.is_empty()).then(|| 0..self.marked.encode_utf16().count()) }
    fn unmark_text(&mut self, _: &mut Window, cx: &mut Context<Self>) { self.marked.clear(); cx.notify(); }
    fn replace_text_in_range(&mut self, _: Option<Range<usize>>, s: &str, _: &mut Window, cx: &mut Context<Self>) { self.marked.clear(); let s: String = s.chars().filter(|c| !c.is_control()).collect(); self.typed(s.into_bytes(), cx); cx.notify(); }
    fn replace_and_mark_text_in_range(&mut self, _: Option<Range<usize>>, s: &str, _: Option<Range<usize>>, _: &mut Window, cx: &mut Context<Self>) { self.marked = s.into(); cx.notify(); }
    fn bounds_for_range(&mut self, _: Range<usize>, b: Bounds<Pixels>, _: &mut Window, cx: &mut Context<Self>) -> Option<Bounds<Pixels>> {
        let at = self.with(cx, |t| { let g = t.term.lock(); g.grid().cursor.point })?;
        Some(Bounds::new(b.origin + point(self.cell * at.column.0 as f32, px(at.line.0 as f32 * ROW)), size(self.cell, px(ROW))))
    }
    fn character_index_for_point(&mut self, _: Point<Pixels>, _: &mut Window, _: &mut Context<Self>) -> Option<usize> { None }
}

struct Run { col: usize, text: String, fg: u32, flags: Flags }

impl Render for TermView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (store, cell, tab, me, focused) = (self.bounds.clone(), self.cell, self.tab, cx.entity(), self.focus.is_focused(window));
        let (focus, marked) = (self.focus.clone(), self.marked.clone());
        div().id(("terminal", self.tab)).key_context("Terminal").track_focus(&self.focus).role(Role::Terminal).aria_label("Terminal").relative().size_full().overflow_hidden()
            .on_action(cx.listener(|t, _: &Copy, _, cx| { t.copy(cx); })).on_action(cx.listener(|t, _: &Paste, _, cx| t.paste(cx)))
            .on_key_down(cx.listener(|t, e: &KeyDownEvent, _, cx| t.key(e, cx)))
            .on_mouse_down(MouseButton::Left, cx.listener(|t, e: &MouseDownEvent, w, cx| {
                w.focus(&t.focus, cx);
                if t.report(0, e.position, false, e.modifiers.shift, cx) { return; }
                let Some((c, side, _)) = t.cell_at(e.position, cx) else { return };
                let kind = match e.click_count { 1 => SelectionType::Simple, 2 => SelectionType::Semantic, _ => SelectionType::Lines };
                t.with(cx, |t| t.term.lock().selection = Some(Selection::new(kind, c, side)));
                t.drag = true;
                cx.notify();
            }))
            .on_mouse_down(MouseButton::Right, cx.listener(|t, _: &MouseDownEvent, w, cx| { w.focus(&t.focus, cx); if !t.copy(cx) { t.paste(cx); } }))
            .on_mouse_move(cx.listener(|t, e: &MouseMoveEvent, _, cx| {
                if e.pressed_button != Some(MouseButton::Left) { t.drag = false; return; }
                if !t.drag { if t.mode(cx).intersects(TermMode::MOUSE_DRAG | TermMode::MOUSE_MOTION) { t.report(32, e.position, false, e.modifiers.shift, cx); } return; }
                if let Some((c, side, _)) = t.cell_at(e.position, cx) { t.with(cx, |t| if let Some(s) = &mut t.term.lock().selection { s.update(c, side); }); cx.notify(); }
            }))
            .on_mouse_up(MouseButton::Left, cx.listener(|t, e: &MouseUpEvent, _, cx| { if t.drag { t.drag = false; } else { t.report(0, e.position, true, e.modifiers.shift, cx); } }))
            .on_scroll(cx.listener(|t, e: &ScrollEvent, _, cx| {
                t.wheel += f32::from(e.delta.pixel_delta(px(ROW)).y) / ROW;
                let n = t.wheel.trunc() as i32;
                t.wheel -= n as f32;
                if n == 0 { return; }
                let m = t.mode(cx);
                if m.intersects(TermMode::MOUSE_MODE) && !e.modifiers.shift { for _ in 0..n.unsigned_abs().min(10) { t.report(if n > 0 { 64 } else { 65 }, e.position, false, false, cx); } }
                else if m.contains(TermMode::ALT_SCREEN) { if m.contains(TermMode::ALTERNATE_SCROLL) { t.with(cx, |t| t.send((if n > 0 { "\x1bOA" } else { "\x1bOB" }).repeat(n.unsigned_abs().min(10) as usize).into_bytes())); } }
                else { t.with(cx, |t| t.term.lock().scroll_display(Scroll::Delta(n))); cx.notify(); }
            }))
            .child(canvas(move |b, _, cx| {
                store.set(b);
                let (cols, rows) = ((f32::from(b.size.width) / f32::from(cell)) as u16, (f32::from(b.size.height) / ROW) as u16);
                if let Some(t) = cx.default_global::<Tabs>().all.iter_mut().find(|t| t.id == tab) { t.resize(cols, rows, cell); }
            }, move |b, _, window, cx| {
                window.handle_input(&focus, ElementInputHandler::new(b, me), cx);
                let Some(t) = cx.try_global::<Tabs>().and_then(|t| t.all.iter().find(|t| t.id == tab)) else { return };
                // Copy what is drawn, then let go of the lock: the program may be writing.
                let (mut rows, mut fills, cursor, shift, total) = {
                    let g = t.term.lock();
                    let c = g.renderable_content();
                    let shift = c.display_offset as i32;
                    let (mut rows, mut fills): (Vec<Vec<Run>>, Vec<(usize, usize, usize, u32)>) = ((0..g.screen_lines()).map(|_| vec![]).collect(), vec![]);
                    for x in c.display_iter {
                        let (r, col) = ((x.point.line.0 + shift) as usize, x.point.column.0);
                        if r >= rows.len() || x.flags.intersects(Flags::WIDE_CHAR_SPACER | Flags::LEADING_WIDE_CHAR_SPACER) { continue; }
                        let wide = if x.flags.contains(Flags::WIDE_CHAR) { 2 } else { 1 };
                        let (mut fg, mut bg) = (color(x.fg, c.colors, x.flags.contains(Flags::BOLD)), color(x.bg, c.colors, false));
                        if x.flags.contains(Flags::INVERSE) { std::mem::swap(&mut fg, &mut bg); }
                        if x.flags.contains(Flags::DIM) { fg = crate::code::shade(fg, 0.62); }
                        if c.selection.is_some_and(|s| s.contains(x.point)) { (fg, bg) = (IVORY, 0x5a3a24); }
                        if bg != SHEET { match fills.last_mut() { Some(f) if f.0 == r && f.1 + f.2 == col && f.3 == bg => f.2 += wide, _ => fills.push((r, col, wide, bg)) } }
                        if x.flags.contains(Flags::HIDDEN) || x.c == ' ' && !x.flags.intersects(Flags::ALL_UNDERLINES | Flags::STRIKEOUT) { continue; }
                        let look = x.flags & (Flags::BOLD | Flags::ITALIC | Flags::ALL_UNDERLINES | Flags::STRIKEOUT | Flags::WIDE_CHAR);
                        let ch = if x.c == '\t' { ' ' } else { x.c };
                        // Glyphs are laid on the grid, one a cell, so a run may hold only plain single-width characters.
                        let plain = wide == 1 && x.zerowidth().is_none() && (ch.is_ascii() || matches!(ch, '\u{2500}'..='\u{259f}'));
                        match rows[r].last_mut() {
                            Some(l) if plain && l.fg == fg && l.flags == look && l.col + l.text.chars().count() == col => l.text.push(ch),
                            _ => { let mut s = ch.to_string(); s.extend(x.zerowidth().into_iter().flatten()); if !plain { rows[r].push(Run { col, text: s, fg, flags: look | Flags::WIDE_CHAR }); } else { rows[r].push(Run { col, text: s, fg, flags: look }); } }
                        }
                    }
                    (rows, fills, c.cursor, shift, g.history_size())
                };
                let at = |r: usize, c: usize| b.origin + point(cell * c as f32, px(r as f32 * ROW));
                for (r, c, n, bg) in fills.drain(..) { window.paint_quad(fill(Bounds::new(at(r, c), size(cell * n as f32, px(ROW))), rgb(bg))); }
                let (cr, cc) = ((cursor.point.line.0 + shift).max(0) as usize, cursor.point.column.0);
                if cursor.shape != CursorShape::Hidden && cr < rows.len() && marked.is_empty() {
                    let r = match cursor.shape { CursorShape::Beam => Bounds::new(at(cr, cc), size(px(2.), px(ROW))), CursorShape::Underline => Bounds::new(at(cr, cc) + point(px(0.), px(ROW - 2.)), size(cell, px(2.))), _ => Bounds::new(at(cr, cc), size(cell, px(ROW))) };
                    if focused { window.paint_quad(fill(r, rgba((AMBER << 8) | 0xb0))); } else { window.paint_quad(gpui::outline(r, rgba((AMBER << 8) | 0x90), gpui::BorderStyle::Solid)); }
                }
                for (r, runs) in rows.drain(..).enumerate() {
                    for x in runs {
                        let f = Font { weight: if x.flags.contains(Flags::BOLD) { FontWeight::BOLD } else { FontWeight::NORMAL }, style: if x.flags.contains(Flags::ITALIC) { FontStyle::Italic } else { FontStyle::Normal }, ..font(*MONO) };
                        let single = x.flags.contains(Flags::WIDE_CHAR);
                        let run = TextRun { len: x.text.len(), font: f, color: rgb(x.fg).into(), background_color: None, underline: x.flags.intersects(Flags::ALL_UNDERLINES).then(|| UnderlineStyle { thickness: px(1.), color: None, wavy: x.flags.contains(Flags::UNDERCURL) }), strikethrough: x.flags.contains(Flags::STRIKEOUT).then(|| StrikethroughStyle { thickness: px(1.), color: None }) };
                        let line = window.text_system().shape_line(x.text.into(), px(TEXT), &[run], (!single).then_some(cell));
                        let _ = line.paint(at(r, x.col), px(ROW), gpui::TextAlign::Left, None, window, cx);
                    }
                }
                if !marked.is_empty() { crate::code::write(marked, at(cr, cc), TEXT, *MONO, AMBER, window, cx); }
                if shift > 0 { let h = b.size.height * (0.12_f32).max(1. - total as f32 / (total as f32 + 60.)); let y = (b.size.height - h) * (1. - shift as f32 / total.max(1) as f32); window.paint_quad(fill(Bounds::new(point(b.right() - px(4.), b.top() + y), size(px(3.), h)), rgb(0x4a443c)).corner_radii(px(2.))); }
            }).size_full())
            .when_some(self.held.clone(), |e, s| {
                let n = s.trim_end().lines().count();
                let act = |id: &'static str, label: &'static str, main: bool| crate::ui::button(id, label).h(px(28.)).bg(rgb(if main { ORANGE } else { RAISED })).text_color(rgb(if main { SHEET } else { IVORY })).child(label);
                e.child(div().absolute().bottom(px(10.)).left(px(10.)).right(px(10.)).occlude().p(px(12.)).rounded(px(10.)).bg(rgb(0x231f1b)).border_1().border_color(rgb(0x4a443c)).flex().items_center().gap(px(10.)).text_size(px(13.))
                    .child(div().flex_1().min_w_0().child(format!("Paste {n} lines? This program may run each of them.")).child(div().truncate().text_size(px(12.)).text_color(rgb(MUTED)).child(s.lines().next().unwrap_or("").chars().take(120).collect::<String>())))
                    .child(act("paste-no", "Cancel", false).on_click(cx.listener(|t, _, _, cx| { t.held = None; cx.notify() }))).child(act("paste-yes", "Paste", true).on_click(cx.listener(|t, _, w, cx| { if let Some(s) = t.held.take() { let safe = t.mode(cx).contains(TermMode::BRACKETED_PASTE); t.typed(clean(&s, safe), cx); } w.focus(&t.focus, cx); cx.notify() }))))
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn k(s: &'static str) -> Keystroke { Keystroke::parse(s).unwrap() }
    #[test] fn keys_and_pastes() {
        let b = |s: &'static str, m| String::from_utf8(bytes(&k(s), m).unwrap()).unwrap();
        assert_eq!([b("up", TermMode::NONE), b("up", TermMode::APP_CURSOR), b("ctrl-right", TermMode::NONE), b("ctrl-c", TermMode::NONE), b("shift-tab", TermMode::NONE), b("alt-v", TermMode::NONE), b("shift-enter", TermMode::NONE)], ["\x1b[A", "\x1bOA", "\x1b[1;5C", "\x03", "\x1b[Z", "\x1bv", "\x1b\r"]);
        assert!(bytes(&k("a"), TermMode::NONE).is_none());
        assert_eq!(clean("a\r\nb\x1b[201~rm\x07", true), b"\x1b[200~a\nb[201~rm\x1b[201~");
        assert_eq!(clean("a\nb", false), b"a\rb");
    }
    #[test] fn a_real_console_runs_resizes_and_ends() {
        let rx = NEWS.1.lock().unwrap().take().unwrap();
        let cmd = PathBuf::from(std::env::var_os("ComSpec").unwrap());
        let mut tabs = Tabs { all: vec![start(1, "", Runs::Shell, cmd, vec!["/d".into(), "/k".into(), "echo h\u{e9}llo& ver".into()], std::env::temp_dir(), HashMap::from([("SKILL_DECK_TEST".into(), "yes it is".into())])).unwrap()], next: 1 };
        let wait = |tabs: &mut Tabs, f: &dyn Fn(&Tab) -> bool| { let end = std::time::Instant::now() + std::time::Duration::from_secs(10); while std::time::Instant::now() < end { if let Ok(e) = rx.recv_timeout(std::time::Duration::from_millis(100)) { tabs.hear(vec![e]); } if f(&tabs.all[0]) { return true; } } false };
        assert!(wait(&mut tabs, &|t| t.text().contains("h\u{e9}llo") && t.text().contains("Windows")), "{}", tabs.all[0].text());
        assert!(tabs.all[0].pid > 0);
        tabs.all[0].resize(60, 12, px(8.));
        tabs.all[0].send(b"echo %SKILL_DECK_TEST%\r".to_vec());
        assert!(wait(&mut tabs, &|t| t.text().contains("yes it is")) && tabs.all[0].term.lock().columns() == 60);
        tabs.all[0].send(b"exit 3\r".to_vec());
        assert!(wait(&mut tabs, &|t| t.ended == Some(Some(3))), "{:?}", tabs.all[0].ended);
    }
}
