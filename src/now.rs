//! The Session view: what Claude sees and does right now, on the map of the project it works in. Also the command palette.
use crate::core::Show;
use crate::live::{self, Context as Room, Event, Listing, Mode, Modes, Reach, Sums};
use crate::ui::{AMBER, BASE, DISPLAY, Deck, IVORY, LINE, MUTED, ORANGE, RAISED, RED, SOFT, View, button, model_name, tokens};
use gpui::{AnyElement, Bounds, Context, Div, FontWeight, MouseButton, MouseDownEvent, MouseMoveEvent, Pixels, Role, SharedString, Stateful, Toggled, Window, canvas, div, fill, point, prelude::*, px, relative, rgb, rgba, size};
use std::{cell::Cell, rc::Rc, time::SystemTime};

#[derive(Default)]
pub struct Now {
    stamp: Option<SystemTime>,
    of: String,
    pub sums: Sums,
    room: Room,
    listing: Listing,
    pub modes: Modes,
    /// Where the next press of a map mode counts. Unset, it is the one in force.
    reach: Option<Reach>,
    strip: Rc<Cell<Bounds<Pixels>>>,
    at: Option<u64>,
    /// Files another open session changed in the last hour too, with the names of those sessions.
    pub clash: Vec<(String, Vec<String>)>,
}

/// One line of the palette and what it does.
pub struct Item { label: String, detail: String, pub act: Act }
#[derive(Clone)]
pub enum Act { Session(String), File(String), Go(View), Map(Mode, Reach), Skills(Show), Follow, Flat, Fit, Forget, Save, Full }

fn ago(ms: u64) -> String { let s = ms / 1000; if s < 60 { format!("{s} s") } else if s < 3600 { format!("{} min", s / 60) } else { format!("{} h {} min", s / 3600, s / 60 % 60) } }
fn short(p: &str) -> &str { p.rsplit(['/', '\\']).next().unwrap_or(p) }
fn percent(a: usize, b: usize) -> String { if b == 0 { "\u{2013}".into() } else { format!("{:.0}%", a as f64 / b as f64 * 100.) } }

impl Deck {
    /// Read what the bridge wrote since the last look. True when something changed.
    pub fn read_now(&mut self) -> bool {
        let id = self.session.clone().unwrap_or_default();
        let stamp = std::fs::metadata(crate::core::data().join(format!("activity/{id}.json"))).and_then(|m| m.modified()).ok();
        let (room, listing, modes) = (live::context(&id), live::listing(&id), live::modes());
        let other = self.now.of != id;
        let mut changed = room != self.now.room || listing != self.now.listing || modes != self.now.modes || other;
        (self.now.room, self.now.listing, self.now.modes) = (room, listing, modes);
        if other || stamp != self.now.stamp {
            (self.now.stamp, self.now.of, changed) = (stamp, id.clone(), true);
            if other { self.now.reach = None; self.code.until = None; }
            self.code.events = live::events(&id);
            self.now.sums = live::sums(&self.code.events);
            self.code.retrace();
        }
        if changed || self.now.of != id {
            let all: Vec<(String, Vec<Event>)> = if self.sessions.len() > 1 { self.sessions.iter().map(|s| (s.name.clone(), if s.id == id { self.code.events.clone() } else { live::events(&s.id) })).collect() } else { vec![] };
            let me = self.current().map(|s| s.name.clone()).unwrap_or_default();
            self.now.clash = live::conflicts(&all, crate::serve::now().saturating_sub(3_600_000)).into_iter().filter(|c| c.1.contains(&me)).map(|(f, v)| (f, v.into_iter().filter(|n| *n != me).collect())).collect();
        }
        changed
    }

    /// The project the map answers for in this session.
    fn work_root(&self) -> String { self.code.root().to_string_lossy().into_owned() }
    pub fn map_mode(&self) -> (Mode, Option<Reach>) { self.now.modes.of(self.session.as_deref().unwrap_or(""), &self.work_root()) }
    fn set_map(&mut self, m: Mode, reach: Reach, cx: &mut Context<Self>) {
        let (id, root) = (self.session.clone().unwrap_or_default(), self.work_root());
        if reach == Reach::Session && id.is_empty() { return self.say("No Claude Code session is open. Choose All sessions instead.", true, cx); }
        self.now.modes.set(m, reach, &id, &root);
        self.now.reach = Some(reach);
        if let Err(e) = self.store_modes() { return self.say(format!("Could not save: {e}"), true, cx); }
        let whom = match reach { Reach::Session => "this session", Reach::Project => "this project", Reach::All => "all sessions" };
        self.say(match m { Mode::Off => format!("The map is off for {whom}."), Mode::First => format!("Claude gets likely places with each prompt, for {whom}."), Mode::Strict => format!("Claude asks the map before it searches, for {whom}.") }, false, cx);
    }

    pub fn store_modes(&mut self) -> std::io::Result<()> { let open: Vec<String> = self.sessions.iter().map(|s| s.id.clone()).chain(self.work.expected.iter().cloned()).collect(); self.now.modes.store(&open.iter().map(String::as_str).collect::<Vec<_>>()) }

    /// The state of the map for this session, in one word and a sentence.
    fn map_state(&self) -> (&'static str, u32, String) {
        let (done, total) = self.code.progress();
        let n = self.code.graph().files.len();
        let last = self.code.events.iter().rev().find(|e| e.is_lookup());
        match self.current() {
            None => ("Disconnected", MUTED, "No Claude Code session is open.".into()),
            Some(s) if !s.connected => ("Disconnected", RED, "This session started without the bridge. Restart it with claude --resume.".into()),
            _ if self.map_mode().0 == Mode::Off => ("Off", MUTED, "Claude finds files by searching. Turn the map on to give it likely places first.".into()),
            _ if last.is_some_and(|e| e.state == "failed") => ("Degraded", RED, "The last lookup failed. Claude searches by hand until the next one works.".into()),
            _ if n == 0 && self.code.loading => ("Indexing", AMBER, if total > 0 { format!("{done} of {total} files read.") } else { "Listing the files.".into() }),
            _ if self.code.loading => ("Updating", AMBER, "Files changed a moment ago.".into()),
            _ if last.is_some() => ("Ready", AMBER, format!("{n} files indexed and watched for changes.")),
            _ => ("Connected", SOFT, "It answers from the next prompt on.".into()),
        }
    }

    /// The largest line on the screen: what is happening, from what really happened.
    pub fn headline(&self) -> (String, String) {
        let Some(s) = self.current() else { return ("No session is open".into(), "Start Claude Code in a project. It appears here by itself.".into()) };
        if !s.connected { return (s.name.clone(), "It started without the bridge, so Skill Deck cannot see its work. Restart it with claude --resume.".into()); }
        let last = self.code.events.iter().rfind(|e| !matches!(e.kind.as_str(), "start" | "end"));
        let file = |e: &Event| short(e.files.first().map_or("", |f| f)).to_string();
        let doing = match last {
            _ if s.status != "busy" => format!("{} is waiting for you", s.name),
            Some(e) => match e.kind.as_str() { "read" => format!("Reading {}", file(e)), "edit" => format!("Changing {}", file(e)), "create" => format!("Writing {}", file(e)), "search" => "Searching by hand".into(), "query" if !e.query.is_empty() => format!("Asking the map for {}", e.query.chars().take(40).collect::<String>()), _ => "Working on your request".into() },
            None => "Working on your request".into(),
        };
        let m = &self.now.sums;
        let mut said = vec![];
        if m.reads + m.edits > 0 { said.push(format!("{} files used", self.code.events.iter().filter(|e| matches!(e.kind.as_str(), "read" | "edit" | "create")).flat_map(|e| &e.files).collect::<std::collections::HashSet<_>>().len())); }
        if m.edits > 0 { said.push(format!("{} changes", m.edits)); }
        if m.lookups > 0 { said.push(format!("the map answered {} of {} lookups", m.answered, m.lookups)); }
        let model = if s.model.is_empty() { String::new() } else { format!(" with {}", model_name(&s.model)) };
        (doing, format!("{}{model}{}", self.code.root().file_name().unwrap_or_default().to_string_lossy(), if said.is_empty() { ". Nothing recorded yet.".to_string() } else { format!(". {}.", said.join(", ")) }))
    }

    /// A row of choices of which one is on.
    fn choice<T: Copy + PartialEq + 'static>(&self, id: &'static str, label: &'static str, on: Option<T>, all: &[(T, &'static str)], cx: &mut Context<Self>, pick: impl Fn(&mut Self, T, &mut Context<Self>) + Clone + 'static) -> Stateful<Div> {
        div().id(id).role(Role::RadioGroup).aria_label(label).flex().p(px(2.)).rounded(px(8.)).bg(rgb(BASE)).children(all.iter().map(|(v, n)| {
            let (v, on, pick) = (*v, on == Some(*v), pick.clone());
            div().id(SharedString::from(format!("{id}-{n}"))).role(Role::RadioButton).aria_label(format!("{label}: {n}")).aria_toggled(if on { Toggled::True } else { Toggled::False }).tab_stop(true).focusable().cursor_pointer().flex_1().h(px(26.)).flex().items_center().justify_center().rounded(px(6.)).border_1().border_color(rgba(0)).focus_visible(|s| s.border_color(rgb(AMBER)))
                .text_size(px(12.)).whitespace_nowrap().text_color(rgb(if on { IVORY } else { MUTED })).when(on, |e| e.bg(rgb(RAISED)).font_weight(FontWeight::MEDIUM)).when(!on, |e| e.hover(|s| s.text_color(rgb(IVORY)))).child(*n).on_click(cx.listener(move |d, _, _, cx| pick(d, v, cx)))
        }))
    }
    fn title(&self, s: &'static str) -> Div { div().font_family(*DISPLAY).font_weight(FontWeight::SEMIBOLD).text_size(px(15.)).child(s) }

    fn map_card(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let (mode, from) = self.map_mode();
        let reach = self.now.reach.or(from).unwrap_or(Reach::Project);
        let (word, color, says) = self.map_state();
        let m = &self.now.sums;
        div().flex().flex_col().gap(px(10.))
            .child(div().flex().items_center().child(div().flex_1().child(self.title("Codebase map"))).child(div().id("map-state").role(Role::Status).aria_label(format!("Codebase map: {word}")).flex().items_center().gap(px(6.)).text_size(px(12.)).text_color(rgb(color)).child(div().size(px(6.)).rounded_full().bg(rgb(color))).child(word)))
            .child(self.choice("map-mode", "Codebase map", Some(mode), &[(Mode::Off, "Off"), (Mode::First, "Map first"), (Mode::Strict, "Before search")], cx, move |d, m, cx| d.set_map(m, reach, cx)))
            .child(self.choice("map-reach", "For", (mode != Mode::Off || from.is_some()).then_some(reach), &[(Reach::Session, "Session"), (Reach::Project, "Project"), (Reach::All, "All sessions")], cx, move |d, r, cx| d.set_map(if mode == Mode::Off { Mode::First } else { mode }, r, cx)))
            .child(div().text_size(px(12.)).line_height(px(17.)).text_color(rgb(MUTED)).child(says))
            .when(m.lookups > 0, |e| e.child(div().pt(px(4.)).flex().items_end().gap(px(10.)).child(div().font_family(*DISPLAY).font_weight(FontWeight::SEMIBOLD).text_size(px(34.)).line_height(px(36.)).child(percent(m.followed, m.answered))).child(div().flex_1().min_w_0().pb(px(2.)).text_size(px(12.)).line_height(px(16.)).text_color(rgb(SOFT)).child(format!("of {} answered lookups led Claude to a file", m.answered))))
                .child(div().flex().flex_col().gap(px(5.)).child(wide("Files returned, opened", format!("{}, {}", m.returned, m.opened))).child(wide("Definitions located", m.symbols.to_string())).child(wide("Median lookup", format!("{:.1} ms", m.ms)))
                    .child(wide("Searches by hand", m.searches.to_string())).child(wide("Text added (estimate)", format!("{} tokens", tokens(m.tokens)))).child(wide("Savings", "not measured here".into()))))
    }

    pub fn room_card(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let r = &self.now.room;
        let kind = |k: &Option<String>| k.clone().unwrap_or_default();
        let mut rows: Vec<_> = r.rows.iter().filter(|x| x.tokens > 0 && !matches!(kind(&x.kind).as_str(), "free" | "buffer" | "deferred")).cloned().collect();
        rows.sort_by_key(|x| std::cmp::Reverse(x.tokens));
        let used: u64 = rows.iter().map(|x| x.tokens).sum();
        let window = r.window.max(1);
        // One hue per place, from the palette: the largest is ivory, the rest step down.
        const TONES: [u32; 6] = [0xe9dfcd, 0xb9a98f, 0x8d7f6a, 0x6b6052, 0x544c42, 0x423c35];
        let l = &self.now.listing;
        let saved = self.saved_show();
        div().flex().flex_col().gap(px(10.))
            .child(div().flex().items_end().child(div().flex_1().child(self.title("Context"))).when(used > 0, |e| e.child(div().text_size(px(12.)).text_color(rgb(SOFT)).child(format!("{} of {}", tokens(r.tokens.unwrap_or(used)), tokens(window))))))
            .map(|e| if rows.is_empty() { e.child(div().text_size(px(12.)).line_height(px(17.)).text_color(rgb(MUTED)).child("Claude Code reports what fills its context after each answer. Nothing reported yet.")) } else {
                e.child(div().flex().h(px(10.)).w_full().rounded(px(3.)).overflow_hidden().bg(rgb(BASE)).children(rows.iter().take(6).enumerate().map(|(i, x)| div().h_full().w(relative(x.tokens as f32 / window as f32)).min_w(px(2.)).mr(px(1.)).bg(rgb(TONES[i])))))
                    .child(div().flex().flex_col().gap(px(5.)).children(rows.iter().take(6).enumerate().map(|(i, x)| div().flex().items_center().gap(px(8.)).text_size(px(12.5)).child(div().flex_none().size(px(8.)).rounded(px(2.)).bg(rgb(TONES[i]))).child(div().flex_1().min_w_0().truncate().text_color(rgb(SOFT)).child(x.name.clone())).child(div().text_color(rgb(IVORY)).child(tokens(x.tokens))))))
            })
            .child(div().pt(px(8.)).flex().items_center().child(div().flex_1().child(self.title("Skills Claude sees"))).when(self.show != saved, |e| e.child(div().text_size(px(12.)).text_color(rgb(ORANGE)).child("Not applied"))))
            .child(self.choice("show", "Skills Claude sees", Some(self.show), &[(Show::Standard, "All"), (Show::Focused, "Selected first"), (Show::Isolated, "Selected only")], cx, |d, s, cx| { d.show = s; cx.notify() }))
            .child(div().text_size(px(12.)).line_height(px(17.)).text_color(rgb(MUTED)).child(match self.show {
                _ if self.show != saved => match self.show { Show::Standard => "Every description, as Claude Code sends it. Press Apply to use it.", Show::Focused => "Full descriptions for selected skills, only names for the rest. Press Apply to use it.", Show::Isolated => "Only selected skills are listed, and Claude cannot start others. You still can, with a slash. Press Apply to use it." }.to_string(),
                _ if l.all == 0 => "Counted when Claude Code next sends its list of skills.".into(),
                Show::Standard => format!("{} descriptions, about {} tokens.", l.all, tokens(l.after)),
                Show::Focused => format!("{} descriptions and {} names, about {} tokens instead of {}.", l.kept, l.shortened, tokens(l.after), tokens(l.before)),
                Show::Isolated => format!("{} of {} listed, about {} tokens instead of {}.", l.kept, l.all, tokens(l.after), tokens(l.before)),
            }))
            .when(self.show != saved, |e| e.child(button("show-apply", "Apply").bg(rgb(ORANGE)).text_color(rgb(BASE)).font_weight(FontWeight::SEMIBOLD).child("Apply").on_click(cx.listener(|d, _, _, cx| d.apply(cx)))))
    }

    /// Everything the session did, on one line of time. Dragging along it shows the map as it was then.
    fn strip(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let ev: Vec<(u64, u8)> = self.code.events.iter().filter_map(|e| Some((e.at, match e.kind.as_str() { "hint" | "query" => 0, "read" => 1, "edit" | "create" => 2, "search" => 3, "failed" => 4, _ => return None }))).collect();
        let first = self.code.events.first().map_or(0, |e| e.at);
        let now = crate::serve::now();
        let last = self.code.events.last().map_or(first, |e| e.at).max(first + 60_000);
        let (store, until) = (self.now.strip.clone(), self.code.until);
        let near = self.now.at.or(until).and_then(|t| self.code.events.iter().filter(|e| !matches!(e.kind.as_str(), "start" | "end")).min_by_key(|e| e.at.abs_diff(t)));
        let says = near.map(|e| format!("{} ago. {}", ago(now.saturating_sub(e.at)), match e.kind.as_str() {
            "hint" => format!("{} places added to your prompt", e.files.len()), "query" => format!("Claude asked the map: {}", if e.query.is_empty() { "overview" } else { &e.query }), "search" => format!("{} by hand", e.note), "failed" => format!("Refused or failed: {}", e.files.first().map_or("", |f| short(f))),
            k => format!("{} {}{}", match k { "read" => "Read", "edit" => "Changed", _ => "Created" }, e.files.first().map_or("", |f| short(f)), if e.note == "subagent" { ", by a subagent" } else { "" }) }));
        let time = move |x: Pixels, b: Bounds<Pixels>| first + ((f32::from(x - b.origin.x) / f32::from(b.size.width).max(1.)).clamp(0., 1.) as f64 * (last - first) as f64) as u64;
        div().flex_none().h(px(96.)).px(px(24.)).pb(px(14.)).flex().flex_col().gap(px(6.))
            .child(div().h(px(22.)).flex().items_center().gap(px(10.)).text_size(px(12.)).text_color(rgb(MUTED))
                .child(div().flex_1().min_w_0().truncate().text_color(rgb(if near.is_some() { SOFT } else { MUTED })).child(says.unwrap_or_else(|| if ev.is_empty() { "Lookups, reads and changes appear here as they happen.".into() } else { format!("{} of work. Drag along it to go back.", ago(last - first)) })))
                .when(until.is_some(), |e| e.child(self.chip("live".into(), "Back to now".into(), true).role(Role::Button).aria_label("Back to now").on_click(cx.listener(|d, _, _, cx| { d.code.until = None; d.code.retrace(); cx.notify() })))))
            .child(div().id("time").role(Role::Slider).aria_label("Session timeline").flex_1().cursor_pointer()
                .on_mouse_down(MouseButton::Left, cx.listener(move |d, e: &MouseDownEvent, _, cx| { if d.code.events.len() > 1 { d.code.until = Some(time(e.position.x, d.now.strip.get())); d.code.retrace(); cx.notify() } }))
                .on_mouse_move(cx.listener(move |d, e: &MouseMoveEvent, _, cx| { let t = time(e.position.x, d.now.strip.get()); if e.pressed_button == Some(MouseButton::Left) && d.code.until.is_some() { d.code.until = Some(t); d.code.retrace(); } d.now.at = Some(t); cx.notify() }))
                .on_hover(cx.listener(|d, on: &bool, _, cx| if !*on { d.now.at = None; cx.notify() }))
                .child(canvas(move |b, _, _| store.set(b), move |b, _, window, _| {
                    let x = |t: u64| b.origin.x + b.size.width * ((t.saturating_sub(first)) as f64 / (last - first) as f64).clamp(0., 1.) as f32;
                    let mid = b.center().y;
                    window.paint_quad(fill(Bounds::new(point(b.origin.x, mid), size(b.size.width, px(1.))), rgb(LINE)));
                    // Above the line: finding. Below it: using. Height tells the kind, so it reads without colour too.
                    for (t, k) in &ev {
                        let past = until.is_none_or(|u| *t <= u);
                        let (up, h, c) = match k { 0 => (true, 18., IVORY), 3 => (true, 8., MUTED), 1 => (false, 10., AMBER), 2 => (false, 20., AMBER), _ => (false, 5., RED) };
                        let c = if past { c } else { LINE };
                        window.paint_quad(fill(Bounds::new(point(x(*t) - px(1.), if up { mid - px(h) } else { mid + px(1.) }), size(px(if *k == 2 { 3. } else { 2. }), px(h))), rgb(c)));
                    }
                    if let Some(u) = until { window.paint_quad(fill(Bounds::new(point(x(u), b.origin.y), size(px(1.5), b.size.height)), rgb(ORANGE))); }
                }).size_full()))
    }

    pub fn overview(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let (head, sub) = self.headline();
        div().flex().flex_1().min_h_0()
            .child(div().flex().flex_col().flex_1().min_w_0()
                .child(div().relative().flex().flex_1().min_h_0().pt(px(60.)).child(self.space(true, cx))
                    .child(div().absolute().top(px(4.)).left(px(24.)).right(px(24.)).flex().flex_col().gap(px(4.))
                        .child(div().id("headline").role(Role::Heading).aria_label(head.clone()).max_w(px(620.)).font_family(*DISPLAY).font_weight(FontWeight::SEMIBOLD).text_size(px(38.)).line_height(px(43.)).child(head))
                        .child(div().max_w(px(560.)).text_size(px(14.)).line_height(px(20.)).text_color(rgb(SOFT)).child(sub))
                        .when_some(self.now.clash.first(), |e, (f, who)| e.child(div().id("clash").role(Role::Status).max_w(px(560.)).text_size(px(13.)).text_color(rgb(RED)).child(format!("{} was also changed by {} in the last hour.{}", short(f), who.join(" and "), match self.now.clash.len() { 1 => String::new(), n => format!(" {} more files overlap.", n - 1) })))))
                    .child(div().absolute().bottom(px(12.)).left(px(24.)).child(self.map_tools(cx))))
                .child(self.strip(cx)))
            .child(div().id("now-side").w(px(312.)).flex_none().overflow_y_scroll().pl(px(8.)).pr(px(24.)).pt(px(10.)).pb(px(20.)).flex().flex_col().gap(px(26.)).child(self.map_card(cx)).child(self.room_card(cx)))
    }

    // ---- Commands: @ sessions, # files, : symbols, > commands ----

    pub fn palette(&self) -> Option<Vec<Item>> {
        let q = self.text.trim_start();
        let kind = q.chars().next().filter(|c| "@#:>".contains(*c))?;
        let q = q[1..].trim().to_lowercase();
        let hit = |s: &str| { let s = s.to_lowercase(); q.split_whitespace().all(|w| s.contains(w)) };
        let g = self.code.graph();
        let mut v: Vec<Item> = match kind {
            '@' => self.sessions.iter().filter(|s| hit(&format!("{} {}", s.name, s.cwd.display()))).map(|s| Item { label: s.name.clone(), detail: format!("{}{}", s.cwd.display(), if s.connected { if s.status == "busy" { ", working" } else { ", waiting" } } else { ", not connected" }), act: Act::Session(s.id.clone()) }).collect(),
            '#' => self.code.search(&q).into_iter().take(60).map(|i| { let f = &g.files[i]; Item { label: short(&f.path).into(), detail: f.path.clone(), act: Act::File(f.path.clone()) } }).collect(),
            ':' => {
                let mut m: Vec<(usize, Item)> = g.files.iter().flat_map(|f| f.symbols.iter().map(move |s| (f, s))).filter(|(_, s)| q.len() > 1 && s.name.to_lowercase().contains(&q)).take(2000).map(|(f, s)| (s.name.len().abs_diff(q.len()) + usize::from(!s.name.to_lowercase().starts_with(&q)) * 8, Item { label: s.name.clone(), detail: format!("{}:{}", f.path, s.line), act: Act::File(f.path.clone()) })).collect();
                m.sort_by_key(|x| x.0);
                m.into_iter().take(60).map(|x| x.1).collect()
            }
            _ => {
                let c = |label: &str, detail: &str, act: Act| Item { label: label.into(), detail: detail.into(), act };
                vec![
                    c("Use the map in this session", "Claude gets likely places with each prompt", Act::Map(Mode::First, Reach::Session)), c("Use the map in this project", "Every session that works in it", Act::Map(Mode::First, Reach::Project)), c("Use the map in all sessions", "Every project", Act::Map(Mode::First, Reach::All)),
                    c("Ask the map before searching", "This session: Grep and Glob wait for a first lookup", Act::Map(Mode::Strict, Reach::Session)), c("Turn the map off in this session", "", Act::Map(Mode::Off, Reach::Session)), c("Turn the map off everywhere", "", Act::Map(Mode::Off, Reach::All)),
                    c("Show Claude all skills", "The normal list", Act::Skills(Show::Standard)), c("Selected skills first", "Only names for the rest", Act::Skills(Show::Focused)), c("Selected skills only", "The rest is not listed", Act::Skills(Show::Isolated)),
                    c("Session", "Ctrl 1", Act::Go(View::Now)), c("Codebase", "Ctrl G", Act::Go(View::Code)), c("Terminal", "Ctrl T. Start, attach to or resume sessions", Act::Go(View::Work)), c("All skills", "", Act::Go(View::All)), c("Presets", "", Act::Go(View::Presets)), c("Constellation", "Ctrl M", Act::Go(View::Map)), c("Settings", "Ctrl ,", Act::Go(View::Settings)),
                    c("Follow Claude on the map", "", Act::Follow), c("Flat map", "", Act::Flat), c("Show the whole project", "", Act::Fit), c("Save selection as a preset", "Ctrl S", Act::Save), c("Forget this session's activity", "Deletes its timeline from this computer", Act::Forget), c("Quick or full deck", "Ctrl E", Act::Full),
                ].into_iter().filter(|i| hit(&format!("{} {}", i.label, i.detail))).collect()
            }
        };
        v.truncate(60);
        Some(v)
    }

    pub fn run(&mut self, act: Act, window: &mut Window, cx: &mut Context<Self>) {
        self.type_text("", window, cx);
        self.text = "".into();
        self.cursor = 0;
        match act {
            Act::Session(id) => self.choose_session(Some(id), cx),
            Act::File(p) => { if self.quick { self.widen(window, cx); } self.go(View::Code, cx); self.find_file(&p, cx); }
            Act::Go(v) => { if self.quick { self.widen(window, cx); } self.go(v, cx) }
            Act::Map(m, r) => self.set_map(m, r, cx),
            Act::Skills(s) => { self.show = s; self.say("Press Ctrl Enter to apply it.", false, cx) }
            Act::Follow => { self.code.follow = true; if self.view != View::Code { self.go(View::Now, cx) } }
            Act::Flat => { self.code.flat = !self.code.flat; cx.notify() }
            Act::Fit => { self.code.fit(); cx.notify() }
            Act::Forget => { if let Some(i) = &self.session { live::forget(i); } self.code.until = None; self.read_now(); self.say("Forgotten.", false, cx) }
            Act::Save => self.start_naming(window, cx),
            Act::Full => { let q = !self.quick; self.set_quick(q, window, cx) }
        }
    }

    pub fn palette_list(&self, items: Vec<Item>, cx: &mut Context<Self>) -> AnyElement {
        let none = items.is_empty();
        div().id("palette").role(Role::ListBox).aria_label("Results").flex_1().min_h_0().overflow_y_scroll().px(px(12.)).pb(px(12.)).flex().flex_col()
            .when(none, |e| e.child(div().px(px(12.)).py(px(8.)).text_size(px(14.)).text_color(rgb(MUTED)).child(if self.text.starts_with(':') { "Type two letters or more of a function, class or type." } else { "Nothing matches." })))
            .children(items.into_iter().enumerate().map(|(i, it)| {
                let here = i == self.cursor;
                let act = it.act.clone();
                div().id(("item", i)).role(Role::ListBoxOption).aria_label(format!("{}. {}", it.label, it.detail)).when(here, |e| e.aria_active_descendant()).flex_none().h(px(38.)).px(px(12.)).rounded(px(8.)).flex().items_center().gap(px(14.)).cursor_pointer().when(here, |e| e.bg(rgb(RAISED))).when(!here, |e| e.hover(|s| s.bg(rgba(0xffffff06))))
                    .child(div().flex_none().max_w(px(360.)).truncate().text_size(px(14.)).child(it.label)).child(div().flex_1().min_w_0().truncate().text_size(px(12.5)).text_color(rgb(MUTED)).child(it.detail)).on_click(cx.listener(move |d, _, w, cx| d.run(act.clone(), w, cx)))
            })).into_any_element()
    }
}

/// A fact with its figure at the right edge, so figures line up.
fn wide(k: &'static str, v: String) -> Div { div().flex().gap(px(10.)).text_size(px(12.5)).child(div().flex_1().text_color(rgb(MUTED)).child(k)).child(div().text_color(rgb(IVORY)).child(v)) }
