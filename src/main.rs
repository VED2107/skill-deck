#![cfg_attr(not(test), windows_subsystem = "windows")]
//! Skill Deck: choose Claude Code skills in a native window. The bridge plugin in `bridge/` delivers them.
mod code;
mod core;
mod graph;
mod input;
mod setup;
mod ui;
mod update;
mod win;

use gpui::{App, Bounds, QuitMode, TitlebarOptions, WindowBounds, WindowHandle, WindowOptions, prelude::*, px, size};
use std::{cell::Cell, env, fs, rc::Rc};
use ui::Deck;

#[derive(Default)]
struct Slot { window: Cell<Option<WindowHandle<Deck>>>, opening: Cell<bool> }
type Open = Rc<Slot>;

/// Focus the window, or create it. It is destroyed on close, so a hidden Skill Deck holds no window or GPU surface.
fn show(slot: &Open, quick: bool, session: Option<String>, hotkey_ok: bool, cx: &mut App) {
    if let Some(w) = slot.window.get() {
        let id = session.clone();
        if w.update(cx, |d, window, cx| { if let Some(i) = id { d.target(i, cx) } window.activate_window() }).is_ok() { return; }
    }
    // Opening is asynchronous: a second key press must not open a second window.
    if slot.opening.replace(true) { return; }
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::centered(None, ui::window_size(quick), cx))),
        titlebar: Some(TitlebarOptions { title: Some("Skill Deck".into()), appears_transparent: true, ..Default::default() }),
        window_min_size: Some(size(px(680.), px(440.))),
        ..Default::default()
    };
    let window = cx.open_window(options, move |window, cx| cx.new(|cx| Deck::new(quick, session, hotkey_ok, window, cx)));
    let slot = slot.clone();
    cx.spawn(async move |_| { slot.window.set(window.await.ok()); slot.opening.set(false); win::test_scaling(); }).detach();
    cx.activate(true);
}

fn report(r: Result<String, String>, quiet: bool) {
    let (text, bad) = match r { Ok(t) => (t, false), Err(t) => (t, true) };
    let _ = fs::create_dir_all(core::data());
    if bad { let _ = fs::write(core::data().join("setup-error.txt"), &text); }
    if !quiet { win::message(&text, bad); }
    if bad { std::process::exit(1); }
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let session = args.iter().position(|a| a == "--session").and_then(|i| args.get(i + 1)).cloned();
    // `--map <folder> <words>`: the bridge's lookup tool. Prints and ends; no window.
    if let Some(i) = args.iter().position(|a| a == "--map") {
        use std::io::Write;
        let root = core::project_root(std::path::Path::new(args.get(i + 1).map_or(".", |s| s)));
        let _ = std::io::stdout().write_all(graph::open(&root).answer(args.get(i + 2).map_or("", |s| s)).as_bytes());
        return;
    }
    // The installer is this same program under another name.
    let named_setup = env::current_exe().is_ok_and(|p| p.file_stem().is_some_and(|n| n.to_string_lossy().to_lowercase().contains("setup")));
    let quiet = args.iter().any(|a| a == "--quiet");
    if args.iter().any(|a| a == "--uninstall") {
        return report(setup::uninstall(args.iter().any(|a| a == "--everything")).map(|_| "Skill Deck was removed.".into()), quiet);
    }
    // `--update`: started by the running app after the user pressed Update.
    let updating = args.iter().any(|a| a == "--update");
    if named_setup || updating || args.iter().any(|a| a == "--install") {
        if !quiet && !updating && !win::confirm(concat!("Install Skill Deck ", env!("CARGO_PKG_VERSION"), " for your account?\n\nIt will:\n\u{2022} copy the program to your local app data folder\n\u{2022} add shortcuts to the desktop and the Start menu\n\u{2022} add a small Claude Code plugin, skill-deck, that connects your sessions\n\nOnce a day it asks GitHub for the newest version. Settings can turn that off.\n\nNo administrator rights are needed. You can remove all of it in Windows Settings > Apps.")) { return; }
        let done = setup::install();
        if let (Ok(exe), false) = (&done, quiet) { let _ = std::process::Command::new(exe).spawn(); return; }
        return report(done.map(|_| "Installed.".into()), quiet);
    }
    // What the running copy should open when it is asked to.
    let note = core::data().join("open.txt");
    if !args.iter().any(|a| a == "--resident") {
        let _ = fs::create_dir_all(core::data());
        let _ = fs::write(&note, session.clone().unwrap_or_default());
    }
    let Some(event) = win::single_instance() else { return };
    if session.is_some() && !args.iter().any(|a| a == "--resident") {
        // Started by `/deck`: hand over to a copy that outlives the session, once this one has let go of the name.
        win::release(event);
        win::spawn_resident(&args);
        return;
    }
    let background = args.iter().any(|a| a == "--background");
    let config: core::Config = core::load("config.json");
    let events = win::listen(event, &config.hotkey);
    gpui_platform::application().run(move |cx: &mut App| {
        cx.set_quit_mode(QuitMode::Explicit);
        ui::bind(cx);
        let slot: Open = Rc::default();
        if !background { show(&slot, session.is_some(), session, true, cx); }
        cx.spawn(async move |cx| {
            let events = std::sync::Arc::new(std::sync::Mutex::new(events));
            let mut hotkey_ok = true;
            loop {
                let rx = events.clone();
                let Ok(e) = cx.background_spawn(async move { rx.lock().unwrap().recv() }).await else { return };
                let slot = slot.clone();
                cx.update(|cx| match e {
                    win::Event::Hotkey => {
                        // The same shortcut closes the window when it is already in front.
                        let front = slot.window.get().and_then(|w| w.update(cx, |_, window, _| { let a = window.is_window_active(); if a { window.remove_window() } a }).ok()).unwrap_or(false);
                        if !front { show(&slot, true, None, hotkey_ok, cx); }
                    }
                    win::Event::Open => {
                        let id = fs::read_to_string(core::data().join("open.txt")).ok().filter(|s| !s.is_empty());
                        show(&slot, id.is_some(), id, hotkey_ok, cx);
                    }
                    win::Event::HotkeyResult(ok) => {
                        hotkey_ok = ok;
                        if !ok && let Some(w) = slot.window.get() { let _ = w.update(cx, |d, _, cx| d.hotkey_failed(cx)); }
                    }
                });
            }
        }).detach();
    });
}
