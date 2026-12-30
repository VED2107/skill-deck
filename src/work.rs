//! The Terminal view: Claude Code sessions and shells side by side, starting several of them, and recipes that remember how.
use crate::core::{self, Pick, Show};
use crate::live::{Mode, Reach};
use crate::input::TextInput;
use crate::talk::Talk;
use crate::term::{self, Runs, Tabs, TermView};
use crate::ui::{AMBER, BASE, DISPLAY, Deck, IVORY, LINE, MUTED, ORANGE, RAISED, RED, SHEET, SOFT, button, icon, model_name, quiet};
use gpui::{AnyElement, Context, Entity, FontWeight, Role, SharedString, Window, div, prelude::*, px, rgb, rgba};
use serde::{Deserialize, Serialize};
use std::{collections::{BTreeMap, HashMap, VecDeque}, path::{Path, PathBuf}, time::Instant};

const MOST: usize = 6;

/// How to start sessions. Names and choices only: a recipe never holds a command, a prompt or a path outside its project.
#[derive(Serialize, Deserialize, Clone, Default, PartialEq, Debug)]
#[serde(default, deny_unknown_fields)]
pub struct Recipe { #[serde(skip_serializing_if = "String::is_empty")] pub folder: String, pub model: String, pub skills: Vec<String>, pub show: Show, pub map: Mode, /** Relative to the project. */ pub focus: Vec<String>, pub sessions: usize, pub worktree: bool }
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Shared { skill_deck_recipe: u32, name: String, recipe: Recipe }

impl Recipe {
    /// Only what this program understands, within bounds. Recipes can come from other people.
    fn checked(mut self) -> Result<Recipe, String> {
        let word = |s: &str, extra: &str, n: usize| s.len() <= n && s.chars().all(|c| c.is_alphanumeric() || extra.contains(c));
        if !word(&self.model, "-[]._", 60) || self.model.starts_with('-') { return Err("its model name is not valid".into()); }
        if self.skills.len() > 40 || !self.skills.iter().all(|s| word(s, "-_:. ", 100)) { return Err("its skill names are not valid".into()); }
        if self.focus.len() > 200 || self.focus.iter().any(|f| f.len() > 400 || f.contains(':') || f.starts_with(['/', '\\']) || f.split(['/', '\\']).any(|p| p == "..") || f.chars().any(char::is_control)) { return Err("its focus points outside the project".into()); }
        self.sessions = self.sessions.clamp(1, MOST);
        Ok(self)
    }
}
pub fn import(text: &str) -> Result<(String, Recipe), String> {
    if text.len() > 200_000 { return Err("the file is too large".into()); }
    let s: Shared = serde_json::from_str(text).map_err(|e| e.to_string())?;
    if s.skill_deck_recipe != 1 { return Err("another version of Skill Deck wrote it".into()); }
    let name: String = s.name.chars().filter(|c| !c.is_control()).take(60).collect();
    if name.trim().is_empty() { return Err("it has no name".into()); }
    let mut r = s.recipe.checked()?;
    r.folder.clear(); // a folder of another computer means nothing here
    Ok((name, r))
}
fn export(name: &str, r: &Recipe) -> String { serde_json::to_string_pretty(&Shared { skill_deck_recipe: 1, name: name.into(), recipe: Recipe { folder: String::new(), ..r.clone() } }).unwrap_or_default() }

/// A background session Claude Code keeps, which any terminal can attach to.
#[derive(Deserialize, Clone, Default, Debug)]
#[serde(default, rename_all = "camelCase")]
pub struct Agent { id: String, name: String, cwd: String, kind: String, state: String, status: String, session_id: String }

struct Launch { recipe: Recipe, id: String, number: usize }

#[derive(Default)]
pub struct Work {
    shown: Vec<usize>,
    views: HashMap<usize, Entity<TermView>>,
    active: usize,
    /// The start page is open although there are terminals.
    fresh: bool,
    closing: Option<usize>,
    pub want_focus: bool,
    draft: Recipe,
    waiting: VecDeque<Launch>,
    last: Option<(String, Instant)>,
    /// Sessions started here that have not reported yet; their settings are kept.
    pub expected: Vec<String>,
    agents: Vec<Agent>,
    recipes: BTreeMap<String, Recipe>,
    pub naming: bool,
    /// The session shown as a conversation. Without one, the terminals show.
    pub reading: Option<String>,
    pub talk: Talk,
    pub composer: Option<Entity<TextInput>>,
    pub feed: gpui::ScrollHandle,
    pub sent: Option<(String, Instant)>,
    hosts: HashMap<u32, &'static str>,
    /// The map and context beside the terminal are put away.
    alone: bool,
}

impl Work {
    /// Read on in the conversation. Stay at its end if the reader is there.
    pub fn follow(&mut self) -> bool {
        if self.reading.is_none() { return false; }
        let low = f32::from(self.feed.max_offset().y + self.feed.offset().y) < 60.;
        let new = self.talk.read();
        if new && low { self.feed.scroll_to_bottom(); }
        new
    }
    pub fn host(&self, pid: u32) -> &'static str { self.hosts.get(&pid).copied().unwrap_or("another terminal") }
}

/// A random version 4 UUID. Claude Code takes the id for a new session, so a selection can wait for it.
fn uuid() -> String {
    use std::hash::{BuildHasher, Hasher};
    let r = || std::hash::RandomState::new().build_hasher().finish();
    let (a, b) = (r(), r());
    format!("{:08x}-{:04x}-4{:03x}-{:04x}-{:012x}", a >> 32, a >> 16 & 0xffff, a & 0xfff, (b >> 48 & 0x3fff) | 0x8000, b & 0xffff_ffff_ffff)
}
fn shell() -> PathBuf {
    std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()).map(|d| d.join("pwsh.exe")).find(|p| p.is_file())
        .unwrap_or_else(|| PathBuf::from(std::env::var_os("WINDIR").unwrap_or("C:/Windows".into())).join("System32/WindowsPowerShell/v1.0/powershell.exe"))
}
fn folder_name(p: &str) -> String { p.trim_end_matches(['/', '\\']).rsplit(['/', '\\']).next().unwrap_or(p).to_string() }

impl Deck {
    /// One of several answers. The chosen one is light and not orange: orange is for the button that starts.
    fn one_of(&self, id: SharedString, label: String, on: bool) -> gpui::Stateful<gpui::Div> { self.chip(id, label, on).role(Role::RadioButton).h(px(28.)).px(px(12.)).text_size(px(13.)).when(on, |e| e.bg(rgb(0x3d3730)).text_color(rgb(IVORY))) }
    pub fn enter_work(&mut self, cx: &mut Context<Self>) {
        let tabs: Vec<usize> = cx.default_global::<Tabs>().all.iter().map(|t| t.id).collect();
        self.work.shown.retain(|i| tabs.contains(i));
        if self.work.shown.is_empty() && let Some(l) = tabs.last() { self.work.shown = vec![*l]; self.work.active = *l; }
        self.work.recipes = core::load("recipes.json");
        self.work.want_focus = true;
        if self.work.draft.folder.is_empty() { self.work.draft = Recipe { folder: self.folders().into_iter().next().unwrap_or_default(), sessions: 1, map: Mode::First, ..Default::default() }; }
        // Asked once each time the view opens; Claude Code answers from its own files.
        cx.spawn(async move |this, cx| {
            let v = cx.background_spawn(async { let c = crate::setup::claude().ok()?; let o = crate::win::hidden(&c).args(["agents", "--json"]).output().ok()?; serde_json::from_slice::<Vec<Agent>>(&o.stdout).ok() }).await;
            this.update(cx, |d, cx| { d.work.agents = v.unwrap_or_default().into_iter().filter(|a| a.kind == "background" && !a.id.is_empty() && a.id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')).collect(); cx.notify() }).ok();
        }).detach();
    }
    /// Projects to choose from: those of open sessions, then those the app was used with.
    fn folders(&self) -> Vec<String> {
        let mut v: Vec<String> = vec![];
        let shown = self.code.root().to_string_lossy().into_owned();
        for p in std::iter::once(shown).chain(self.sessions.iter().map(|s| core::project_root(&s.cwd).to_string_lossy().into_owned())).chain(self.cfg.folders.iter().cloned()) { let p = p.replace('\\', "/"); if !p.is_empty() && Path::new(&p).is_dir() && !v.iter().any(|x| core::norm(x) == core::norm(&p)) { v.push(p); } }
        v.truncate(8);
        v
    }

    /// Put sessions in line. They start one after another, so that they do not fight over the disk and the same files.
    fn launch(&mut self, r: Recipe, cx: &mut Context<Self>) {
        let r = match r.checked() { Ok(r) => r, Err(e) => return self.say(format!("Not started: {e}."), true, cx) };
        if !Path::new(&r.folder).is_dir() { return self.say("Choose a folder that exists.", true, cx); }
        if !self.cfg.folders.contains(&r.folder) { self.cfg.folders.insert(0, r.folder.clone()); self.cfg.folders.truncate(8); let _ = core::save("config.json", &self.cfg); }
        for n in 0..r.sessions { self.work.waiting.push_back(Launch { recipe: r.clone(), id: uuid(), number: if r.sessions > 1 { n + 1 } else { 0 } }); }
        self.work.fresh = false;
        self.launch_next(cx);
    }
    /// Start the next session in line, once the one before it has reported or had its time.
    pub fn launch_next(&mut self, cx: &mut Context<Self>) {
        self.work.expected.retain(|i| !self.sessions.iter().any(|s| s.id == *i && s.connected));
        if self.work.waiting.is_empty() { return; }
        if let Some((id, at)) = &self.work.last && at.elapsed().as_secs() < self.cfg.launch_gap.clamp(1, 120) && !self.sessions.iter().any(|s| s.id == *id && s.connected) { return; }
        let l = self.work.waiting.pop_front().unwrap();
        self.work.last = Some((l.id.clone(), Instant::now()));
        if let Err(e) = self.start_session(&l, cx) { self.work.waiting.clear(); self.say(format!("Claude Code did not start: {e}"), true, cx); }
    }
    fn start_session(&mut self, l: &Launch, cx: &mut Context<Self>) -> Result<(), String> {
        let r = &l.recipe;
        let claude = crate::setup::claude()?;
        let picks: Vec<Pick> = core::preset_ids(&self.skills, &r.skills).iter().filter_map(|i| self.skills.iter().find(|s| s.id == *i)).map(Pick::from).collect();
        let focus: Vec<String> = r.focus.iter().map(|f| format!("{}/{f}", r.folder.trim_end_matches('/'))).collect();
        self.work.expected.push(l.id.clone());
        // The selection waits under the new session's id; the bridge takes it with the first prompt.
        if !picks.is_empty() || !focus.is_empty() || r.show != Show::Standard { core::queue_new(&l.id, picks, focus, r.show).map_err(|e| e.to_string())?; }
        self.now.modes.set(r.map, Reach::Session, &l.id, &r.folder);
        self.store_modes().map_err(|e| e.to_string())?;
        let mut args = vec!["--session-id".to_string(), l.id.clone()];
        if !r.model.is_empty() { args.extend(["--model".into(), r.model.clone()]); }
        // Claude Code makes the worktree itself; it asks before it removes one with changes.
        if r.worktree { args.extend(["--worktree".into(), format!("deck-{}", &l.id[..8])]); }
        let title = if l.number > 0 { format!("{} {}", folder_name(&r.folder), l.number) } else { folder_name(&r.folder) };
        let id = term::open(cx, &title, Runs::Claude, claude, args, r.folder.clone().into(), HashMap::new()).map_err(|e| e.to_string())?;
        self.show_tab(id, l.number == 2, cx);
        Ok(())
    }
    fn open_other(&mut self, title: &str, runs: Runs, program: Result<PathBuf, String>, args: Vec<String>, folder: String, cx: &mut Context<Self>) {
        let dir = if Path::new(&folder).is_dir() { PathBuf::from(folder) } else { core::home() };
        match program.and_then(|p| term::open(cx, title, runs, p, args, dir, HashMap::new()).map_err(|e| e.to_string())) { Ok(id) => self.show_tab(id, false, cx), Err(e) => self.say(format!("It did not start: {e}"), true, cx) }
    }
    fn show_tab(&mut self, id: usize, beside: bool, cx: &mut Context<Self>) {
        let w = &mut self.work;
        (w.fresh, w.reading) = (false, None);
        if !w.shown.contains(&id) { if beside && w.shown.len() == 1 { w.shown.push(id); } else { match w.shown.iter().position(|i| *i == w.active) { Some(p) => w.shown[p] = id, None => w.shown = vec![id] } } }
        (w.active, w.want_focus) = (id, true);
        // The deck follows the terminal: its skills, map and context are those of the session on screen.
        let pid = cx.default_global::<Tabs>().all.iter().find(|t| t.id == id).map_or(0, |t| t.pid);
        if let Some(s) = self.sessions.iter().find(|s| s.pid == pid && pid > 0).map(|s| s.id.clone()) && Some(&s) != self.session.as_ref() { self.choose_session(Some(s), cx); }
        cx.notify();
    }
    /// Show a session as a conversation, wherever it runs.
    pub fn read_session(&mut self, id: String, window: &mut Window, cx: &mut Context<Self>) {
        if self.work.composer.is_none() { self.work.composer = Some(cx.new(|cx| TextInput::new("Message Claude", cx))); }
        if let Some(c) = &self.work.composer { let f = gpui::Focusable::focus_handle(c, cx); window.focus(&f, cx); }
        if let Some(p) = self.sessions.iter().find(|s| s.id == id).map(|s| s.pid) { self.work.hosts.entry(p).or_insert_with(|| crate::win::host(p)); }
        self.work.fresh = false;
        self.work.talk.open(&id);
        self.work.feed.scroll_to_bottom();
        self.work.reading = Some(id.clone());
        if self.session.as_ref() != Some(&id) { self.choose_session(Some(id), cx); }
        cx.notify();
    }
    fn close_tab(&mut self, id: usize, sure: bool, cx: &mut Context<Self>) {
        let ask = cx.default_global::<Tabs>().all.iter().any(|t| t.id == id && t.alive() && t.runs != Runs::Attached);
        if ask && !sure { self.work.closing = Some(id); return cx.notify(); }
        term::close(id, cx);
        self.work.closing = None;
        self.work.views.remove(&id);
        self.work.shown.retain(|i| *i != id);
        if self.work.active == id { self.work.active = self.work.shown.first().copied().unwrap_or(0); }
        self.enter_work(cx);
        cx.notify();
    }
    /// Programs of ours that would end with this one.
    pub fn running(cx: &mut Context<Self>) -> usize { cx.default_global::<Tabs>().all.iter().filter(|t| t.alive() && t.runs != Runs::Attached).count() }
    pub fn next_tab(&mut self, cx: &mut Context<Self>) { let all: Vec<usize> = cx.default_global::<Tabs>().all.iter().map(|t| t.id).collect(); if let Some(i) = all.iter().position(|i| *i == self.work.active) { self.show_tab(all[(i + 1) % all.len()], false, cx); } }

    pub fn save_recipe(&mut self, name: String, cx: &mut Context<Self>) {
        self.work.recipes.insert(name.clone(), self.work.draft.clone());
        match core::save("recipes.json", &self.work.recipes) { Ok(()) => self.say(format!("Saved the recipe \"{name}\"."), false, cx), Err(e) => self.say(format!("Could not save: {e}"), true, cx) }
    }

    pub fn workspace(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let tabs: Vec<(usize, String, Runs, Option<Option<i32>>, u32)> = cx.default_global::<Tabs>().all.iter().map(|t| (t.id, t.title.clone(), t.runs.clone(), t.ended, t.pid)).collect();
        self.work.shown.retain(|i| tabs.iter().any(|t| t.0 == *i));
        for i in self.work.shown.clone() { if !self.work.views.contains_key(&i) { let v = cx.new(|cx| TermView::new(i, window, cx)); self.work.views.insert(i, v); } }
        let reading = self.work.reading.clone().filter(|_| !self.work.fresh);
        let away: Vec<(String, String, bool)> = self.sessions.iter().filter(|s| !tabs.iter().any(|t| t.4 == s.pid)).map(|s| (s.id.clone(), s.name.clone(), s.status == "busy")).collect();
        // The conversation of the session in the terminal on screen, for the switch between the two.
        let twin = tabs.iter().find(|t| t.0 == self.work.active && t.2 != Runs::Shell).and_then(|t| self.sessions.iter().find(|s| s.pid == t.4)).map(|s| s.id.clone());
        let start = self.work.fresh || reading.is_none() && (tabs.is_empty() || self.work.shown.is_empty());
        if std::mem::take(&mut self.work.want_focus) && !start && let Some(v) = self.work.views.get(&self.work.active) { let f = gpui::Focusable::focus_handle(v, cx); window.focus(&f, cx); }
        let small = |id: SharedString, code: &'static str, label: &'static str| div().id(id).role(Role::Button).aria_label(label).tab_stop(true).focusable().flex_none().size(px(26.)).flex().items_center().justify_center().rounded(px(6.)).cursor_pointer().border_1().border_color(rgba(0)).focus_visible(|s| s.border_color(rgb(AMBER))).text_color(rgb(MUTED)).hover(|s| s.bg(rgb(RAISED)).text_color(rgb(IVORY))).child(icon(code, 10.));
        let strip = div().id("tabs").role(Role::TabList).aria_label("Terminals").flex_none().h(px(48.)).px(px(12.)).flex().items_center().gap(px(4.)).overflow_x_scroll()
            .children(tabs.iter().map(|(id, title, runs, ended, pid)| {
                let (id, on) = (*id, !start && self.work.shown.contains(id) && (reading.is_none() || reading == twin));
                let busy = self.sessions.iter().any(|s| s.pid == *pid && s.status == "busy");
                let color = if ended.is_some() { MUTED } else if busy { AMBER } else if *runs == Runs::Shell { SOFT } else { IVORY };
                div().id(("tab", id)).role(Role::Tab).aria_label(format!("{title}{}", if ended.is_some() { ", ended" } else if busy { ", working" } else { "" })).aria_selected(on).tab_stop(true).focusable().flex_none().max_w(px(220.)).h(px(32.)).pl(px(12.)).pr(px(4.)).rounded(px(8.)).flex().items_center().gap(px(8.)).cursor_pointer().border_1().border_color(rgba(0)).focus_visible(|s| s.border_color(rgb(AMBER)))
                    .text_size(px(13.)).text_color(rgb(if on { IVORY } else { MUTED })).when(on, |e| e.bg(rgb(RAISED))).when(!on, |e| e.hover(|s| s.text_color(rgb(IVORY))))
                    .child(div().flex_none().size(px(7.)).rounded_full().map(|e| if ended.is_some() { e.border_1().border_color(rgb(color)) } else { e.bg(rgb(color)) }))
                    .child(div().min_w_0().truncate().child(if title.is_empty() { "Shell".to_string() } else { title.clone() }))
                    .child(small(format!("x{id}").into(), "\u{e8bb}", "Close").on_click(cx.listener(move |d, _, _, cx| { cx.stop_propagation(); d.close_tab(id, false, cx) })))
                    .on_click(cx.listener(move |d, _, _, cx| d.show_tab(id, false, cx)))
            }))
            .children(away.iter().map(|(id, name, busy)| {
                let (on, go) = (reading.as_ref() == Some(id), id.clone());
                div().id(SharedString::from(format!("away-{id}"))).role(Role::Tab).aria_label(format!("{name}, runs elsewhere")).aria_selected(on).tab_stop(true).focusable().flex_none().max_w(px(240.)).h(px(32.)).px(px(12.)).rounded(px(8.)).flex().items_center().gap(px(8.)).cursor_pointer().border_1().border_color(rgba(0)).focus_visible(|s| s.border_color(rgb(AMBER)))
                    .text_size(px(13.)).text_color(rgb(if on { IVORY } else { MUTED })).when(on, |e| e.bg(rgb(RAISED))).when(!on, |e| e.hover(|s| s.text_color(rgb(IVORY))))
                    // An open ring: it runs in another program, this is a view of it.
                    .child(div().flex_none().size(px(8.)).rounded_full().border_2().border_color(rgb(if *busy { AMBER } else { SOFT }))).child(div().min_w_0().truncate().child(name.clone()))
                    .on_click(cx.listener(move |d, _, w, cx| d.read_session(go.clone(), w, cx)))
            }))
            .when(!tabs.is_empty() || !away.is_empty(), |e| e.child(small("new".into(), "\u{e710}", "New terminal").on_click(cx.listener(|d, _, _, cx| { d.work.fresh = !d.work.fresh; cx.notify() }))))
            .child(div().flex_1())
            .when_some(twin.clone().filter(|t| !start && (reading.is_none() || reading.as_ref() == Some(t))), |e, id| {
                let (talk, back) = (reading.is_some(), self.work.active);
                e.child(self.one_of("as-term".into(), "Terminal".into(), !talk).on_click(cx.listener(move |d, _, _, cx| d.show_tab(back, false, cx)))).child(self.one_of("as-talk".into(), "Conversation".into(), talk).on_click(cx.listener(move |d, _, w, cx| d.read_session(id.clone(), w, cx))))
            })
            .when(!start && window.viewport_size().width > px(1100.), |e| e.child(self.chip("side".into(), "Map".into(), false).when(!self.work.alone, |e| e.text_color(rgb(IVORY)).bg(rgb(0x3d3730))).aria_label("Show the live map beside it").on_click(cx.listener(|d, _, _, cx| { d.work.alone = !d.work.alone; cx.notify() }))))
            .when(!start && reading.is_none() && tabs.len() > 1, |e| e.child(self.chip("split".into(), "Side by side".into(), self.work.shown.len() > 1).aria_label("Show two terminals side by side").on_click(cx.listener(|d, _, _, cx| {
                if d.work.shown.len() > 1 { let a = d.work.active; d.work.shown = vec![a]; } else if let Some(o) = cx.default_global::<Tabs>().all.iter().map(|t| t.id).find(|i| *i != d.work.active) { d.work.shown.push(o); }
                cx.notify()
            }))))
            .when(!self.work.waiting.is_empty(), |e| e.child(div().flex_none().text_size(px(12.)).text_color(rgb(MUTED)).child(format!("{} more to start", self.work.waiting.len()))).child(self.chip("stop".into(), "Stop".into(), false).role(Role::Button).aria_label("Do not start the rest").on_click(cx.listener(|d, _, _, cx| { d.work.waiting.clear(); cx.notify() }))));
        let body = if start { self.start_page(cx) } else if let Some(id) = &reading { self.conversation(id, cx) } else {
            let pair = self.work.shown.len() > 1;
            div().flex().flex_1().min_h_0().gap(px(8.)).px(px(12.)).pb(px(8.)).children(self.work.shown.iter().filter_map(|i| {
                let (id, v) = (*i, self.work.views.get(i)?.clone());
                let t = tabs.iter().find(|t| t.0 == id)?;
                Some(div().id(("pane", id)).relative().flex_1().min_w_0().flex().flex_col().rounded(px(8.)).when(pair, |e| e.border_1().border_color(rgb(if self.work.active == id { LINE } else { SHEET }))).px(px(8.)).py(px(4.))
                    .on_mouse_down(gpui::MouseButton::Left, cx.listener(move |d, _, _, cx| if d.work.active != id { d.show_tab(id, false, cx); }))
                    .child(div().flex_1().min_h_0().child(v))
                    .when_some(t.3, |e, code| e.child(div().flex_none().h(px(34.)).flex().items_center().gap(px(10.)).text_size(px(13.)).text_color(rgb(MUTED)).child(div().flex_1().child(match code { Some(0) | None => "It ended.".to_string(), Some(c) => format!("It ended with code {c}.") })).child(quiet(button(("shut", id), "Close this terminal")).h(px(26.)).child("Close").on_click(cx.listener(move |d, _, _, cx| d.close_tab(id, true, cx)))))))
            })).into_any_element()
        };
        let closing = self.work.closing.and_then(|i| tabs.iter().find(|t| t.0 == i)).map(|t| (t.0, t.2 == Runs::Claude));
        div().flex().flex_col().flex_1().min_h_0().child(strip)
            .when_some(closing, |e, (id, claude)| e.child(div().id("closing").role(Role::AlertDialog).aria_label("Close this terminal?").flex_none().mx(px(12.)).mb(px(8.)).p(px(12.)).rounded(px(10.)).bg(rgb(RAISED)).flex().items_center().gap(px(10.)).text_size(px(13.))
                .child(div().flex_1().child(if claude { "Closing ends this Claude Code session. You can take it up again later with Resume." } else { "Closing ends whatever runs in this terminal." }))
                .child(quiet(button("keep", "Keep it open")).child("Keep open").on_click(cx.listener(|d, _, _, cx| { d.work.closing = None; cx.notify() }))).child(button("end", "End it").bg(rgb(RED)).text_color(rgb(BASE)).font_weight(FontWeight::SEMIBOLD).child("End it").on_click(cx.listener(move |d, _, _, cx| d.close_tab(id, true, cx))))))
            .child(if !start && !self.work.alone && self.session.is_some() && window.viewport_size().width > px(1100.) && self.work.shown.len() < 2 { div().flex().flex_1().min_h_0().child(div().flex().flex_col().flex_1().min_w_0().min_h_0().child(body)).child(self.rail(cx)).into_any_element() } else { body }).into_any_element()
    }
    /// What Claude is doing in the project, beside the words: the live map, then the room left.
    fn rail(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let (doing, sub) = self.headline();
        div().id("rail").w(px(320.)).flex_none().overflow_y_scroll().pl(px(12.)).pr(px(24.)).pb(px(20.)).flex().flex_col().gap(px(14.))
            .child(div().relative().flex().h(px(280.)).flex_none().rounded(px(12.)).bg(rgb(BASE)).overflow_hidden().child(self.space(true, cx)))
            .child(div().flex_none().child(div().font_family(*DISPLAY).font_weight(FontWeight::SEMIBOLD).text_size(px(17.)).line_height(px(23.)).child(doing)).child(div().text_size(px(12.)).line_height(px(17.)).text_color(rgb(MUTED)).child(sub)))
            .child(self.room_card(cx))
    }

    fn start_page(&self, cx: &mut Context<Self>) -> AnyElement {
        let r = &self.work.draft;
        let folders = self.folders();
        let models: Vec<String> = self.sessions.iter().find(|s| !s.models.is_empty()).map(|s| s.models.iter().filter(|m| *m != "default").cloned().collect()).unwrap_or_else(|| ["opus", "sonnet", "haiku"].map(String::from).to_vec());
        let label = |s: &'static str| div().w(px(104.)).flex_none().pt(px(4.)).text_size(px(13.)).text_color(rgb(MUTED)).child(s);
        let line = || div().flex().items_start().gap(px(12.));
        let chips = || div().flex().flex_wrap().flex_1().min_w_0().gap(px(6.));
        let names = self.picked.iter().filter_map(|i| self.skills.iter().find(|s| s.id == *i)).map(|s| s.name.clone()).collect::<Vec<_>>();
        let tabs: Vec<(usize, u32, Runs)> = cx.default_global::<Tabs>().all.iter().map(|t| (t.id, t.pid, t.runs.clone())).collect();
        let side = |title: &'static str| div().font_family(*DISPLAY).font_weight(FontWeight::SEMIBOLD).text_size(px(15.)).pb(px(6.)).child(title);
        let entry = |id: SharedString, name: String, detail: String, word: &'static str, on: bool| div().id(id).role(Role::Button).aria_label(format!("{name}. {detail}. {word}")).tab_stop(true).focusable().cursor_pointer().flex().items_center().gap(px(10.)).px(px(10.)).mx(px(-10.)).py(px(6.)).rounded(px(8.)).border_1().border_color(rgba(0)).focus_visible(|s| s.border_color(rgb(AMBER))).hover(|s| s.bg(rgb(RAISED)))
            .child(div().flex_1().min_w_0().child(div().truncate().text_size(px(13.)).child(name)).child(div().truncate().text_size(px(12.)).text_color(rgb(MUTED)).child(detail))).child(div().flex_none().text_size(px(12.)).text_color(rgb(if on { AMBER } else { SOFT })).child(word));
        let with = [(!r.skills.is_empty()).then(|| format!("{} skills", r.skills.len())), (!r.focus.is_empty()).then(|| format!("{} focus files", r.focus.len()))].into_iter().flatten().collect::<Vec<_>>().join(", ");
        div().id("start-page").flex_1().min_h_0().overflow_y_scroll().flex().gap(px(48.)).px(px(24.)).pt(px(12.)).pb(px(24.))
            .child(div().flex_1().min_w_0().max_w(px(640.)).flex().flex_col().gap(px(18.))
                .child(div().flex().flex_col().gap(px(4.)).pb(px(6.)).child(div().font_family(*DISPLAY).font_weight(FontWeight::SEMIBOLD).text_size(px(38.)).line_height(px(43.)).child("Start Claude Code")).child(div().text_size(px(14.)).text_color(rgb(SOFT)).child("Sessions run here, in real terminals. They keep running when you close the window.")))
                .child(line().child(label("Project")).child(chips().children(folders.into_iter().map(|f| { let on = core::norm(&f) == core::norm(&r.folder); self.one_of(format!("dir-{f}").into(), folder_name(&f), on).aria_label(f.clone()).on_click(cx.listener(move |d, _, _, cx| { d.work.draft.folder = f.clone(); cx.notify() })) }))
                    .child(self.chip("dir-other".into(), "Other folder".into(), false).role(Role::Button).aria_label("Choose another folder").on_click(cx.listener(|_, _, _, cx| {
                        let pick = cx.prompt_for_paths(gpui::PathPromptOptions { files: false, directories: true, multiple: false, prompt: Some("Start here".into()) });
                        cx.spawn(async move |this, cx| { if let Ok(Ok(Some(v))) = pick.await && let Some(p) = v.into_iter().next() { this.update(cx, |d, cx| { let p = p.to_string_lossy().replace('\\', "/"); d.cfg.folders.insert(0, p.clone()); d.work.draft.folder = p; cx.notify() }).ok(); } }).detach();
                    })))))
                .child(line().child(label("Model")).child(chips().child(self.one_of("m-".into(), "Your default".into(), r.model.is_empty()).aria_label("Your default model").on_click(cx.listener(|d, _, _, cx| { d.work.draft.model.clear(); cx.notify() })))
                    .children(models.into_iter().map(|m| { let on = r.model == m; self.one_of(format!("m-{m}").into(), model_name(&m), on).aria_label(model_name(&m)).on_click(cx.listener(move |d, _, _, cx| { d.work.draft.model = m.clone(); cx.notify() })) }))))
                .child(line().child(label("Sessions")).child(chips().children((1..=MOST).map(|n| self.one_of(format!("n-{n}").into(), n.to_string(), r.sessions == n).aria_label(format!("{n} sessions")).on_click(cx.listener(move |d, _, _, cx| { d.work.draft.sessions = n; cx.notify() }))))
                    .when(r.sessions > 1, |e| e.child(div().w_full().text_size(px(12.)).text_color(rgb(MUTED)).child("Each starts once the one before it is ready.")))))
                .child(line().child(label("Files")).child(chips().child(self.one_of("w-no".into(), "Shared folder".into(), !r.worktree).aria_label("All sessions work in the project folder").on_click(cx.listener(|d, _, _, cx| { d.work.draft.worktree = false; cx.notify() })))
                    .child(self.one_of("w-yes".into(), "Own git worktree each".into(), r.worktree).aria_label("Each session gets its own copy of the files").on_click(cx.listener(|d, _, _, cx| { d.work.draft.worktree = true; cx.notify() })))
                    .child(div().w_full().text_size(px(12.)).text_color(rgb(MUTED)).child(if r.worktree { "Claude Code makes a separate working copy and branch for each session. Your own files stay as they are." } else if r.sessions > 1 { "Sessions see each other's changes. Skill Deck warns when two change the same file." } else { "Claude works directly in the project." }))))
                .child(line().child(label("Codebase map")).child(chips().children([(Mode::Off, "Off"), (Mode::First, "Map first"), (Mode::Strict, "Before search")].map(|(m, n)| self.one_of(format!("map-{n}").into(), n.into(), r.map == m).aria_label(n).on_click(cx.listener(move |d, _, _, cx| { d.work.draft.map = m; cx.notify() }))))))
                .child(line().child(label("Starts with")).child(chips().items_center().child(div().text_size(px(13.)).text_color(rgb(SOFT)).child(if with.is_empty() { "No skills or focus".to_string() } else { with }))
                    .when(!names.is_empty() || !self.code.focus.is_empty(), |e| e.child(self.chip("take".into(), "Take the current selection".into(), false).role(Role::Button).aria_label("Start with the skills and focus selected now").on_click(cx.listener(move |d, _, _, cx| {
                        let base = format!("{}/", core::norm(&d.work.draft.folder).trim_end_matches('/'));
                        d.work.draft.focus = d.code.focus.iter().filter(|f| core::norm(f).starts_with(&base)).map(|f| f[base.len()..].to_string()).collect();
                        (d.work.draft.skills, d.work.draft.show) = (names.clone(), d.show);
                        cx.notify()
                    }))))
                    .when(!r.skills.is_empty() || !r.focus.is_empty(), |e| e.child(self.chip("drop".into(), "Clear".into(), false).role(Role::Button).aria_label("Start without skills and focus").on_click(cx.listener(|d, _, _, cx| { d.work.draft.skills.clear(); d.work.draft.focus.clear(); d.work.draft.show = Show::Standard; cx.notify() }))))))
                .child(div().pt(px(8.)).flex().flex_wrap().gap(px(8.))
                    .child(button("start", "Start").h(px(38.)).px(px(22.)).text_size(px(14.)).font_weight(FontWeight::SEMIBOLD).bg(rgb(ORANGE)).text_color(rgb(BASE)).hover(|s| s.bg(rgb(0xe67a40))).active(|s| s.bg(rgb(0xc45720))).child(if r.sessions > 1 { format!("Start {} sessions", r.sessions) } else { "Start session".into() }).on_click(cx.listener(|d, _, _, cx| { let r = d.work.draft.clone(); d.launch(r, cx) })))
                    .child(quiet(button("resume", "Resume a past session")).h(px(38.)).child("Resume a past one").on_click(cx.listener(|d, _, _, cx| { let f = d.work.draft.folder.clone(); d.open_other(&format!("Resume in {}", folder_name(&f)), Runs::Claude, crate::setup::claude(), vec!["--resume".into()], f, cx) })))
                    .child(quiet(button("shell", "Open a shell")).h(px(38.)).child("Open a shell").on_click(cx.listener(|d, _, _, cx| { let f = d.work.draft.folder.clone(); d.open_other("", Runs::Shell, Ok(shell()), vec!["-NoLogo".into()], f, cx) })))
                    .child(quiet(button("save-recipe", "Save as a recipe")).h(px(38.)).child("Save as recipe").on_click(cx.listener(|d, _, w, cx| d.name_recipe(w, cx))))))
            .child(div().w(px(300.)).flex_none().flex().flex_col().gap(px(26.)).pt(px(8.))
                .child(div().flex().flex_col().child(side("Open sessions"))
                    .when(self.sessions.is_empty() && self.work.agents.is_empty(), |e| e.child(div().text_size(px(13.)).text_color(rgb(MUTED)).child("None. Sessions you start elsewhere appear here too.")))
                    .children(self.sessions.iter().map(|s| {
                        let tab = tabs.iter().find(|t| t.1 == s.pid && s.pid > 0).cloned();
                        let word = match &tab { Some(t) if t.2 == Runs::Attached => "Attached", Some(_) => "Embedded", None if s.remote => "Open", None if s.connected => "Read along", None => "Not connected" };
                        let id = s.id.clone();
                        entry(format!("ses-{id}").into(), s.name.clone(), format!("{}{}", folder_name(&s.cwd.to_string_lossy()), if s.status == "busy" { ", working" } else { ", waiting" }), word, tab.is_some()).on_click(cx.listener(move |d, _, w, cx| match &tab { Some(t) => d.show_tab(t.0, false, cx), None => d.read_session(id.clone(), w, cx) }))
                    }))
                    .children(self.work.agents.iter().map(|a| { let a = a.clone(); entry(format!("bg-{}", a.id).into(), if a.name.is_empty() { a.id.clone() } else { a.name.clone() }, format!("{}, in the background{}", folder_name(&a.cwd), if a.status.is_empty() { &a.state } else { &a.status }.split_whitespace().next().map_or(String::new(), |s| format!(", {s}"))), "Attach", false).on_click(cx.listener(move |d, _, _, cx| d.open_other(if a.name.is_empty() { &a.id } else { &a.name }, Runs::Attached, crate::setup::claude(), vec!["attach".into(), a.id.clone()], a.cwd.clone(), cx))) })))
                .child(div().flex().flex_col().child(div().flex().items_center().child(div().flex_1().child(side("Recipes"))).child(self.chip("import".into(), "Import".into(), false).role(Role::Button).aria_label("Import a recipe").on_click(cx.listener(|_, _, _, cx| {
                        let pick = cx.prompt_for_paths(gpui::PathPromptOptions { files: true, directories: false, multiple: false, prompt: Some("Import".into()) });
                        cx.spawn(async move |this, cx| { if let Ok(Ok(Some(v))) = pick.await && let Some(p) = v.into_iter().next() {
                            let r = std::fs::read_to_string(&p).map_err(|e| e.to_string()).and_then(|t| import(&t));
                            // Only filled in, for the user to look at. Nothing starts and nothing is saved by itself.
                            this.update(cx, |d, cx| match r { Ok((name, r)) => { let have = core::preset_ids(&d.skills, &r.skills).len(); let gone = r.skills.len() - have; let folder = d.work.draft.folder.clone(); d.work.draft = Recipe { folder, ..r }; d.say(if gone > 0 { format!("Filled in \"{name}\". {gone} of its skills are not installed here.") } else { format!("Filled in \"{name}\". Look it over, then start or save it.") }, gone > 0, cx) } Err(e) => d.say(format!("Not imported: {e}."), true, cx) }).ok();
                        } }).detach();
                    }))))
                    .when(self.work.recipes.is_empty(), |e| e.child(div().text_size(px(13.)).line_height(px(18.)).text_color(rgb(MUTED)).child("Set up a start on the left and save it. A recipe keeps the project, model, skills, focus and map mode.")))
                    .children(self.work.recipes.iter().map(|(n, r)| {
                        let (use_it, name, gone) = (r.clone(), n.clone(), n.clone());
                        let give = export(n, r);
                        div().flex().items_center().child(div().flex_1().min_w_0().child(entry(format!("rec-{n}").into(), n.clone(), format!("{}, {}", folder_name(&r.folder), if r.sessions > 1 { format!("{} sessions", r.sessions) } else { "1 session".into() }), "Use", false).mr(px(4.)).on_click(cx.listener(move |d, _, _, cx| { d.work.draft = use_it.clone(); cx.notify() }))))
                            .child(quiet(button(SharedString::from(format!("give-{n}")), format!("Export {n}"))).w(px(28.)).h(px(26.)).px(px(0.)).bg(rgba(0)).child(icon("\u{ede1}", 12.)).on_click(cx.listener(move |_, _, _, cx| {
                                let (to, give) = (cx.prompt_for_new_path(&core::home(), Some(&format!("{name}.json"))), give.clone());
                                cx.spawn(async move |this, cx| { if let Ok(Ok(Some(p))) = to.await { let r = std::fs::write(&p, give); this.update(cx, |d, cx| match r { Ok(()) => d.say("Exported. It holds no paths, prompts or commands.", false, cx), Err(e) => d.say(format!("Could not write it: {e}"), true, cx) }).ok(); } }).detach();
                            })))
                            .child(quiet(button(SharedString::from(format!("del-{n}")), format!("Delete {n}"))).w(px(28.)).h(px(26.)).px(px(0.)).bg(rgba(0)).child(icon("\u{e74d}", 12.)).on_click(cx.listener(move |d, _, _, cx| { d.work.recipes.remove(&gone); let _ = core::save("recipes.json", &d.work.recipes); cx.notify() })))
                    }))))
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn recipes_from_others_are_checked() {
        let r = Recipe { folder: "C:/Users/me/p".into(), model: "opus[1m]".into(), skills: vec!["a:b".into()], focus: vec!["src/x.ts".into()], sessions: 3, ..Default::default() };
        let t = export("Two reviewers", &r);
        assert!(!t.contains("Users"));
        assert_eq!(import(&t).unwrap(), ("Two reviewers".into(), Recipe { folder: String::new(), ..r.clone() }));
        for (what, bad) in [("src/x.ts", "../../secret"), ("src/x.ts", "C:/secret"), ("opus[1m]", "--dangerously-skip-permissions"), ("\"worktree\"", "\"command\""), ("a:b", "a & calc.exe")] { assert!(import(&t.replace(what, bad)).is_err(), "{bad}"); }
        assert_eq!(import(&t.replace("\"sessions\": 3", "\"sessions\": 900")).unwrap().1.sessions, MOST);
    }
    #[test] fn ids_are_uuids() { let (a, b) = (uuid(), uuid()); assert!(a != b && a.len() == 36 && a.as_bytes()[14] == b'4' && b"89ab".contains(&a.as_bytes()[19]), "{a}"); }
}
