//! The window: sidebar, command bar, skill list, inspector and dock.
use std::sync::LazyLock;
use crate::core::{self, Advice, Show, CATEGORIES, Config, Defaults, Delivered, Label, PRESETS, Pick, Scope, Session, Skill, Status};
use crate::{input::TextInput, win};
use gpui::{
    Animation, AnimationExt, AnyElement, App, Bounds, Context, Div, Entity, FocusHandle, Focusable, FontWeight, KeyBinding, KeyDownEvent, MouseButton, MouseDownEvent,
    MouseMoveEvent, PathBuilder, Pixels, Role, ScrollStrategy, SharedString, Stateful, Task, Toggled, UniformListScrollHandle, Window, WindowControlArea, actions, canvas, div,
    ease_out_quint, fill, point, prelude::*, px, relative, rgb, rgba, size, uniform_list,
};
use std::{cell::Cell, collections::HashMap, path::PathBuf, rc::Rc, time::Duration};

// Warm neutrals: a dark frame, one sheet on it, and tones instead of lines. Orange means "yours": selected or primary. Amber means "live": Claude has really loaded it.
pub const BASE: u32 = 0x110f0d;
pub const SHEET: u32 = 0x1a1815;
pub const RAISED: u32 = 0x2a2622;
pub const LINE: u32 = 0x35302a;
pub const IVORY: u32 = 0xf3ecdf;
pub const SOFT: u32 = 0xc9c0b1;
pub const MUTED: u32 = 0x9a9184;
pub const ORANGE: u32 = 0xd9662b;
pub const AMBER: u32 = 0xe8a548;
pub const RED: u32 = 0xe5735a;
/// The first of these fonts this Windows has: the newer ones came with Windows 11.
fn installed(files: &[(&str, &'static str)], last: &'static str) -> &'static str {
    let dir = std::path::PathBuf::from(std::env::var_os("WINDIR").unwrap_or("C:/Windows".into())).join("Fonts");
    files.iter().find(|(f, _)| dir.join(f).is_file()).map_or(last, |x| x.1)
}
pub static SANS: LazyLock<&str> = LazyLock::new(|| installed(&[("SegUIVar.ttf", "Segoe UI Variable Text")], "Segoe UI"));
pub static DISPLAY: LazyLock<&str> = LazyLock::new(|| installed(&[("SegUIVar.ttf", "Segoe UI Variable Display")], "Segoe UI"));
pub static MONO: LazyLock<&str> = LazyLock::new(|| installed(&[("CascadiaMono.ttf", "Cascadia Mono")], "Consolas"));
static ICONS: LazyLock<&str> = LazyLock::new(|| installed(&[("SegoeIcons.ttf", "Segoe Fluent Icons")], "Segoe MDL2 Assets"));
const ROW: f32 = 54.;

actions!(deck, [Up, Down, PageUp, PageDown, Toggle, Apply, Dismiss, Favorite, SavePreset, Expand, Map, Codebase, NextSession, NextScope, ClearPicks, FocusNext, FocusPrev, Preferences, Overview, Back, Ahead, Commands, Terminals, NextTab]);

pub fn bind(cx: &mut App) {
    crate::input::bind(cx);
    crate::term::bind(cx);
    let c = Some("Deck");
    cx.bind_keys([
        KeyBinding::new("up", Up, c), KeyBinding::new("down", Down, c), KeyBinding::new("pageup", PageUp, c), KeyBinding::new("pagedown", PageDown, c),
        KeyBinding::new("enter", Toggle, Some("TextInput")), KeyBinding::new("ctrl-enter", Apply, c), KeyBinding::new("escape", Dismiss, c), KeyBinding::new("ctrl-d", Favorite, c),
        KeyBinding::new("ctrl-s", SavePreset, c), KeyBinding::new("ctrl-e", Expand, c), KeyBinding::new("ctrl-m", Map, c), KeyBinding::new("ctrl-g", Codebase, c), KeyBinding::new("ctrl-tab", NextSession, c),
        KeyBinding::new("ctrl-j", NextScope, c), KeyBinding::new("ctrl-backspace", ClearPicks, c), KeyBinding::new("tab", FocusNext, c), KeyBinding::new("shift-tab", FocusPrev, c),
        KeyBinding::new("ctrl-,", Preferences, c), KeyBinding::new("ctrl-1", Overview, c), KeyBinding::new("alt-left", Back, c), KeyBinding::new("alt-right", Ahead, c), KeyBinding::new("ctrl-k", Commands, c), KeyBinding::new("ctrl-shift-p", Commands, c), KeyBinding::new("ctrl-t", Terminals, c), KeyBinding::new("ctrl-shift-t", NextTab, c),
    ]);
}

#[derive(Clone, PartialEq, Debug)]
pub enum View { Now, Work, ForYou, Picked, Favorites, All, Category(&'static str), Presets, Map, Code, Settings }

/// Where one selected skill stands in the chosen session. Only the bridge can move it past Queued.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Stage { Selected, Queued, Delivered, Invoked }

pub struct Deck {
    pub skills: Vec<Skill>,
    rows: Vec<usize>,
    advice: HashMap<String, Advice>,
    pub picked: Vec<String>,
    pub cursor: usize,
    pub view: View,
    pub quick: bool,
    pub sessions: Vec<Session>,
    pub session: Option<String>,
    queued: Vec<String>,
    pub delivered: Option<Delivered>,
    defaults: Defaults,
    scope: Scope,
    pub cfg: Config,
    stack: Vec<&'static str>,
    stack_of: PathBuf,
    pub text: SharedString,
    /// Chips that are on: kinds from `core::FILTERS` and source names.
    tags: Vec<String>,
    ready_only: bool,
    show_sources: bool,
    show_models: bool,
    show_effort: bool,
    input: Entity<TextInput>,
    focus: FocusHandle,
    list: UniformListScrollHandle,
    note: Option<(SharedString, bool)>,
    note_id: usize,
    naming: bool,
    recording: bool,
    autostart: bool,
    scanning: bool,
    stars: Rc<Vec<Star>>,
    map_bounds: Rc<Cell<Bounds<Pixels>>>,
    hover: Option<usize>,
    pub code: crate::code::Code,
    /// What the bridge wrote down about the chosen session.
    pub now: crate::now::Now,
    pub work: crate::work::Work,
    /// What Claude is told about the skills that are not selected.
    pub show: Show,
    /// A newer version, when there is one, and whether it is being fetched.
    release: Option<crate::update::Release>,
    updating: bool,
    /// Quit was pressed once although terminals run.
    sure: bool,
    _poll: Task<()>,
}

impl Focusable for Deck { fn focus_handle(&self, _: &App) -> FocusHandle { self.focus.clone() } }

impl Deck {
    pub fn new(quick: bool, session: Option<String>, hotkey_ok: bool, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let input = cx.new(|cx| TextInput::new(SEARCH, cx));
        window.focus(&input.focus_handle(cx), cx);
        cx.observe(&input, |this, input, cx| {
            let t = input.read(cx).content.clone();
            if t != this.text { this.text = t; if !this.naming { this.cursor = 0; this.refresh(cx); if this.view == View::Code { this.code.cursor = 0; this.refresh_code(cx); } } }
        }).detach();
        let mut deck = Deck {
            skills: core::cached(), rows: vec![], advice: HashMap::new(), picked: vec![], cursor: 0, view: View::ForYou, quick, sessions: core::sessions(win::alive), session: None,
            queued: vec![], delivered: None, defaults: core::load("defaults.json"), scope: Scope::Session, cfg: core::load("config.json"), stack: vec![], stack_of: PathBuf::new(),
            text: "".into(), tags: vec![], ready_only: false, show_sources: false, show_models: false, show_effort: false, input, focus: cx.focus_handle(), list: UniformListScrollHandle::new(), note: None, note_id: 0, naming: false, recording: false, autostart: false,
            scanning: true, stars: Rc::new(vec![]), map_bounds: Rc::default(), hover: None, code: Default::default(), now: Default::default(), work: Default::default(), show: Show::default(), release: None, updating: false, sure: false, _poll: Task::ready(()),
        };
        let first = session.or_else(|| deck.sessions.iter().find(|s| s.connected).or(deck.sessions.first()).map(|s| s.id.clone()));
        deck.choose_session(first, cx);
        if !quick && deck.session.is_some() { deck.go(View::Now, cx); }
        if !hotkey_ok { deck.say(format!("{} is taken by another program. Choose another shortcut in Settings.", deck.cfg.hotkey), true, cx); }
        if deck.cfg.updates { deck.look_for_update(false, cx); }
        // Sessions and delivery change outside the app; look only while the window exists.
        deck._poll = cx.spawn(async move |this, cx| loop {
            cx.background_executor().timer(Duration::from_millis(700)).await;
            let sessions = cx.background_spawn(async { core::sessions(win::alive) }).await;
            if this.update(cx, |d, cx| d.sync(sessions, cx)).is_err() { return; }
        });
        deck
    }

    fn look_for_update(&mut self, asked: bool, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let found = cx.background_spawn(async move { crate::update::check(asked) }).await;
            let _ = this.update(cx, |d, cx| {
                match found {
                    Ok(r) => { if asked && r.is_none() { d.say(format!("{} is the newest version.", crate::update::VERSION), false, cx); } d.release = r; }
                    Err(e) if asked => d.say(format!("Could not look for a new version. {e}"), true, cx),
                    Err(_) => {} // offline is normal; the next opening tries again
                }
                cx.notify();
            });
        }).detach();
    }
    fn install_update(&mut self, cx: &mut Context<Self>) {
        let Some(r) = self.release.clone().filter(|_| !self.updating) else { return };
        let n = Self::running(cx);
        if n > 0 { return self.say(format!("The update restarts Skill Deck and would end what runs in {n} of its terminals. Close them first."), true, cx); }
        self.updating = true;
        self.say(format!("Downloading {}. Skill Deck restarts by itself.", r.version), false, cx);
        cx.spawn(async move |this, cx| {
            let done = cx.background_spawn(async move { crate::update::install(&r) }).await;
            let _ = this.update(cx, |d, cx| if let Err(e) = done { d.updating = false; d.say(format!("The update did not install. {e}"), true, cx) });
        }).detach();
    }

    fn sync(&mut self, sessions: Vec<Session>, cx: &mut Context<Self>) {
        self.follow_index(cx);
        self.launch_next(cx);
        let gone = self.session.as_ref().is_some_and(|i| !sessions.iter().any(|s| &s.id == i));
        let changed = sessions != self.sessions;
        self.sessions = sessions;
        if self.view == View::Work && self.work.follow() { cx.notify(); }
        if gone || self.session.is_none() { let next = self.sessions.first().map(|s| s.id.clone()); if next != self.session { self.choose_session(next, cx); } }
        if self.read_delivery() || changed { cx.notify(); }
    }

    fn read_delivery(&mut self) -> bool {
        let (q, d) = self.session.as_ref().map_or((vec![], None), |i| (core::queued(i).unwrap_or_default(), core::delivered(i)));
        let count = |d: &Option<Delivered>| d.as_ref().map(|d| (d.token.clone(), d.loaded.len()));
        let changed = q != self.queued || count(&d) != count(&self.delivered);
        let changed = self.read_now() || changed;
        self.queued = q;
        self.delivered = d;
        changed
    }

    pub fn choose_session(&mut self, id: Option<String>, cx: &mut Context<Self>) {
        self.session = id;
        self.read_delivery();
        self.code.focus = self.session.as_ref().and_then(|i| core::queued_focus(i)).unwrap_or_default();
        self.show = self.saved_show();
        if matches!(self.view, View::Code | View::Now | View::Work) { self.show_code(cx); }
        // Start from what this session already has, so applying again never drops a skill silently.
        self.picked = if !self.queued.is_empty() { self.queued.clone() } else { self.delivered.iter().flat_map(|d| d.skills.iter().map(|s| s.id.clone())).collect() };
        let cwd = self.current().map(|s| s.cwd.clone()).unwrap_or_default();
        if cwd != self.stack_of || self.scanning { self.scan(cwd, cx); }
        self.refresh(cx);
    }

    fn scan(&mut self, cwd: PathBuf, cx: &mut Context<Self>) {
        self.scanning = true;
        self.stack_of = cwd.clone();
        cx.spawn(async move |this, cx| {
            let of = cwd.clone();
            let (skills, stack) = cx.background_spawn(async move {
                let root = core::project_root(&cwd);
                let skills = core::discover((!cwd.as_os_str().is_empty()).then_some(root.as_path()));
                let _ = core::save("index.json", &skills);
                (skills, if cwd.as_os_str().is_empty() { vec![] } else { core::stack(&cwd) })
            }).await;
            this.update(cx, |d, cx| {
                if d.stack_of != of { return; }
                d.scanning = false;
                d.stack = stack;
                if d.skills != skills || d.stars.is_empty() { d.skills = skills; d.stars = Rc::new(stars(&d.skills)); }
                d.refresh(cx);
            }).ok();
        }).detach();
    }

    pub fn current(&self) -> Option<&Session> { self.sessions.iter().find(|s| Some(&s.id) == self.session.as_ref()) }
    fn skill(&self, id: &str) -> Option<&Skill> { self.skills.iter().find(|s| s.id == id) }
    fn at_cursor(&self) -> Option<&Skill> { self.rows.get(self.cursor).map(|i| &self.skills[*i]) }

    fn stage(&self, id: &str) -> Stage {
        let id = id.to_string();
        if self.queued.contains(&id) { return Stage::Queued; }
        match &self.delivered {
            Some(d) if d.loaded.iter().any(|l| l.id == id) => Stage::Invoked,
            Some(d) if d.skills.iter().any(|s| s.id == id) => Stage::Delivered,
            _ => Stage::Selected,
        }
    }
    pub fn saved_show(&self) -> Show { self.session.as_ref().and_then(|i| core::queued_show(i)).or(self.delivered.as_ref().map(|d| d.show)).unwrap_or_default() }
    /// The selection differs from what the session already has.
    fn dirty(&self) -> bool {
        let mut have = if !self.queued.is_empty() { self.queued.clone() } else { self.delivered.iter().flat_map(|d| d.skills.iter().map(|s| s.id.clone())).collect() };
        let mut want = self.picked.clone();
        have.sort();
        want.sort();
        have != want || self.show != self.saved_show() || self.code.focus != self.session.as_ref().and_then(|i| core::queued_focus(i)).unwrap_or_default()
    }

    fn refresh(&mut self, cx: &mut Context<Self>) {
        let (typed, t) = core::split_tags(&self.text, &self.sources());
        let tags: Vec<String> = self.tags.iter().cloned().chain(typed).collect();
        self.advice = core::recommend(&self.skills, &t, &self.stack, &self.picked);
        let by_advice = |s: &Self| {
            let mut v: Vec<usize> = (0..s.skills.len()).filter(|i| s.advice.contains_key(&s.skills[*i].id)).collect();
            v.sort_by_key(|i| (s.advice[&s.skills[*i].id].label, s.skills[*i].name.clone()));
            v
        };
        let all = |s: &Self, f: &dyn Fn(&Skill) -> bool| (0..s.skills.len()).filter(|i| f(&s.skills[*i])).collect::<Vec<_>>();
        let scope: Vec<usize> = match &self.view {
            View::Picked => all(self, &|s| self.picked.contains(&s.id)),
            View::Favorites => all(self, &|s| self.cfg.favorites.contains(&s.id)),
            View::Category(c) => all(self, &|s| s.category == *c),
            // With filters on and nothing typed, show everything that passes them, not only the suggestions.
            View::ForYou if t.trim().is_empty() && tags.is_empty() => by_advice(self),
            _ => (0..self.skills.len()).collect(),
        };
        self.rows = if t.trim().is_empty() { scope } else {
            // Exact matches first, then what the description suggests.
            let mut v: Vec<usize> = core::search(&self.skills, &t).into_iter().filter(|i| scope.contains(i)).collect();
            if self.view == View::ForYou {
                let extra = by_advice(self);
                if t.split_whitespace().count() > 2 { v.retain(|i| !extra.contains(i)); v.splice(0..0, extra); } else { v.extend(extra.into_iter().filter(|i| !v.contains(i)).collect::<Vec<_>>()); }
            }
            v
        };
        self.rows.retain(|i| core::passes(&self.skills[*i], &tags, self.ready_only));
        self.cursor = self.cursor.min(self.rows.len().saturating_sub(1));
        cx.notify();
    }

    /// Built-in presets this computer has any skills for.
    fn ready_presets(&self) -> impl Iterator<Item = &'static (&'static str, &'static [&'static str])> + '_ { PRESETS.iter().filter(|(_, names)| !core::preset_ids(&self.skills, names).is_empty()) }
    pub fn query(&self) -> String { self.text.to_string() }
    pub fn type_text(&mut self, t: &str, window: &mut Window, cx: &mut Context<Self>) { self.input.update(cx, |i, cx| i.set(t, window, cx)); }
    pub fn show_code(&mut self, cx: &mut Context<Self>) { if let Some(root) = self.code.chosen.clone().or_else(|| self.current().map(|s| core::working_root(&s.cwd, &core::touched(&s.id)))) { self.open_code(root, cx); } }

    fn sources(&self) -> Vec<String> {
        let mut v: Vec<String> = self.skills.iter().map(|s| s.source.clone()).collect();
        v.sort();
        v.dedup();
        v
    }
    fn tag(&mut self, t: String, cx: &mut Context<Self>) {
        if let Some(i) = self.tags.iter().position(|x| *x == t) { self.tags.remove(i); } else { self.tags.push(t); }
        self.cursor = 0;
        self.list.scroll_to_item(0, ScrollStrategy::Top);
        self.refresh(cx);
    }

    pub fn go(&mut self, v: View, cx: &mut Context<Self>) {
        // A question about skills means nothing to the map of files, and the other way round.
        if (v == View::Code) != (self.view == View::Code) {
            self.text = Default::default();
            self.input.update(cx, |i, cx| i.clear(if v == View::Code { "Find a file, function or folder, or describe a task" } else { SEARCH }, cx));
        }
        if v == View::Work { self.enter_work(cx); }
        self.view = v;
        self.cursor = 0;
        self.recording = false;
        if matches!(self.view, View::Code | View::Now | View::Work) { self.show_code(cx); self.refresh_code(cx); }
        if self.view == View::Settings { self.autostart = win::starts_at_sign_in(); }
        self.list.scroll_to_item(0, ScrollStrategy::Top);
        self.refresh(cx);
    }

    fn move_by(&mut self, d: isize, cx: &mut Context<Self>) {
        if let Some(p) = self.palette() { self.cursor = self.cursor.saturating_add_signed(d).min(p.len().saturating_sub(1)); return cx.notify(); }
        if self.view == View::Code { self.code.step(d); return cx.notify(); }
        if self.rows.is_empty() { return; }
        self.cursor = self.cursor.saturating_add_signed(d).min(self.rows.len() - 1);
        self.list.scroll_to_item(self.cursor, ScrollStrategy::Nearest);
        cx.notify();
    }

    pub fn say(&mut self, s: impl Into<SharedString>, bad: bool, cx: &mut Context<Self>) {
        self.note = Some((s.into(), bad));
        self.note_id += 1;
        let id = self.note_id;
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Duration::from_secs(if bad { 9 } else { 4 })).await;
            this.update(cx, |d, cx| if d.note_id == id { d.note = None; cx.notify(); }).ok();
        }).detach();
        cx.notify();
    }

    pub fn toggle(&mut self, id: String, cx: &mut Context<Self>) {
        if let Some(i) = self.picked.iter().position(|p| *p == id) { self.picked.remove(i); }
        else {
            let Some(s) = self.skill(&id) else { return };
            match s.status {
                Status::Ready => self.picked.push(id),
                Status::Off => { let m = format!("{} is unavailable: its plugin is turned off.", s.name); return self.say(m, true, cx); }
                Status::Manual => { let m = format!("Its author reserved this one for you. Type /{} in Claude Code.", s.name); return self.say(m, true, cx); }
            }
        }
        let keep = self.rows.get(self.cursor).copied();
        self.refresh(cx);
        if let Some(i) = keep.and_then(|k| self.rows.iter().position(|r| *r == k)) { self.cursor = i; }
    }

    fn enter(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.naming && let Some(p) = self.palette() { if let Some(i) = p.into_iter().nth(self.cursor) { self.run(i.act, window, cx); } return; }
        if self.naming {
            let name = self.text.trim().to_string();
            if name.is_empty() { return self.say("Type a name for the preset.", true, cx); }
            if self.work.naming { self.stop_naming(window, cx); return self.save_recipe(name, cx); }
            let names = self.picked.iter().filter_map(|i| self.skill(i)).map(|s| s.name.clone()).collect();
            self.cfg.presets.insert(name.clone(), names);
            self.stop_naming(window, cx);
            self.write_config(format!("Saved the preset \"{name}\"."), cx);
        } else if self.view == View::Code { if let Some(p) = self.code.path_at_cursor() { self.code.toggle(p); cx.notify(); } }
        else if let Some(id) = self.at_cursor().map(|s| s.id.clone()) { self.toggle(id, cx); }
    }

    pub fn name_recipe(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        (self.naming, self.work.naming) = (true, true);
        self.input.update(cx, |i, cx| { i.placeholder = "Name this recipe, then press Enter".into(); i.set("", window, cx); });
        window.focus(&self.input.focus_handle(cx), cx);
        cx.notify();
    }
    fn stop_naming(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        (self.naming, self.work.naming) = (false, false);
        self.input.update(cx, |i, cx| { i.placeholder = SEARCH.into(); i.set("", window, cx); });
    }

    pub fn start_naming(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.picked.is_empty() { return self.say("Select some skills first.", true, cx); }
        self.naming = true;
        self.input.update(cx, |i, cx| { i.placeholder = "Name this preset, then press Enter".into(); i.set("", window, cx); });
        window.focus(&self.input.focus_handle(cx), cx);
        cx.notify();
    }

    pub fn write_config(&mut self, ok: impl Into<SharedString>, cx: &mut Context<Self>) {
        match core::save("config.json", &self.cfg) { Ok(()) => self.say(ok, false, cx), Err(e) => self.say(format!("Could not save settings: {e}"), true, cx) }
    }

    fn favorite(&mut self, id: String, cx: &mut Context<Self>) {
        let added = !self.cfg.favorites.contains(&id);
        if added { self.cfg.favorites.push(id); } else { self.cfg.favorites.retain(|f| *f != id); }
        self.write_config(if added { "Added to favorites." } else { "Removed from favorites." }, cx);
        self.refresh(cx);
    }

    pub fn apply(&mut self, cx: &mut Context<Self>) {
        let s = self.current().cloned();
        if self.scope != Scope::All {
            match &s {
                None => return self.say("No Claude Code session is open. Start one, or use the All projects scope.", true, cx),
                Some(s) if !s.connected => return self.say("This session started before the Skill Deck bridge was installed. Restart it with claude --resume.", true, cx),
                _ => {}
            }
        }
        let picks: Vec<Pick> = self.picked.iter().filter_map(|i| self.skill(i)).map(Pick::from).collect();
        let (n, live) = (picks.len(), s.filter(|s| s.connected));
        let token = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis()).to_string();
        if let Err(e) = core::queue(live.as_ref(), self.scope, &token, picks, self.code.focus.clone(), self.show) { return self.say(format!("Could not queue the selection: {e}"), true, cx); }
        self.defaults = core::load("defaults.json");
        self.read_delivery();
        let files = self.code.focus.len();
        let when = |s: &Session| if s.status == "busy" { "Claude gets it at its next step." } else { "Claude gets it with your next prompt." };
        self.say(match (n, live) {
            (0, Some(s)) if files > 0 => format!("Focus applied to {}. {}", s.name, when(&s)),
            (0, Some(s)) => format!("Cleared for {}. {}", s.name, when(&s)),
            (0, None) => "Cleared.".to_string(),
            (_, None) => "Saved. New sessions start with this selection.".into(),
            (n, Some(s)) => format!("{n} {} applied to {}. {}", if n == 1 { "skill" } else { "skills" }, s.name, when(&s)),
        }, false, cx);
    }

    fn set_model(&mut self, model: &str, cx: &mut Context<Self>) {
        let Some(s) = self.current().cloned() else { return };
        self.show_models = false;
        match core::set_model(&s, model) {
            Ok(()) => self.say(format!("Switching {} to {}.", s.name, model_name(model)), false, cx),
            Err(e) => self.say(format!("Could not switch the model: {e}"), true, cx),
        }
    }

    fn set_effort(&mut self, effort: &str, cx: &mut Context<Self>) {
        let Some(s) = self.current().cloned() else { return };
        self.show_effort = false;
        match core::set_effort(&s, effort) {
            Ok(()) if effort == "default" => self.say(format!("{} goes back to its Claude Code effort setting.", s.name), false, cx),
            Ok(()) => self.say(format!("Setting {} to {} effort.", s.name, effort_name(effort).to_lowercase()), false, cx),
            Err(e) => self.say(format!("Could not change the effort: {e}"), true, cx),
        }
    }

    fn use_preset(&mut self, names: Vec<String>, cx: &mut Context<Self>) {
        self.picked = core::preset_ids(&self.skills, &names);
        let missing = names.len() - self.picked.len();
        if missing > 0 { self.say(format!("{missing} of its skills are not available now."), true, cx); }
        self.go(View::Picked, cx);
    }

    fn cycle_session(&mut self, cx: &mut Context<Self>) {
        if self.sessions.len() < 2 { return self.say("Only one session is open.", false, cx); }
        let i = self.sessions.iter().position(|s| Some(&s.id) == self.session.as_ref()).map_or(0, |i| (i + 1) % self.sessions.len());
        let id = self.sessions[i].id.clone();
        self.choose_session(Some(id), cx);
    }

    /// The full window, without changing the view.
    pub fn widen(&mut self, window: &mut Window, cx: &mut Context<Self>) { self.quick = false; window.resize(window_size(false)); cx.notify(); }
    pub fn set_quick(&mut self, quick: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.quick = quick;
        if quick { self.view = View::ForYou; self.refresh(cx); } else if self.session.is_some() { self.go(View::Now, cx); }
        window.resize(window_size(quick));
        cx.notify();
    }

    fn record(&mut self, e: &KeyDownEvent, cx: &mut Context<Self>) {
        let k = &e.keystroke;
        if k.key == "escape" { self.recording = false; return cx.notify(); }
        if matches!(k.key.as_str(), "control" | "shift" | "alt" | "platform" | "ctrl") { return; }
        let m = &k.modifiers;
        let combo = [(m.control, "Ctrl"), (m.alt, "Alt"), (m.platform, "Win"), (m.shift, "Shift")].iter().filter(|x| x.0).map(|x| x.1.to_string()).chain([k.key.to_uppercase()]).collect::<Vec<_>>().join("+");
        if win::parse_hotkey(&combo).is_none() { return self.say("Use Ctrl, Alt or Win with a letter, a digit or an F key.", true, cx); }
        self.recording = false;
        self.cfg.hotkey = combo.clone();
        win::set_hotkey(&combo);
        self.write_config(format!("{combo} now opens Skill Deck."), cx);
    }

    pub fn hotkey_failed(&mut self, cx: &mut Context<Self>) { let m = format!("{} is taken by another program. Choose another.", self.cfg.hotkey); self.say(m, true, cx); }
    pub fn target(&mut self, id: String, cx: &mut Context<Self>) { if self.sessions.iter().any(|s| s.id == id) { self.choose_session(Some(id), cx); } }
}

pub fn window_size(quick: bool) -> gpui::Size<Pixels> { if quick { size(px(720.), px(540.)) } else { size(px(1240.), px(800.)) } }

// ---- Pieces ----

/// `claude-opus-5-6` as Opus 5.6, `sonnet[1m]` as Sonnet 1M.
pub fn model_name(m: &str) -> String {
    let (m, long) = m.strip_suffix("[1m]").map_or((m, ""), |m| (m, " 1M"));
    let mut p = m.trim_start_matches("claude-").split('-').filter(|p| p.len() < 8 || !p.bytes().all(|b| b.is_ascii_digit()));
    let family = p.next().unwrap_or("");
    let name = match family { "opusplan" => "Opus to plan, Sonnet to build".into(), f => f.chars().take(1).flat_map(char::to_uppercase).chain(f.chars().skip(1)).collect::<String>() };
    let version = p.collect::<Vec<_>>().join(".");
    format!("{name}{}{version}{long}", if version.is_empty() { "" } else { " " })
}

fn effort_name(e: &str) -> String {
    match e { "" => "Effort".into(), "xhigh" => "Extra high".into(), "default" => "Claude Code setting".into(), e => e.chars().take(1).flat_map(char::to_uppercase).chain(e.chars().skip(1)).collect() }
}

pub fn icon(code: &'static str, at: f32) -> Div { div().font_family(*ICONS).text_size(px(at)).line_height(px(at + 2.)).child(code) }
pub fn fact(k: &'static str, v: String) -> Div { div().flex().gap(px(10.)).text_size(px(12.)).child(div().w(px(64.)).flex_none().text_color(rgb(MUTED)).child(k)).child(div().flex_1().min_w_0().text_color(rgb(SOFT)).child(v)) }
pub fn mono(s: impl Into<SharedString>) -> Div { div().font_family(*MONO).text_size(px(11.)).text_color(rgb(MUTED)).child(s.into()) }
fn key(s: &'static str) -> Div { mono(s).px(px(5.)).py(px(1.)).rounded(px(4.)).bg(rgb(RAISED)).text_color(rgb(SOFT)) }
pub fn tokens(t: u64) -> String { if t < 1000 { format!("{t}") } else { format!("{:.1}k", t as f64 / 1000.) } }

/// A button that works with the mouse, the keyboard and a screen reader.
pub fn button(id: impl Into<gpui::ElementId>, label: impl Into<SharedString>) -> Stateful<Div> {
    div().id(id).role(Role::Button).aria_label(label.into()).tab_stop(true).focusable().cursor_pointer().flex().items_center().justify_center().gap(px(6.)).px(px(12.)).h(px(30.)).rounded(px(7.))
        .text_size(px(13.)).border_1().border_color(rgba(0)).focus_visible(|s| s.border_color(rgb(AMBER)))
}
pub fn quiet(b: Stateful<Div>) -> Stateful<Div> { b.bg(rgb(RAISED)).text_color(rgb(IVORY)).hover(|s| s.bg(rgb(LINE))).active(|s| s.bg(rgb(SHEET))) }

fn stage_look(s: Stage) -> (u32, &'static str) {
    match s { Stage::Selected => (ORANGE, "Selected"), Stage::Queued => (SOFT, "Queued"), Stage::Delivered => (IVORY, "Delivered"), Stage::Invoked => (AMBER, "Loaded") }
}
fn label_look(l: Label) -> (u32, &'static str) {
    match l {
        Label::Essential => (AMBER, "Essential"), Label::Recommended => (IVORY, "Recommended"), Label::Optional => (MUTED, "Optional"),
        Label::Redundant => (MUTED, "Redundant"), Label::Conflicting => (RED, "Conflicts"), Label::Unavailable => (MUTED, "Unavailable"),
    }
}

impl Deck {
    fn title_bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let ctl = |id: &'static str, code, name: &'static str, area| div().id(id).role(Role::Button).aria_label(name).window_control_area(area).occlude().flex().items_center().justify_center().w(px(44.)).h_full()
            .text_color(rgb(MUTED)).hover(move |s| if id == "close" { s.bg(rgb(0xb3402a)).text_color(rgb(IVORY)) } else { s.bg(rgb(RAISED)).text_color(rgb(IVORY)) }).child(icon(code, 10.));
        div().flex().items_center().h(px(40.)).flex_none()
            .child(div().id("drag").window_control_area(WindowControlArea::Drag).flex().flex_1().items_center().gap(px(9.)).h_full().pl(px(14.))
                // The mark: three leaning cards, the chosen one drawn out. Same geometry as assets/icon.py.
                .child(canvas(|_, _, _| (), |b, _, window, _| for (x, y, c) in [(4.6, 0., IVORY), (6.6, 5., ORANGE), (0., 10., IVORY)] {
                    let mut p = PathBuilder::fill();
                    let at = |dx: f32, dy: f32| b.origin + point(px(x + dx), px(y + dy));
                    p.move_to(at(2.2, 0.)); p.line_to(at(12.2, 0.)); p.line_to(at(10., 4.)); p.line_to(at(0., 4.)); p.close();
                    if let Ok(p) = p.build() { window.paint_path(p, rgb(c)); }
                }).w(px(19.)).h(px(14.)))
                .child(div().font_family(*DISPLAY).font_weight(FontWeight::SEMIBOLD).text_size(px(13.)).child("Skill Deck")))
            .when_some(self.release.clone(), |e, r| e.child(self.chip("update".into(), if self.updating { "Updating".into() } else { format!("Update to {}", r.version) }, true).role(Role::Button).occlude().mr(px(8.)).on_click(cx.listener(|d, _, _, cx| d.install_update(cx)))))
            .child(div().id("mode").role(Role::Button).aria_label(if self.quick { "Open the full deck" } else { "Switch to the quick deck" }).tab_stop(true).focusable().occlude().cursor_pointer().flex().items_center().gap(px(7.)).px(px(10.)).h(px(26.)).mr(px(6.))
                .rounded(px(6.)).border_1().border_color(rgba(0)).focus_visible(|s| s.border_color(rgb(AMBER))).text_size(px(12.)).text_color(rgb(MUTED)).hover(|s| s.text_color(rgb(IVORY)).bg(rgb(RAISED)))
                .child(if self.quick { "Full deck" } else { "Quick deck" }).child(key("Ctrl E")).on_click(cx.listener(|d, _, w, cx| { let q = !d.quick; d.set_quick(q, w, cx) })))
            .child(ctl("min", "\u{e921}", "Minimize", WindowControlArea::Min))
            .when(!self.quick, |e| e.child(ctl("max", "\u{e922}", "Maximize", WindowControlArea::Max)))
            .child(ctl("close", "\u{e8bb}", "Close", WindowControlArea::Close))
    }

    fn nav(&self, id: SharedString, code: &'static str, label: &'static str, count: Option<usize>, v: View, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let on = self.view == v;
        div().id(id).role(Role::Tab).aria_label(label).aria_selected(on).tab_stop(true).focusable().cursor_pointer().flex_none().flex().items_center().gap(px(10.)).h(px(28.)).px(px(10.)).rounded(px(7.)).border_1().border_color(rgba(0))
            .focus_visible(|s| s.border_color(rgb(AMBER))).text_size(px(13.)).text_color(rgb(if on { IVORY } else { SOFT }))
            .when(on, |s| s.bg(rgb(RAISED)).font_weight(FontWeight::SEMIBOLD)).when(!on, |s| s.hover(|s| s.bg(rgba(0xffffff08))))
            .when(!code.is_empty(), |s| s.child(icon(code, 14.).text_color(rgb(if on { ORANGE } else { MUTED })))).child(div().flex_1().truncate().child(label))
            .when_some(count, |s, n| s.child(mono(n.to_string()))).on_click(cx.listener(move |d, _, _, cx| d.go(v.clone(), cx)))
    }

    fn sidebar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let count = |c: &str| self.skills.iter().filter(|s| s.category == c).count();
        div().id("sidebar").role(Role::TabList).aria_label("Views").w(px(208.)).flex_none().flex().flex_col()
            .child(div().id("side-scroll").flex_1().overflow_y_scroll().px(px(10.)).pt(px(4.)).pb(px(12.)).flex().flex_col().gap(px(1.))
                .child(self.nav("v-now".into(), "\u{e9d9}", "Session", None, View::Now, cx))
                .child(self.nav("v-code".into(), "\u{e943}", "Codebase", None, View::Code, cx))
                .child(self.nav("v-work".into(), "\u{e756}", "Terminal", None, View::Work, cx))
                .child(div().flex_none().h(px(18.)))
                .child(self.nav("v-you".into(), "\u{e735}", "For this project", None, View::ForYou, cx))
                .child(self.nav("v-pick".into(), "\u{e73e}", "Selected", Some(self.picked.len()), View::Picked, cx))
                .child(self.nav("v-fav".into(), "\u{eb51}", "Favorites", Some(self.cfg.favorites.len()), View::Favorites, cx))
                .child(self.nav("v-all".into(), "\u{e8fd}", "All skills", Some(self.skills.len()), View::All, cx))
                .child(self.nav("v-pre".into(), "\u{e81e}", "Presets", Some(self.ready_presets().count() + self.cfg.presets.len()), View::Presets, cx))
                .child(self.nav("v-map".into(), "\u{e909}", "Constellation", None, View::Map, cx))
                .child(div().flex_none().h(px(18.)))
                .children(CATEGORIES.map(|c| self.nav(format!("c-{c}").into(), "", c, Some(count(c)), View::Category(c), cx))))
            .child(div().px(px(10.)).py(px(8.)).child(self.nav("v-set".into(), "\u{e713}", "Settings", None, View::Settings, cx)))
    }

    fn command_bar(&self) -> impl IntoElement {
        div().flex().items_center().gap(px(12.)).h(px(58.)).flex_none().px(px(24.)).text_size(px(17.))
            .child(icon(if self.naming { "\u{e74e}" } else { "\u{e721}" }, 16.).text_color(rgb(if self.naming { AMBER } else { MUTED }))).child(div().flex_1().child(self.input.clone()))
            .when(self.scanning, |e| e.child(mono("scanning")))
    }

    pub fn chip(&self, id: SharedString, label: String, on: bool) -> Stateful<Div> {
        div().id(id).role(Role::CheckBox).aria_label(format!("Filter: {label}")).aria_toggled(if on { Toggled::True } else { Toggled::False }).tab_stop(true).focusable().cursor_pointer().flex_none().flex().items_center().h(px(24.)).px(px(9.)).rounded(px(6.))
            .border_1().border_color(rgba(0)).focus_visible(|s| s.border_color(rgb(AMBER))).text_size(px(12.)).map(|e| if on { e.bg(rgb(ORANGE)).text_color(rgb(BASE)).font_weight(FontWeight::MEDIUM) } else { e.bg(rgb(RAISED)).text_color(rgb(SOFT)).hover(|s| s.bg(rgb(LINE)).text_color(rgb(IVORY))) }).child(label)
    }

    fn filters(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let picked_source = self.tags.iter().any(|t| !core::FILTERS.iter().any(|f| f.0 == t));
        let line = || div().flex().flex_wrap().items_center().gap(px(5.));
        div().id("filters").role(Role::Group).aria_label("Filters").flex_none().flex().flex_col().gap(px(5.)).px(px(24.)).pb(px(10.))
            .child(line().children(core::FILTERS.iter().map(|(n, _)| self.chip(format!("f-{n}").into(), n.to_string(), self.tags.iter().any(|t| t == n)).on_click(cx.listener(move |d, _, _, cx| d.tag(n.to_string(), cx)))))
                .child(div().w(px(1.)).h(px(14.)).mx(px(3.)).bg(rgb(LINE)))
                .child(self.chip("f-source".into(), "Source".into(), picked_source).aria_expanded(self.show_sources).child(icon(if self.show_sources { "\u{e70e}" } else { "\u{e70d}" }, 8.).ml(px(6.))).on_click(cx.listener(|d, _, _, cx| { d.show_sources = !d.show_sources; cx.notify() })))
                .child(self.chip("f-ready".into(), "Ready only".into(), self.ready_only).on_click(cx.listener(|d, _, _, cx| { d.ready_only = !d.ready_only; d.cursor = 0; d.refresh(cx) })))
                .when(!self.tags.is_empty() || self.ready_only, |e| e.child(div().id("f-clear").role(Role::Button).aria_label("Clear all filters").tab_stop(true).focusable().cursor_pointer().px(px(8.)).h(px(24.)).flex().items_center().rounded(px(6.)).border_1().border_color(rgba(0)).focus_visible(|s| s.border_color(rgb(AMBER)))
                    .text_size(px(12.)).text_color(rgb(MUTED)).hover(|s| s.text_color(rgb(IVORY))).child(format!("Clear, {} shown", self.rows.len())).on_click(cx.listener(|d, _, _, cx| { d.tags.clear(); d.ready_only = false; d.refresh(cx) })))))
            .when(self.show_sources, |e| e.child(line().children(self.sources().into_iter().map(|n| { let on = self.tags.contains(&n); self.chip(format!("s-{n}").into(), n.replace("Plugin: ", ""), on).on_click(cx.listener(move |d, _, _, cx| d.tag(n.clone(), cx))) }))))
    }

    fn row(&self, ix: usize, cx: &mut Context<Self>) -> AnyElement {
        let s = &self.skills[self.rows[ix]];
        let on = self.picked.contains(&s.id);
        let here = ix == self.cursor;
        let ready = s.status == Status::Ready;
        let advice = self.advice.get(&s.id);
        let (id, click) = (s.id.clone(), s.id.clone());
        let stage = on.then(|| stage_look(self.stage(&s.id)));
        div().id(("row", ix)).role(Role::ListBoxOption).aria_label(format!("{}. {}", s.name, s.description)).aria_selected(on).aria_position_in_set(ix + 1).aria_size_of_set(self.rows.len()).when(here, |e| e.aria_active_descendant())
            .h(px(ROW)).w_full().px(px(8.)).child(div().flex().items_center().gap(px(12.)).size_full().px(px(12.)).rounded(px(8.)).cursor_pointer().when(here, |e| e.bg(rgb(RAISED))).when(!here, |e| e.hover(|s| s.bg(rgba(0xffffff06))))
                .child(div().id(("check", ix)).flex_none().size(px(18.)).rounded(px(5.)).border_1().flex().items_center().justify_center()
                    .map(|e| if on { e.bg(rgb(ORANGE)).border_color(rgb(ORANGE)).text_color(rgb(BASE)).child(icon("\u{e73e}", 11.)) } else { e.border_color(rgb(if ready { MUTED } else { LINE })) })
                    .on_click(cx.listener(move |d, _, _, cx| { cx.stop_propagation(); d.cursor = ix; d.toggle(id.clone(), cx) })))
                .child(div().flex_1().min_w_0().flex().flex_col().gap(px(1.))
                    .child(div().flex().items_center().gap(px(8.)).child(div().truncate().text_size(px(14.)).font_weight(FontWeight::MEDIUM).text_color(rgb(if ready { IVORY } else { MUTED })).child(s.name.clone())))
                    .child(div().truncate().text_size(px(12.)).text_color(rgb(MUTED)).child(advice.filter(|a| a.label >= Label::Redundant || self.view == View::ForYou && self.text.is_empty()).map_or(s.description.clone(), |a| a.why.clone()))))
                .map(|e| match (stage, advice) {
                    (Some((c, n)), _) => e.child(div().flex_none().flex().items_center().gap(px(6.)).text_size(px(12.)).text_color(rgb(c)).child(div().size(px(6.)).rounded_full().bg(rgb(c))).child(n)),
                    (_, Some(a)) => { let (c, n) = label_look(a.label); e.child(div().flex_none().text_size(px(12.)).text_color(rgb(c)).child(n)) }
                    _ if !ready => e.child(div().flex_none().text_size(px(12.)).text_color(rgb(MUTED)).child(if s.status == Status::Off { "Plugin off" } else { "Manual only" })),
                    _ => e.child(div().flex_none().text_size(px(12.)).text_color(rgb(MUTED)).child(s.source.clone())),
                }))
            .on_click(cx.listener(move |d, e: &gpui::ClickEvent, _, cx| { d.cursor = ix; if e.click_count() > 1 { d.toggle(click.clone(), cx) } else { cx.notify() } }))
            .into_any_element()
    }

    fn list(&self, cx: &mut Context<Self>) -> AnyElement {
        if self.rows.is_empty() {
            let (a, b) = match self.view {
                _ if !self.text.is_empty() || !self.tags.is_empty() || self.ready_only => ("Nothing matches", "Try fewer words, or clear a filter."),
                View::Picked => ("No skills selected", "Press Enter on a skill, or start from a preset."),
                View::Favorites => ("No favorites yet", "Press Ctrl D on a skill to keep it here."),
                View::ForYou => ("Describe the work", "Type what you are building and the best skills appear here."),
                _ if self.scanning => ("Looking for skills", "The first scan takes a few seconds."),
                _ if self.skills.is_empty() => ("No skills installed yet", "Add skills or plugins to Claude Code, then open Skill Deck again."),
                _ => ("Nothing here", "None of your skills are in this category."),
            };
            return div().flex_1().flex().flex_col().items_center().justify_center().gap(px(4.)).child(div().font_family(*DISPLAY).text_size(px(18.)).child(a)).child(div().text_size(px(13.)).text_color(rgb(MUTED)).child(b)).into_any_element();
        }
        div().id("skills").role(Role::ListBox).aria_label("Skills").flex_1().min_h_0().py(px(8.))
            .child(uniform_list("rows", self.rows.len(), cx.processor(|d: &mut Self, r: std::ops::Range<usize>, _, cx| r.map(|i| d.row(i, cx)).collect::<Vec<_>>())).track_scroll(&self.list).size_full()).into_any_element()
    }

    /// Nothing typed and nothing in this folder to go on: offer the presets instead of an empty list.
    fn blank(&self) -> bool { self.view == View::ForYou && self.rows.is_empty() && self.text.is_empty() && self.tags.is_empty() && !self.ready_only }
    fn start(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let (title, hint) = if self.skills.is_empty() { ("No skills found yet", "Add a plugin in Claude Code, or put a skill folder in .claude\\skills in your user folder. It appears here by itself.") }
            else { ("What are you building?", "Describe it above to see the best skills, or start from a preset.") };
        div().flex_1().min_h_0().flex().flex_col()
            .child(div().px(px(24.)).pt(px(20.)).pb(px(4.)).flex().flex_col().gap(px(2.)).child(div().font_family(*DISPLAY).font_weight(FontWeight::SEMIBOLD).text_size(px(32.)).line_height(px(38.)).child(title))
                .child(div().text_size(px(13.)).text_color(rgb(MUTED)).child(hint)))
            .child(self.presets(cx))
    }

    fn inspector(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let body = div().id("inspector").role(Role::Region).aria_label("Skill details").w(px(312.)).flex_none();
        let shown = if self.view == View::Map { self.hover.map(|i| &self.skills[i]).or(self.at_cursor()) } else { self.at_cursor() };
        let Some(s) = shown else { return body };
        let on = self.picked.contains(&s.id);
        let fav = self.cfg.favorites.contains(&s.id);
        let stage = self.stage(&s.id);
        let (a, b) = (s.id.clone(), s.id.clone());
        let steps = [Stage::Selected, Stage::Queued, Stage::Delivered, Stage::Invoked];
        body.flex().flex_col()
            .child(div().id("inspect-scroll").flex_1().min_h_0().overflow_y_scroll().p(px(20.)).flex().flex_col().gap(px(16.))
                .child(div().flex().flex_col().gap(px(8.)).child(div().font_family(*DISPLAY).font_weight(FontWeight::SEMIBOLD).text_size(px(26.)).line_height(px(30.)).child(s.name.replace(':', ": ")))
                    .when_some(self.advice.get(&s.id), |e, a| { let (c, n) = label_look(a.label); e.child(div().text_size(px(12.)).text_color(rgb(c)).child(format!("{n}. {}", a.why))) }))
                .child(div().text_size(px(13.)).line_height(px(20.)).text_color(rgb(SOFT)).child(if s.description.is_empty() { "This skill has no description.".to_string() } else { s.description.chars().take(420).collect::<String>() + if s.description.chars().count() > 420 { "\u{2026}" } else { "" } }))
                .child(div().flex().flex_col().gap(px(6.)).child(fact("Source", s.source.clone())).child(fact("Category", s.category.clone())).child(fact("Cost", format!("about {} tokens", tokens(s.tokens))))
                    .child(fact("Loads by", if s.native { "Skill tool".into() } else { "reading its file".into() })))
                .when(on, |e| e.child(div().flex().flex_col().gap(px(7.)).children(steps.map(|k| {
                    let done = k as u8 <= stage as u8;
                    let (c, n) = stage_look(k);
                    div().flex().items_center().gap(px(9.)).text_size(px(12.)).text_color(rgb(if done { IVORY } else { MUTED }))
                        .child(div().size(px(8.)).rounded_full().border_1().border_color(rgb(if done { c } else { MUTED })).when(done, |d| d.bg(rgb(c)))).child(n)
                })))))
            .child(div().flex().gap(px(8.)).p(px(20.))
                .child(quiet(button("inspect-toggle", if on { "Remove from selection" } else { "Select skill" })).flex_1().child(if on { "Remove" } else { "Select" }).on_click(cx.listener(move |d, _, _, cx| d.toggle(a.clone(), cx))))
                .child(quiet(button("inspect-fav", if fav { "Remove from favorites" } else { "Add to favorites" })).w(px(40.)).px(px(0.)).child(icon(if fav { "\u{eb52}" } else { "\u{eb51}" }, 14.).text_color(rgb(if fav { ORANGE } else { SOFT }))).on_click(cx.listener(move |d, _, _, cx| d.favorite(b.clone(), cx)))))
    }

    fn presets(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let mine = self.cfg.presets.iter().map(|(n, s)| (n.clone(), s.clone(), true));
        let all = mine.chain(self.ready_presets().map(|(n, s)| (n.to_string(), s.iter().map(|x| x.to_string()).collect(), false)));
        let q = self.text.to_lowercase();
        div().id("presets").role(Role::List).aria_label("Presets").flex_1().min_h_0().overflow_y_scroll().p(px(12.)).flex().flex_col()
            .children(all.filter(|(n, s, _)| q.is_empty() || n.to_lowercase().contains(&q) || s.iter().any(|x| x.contains(&q))).enumerate().map(|(i, (name, skills, own))| {
                let cost: u64 = skills.iter().filter_map(|n| self.skills.iter().find(|s| s.name == *n)).map(|s| s.tokens).sum();
                let (use_it, del) = (skills.clone(), name.clone());
                div().id(("preset", i)).role(Role::Button).aria_label(format!("Use the preset {name}: {}", skills.join(", "))).tab_stop(true).focusable().cursor_pointer().flex().items_center().gap(px(14.)).px(px(12.)).py(px(10.)).rounded(px(8.)).border_1().border_color(rgba(0))
                    .focus_visible(|s| s.border_color(rgb(AMBER))).hover(|s| s.bg(rgb(RAISED)))
                    .child(div().flex_1().min_w_0().flex().flex_col().gap(px(2.)).child(div().text_size(px(14.)).font_weight(FontWeight::MEDIUM).child(name))
                        .child(div().truncate().text_size(px(12.)).text_color(rgb(MUTED)).child(skills.iter().map(|s| s.rsplit(':').next().unwrap_or(s)).collect::<Vec<_>>().join(", "))))
                    .child(mono(format!("{} tokens", tokens(cost))))
                    .when(own, |e| e.child(quiet(button(("del", i), format!("Delete the preset {del}"))).w(px(30.)).px(px(0.)).child(icon("\u{e74d}", 12.)).on_click(cx.listener(move |d, _, _, cx| { cx.stop_propagation(); d.cfg.presets.remove(&del); d.write_config(format!("Deleted the preset \"{del}\"."), cx) }))))
                    .on_click(cx.listener(move |d, _, _, cx| d.use_preset(use_it.clone(), cx)))
            }))
    }

    fn settings(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let line = |t: &'static str, d: String, c: AnyElement| div().flex().items_center().gap(px(24.)).py(px(14.)).border_b_1().border_color(rgb(LINE))
            .child(div().flex_1().min_w_0().flex().flex_col().gap(px(2.)).child(div().text_size(px(14.)).child(t)).child(div().text_size(px(12.)).text_color(rgb(MUTED)).child(d))).child(c);
        let switch = |id: &'static str, name: &'static str, on: bool| div().id(id).role(Role::Switch).aria_label(name).aria_toggled(if on { Toggled::True } else { Toggled::False }).tab_stop(true).focusable().cursor_pointer().flex_none()
            .w(px(40.)).h(px(22.)).rounded_full().border_1().border_color(rgba(0)).focus_visible(|s| s.border_color(rgb(AMBER))).bg(rgb(if on { ORANGE } else { LINE })).p(px(2.)).flex().when(on, |e| e.justify_end()).child(div().size(px(16.)).rounded_full().bg(rgb(IVORY)));
        let linked = self.sessions.iter().filter(|s| s.connected).count();
        let named = |v: &[Pick]| v.iter().map(|p| p.name.clone()).collect::<Vec<_>>().join(", ");
        div().id("settings").flex_1().min_h_0().overflow_y_scroll().px(px(24.)).py(px(8.)).flex().flex_col()
            .child(line("Shortcut", "Opens the quick deck from any program while Skill Deck is running.".into(), quiet(button("hotkey", "Change the shortcut")).child(if self.recording { "Press the new keys".to_string() } else { self.cfg.hotkey.replace('+', " ") })
                .when(self.recording, |b| b.border_color(rgb(AMBER))).on_click(cx.listener(|d, _, w, cx| { d.recording = true; w.focus(&d.focus, cx); cx.notify() })).into_any_element()))
            .child(line("Start when you sign in", "Keeps the shortcut ready. The window stays closed until you need it.".into(), switch("autostart", "Start when you sign in", self.autostart).on_click(cx.listener(|d, _, _, cx| {
                if win::set_start_at_sign_in(!d.autostart) { d.autostart = !d.autostart; cx.notify() } else { d.say("Windows refused the change.", true, cx) } })).into_any_element()))
            .child(line("Reduce motion", "Turns off the opening fade.".into(), switch("motion", "Reduce motion", self.cfg.reduce_motion).on_click(cx.listener(|d, _, _, cx| { d.cfg.reduce_motion = !d.cfg.reduce_motion; d.write_config("Saved.", cx) })).into_any_element()))
            .child(line("Look for new versions", format!("You have {}. Once a day, Skill Deck asks GitHub for the newest version. It installs only when you press Update.", crate::update::VERSION), div().flex().items_center().gap(px(12.))
                .child(match &self.release { Some(r) => quiet(button("update-now", "Update now")).child(format!("Update to {}", r.version)).on_click(cx.listener(|d, _, _, cx| d.install_update(cx))), None => quiet(button("update-check", "Check for a new version now")).child("Check now").on_click(cx.listener(|d, _, _, cx| d.look_for_update(true, cx))) })
                .child(switch("updates", "Look for new versions", self.cfg.updates).on_click(cx.listener(|d, _, _, cx| { d.cfg.updates = !d.cfg.updates; if !d.cfg.updates { d.release = None; } d.write_config("Saved.", cx) }))).into_any_element()))
            .child(line("Claude Code bridge", format!("{linked} of {} open sessions connected. Sessions connect when they start.", self.sessions.len()), div().into_any_element()))
            .when_some(self.defaults.all.clone(), |e, v| e.child(line("Default for all projects", named(&v), quiet(button("clear-all", "Clear the default for all projects")).child("Clear").on_click(cx.listener(|d, _, _, cx| { d.defaults.all = None; d.write_defaults(cx) })).into_any_element())))
            .children(self.defaults.projects.iter().enumerate().map(|(i, (p, v))| { let k = p.clone(); line("Default for a project", format!("{p}: {}", named(v)), quiet(button(("clear", i), format!("Clear the default for {p}"))).child("Clear").on_click(cx.listener(move |d, _, _, cx| { d.defaults.projects.remove(&k); d.write_defaults(cx) })).into_any_element()) }))
            .child(line("Files", format!("Your skills, selections and code maps stay on this computer, in {}", core::data().display()), div().into_any_element()))
            .child(line("Quit", "Closes Skill Deck completely. The shortcut stops working until you start it again.".into(), quiet(button("quit", "Quit Skill Deck")).child("Quit").on_click(cx.listener(|d, _, _, cx| { let n = Self::running(cx); if n > 0 && !std::mem::replace(&mut d.sure, true) { d.say(format!("{n} terminals are still running and would end. Press Quit again to end them."), true, cx) } else { cx.quit() } })).into_any_element()))
    }
    fn write_defaults(&mut self, cx: &mut Context<Self>) { match core::save("defaults.json", &self.defaults) { Ok(()) => self.say("Cleared.", false, cx), Err(e) => self.say(format!("Could not save: {e}"), true, cx) } }

    fn dock(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let cost: u64 = self.picked.iter().filter_map(|i| self.skill(i)).map(|s| s.tokens).sum();
        let s = self.current();
        let dirty = self.dirty();
        let scopes = [(Scope::Prompt, "Next prompt"), (Scope::Session, "Session"), (Scope::Project, "Project"), (Scope::All, "All projects")];
        div().flex_none().flex().flex_col()
            .child(div().flex().items_center().gap(px(8.)).h(px(40.)).px(px(18.)).overflow_hidden()
                .map(|e| match &self.note {
                    Some((n, bad)) => e.child(div().id("note").role(Role::Status).aria_label(n.clone()).text_size(px(13.)).text_color(rgb(if *bad { RED } else { AMBER })).child(n.clone())),
                    None if self.show_models => e.child(div().flex_none().text_size(px(12.)).text_color(rgb(MUTED)).child("Also the default for new sessions"))
                        .child(div().id("models").flex().flex_1().min_w_0().gap(px(6.)).overflow_x_scroll().children(s.into_iter().flat_map(|s| s.models.iter().map(move |m| (s.model.clone(), m.clone()))).map(|(now, m)| {
                            let on = now == m;
                            self.chip(format!("model-{m}").into(), model_name(&m), on).aria_label(format!("Use {}", model_name(&m))).on_click(cx.listener(move |d, _, _, cx| d.set_model(&m, cx)))
                        }))),
                    None if self.show_effort => e.child(div().flex_none().text_size(px(12.)).text_color(rgb(MUTED)).child("How hard Claude thinks, for this session"))
                        .child(div().id("efforts").flex().flex_1().min_w_0().gap(px(6.)).overflow_x_scroll().children(s.into_iter().flat_map(|s| s.efforts.iter().map(|l| (s.effort == *l, l.clone())).chain(s.effort_picked.then(|| (false, "default".into())))).map(|(on, l)| {
                            self.chip(format!("effort-{l}").into(), effort_name(&l), on).aria_label(format!("Use effort {}", effort_name(&l))).on_click(cx.listener(move |d, _, _, cx| d.set_effort(&l, cx)))
                        }))),
                    None if !self.code.focus.is_empty() && (self.view == View::Code || self.picked.is_empty()) => e.child(div().flex_1().min_w_0().truncate().text_size(px(13.)).child(format!("Focus: {}", self.code.focus.iter().map(|p| p.trim_end_matches('/').rsplit('/').next().unwrap_or(p)).collect::<Vec<_>>().join(", ")))).child(quiet(button("clear-focus", "Clear the focus")).h(px(26.)).child("Clear").on_click(cx.listener(|d, _, _, cx| { d.code.focus.clear(); cx.notify() }))),
                    None if self.view == View::Code => e.child(div().text_size(px(13.)).text_color(rgb(MUTED)).child("Press Enter to make the highlighted file a focus for Claude.")),
                    None if self.picked.is_empty() && self.view == View::Work => e.child(div().text_size(px(13.)).text_color(rgb(MUTED)).child("Terminals keep running when you close the window. Ctrl Shift T shows the next one.")),
                    None if self.picked.is_empty() && self.view == View::Now => e.child(div().text_size(px(13.)).text_color(rgb(MUTED)).child("Ctrl K for every command. Drag the map to turn it, scroll to come closer.")),
                    None if self.picked.is_empty() => e.child(div().text_size(px(13.)).text_color(rgb(MUTED)).child("Nothing selected. Press Enter to select the highlighted skill.")),
                    None => e.child(div().flex_1().min_w_0().flex().gap(px(6.)).overflow_hidden().children(self.picked.iter().enumerate().filter_map(|(i, id)| {
                        let s = self.skill(id)?;
                        let (c, n) = stage_look(self.stage(id));
                        let id = id.clone();
                        Some(div().id(("chip", i)).role(Role::Button).aria_label(format!("Remove {}, {n}", s.name)).tab_stop(true).focusable().flex_none().cursor_pointer().flex().items_center().gap(px(7.)).h(px(26.)).px(px(10.)).rounded(px(6.)).bg(rgb(RAISED)).border_1().border_color(rgba(0))
                            .focus_visible(|s| s.border_color(rgb(AMBER))).hover(|s| s.bg(rgb(LINE))).text_size(px(12.)).child(div().size(px(6.)).rounded_full().bg(rgb(c))).child(s.name.rsplit(':').next().unwrap_or(&s.name).to_string()).on_click(cx.listener(move |d, _, _, cx| d.toggle(id.clone(), cx))))
                    }))).child(mono(format!("{} tokens", tokens(cost))).flex_none()),
                }))
            .child(div().flex().items_center().gap(px(10.)).h(px(48.)).px(px(12.)).pb(px(6.))
                .child(div().id("session").role(Role::Button).aria_label(s.map_or("No session".to_string(), |s| format!("Session {}, in {}. Press to switch.", s.name, s.cwd.display()))).tab_stop(true).focusable().cursor_pointer().flex().items_center().gap(px(8.)).h(px(30.)).px(px(8.)).max_w(px(230.)).min_w_0().rounded(px(7.)).border_1().border_color(rgba(0))
                    .focus_visible(|s| s.border_color(rgb(AMBER))).hover(|s| s.bg(rgb(RAISED))).child(div().flex_none().size(px(7.)).rounded_full().map(|e| match s { Some(s) if s.connected => e.bg(rgb(AMBER)), _ => e.border_1().border_color(rgb(MUTED)) }))
                    .child(div().truncate().text_size(px(13.)).child(s.map_or("No open session".to_string(), |s| s.name.clone()))).when(self.sessions.len() > 1, |e| e.child(mono(format!("1/{}", self.sessions.len())).flex_none())).on_click(cx.listener(|d, _, _, cx| d.cycle_session(cx))))
                .when_some(s.filter(|s| !s.models.is_empty()), |e, s| e.child(self.chip("model".into(), model_name(&s.model), self.show_models).flex_none().aria_label(format!("Model {}. Press to change.", model_name(&s.model))).aria_expanded(self.show_models)
                    .child(icon(if self.show_models { "\u{e70e}" } else { "\u{e70d}" }, 8.).ml(px(6.))).on_click(cx.listener(|d, _, _, cx| { d.show_models = !d.show_models; d.show_effort = false; d.note = None; cx.notify() }))))
                .when_some(s.filter(|s| !s.efforts.is_empty()), |e, s| e.child(self.chip("effort".into(), effort_name(&s.effort), self.show_effort).flex_none().aria_label(format!("Effort {}. Press to change.", if s.effort.is_empty() { "as set in Claude Code".into() } else { effort_name(&s.effort) })).aria_expanded(self.show_effort)
                    .child(icon(if self.show_effort { "\u{e70e}" } else { "\u{e70d}" }, 8.).ml(px(6.))).on_click(cx.listener(|d, _, _, cx| { d.show_effort = !d.show_effort; d.show_models = false; d.note = None; cx.notify() }))))
                .child(div().flex_1())
                .child(div().id("scope").role(Role::RadioGroup).aria_label("Apply to").flex().p(px(2.)).rounded(px(8.)).bg(rgb(SHEET)).children(scopes.map(|(v, n)| {
                    let on = self.scope == v;
                    div().id(n).role(Role::RadioButton).aria_label(n).aria_toggled(if on { Toggled::True } else { Toggled::False }).tab_stop(true).focusable().cursor_pointer().px(px(10.)).h(px(26.)).flex().items_center().rounded(px(6.)).border_1().border_color(rgba(0)).focus_visible(|s| s.border_color(rgb(AMBER)))
                        .text_size(px(12.)).text_color(rgb(if on { IVORY } else { MUTED })).when(on, |e| e.bg(rgb(RAISED))).when(!on, |e| e.hover(|s| s.text_color(rgb(IVORY)))).child(n).on_click(cx.listener(move |d, _, _, cx| { d.scope = v; cx.notify() }))
                })))
                .when(!self.quick, |e| e.child(quiet(button("save", "Save selection as a preset")).child("Save preset").on_click(cx.listener(|d, _, w, cx| d.start_naming(w, cx)))))
                .child(button("apply", "Apply the selection").px(px(16.)).font_weight(FontWeight::SEMIBOLD).map(|b| if dirty || self.scope != Scope::Session { b.bg(rgb(ORANGE)).text_color(rgb(BASE)).hover(|s| s.bg(rgb(0xe67a40))).active(|s| s.bg(rgb(0xc45720))) } else { b.bg(rgb(RAISED)).text_color(rgb(MUTED)) })
                    .child(if self.picked.is_empty() && self.code.focus.is_empty() && dirty { "Clear" } else { "Apply" }).child(div().font_family(*MONO).text_size(px(11.)).font_weight(FontWeight::NORMAL).child("Ctrl \u{21b5}")).on_click(cx.listener(|d, _, _, cx| d.apply(cx)))))
    }

    // ---- Constellation: every skill as a point, grouped by category; the selection is wired to the session in the middle. ----

    fn star_at(&self, p: gpui::Point<Pixels>) -> Option<usize> {
        let b = self.map_bounds.get();
        self.stars.iter().map(|s| (dist(s.at(b), p), s.skill)).filter(|x| x.0 < 12.).min_by(|a, b| a.0.total_cmp(&b.0)).map(|x| x.1)
    }

    fn map(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let (stars, store, here) = (self.stars.clone(), self.map_bounds.clone(), self.hover.or(self.rows.get(self.cursor).copied()));
        let searching = !self.text.trim().is_empty() || !self.tags.is_empty() || self.ready_only;
        let looks: Vec<(u32, f32, bool)> = stars.iter().map(|s| {
            let k = &self.skills[s.skill];
            let on = self.picked.contains(&k.id);
            let c = match self.advice.get(&k.id).map(|a| a.label) { _ if on => stage_look(self.stage(&k.id)).0, Some(Label::Essential) => AMBER, Some(Label::Recommended) => IVORY, _ => 0x6f675c };
            (c, if on { 5.5 } else if searching && !self.rows.contains(&s.skill) { 1. } else { s.r }, on)
        }).collect();
        let ring = Some(here).flatten();
        div().id("map").role(Role::Region).aria_label("Skill constellation. Use the arrow keys to move through the same skills as the list.").relative().flex_1().min_h_0().overflow_hidden().cursor_pointer()
            .on_mouse_move(cx.listener(|d, e: &MouseMoveEvent, _, cx| { let h = d.star_at(e.position); if h != d.hover { d.hover = h; cx.notify(); } }))
            .on_mouse_down(MouseButton::Left, cx.listener(|d, e: &MouseDownEvent, _, cx| if let Some(i) = d.star_at(e.position) { let id = d.skills[i].id.clone(); d.toggle(id, cx) }))
            .child(canvas(move |b, _, _| store.set(b), move |b, _, window, _| {
                let c = b.center();
                for (s, l) in stars.iter().zip(&looks).filter(|x| x.1.2) {
                    let mut p = PathBuilder::stroke(px(1.));
                    p.move_to(c);
                    p.line_to(s.at(b));
                    if let Ok(p) = p.build() { window.paint_path(p, rgba((l.0 << 8) | 0x88)); }
                }
                for (s, l) in stars.iter().zip(&looks) {
                    let at = s.at(b);
                    if ring == Some(s.skill) { window.paint_quad(dot(at, 8.5, AMBER)); window.paint_quad(dot(at, 7., BASE)); }
                    window.paint_quad(dot(at, l.1, l.0));
                }
                window.paint_quad(dot(c, 7., ORANGE));
            }).size_full())
            .children(CATEGORIES[..12].iter().enumerate().filter_map(|(i, c)| { let (x, y) = CLUSTERS[i]; let n = self.skills.iter().filter(|s| s.category == *c).count() as f32; (n > 0.).then(|| div().absolute().left(relative(0.5 + x * 0.5)).top(relative(0.5 + y * 0.5)).mt(px(spread(n) + 7.)).ml(px(-60.)).w(px(120.)).flex().justify_center().text_size(px(11.)).text_color(rgb(MUTED)).child(*c) )}))
    }
}

struct Star { skill: usize, x: f32, y: f32, dx: f32, dy: f32, r: f32 }
impl Star {
    fn at(&self, b: Bounds<Pixels>) -> gpui::Point<Pixels> { b.center() + point(b.size.width * 0.5 * self.x + px(self.dx), b.size.height * 0.5 * self.y + px(self.dy)) }
}
pub fn dist(a: gpui::Point<Pixels>, b: gpui::Point<Pixels>) -> f32 { f32::from(a.x - b.x).hypot(f32::from(a.y - b.y)) }
pub fn dot(c: gpui::Point<Pixels>, r: f32, color: u32) -> gpui::PaintQuad { fill(Bounds::centered_at(c, size(px(r * 2.), px(r * 2.))), rgb(color)).corner_radii(px(r)) }
/// Where each category sits, as fractions of the half width and height. Interface skills share the left, engineering the right.
const CLUSTERS: [(f32, f32); 12] = [
    (-0.44, -0.40), (-0.10, -0.66), (-0.78, -0.14), (-0.28, 0.06), (0.26, -0.64), (0.62, -0.46), (0.40, -0.20), (0.80, -0.02), (0.38, 0.36), (-0.05, 0.60), (-0.38, 0.54), (-0.60, 0.20),
];
/// Cluster radius for `n` skills, in pixels.
fn spread(n: f32) -> f32 { 5.2 * n.sqrt() }
const SEARCH: &str = "Search skills or describe the work. @ sessions, # files, : symbols, > commands";
fn stars(skills: &[Skill]) -> Vec<Star> {
    let mut n = [0f32; 13];
    skills.iter().enumerate().map(|(i, s)| {
        let c = CATEGORIES.iter().position(|c| s.category == *c).unwrap_or(8);
        let k = n[c];
        n[c] += 1.;
        let a = k * 2.399_963; // golden angle: even spacing at any count
        if c == 12 {
            // Hundreds of service connectors form a faint belt around everything else.
            let r = 0.93 + 0.06 * (k * 0.754_878).fract();
            return Star { skill: i, x: a.cos() * r, y: a.sin() * r, dx: 0., dy: 0., r: 1. };
        }
        let (x, y) = CLUSTERS[c];
        let d = spread(k);
        Star { skill: i, x, y, dx: d * a.cos(), dy: d * a.sin(), r: 2.2 }
    }).collect()
}

impl Render for Deck {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let still = self.cfg.reduce_motion || cx.reduce_motion();
        if matches!(self.view, View::Code | View::Now | View::Work) && self.code.tick(still) { window.request_animation_frame(); }
        let palette = if self.naming { None } else { self.palette() };
        let searching = palette.is_some();
        let root = div().id("deck").key_context("Deck").track_focus(&self.focus).size_full().flex().flex_col().bg(rgb(BASE)).text_color(rgb(IVORY)).font_family(*SANS)
            .on_action(cx.listener(|d, _: &Up, _, cx| d.move_by(-1, cx))).on_action(cx.listener(|d, _: &Down, _, cx| d.move_by(1, cx)))
            .on_action(cx.listener(|d, _: &PageUp, _, cx| d.move_by(-8, cx))).on_action(cx.listener(|d, _: &PageDown, _, cx| d.move_by(8, cx)))
            .on_action(cx.listener(|d, _: &Toggle, w, cx| if d.view == View::Work && d.work.composer.as_ref().is_some_and(|c| c.focus_handle(cx).is_focused(w)) { d.send(w, cx) } else { d.enter(w, cx) })).on_action(cx.listener(|d, _: &Apply, _, cx| d.apply(cx)))
            .on_action(cx.listener(|d, _: &Dismiss, w, cx| if d.naming { d.stop_naming(w, cx) } else if d.recording { d.recording = false; cx.notify() } else if !d.text.is_empty() { d.input.update(cx, |i, cx| i.set("", w, cx)) } else { w.remove_window() }))
            .on_action(cx.listener(|d, _: &Favorite, _, cx| if let Some(id) = d.at_cursor().map(|s| s.id.clone()) { d.favorite(id, cx) }))
            .on_action(cx.listener(|d, _: &SavePreset, w, cx| d.start_naming(w, cx))).on_action(cx.listener(|d, _: &Expand, w, cx| { let q = !d.quick; d.set_quick(q, w, cx) }))
            .on_action(cx.listener(|d, _: &Map, w, cx| { if d.quick { d.set_quick(false, w, cx) } let v = if d.view == View::Map { View::ForYou } else { View::Map }; d.go(v, cx) }))
            .on_action(cx.listener(|d, _: &Codebase, w, cx| { if d.quick { d.set_quick(false, w, cx) } d.go(View::Code, cx) }))
            .on_action(cx.listener(|d, _: &Overview, w, cx| { if d.quick { d.set_quick(false, w, cx) } d.go(View::Now, cx) }))
            .on_action(cx.listener(|d, _: &Terminals, w, cx| { if d.quick { d.widen(w, cx) } d.go(View::Work, cx) })).on_action(cx.listener(|d, _: &NextTab, _, cx| d.next_tab(cx)))
            .on_action(cx.listener(|d, _: &Commands, w, cx| { d.type_text(">", w, cx); let f = d.input.focus_handle(cx); w.focus(&f, cx) }))
            .on_action(cx.listener(|d, _: &Back, _, cx| d.travel(true, cx))).on_action(cx.listener(|d, _: &Ahead, _, cx| d.travel(false, cx)))
            .on_action(cx.listener(|d, _: &Preferences, w, cx| { if d.quick { d.set_quick(false, w, cx) } d.go(View::Settings, cx) }))
            .on_action(cx.listener(|d, _: &NextSession, _, cx| d.cycle_session(cx)))
            .on_action(cx.listener(|d, _: &NextScope, _, cx| { d.scope = match d.scope { Scope::Prompt => Scope::Session, Scope::Session => Scope::Project, Scope::Project => Scope::All, Scope::All => Scope::Prompt }; cx.notify() }))
            .on_action(cx.listener(|d, _: &ClearPicks, _, cx| { d.picked.clear(); d.refresh(cx) }))
            .on_action(cx.listener(|_, _: &FocusNext, w, cx| w.focus_next(cx))).on_action(cx.listener(|_, _: &FocusPrev, w, cx| w.focus_prev(cx)))
            .when(self.recording, |e| e.on_key_down(cx.listener(|d, e: &KeyDownEvent, _, cx| d.record(e, cx))))
            .child(self.title_bar(cx))
            .child(div().flex().flex_1().min_h_0()
                .when(!self.quick, |e| e.child(self.sidebar(cx)))
                .child(div().flex().flex_1().min_w_0().min_h_0().mr(px(8.)).when(self.quick, |e| e.ml(px(8.))).bg(rgb(SHEET)).rounded(px(12.)).overflow_hidden().child(div().flex().flex_col().flex_1().min_w_0()
                    .when(self.view != View::Work || searching || self.naming, |e| e.child(self.command_bar()))
                    .when(palette.is_none() && !matches!(self.view, View::Presets | View::Settings | View::Code | View::Now | View::Work), |e| e.child(self.filters(cx)))
                    .child(match self.view { _ if palette.is_some() => self.palette_list(palette.unwrap_or_default(), cx), View::Now => self.overview(cx).into_any_element(), View::Work => self.workspace(window, cx), View::Presets => self.presets(cx).into_any_element(), View::Settings => self.settings(cx).into_any_element(), View::Map => self.map(cx).into_any_element(), View::Code => self.codebase(cx).into_any_element(), _ if self.blank() => self.start(cx).into_any_element(), _ => self.list(cx) }))
                .when(!self.quick && !searching && !matches!(self.view, View::Presets | View::Settings | View::Code | View::Now | View::Work) && !self.rows.is_empty(), |e| e.child(self.inspector(cx)))))
            .child(self.dock(cx));
        if still { root.into_any_element() } else { root.with_animation("open", Animation::new(Duration::from_millis(140)).with_easing(ease_out_quint()), |e, t| e.opacity(0.4 + 0.6 * t)).into_any_element() }
    }
}
