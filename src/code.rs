//! The project as a map of files and imports, with the route Claude takes through it. Used by the Session and the Codebase views.
//! Drag turns it, the wheel zooms to the pointer, right-drag moves it, a click picks a file, Shift-drag focuses a region.
use crate::find::Near;
use crate::graph::Graph;
use crate::live::{self, Event, Trace};
use crate::serve::{Index, Project};
use crate::ui::{AMBER, DISPLAY, Deck, IVORY, MUTED, ORANGE, RAISED, RED, SANS, SHEET, SOFT, button, dist, dot, fact, icon, quiet, tokens};
use gpui::{
    AnyElement, App, Bounds, Context, FontWeight, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, PathBuilder, Pixels, Point, Role, ScrollEvent, ScrollStrategy, SharedString, TextRun, UniformListScrollHandle, Window, canvas, div, font,
    point, prelude::*, px, rgb, rgba, size, uniform_list,
};
use std::{cell::Cell, collections::{HashMap, HashSet}, path::PathBuf, rc::Rc, sync::Arc, time::Instant};

/// Lines beyond this add nothing the eye can follow, and cost time while turning.
const MAX_LINES: usize = 2600;
/// Files drawn at once. Zooming in brings up the smaller ones.
const MAX_DOTS: usize = 5000;
const FILE: u32 = 0x9c9183;
/// How much of the shorter side the project fills at zoom 1.
const SPREAD: f32 = 0.56;

/// Where the map is looked at from. `pan` is in pixels, so zooming can hold the place under the pointer.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Camera { yaw: f32, pitch: f32, zoom: f32, pan: (f32, f32) }
impl Default for Camera { fn default() -> Self { Camera { yaw: 0.6, pitch: -0.35, zoom: 1., pan: (0., 0.) } } }
impl Camera {
    /// Screen position, and depth from 0 (far) to 1 (near).
    fn project(&self, p: [f32; 3], b: Bounds<Pixels>) -> (Point<Pixels>, f32) {
        let ((sy, cy), (sx, cx)) = (self.yaw.sin_cos(), self.pitch.sin_cos());
        let (x, z) = (p[0] * cy + p[2] * sy, p[2] * cy - p[0] * sy);
        let (y, z) = (p[1] * cx - z * sx, z * cx + p[1] * sx);
        let k = 2.6 / (2.6 - z) * self.zoom * f32::from(b.size.width.min(b.size.height)) * SPREAD;
        (b.center() + point(px(x * k + self.pan.0), px(y * k + self.pan.1)), ((z + 1.) / 2.).clamp(0., 1.))
    }
    fn zoom_at(&mut self, at: Point<Pixels>, b: Bounds<Pixels>, by: f32) {
        let zoom = (self.zoom * by).clamp(0.4, 14.);
        let k = zoom / self.zoom;
        let c = at - b.center();
        self.pan = (f32::from(c.x) - (f32::from(c.x) - self.pan.0) * k, f32::from(c.y) - (f32::from(c.y) - self.pan.1) * k);
        self.zoom = zoom;
    }
    /// The same view with a place in the middle.
    fn on(mut self, p: [f32; 3], zoom: f32, b: Bounds<Pixels>) -> Camera {
        (self.zoom, self.pan) = (zoom, (0., 0.));
        let v = self.project(p, b).0 - b.center();
        self.pan = (-f32::from(v.x), -f32::from(v.y));
        self
    }
}

#[derive(Default)]
pub struct Code {
    root: PathBuf,
    /// Root as paths are compared: lower case, forward slashes, a slash at the end.
    base: String,
    project: Option<Live>,
    index: Option<Arc<Index>>,
    at: Arc<Vec<[f32; 3]>>,
    folders: Arc<Vec<(String, [f32; 3], f32)>>,
    /// Files by how many others need them, the order in which they are drawn.
    order: Arc<Vec<u32>>,
    pub loading: bool,
    /// The choice of what to index is open.
    pub scope: bool,
    placing: bool,
    cam: Camera,
    goal: Option<Camera>,
    ticked: Option<Instant>,
    pub flat: bool,
    /// The view follows the file Claude used last. Any movement by hand ends it.
    pub follow: bool,
    pub impact: bool,
    hover: Option<usize>,
    pub cursor: usize,
    pub rows: Vec<usize>,
    /// The search or the "used" filter is narrowing the list.
    narrowed: bool,
    pub only_touched: bool,
    /// Full paths Claude is told to start from: the map may show another project than the session's folder.
    pub focus: Vec<String>,
    pub events: Vec<Event>,
    /// Show the session as it was at this time.
    pub until: Option<u64>,
    /// What was done with each file of this project, and the order in which Claude went through them.
    traces: HashMap<usize, Trace>,
    route: Arc<Vec<(usize, Trace)>>,
    /// The folder the user chose instead of the one Claude works in.
    pub chosen: Option<PathBuf>,
    past: Vec<usize>,
    ahead: Vec<usize>,
    drag: Option<Drag>,
    bounds: Rc<Cell<Bounds<Pixels>>>,
    list: UniformListScrollHandle,
}
#[derive(Clone, Copy)]
struct Drag { from: Point<Pixels>, last: Point<Pixels>, moved: bool, kind: Kind }
#[derive(Clone, Copy, PartialEq)]
enum Kind { Turn, Move, Region }

/// The project on show. Letting go of it ends the watching; saving happens off the window's thread.
struct Live(Arc<Project>);
impl Drop for Live { fn drop(&mut self) { let p = self.0.clone(); std::thread::spawn(move || p.close()); } }

static NOTHING: std::sync::LazyLock<(Graph, Vec<Vec<u32>>)> = std::sync::LazyLock::new(Default::default);

impl Code {
    pub fn graph(&self) -> &Graph { self.index.as_ref().map_or(&NOTHING.0, |i| &i.graph) }
    fn used_by(&self) -> &[Vec<u32>] { self.index.as_ref().map_or(&NOTHING.1, |i| &i.finder.used_by) }
    pub fn progress(&self) -> (usize, usize) { use std::sync::atomic::Ordering::Relaxed; self.project.as_ref().map_or((0, 0), |p| (p.0.progress.done.load(Relaxed), p.0.progress.total.load(Relaxed))) }
    pub fn root(&self) -> &PathBuf { &self.root }
    fn selected(&self) -> Option<usize> { self.rows.get(self.cursor).copied() }
    fn place(&self, i: usize) -> [f32; 3] { let p = self.at[i]; if self.flat { [p[0], p[1], 0.] } else { p } }
    fn view(&self) -> Camera { if self.flat { Camera { yaw: 0., pitch: 0., ..self.cam } } else { self.cam } }

    fn hit(&self, p: Point<Pixels>) -> Option<usize> {
        let (b, cam) = (self.bounds.get(), self.view());
        let shown: HashSet<usize> = if self.narrowed { self.rows.iter().copied().collect() } else { HashSet::new() };
        (0..self.at.len()).filter(|i| !self.narrowed || shown.contains(i)).map(|i| { let (q, z) = cam.project(self.place(i), b); (dist(q, p), z, i) }).filter(|x| x.0 < 11.).max_by(|a, b| (a.1 - a.0 * 0.05).total_cmp(&(b.1 - b.0 * 0.05))).map(|x| x.2)
    }

    pub fn filter(&mut self, q: &str) {
        let q = q.trim();
        self.narrowed = !q.is_empty() || self.only_touched;
        self.rows = if q.is_empty() { self.order.iter().map(|i| *i as usize).collect() }
            else if let Some(dir) = q.strip_suffix('/') { let dir = format!("{dir}/"); self.graph().files.iter().enumerate().filter(|(_, f)| f.path.starts_with(&dir)).map(|x| x.0).collect() }
            else { self.search(q) };
        if self.only_touched { let t = &self.traces; self.rows.retain(|i| t.contains_key(i)); }
        self.cursor = self.cursor.min(self.rows.len().saturating_sub(1));
    }
    pub fn search(&self, q: &str) -> Vec<usize> { if q.is_empty() { return self.order.iter().map(|i| *i as usize).collect(); } self.index.as_ref().map(|i| i.finder.rank(&i.graph, q, &Near::default()).into_iter().map(|h| h.file).collect()).unwrap_or_default() }
    pub fn step(&mut self, d: isize) {
        if self.rows.is_empty() { return; }
        self.cursor = self.cursor.saturating_add_signed(d).min(self.rows.len() - 1);
        self.list.scroll_to_item(self.cursor, ScrollStrategy::Nearest);
    }
    pub fn path_at_cursor(&self) -> Option<String> { self.selected().map(|i| self.graph().files[i].path.clone()) }
    fn full(&self, rel: &str) -> String { format!("{}/{rel}", self.root.to_string_lossy().replace('\\', "/").trim_end_matches('/')) }
    fn focused(&self, rel: &str) -> bool { let f = self.full(rel); self.focus.iter().any(|x| *x == f || x.ends_with('/') && f.starts_with(x.as_str())) }
    pub fn toggle(&mut self, rel: String) { let path = self.full(&rel); if let Some(i) = self.focus.iter().position(|f| *f == path) { self.focus.remove(i); } else { self.focus.push(path); } }
    fn add(&mut self, files: impl IntoIterator<Item = usize>) { for i in files { let p = self.graph().files[i].path.clone(); if !self.focused(&p) { let p = self.full(&p); self.focus.push(p); } } }

    /// Work out what each file of this project went through, from what the bridge wrote down.
    pub fn retrace(&mut self) {
        let Some(index) = self.index.clone() else { return };
        let until = self.until.unwrap_or(u64::MAX);
        let find = |p: &str| p.strip_prefix(&self.base).and_then(|r| index.graph.files.binary_search_by(|f| f.path.as_str().cmp(r)).ok().or_else(|| index.graph.files.iter().position(|f| f.path.to_lowercase() == r)));
        let traces = live::traces(&self.events, until).into_iter().filter_map(|(p, (t, _))| Some((find(&p)?, t))).collect();
        let mut route: Vec<(usize, Trace)> = vec![];
        for e in self.events.iter().filter(|e| e.at <= until) {
            let t = match e.kind.as_str() { "read" => Trace::Read, "edit" | "create" => Trace::Changed, _ => continue };
            for f in &e.files { if let Some(i) = find(&e.full(f)) && route.last().is_none_or(|l| l.0 != i) { route.push((i, t)); } }
        }
        let route = route.split_off(route.len().saturating_sub(40));
        let new = route.last() != self.route.last();
        (self.traces, self.route) = (traces, Arc::new(route));
        if new && self.follow && let Some((i, _)) = self.route.last().copied() { self.fly(i, 2.4); }
    }
    pub fn traced(&self) -> usize { self.traces.len() }

    fn fly(&mut self, i: usize, zoom: f32) { if i < self.at.len() { self.goal = Some(self.view().on(self.place(i), zoom.max(self.cam.zoom.min(4.)), self.bounds.get())); self.ticked = None; } }
    pub fn fit(&mut self) { self.goal = Some(Camera { zoom: 1., pan: (0., 0.), ..self.cam }); self.ticked = None; }
    /// Move one frame closer to where the camera is going. True while it is still moving.
    pub fn tick(&mut self, still: bool) -> bool {
        let Some(goal) = self.goal else { return false };
        let dt = self.ticked.replace(Instant::now()).map_or(0.016, |t| t.elapsed().as_secs_f32()).min(0.05);
        let k = 1. - (-dt * 9.).exp();
        let c = &mut self.cam;
        c.zoom += (goal.zoom - c.zoom) * k; c.pan.0 += (goal.pan.0 - c.pan.0) * k; c.pan.1 += (goal.pan.1 - c.pan.1) * k;
        if still || (goal.zoom - c.zoom).abs() < 0.004 && (goal.pan.0 - c.pan.0).hypot(goal.pan.1 - c.pan.1) < 0.5 { (c.zoom, c.pan) = (goal.zoom, goal.pan); self.goal = None; return false; }
        true
    }
    fn by_hand(&mut self) { self.goal = None; self.follow = false; }
}

pub fn shade(c: u32, k: f32) -> u32 {
    let mix = |s: u32| { let (a, b) = ((SHEET >> s & 255) as f32, (c >> s & 255) as f32); ((a + (b - a) * k) as u32) << s };
    mix(16) | mix(8) | mix(0)
}
/// One line of text painted straight onto a canvas. Returns the space it took.
pub fn write(s: impl Into<SharedString>, at: Point<Pixels>, px_size: f32, family: &'static str, color: u32, window: &mut Window, cx: &mut App) -> Bounds<Pixels> {
    let s = s.into();
    let run = TextRun { len: s.len(), font: font(family), color: rgb(color).into(), background_color: None, underline: None, strikethrough: None };
    let line = window.text_system().shape_line(s, px(px_size), &[run], None);
    let _ = line.paint(at, px(px_size + 4.), gpui::TextAlign::Left, None, window, cx);
    Bounds::new(at, size(line.width, px(px_size + 4.)))
}
fn name(p: &str) -> String { p.rsplit('/').next().unwrap_or(p).to_string() }

impl Deck {
    /// Show a project, and keep its index up to date for as long as the window shows it.
    pub fn open_code(&mut self, root: PathBuf, cx: &mut Context<Self>) {
        if root.as_os_str().is_empty() || self.code.root == root { return; }
        let project = Project::start(root.clone());
        let old = std::mem::take(&mut self.code);
        self.code = Code { base: format!("{}/", crate::core::norm(&root.to_string_lossy()).trim_end_matches('/')), root, project: Some(Live(project)), loading: true, list: old.list.clone(), events: old.events, focus: old.focus, chosen: old.chosen, flat: old.flat, follow: old.follow, ..Default::default() };
        cx.notify();
    }
    /// Take over a newer index, if there is one.
    pub fn follow_index(&mut self, cx: &mut Context<Self>) {
        let Some(p) = &self.code.project else { return };
        let (new, fresh) = p.0.peek();
        if self.code.loading == fresh { self.code.loading = !fresh; cx.notify(); }
        if !fresh { cx.notify(); }
        let Some(new) = new else { return };
        if self.code.index.as_ref().is_some_and(|i| Arc::ptr_eq(i, &new)) || self.code.placing { return; }
        self.code.placing = true;
        cx.spawn(async move |this, cx| {
            let of = new.clone();
            let (at, order) = cx.background_spawn(async move {
                // Without a search, the files most others depend on come first.
                let mut order: Vec<u32> = (0..of.graph.files.len() as u32).collect();
                order.sort_by_key(|i| (std::cmp::Reverse(of.finder.used_by[*i as usize].len()), *i));
                (of.graph.layout(), order)
            }).await;
            this.update(cx, |d, cx| {
                d.code.placing = false;
                if new.graph.root != d.code.root { return; }
                // Positions in the lists change with the files, so what is selected is found again by name.
                let kept = d.code.path_at_cursor();
                let now = |p: &Option<String>| p.as_ref().and_then(|p| new.graph.index(p));
                let (cursor, hover) = (now(&kept), None);
                d.code.past.clear(); d.code.ahead.clear();
                (d.code.index, d.code.at, d.code.folders, d.code.order, d.code.hover) = (Some(new), Arc::new(at.0), Arc::new(at.1), Arc::new(order), hover);
                d.code.retrace();
                d.refresh_code(cx);
                if let Some(r) = cursor.and_then(|i| d.code.rows.iter().position(|r| *r == i)) { d.code.cursor = r; }
            }).ok();
        }).detach();
    }
    pub fn refresh_code(&mut self, cx: &mut Context<Self>) { let q = self.query(); self.code.filter(&q); cx.notify(); }

    fn pick_file(&mut self, i: usize, cx: &mut Context<Self>) {
        if let Some(old) = self.code.selected().filter(|o| *o != i) { self.code.past.push(old); self.code.ahead.clear(); }
        self.show_file(i, cx);
    }
    fn show_file(&mut self, i: usize, cx: &mut Context<Self>) {
        if let Some(r) = self.code.rows.iter().position(|r| *r == i) { self.code.cursor = r; self.code.list.scroll_to_item(r, ScrollStrategy::Center); }
        cx.notify();
    }
    /// Back or forward through the files looked at.
    pub fn travel(&mut self, back: bool, cx: &mut Context<Self>) {
        let c = &mut self.code;
        let here = c.selected();
        let (from, to) = if back { (&mut c.past, &mut c.ahead) } else { (&mut c.ahead, &mut c.past) };
        let Some(i) = from.pop() else { return };
        to.extend(here);
        c.fly(i, 2.2);
        self.show_file(i, cx);
    }

    /// The map itself. `calm` leaves out the parts for exploring, for the Session view.
    pub fn space(&self, calm: bool, cx: &mut Context<Self>) -> AnyElement {
        let c = &self.code;
        let store = c.bounds.clone();
        let sel = if calm { None } else { c.selected() };
        let here = c.hover.or(sel);
        let near: HashSet<usize> = here.iter().flat_map(|i| c.graph().files[*i].uses.iter().chain(&c.used_by()[*i]).map(|u| *u as usize)).collect();
        let shown: Option<HashSet<usize>> = c.narrowed.then(|| c.rows.iter().copied().collect());
        // What would feel a change of the selected file, by distance.
        let hurt: HashMap<usize, usize> = if c.impact && !calm { sel.and_then(|i| Some(c.index.as_ref()?.finder.impact(i, 3).into_iter().collect())).unwrap_or_default() } else { HashMap::new() };
        let marks: HashMap<usize, (u32, Option<Trace>)> = {
            let mut m: HashMap<usize, (u32, Option<Trace>)> = c.traces.iter().map(|(i, t)| (*i, (if *t == Trace::Suggested { SOFT } else { AMBER }, Some(*t)))).collect();
            if !c.focus.is_empty() { for (i, f) in c.graph().files.iter().enumerate() { if c.focused(&f.path) { m.entry(i).or_insert((ORANGE, None)).0 = ORANGE; } } }
            m
        };
        let (index, at, folders, order, route, flat, cam) = (c.index.clone(), c.at.clone(), c.folders.clone(), c.order.clone(), c.route.clone(), c.flat, c.view());
        let region = c.drag.filter(|d| d.kind == Kind::Region && d.moved).map(|d| Bounds::from_corners(point(d.from.x.min(d.last.x), d.from.y.min(d.last.y)), point(d.from.x.max(d.last.x), d.from.y.max(d.last.y))));
        let start = |kind: Kind| cx.listener(move |d: &mut Deck, e: &MouseDownEvent, _, cx| {
            let kind = if kind == Kind::Turn && e.modifiers.shift { Kind::Region } else if kind == Kind::Turn && d.code.flat { Kind::Move } else { kind };
            d.code.drag = Some(Drag { from: e.position, last: e.position, moved: false, kind }); cx.notify()
        });
        div().id("space").role(Role::Region).aria_label("Codebase map. The file list holds the same files.").relative().flex_1().min_w_0().min_h_0().overflow_hidden().cursor_grab()
            .on_mouse_down(MouseButton::Left, start(Kind::Turn)).on_mouse_down(MouseButton::Right, start(Kind::Move)).on_mouse_down(MouseButton::Middle, start(Kind::Move))
            .on_mouse_move(cx.listener(|d, e: &MouseMoveEvent, _, cx| match d.code.drag {
                Some(mut g) if e.pressed_button.is_some() => {
                    if !g.moved && dist(g.from, e.position) < 4. { return; }
                    let v = e.position - g.last;
                    let c = &mut d.code;
                    if g.kind != Kind::Region { c.by_hand(); }
                    match g.kind {
                        Kind::Turn => { c.cam.yaw += f32::from(v.x) * 0.008; c.cam.pitch = (c.cam.pitch + f32::from(v.y) * 0.008).clamp(-1.5, 1.5); }
                        Kind::Move => { c.cam.pan.0 += f32::from(v.x); c.cam.pan.1 += f32::from(v.y); }
                        Kind::Region => {}
                    }
                    (g.last, g.moved) = (e.position, true);
                    c.drag = Some(g);
                    cx.notify();
                }
                _ => { d.code.drag = None; let h = d.code.hit(e.position); if h != d.code.hover { d.code.hover = h; cx.notify(); } }
            }))
            .on_mouse_up(MouseButton::Left, cx.listener(|d, e: &MouseUpEvent, _, cx| {
                match d.code.drag.take() {
                    Some(g) if g.moved && g.kind == Kind::Region => {
                        let (b, cam) = (Bounds::from_corners(point(g.from.x.min(g.last.x), g.from.y.min(g.last.y)), point(g.from.x.max(g.last.x), g.from.y.max(g.last.y))), d.code.view());
                        let v: Vec<usize> = (0..d.code.at.len()).filter(|i| b.contains(&cam.project(d.code.place(*i), d.code.bounds.get()).0)).collect();
                        // A focus is a hint to start from. Hundreds of files would say nothing.
                        if v.len() > 60 { d.say(format!("That region has {} files. Zoom in and draw around 60 or fewer.", v.len()), true, cx); } else { d.code.add(v); }
                    }
                    Some(g) if !g.moved => if let Some(i) = d.code.hit(e.position) {
                        if e.click_count > 1 || e.modifiers.control { let p = d.code.graph().files[i].path.clone(); d.code.toggle(p); }
                        d.pick_file(i, cx);
                    },
                    _ => {}
                }
                cx.notify();
            }))
            .on_mouse_up(MouseButton::Right, cx.listener(|d, _: &MouseUpEvent, _, _| d.code.drag = None)).on_mouse_up(MouseButton::Middle, cx.listener(|d, _: &MouseUpEvent, _, _| d.code.drag = None))
            .on_scroll(cx.listener(|d, e: &ScrollEvent, _, cx| { let y = f32::from(e.delta.pixel_delta(px(40.)).y); let b = d.code.bounds.get(); d.code.by_hand(); d.code.cam.zoom_at(e.position, b, (y * 0.0025).exp()); cx.notify() }))
            .child(canvas(move |b, _, _| store.set(b), move |b, _, window, cx| {
                let Some(index) = index else { return };
                let (graph, used_by) = (&index.graph, &index.finder.used_by);
                let q: Vec<(Point<Pixels>, f32)> = at.iter().map(|p| cam.project(if flat { [p[0], p[1], 0.] } else { *p }, b)).collect();
                let live = |i: usize| shown.as_ref().is_none_or(|s| s.contains(&i)) && (hurt.is_empty() || hurt.contains_key(&i) || sel == Some(i));
                let wide = b.dilate(px(20.));
                // The files on screen that matter most, and always the ones Claude or the user has marked.
                let mut dots: Vec<usize> = order.iter().map(|i| *i as usize).filter(|i| wide.contains(&q[*i].0)).take(MAX_DOTS).collect();
                if order.len() > MAX_DOTS { let have: HashSet<usize> = dots.iter().copied().collect(); dots.extend(marks.keys().copied().chain(here).filter(|i| *i < q.len() && !have.contains(i))); }
                let drawn: HashSet<usize> = if order.len() > MAX_DOTS { dots.iter().copied().collect() } else { HashSet::new() };
                let there = |i: usize| drawn.is_empty() || drawn.contains(&i);
                // Lines in three depth bands, each one path: far less work than a path a line.
                let every = (dots.iter().map(|i| graph.files[*i].uses.len()).sum::<usize>() / MAX_LINES).max(1);
                let mut bands = [PathBuilder::stroke(px(0.7)), PathBuilder::stroke(px(0.8)), PathBuilder::stroke(px(1.))];
                let mut strong = PathBuilder::stroke(px(1.3));
                let (mut n, mut used, mut any) = (0, [false; 3], false);
                for i in &dots {
                    let i = *i;
                    for u in &graph.files[i].uses {
                        let u = *u as usize;
                        n += 1;
                        if here == Some(i) || here == Some(u) || hurt.contains_key(&i) && (hurt.contains_key(&u) || sel == Some(u)) { strong.move_to(q[i].0); strong.line_to(q[u].0); any = true; continue; }
                        if n % every != 0 || !live(i) || !live(u) || !there(u) { continue; }
                        let k = (((q[i].1 + q[u].1) * 1.5) as usize).min(2);
                        bands[k].move_to(q[i].0);
                        bands[k].line_to(q[u].0);
                        used[k] = true;
                    }
                }
                for ((p, yes), a) in bands.into_iter().zip(used).zip([0x1c, 0x2e, 0x48]) { if yes && let Ok(p) = p.build() { window.paint_path(p, rgba((0x6d6458 << 8) | a)); } }
                if any && let Ok(p) = strong.build() { window.paint_path(p, rgba((if hurt.is_empty() { IVORY } else { RED } << 8) | 0x88)); }
                dots.sort_by(|a, b| q[*a].1.total_cmp(&q[*b].1));
                for i in &dots {
                    let i = *i;
                    let (p, z) = q[i];
                    let mark = marks.get(&i);
                    let col = if hurt.contains_key(&i) { RED } else { match mark { Some(m) => m.0, None if near.contains(&i) || here == Some(i) => IVORY, None => FILE } };
                    let k = if !live(i) { 0.12 } else if mark.is_some() { 1. } else { 0.3 + 0.6 * z };
                    let k = match hurt.get(&i) { Some(d) => 1.15 - 0.25 * *d as f32, None => k };
                    let r = (1.5 + (used_by[i].len() as f32).sqrt() * 0.72).min(8.) * (0.7 + 0.6 * z) * cam.zoom.sqrt().min(2.4);
                    // Large projects: smaller, quieter dots, so folders look like clouds and not like balls. Coming closer brings them back.
                    let thin = ((700. / graph.files.len().max(1) as f32).sqrt() * cam.zoom).clamp(0.3, 1.);
                    let (r, k) = if mark.is_some() || hurt.contains_key(&i) || sel == Some(i) { (r.max(3.4), k) } else { ((r * thin).max(0.7), k * (0.55 + 0.45 * thin)) };
                    if sel == Some(i) { window.paint_quad(dot(p, r + 4.5, IVORY)); window.paint_quad(dot(p, r + 3., SHEET)); }
                    match mark.and_then(|m| m.1) {
                        // Suggested only: an open ring, because Claude has not looked yet.
                        Some(Trace::Suggested) if mark.is_some_and(|m| m.0 != ORANGE) => { window.paint_quad(dot(p, r + 0.6, shade(SOFT, 0.9))); window.paint_quad(dot(p, (r - 0.9).max(1.), SHEET)); }
                        Some(Trace::Changed) => { window.paint_quad(dot(p, r + 4., shade(AMBER, 0.55))); window.paint_quad(dot(p, r + 2.6, SHEET)); window.paint_quad(dot(p, r, col)); }
                        _ => window.paint_quad(dot(p, r, shade(col, k))),
                    }
                }
                // Claude's route: from file to file in the order it used them, older steps fainter.
                let steps = route.len();
                for (n, w) in route.windows(2).enumerate() {
                    let (a, z) = (q[w[0].0].0, q[w[1].0].0);
                    let v = z - a;
                    let mid = a + point(v.x * 0.5 - v.y * 0.16, v.y * 0.5 + v.x * 0.16);
                    let age = (n + 2) as f32 / steps as f32;
                    let mut p = PathBuilder::stroke(px(1. + 0.9 * age));
                    p.move_to(a);
                    p.curve_to(z, mid);
                    if let Ok(p) = p.build() { window.paint_path(p, rgba((AMBER << 8) | (30. + 190. * age * age) as u32)); }
                }
                let mut taken: Vec<Bounds<Pixels>> = vec![];
                let mut label = |s: String, at: Point<Pixels>, big: f32, family: &'static str, color: u32, window: &mut Window, cx: &mut App| {
                    let wide = px(s.chars().count() as f32 * big * 0.58);
                    let area = Bounds::new(at, size(wide, px(big + 5.)));
                    if !b.contains(&area.origin) || !b.contains(&area.bottom_right()) || taken.iter().any(|t| t.intersects(&area)) { return; }
                    // A veil under the name, so dots and lines do not run through the letters.
                    window.paint_quad(gpui::fill(Bounds::new(at - point(px(3.), px(0.)), size(px(s.chars().count() as f32 * big * 0.49 + 6.), px(big + 6.))), rgba((SHEET << 8) | 0xb0)).corner_radii(px(4.)));
                    taken.push(write(s, at, big, family, color, window, cx));
                };
                // Names, the most useful first: the file under the pointer, Claude's last steps, then folders, then files once there is room.
                if let Some(i) = here { label(name(&graph.files[i].path), q[i].0 + point(px(12.), px(-8.)), 13., *SANS, IVORY, window, cx); }
                let mut said = HashSet::new();
                for (n, (i, _)) in route.iter().rev().enumerate().take(12) { if said.len() < 6 && said.insert(*i) { label(name(&graph.files[*i].path), q[*i].0 + point(px(11.), px(-8.)), if n == 0 { 13. } else { 12. }, *SANS, if n == 0 { IVORY } else { shade(AMBER, 0.85) }, window, cx); } }
                let mut names: Vec<_> = folders.iter().map(|(n, c, r)| { let (p, z) = cam.project(if flat { [c[0], c[1], 0.] } else { *c }, b); let s = f32::from(b.size.width.min(b.size.height)) * SPREAD * cam.zoom * 2.6 / (2.6 - (z * 2. - 1.)); (z, p, s * r, n) }).collect();
                names.sort_by(|a, b| b.2.total_cmp(&a.2));
                for (z, p, r, n) in names.into_iter().take(40) {
                    let parts: Vec<&str> = n.split('/').filter(|s| !s.is_empty()).collect();
                    let short = match parts.as_slice() { [] => continue, [.., a, "src" | "lib"] => (*a).to_string(), [.., a, "src" | "lib", b] => format!("{a}/{b}"), [.., a, b] => format!("{a}/{b}"), [a] => (*a).to_string() };
                    let w = short.chars().count() as f32 * 3.4;
                    label(short, point(p.x - px(w), p.y + px(r + 5.)), 12., *SANS, shade(SOFT, if shown.is_some() { 0.4 } else { 0.4 + 0.5 * z }), window, cx);
                }
                if cam.zoom > 2.2 { for i in dots.iter().rev().take(400) { if live(*i) { label(name(&graph.files[*i].path), q[*i].0 + point(px(9.), px(-7.)), 11., *SANS, shade(SOFT, 0.35 + 0.4 * q[*i].1), window, cx); } } }
                if let Some(r) = region { window.paint_quad(gpui::fill(r, rgba((ORANGE << 8) | 0x1c)).corner_radii(px(4.))); window.paint_quad(gpui::outline(r, rgba((ORANGE << 8) | 0xaa), gpui::BorderStyle::Solid).corner_radii(px(4.))); }
            }).size_full())
            .when(c.graph().files.is_empty(), |e| e.child(div().absolute().inset_0().flex().flex_col().items_center().justify_center().gap(px(6.)).map(|e| {
                let (done, total) = c.progress();
                if c.loading { e.child("Reading the project").child(div().text_size(px(13.)).text_color(rgb(MUTED)).child(if total > 0 { format!("{done} of {total} files") } else { "Listing files".into() })) }
                else { e.child("No files in this folder").child(div().text_size(px(13.)).text_color(rgb(MUTED)).child("The map follows the project Claude works in. To see another one, choose its folder.")) }
            })))
            .into_any_element()
    }

    /// Small controls that lie on the map.
    pub fn map_tools(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let c = &self.code;
        div().flex().items_center().gap(px(6.)).occlude()
            .child(self.chip("follow".into(), "Follow Claude".into(), c.follow).aria_label("Follow the file Claude uses").on_click(cx.listener(|d, _, _, cx| { d.code.follow = !d.code.follow; if d.code.follow && let Some((i, _)) = d.code.route.last().copied() { d.code.fly(i, 2.4); } cx.notify() })))
            .child(self.chip("flat".into(), "Flat".into(), c.flat).aria_label("Show the map flat").on_click(cx.listener(|d, _, _, cx| { d.code.flat = !d.code.flat; d.code.goal = None; d.code.cam = Camera::default(); cx.notify() })))
            .child(self.chip("fit".into(), "Fit".into(), false).role(Role::Button).aria_label("Show the whole project").on_click(cx.listener(|d, _, _, cx| { d.code.follow = false; d.code.fit(); cx.notify() })))
    }

    fn file_row(&self, ix: usize, cx: &mut Context<Self>) -> AnyElement {
        let i = self.code.rows[ix];
        let f = &self.code.graph().files[i];
        let (on, here) = (self.code.focused(&f.path), ix == self.code.cursor);
        let (dir, name) = f.path.rsplit_once('/').unwrap_or(("", &f.path));
        let path = f.path.clone();
        let trace = self.code.traces.get(&i).copied();
        let what = match trace { Some(Trace::Changed) => "Changed", Some(Trace::Read) => "Read", Some(Trace::Suggested) => "Suggested", None => "" };
        div().id(("file", ix)).role(Role::ListBoxOption).aria_label(format!("{}, used by {} files. {what}", f.path, self.code.used_by()[i].len())).aria_selected(on).when(here, |e| e.aria_active_descendant()).h(px(44.)).w_full().px(px(8.))
            .child(div().flex().items_center().gap(px(10.)).size_full().px(px(10.)).rounded(px(8.)).cursor_pointer().when(here, |e| e.bg(rgb(RAISED))).when(!here, |e| e.hover(|s| s.bg(rgba(0xffffff06))))
                .child(div().flex_none().size(px(7.)).rounded_full().map(|e| match trace { _ if on => e.bg(rgb(ORANGE)), Some(Trace::Read | Trace::Changed) => e.bg(rgb(AMBER)), Some(_) => e.border_1().border_color(rgb(SOFT)), None => e.bg(rgb(0x4a443c)) }))
                .child(div().flex_1().min_w_0().flex().flex_col().child(div().truncate().text_size(px(13.)).text_color(rgb(IVORY)).child(name.to_string())).child(div().truncate().text_size(px(11.5)).text_color(rgb(MUTED)).child(if dir.is_empty() { "project folder".into() } else { dir.to_string() })))
                .child(div().flex_none().text_size(px(11.5)).text_color(rgb(if trace.is_some_and(|t| t != Trace::Suggested) { AMBER } else { MUTED })).child(if what.is_empty() { self.code.used_by()[i].len().to_string() } else { what.to_string() })))
            .on_click(cx.listener(move |d, e: &gpui::ClickEvent, _, cx| { let i = d.code.rows[ix]; if d.code.cursor != ix { d.pick_file(i, cx); d.code.by_hand(); d.code.fly(i, 2.2); }
                if e.click_count() > 1 { d.code.toggle(path.clone()); } cx.notify() })).into_any_element()
    }

    fn file_info(&self, i: usize, cx: &mut Context<Self>) -> AnyElement {
        let c = &self.code;
        let f = &c.graph().files[i];
        let on = c.focused(&f.path);
        let (path, dir) = (f.path.clone(), f.path.rsplit_once('/').map(|x| x.0.to_string()));
        let links = |title: &'static str, v: &[u32], cx: &mut Context<Self>| {
            let more = v.len().saturating_sub(4);
            div().flex().flex_col().gap(px(1.)).when(!v.is_empty(), |e| e.child(div().text_size(px(12.)).text_color(rgb(MUTED)).child(format!("{title} {}", v.len()))).children(v.iter().take(4).map(|u| {
                let u = *u as usize;
                let p = c.graph().files[u].path.clone();
                div().id((title, u)).role(Role::Link).aria_label(p.clone()).tab_stop(true).focusable().cursor_pointer().truncate().text_size(px(12.5)).text_color(rgb(SOFT)).focus_visible(|s| s.text_color(rgb(AMBER))).hover(|s| s.text_color(rgb(IVORY))).child(p.rsplit('/').take(2).collect::<Vec<_>>().into_iter().rev().collect::<Vec<_>>().join("/"))
                    .on_click(cx.listener(move |d, _, _, cx| { d.pick_file(u, cx); d.code.by_hand(); d.code.fly(u, 2.2) }))
            })).when(more > 0, |e| e.child(div().text_size(px(12.)).text_color(rgb(MUTED)).child(format!("and {more} more")))))
        };
        let impact = c.impact.then(|| c.index.as_ref().map(|x| { let v = x.finder.impact(i, 3); let t = x.finder.tests(&x.graph, i).len(); (v.iter().filter(|x| x.1 == 1).count(), v.len(), t) })).flatten();
        let mut at = String::new();
        let crumbs: Vec<(String, String)> = f.path.split('/').rev().skip(1).collect::<Vec<_>>().into_iter().rev().map(|s| { at = format!("{at}{s}/"); (s.to_string(), at.clone()) }).collect();
        let act = |id: &'static str, label: &'static str| quiet(button(id, label)).h(px(28.)).px(px(10.)).text_size(px(12.)).child(label);
        div().id("file-info").flex_none().max_h(px(300.)).overflow_y_scroll().mx(px(8.)).mb(px(8.)).p(px(14.)).flex().flex_col().gap(px(12.)).bg(rgb(0x231f1b)).rounded(px(10.))
            .child(div().flex().flex_col().gap(px(2.))
                .child(div().flex().items_center().gap(px(6.)).child(div().flex_1().min_w_0().truncate().font_family(*DISPLAY).font_weight(FontWeight::SEMIBOLD).text_size(px(18.)).child(name(&f.path)))
                    .children([("back", "\u{e72b}", "Back", c.past.is_empty(), true), ("ahead", "\u{e72a}", "Forward", c.ahead.is_empty(), false)].map(|(id, code, label, none, back)| div().id(id).role(Role::Button).aria_label(label).tab_stop(true).focusable().flex_none().size(px(26.)).flex().items_center().justify_center().rounded(px(6.)).border_1().border_color(rgba(0)).focus_visible(|s| s.border_color(rgb(AMBER)))
                        .text_color(rgb(if none { 0x4a443c } else { SOFT })).when(!none, |e| e.cursor_pointer().hover(|s| s.bg(rgb(RAISED)))).child(icon(code, 11.)).on_click(cx.listener(move |d, _, _, cx| d.travel(back, cx))))))
                .child(div().flex().flex_wrap().text_size(px(12.)).text_color(rgb(MUTED)).children(crumbs.clone().into_iter().enumerate().map(|(n, (s, to))| div().id(("crumb", n)).role(Role::Link).aria_label(format!("Only files in {to}")).cursor_pointer().hover(|s| s.text_color(rgb(IVORY))).child(format!("{s}/")).on_click(cx.listener(move |d, _, w, cx| d.type_text(&to, w, cx)))))))
            .child(div().flex().flex_col().gap(px(4.)).child(fact("Size", if f.lines > 0 { format!("{}, about {} tokens", f.size(), tokens(f.tokens as u64)) } else { f.size() }))
                .when(!f.symbols.is_empty(), |e| e.child(fact("Defines", f.symbols.iter().take(5).map(|s| s.name.as_str()).collect::<Vec<_>>().join(", ") + if f.symbols.len() > 5 { " and more" } else { "" })))
                .when(!f.broken.is_empty(), |e| e.child(fact("Not found", f.broken.iter().take(4).cloned().collect::<Vec<_>>().join(", ")))))
            .when_some(impact, |e, (direct, all, tests)| e.child(div().text_size(px(13.)).text_color(rgb(if all > 0 { RED } else { SOFT })).child(if all == 0 { "Nothing in the project imports this file.".to_string() } else { format!("A change reaches {all} files: {direct} import it directly. {}", match tests { 0 => "No test covers it by import or name.".into(), 1 => "1 test file covers it.".to_string(), n => format!("{n} test files cover it.") }) })))
            .child(links("Used by", &c.used_by()[i], cx)).child(links("Imports", &f.uses, cx))
            .child(div().flex().flex_wrap().gap(px(6.))
                .child(act("focus-file", if on { "Remove file from focus" } else { "Add file to focus" }).on_click(cx.listener(move |d, _, _, cx| { d.code.toggle(path.clone()); cx.notify() })))
                .when_some(dir, |e, dir| { let dir = format!("{dir}/"); let on = c.focus.contains(&c.full(&dir)); e.child(act("focus-folder", if on { "Remove folder" } else { "Add folder" }).on_click(cx.listener(move |d, _, _, cx| { d.code.toggle(dir.clone()); cx.notify() }))) })
                .when(!f.uses.is_empty() && f.uses.len() <= 60, |e| e.child(act("focus-uses", "Add its imports").on_click(cx.listener(move |d, _, _, cx| { let v: Vec<usize> = d.code.graph().files[i].uses.iter().map(|u| *u as usize).collect(); d.code.add(v); cx.notify() }))))
                .when((1..=60).contains(&c.used_by()[i].len()), |e| e.child(act("focus-by", "Add its importers").on_click(cx.listener(move |d, _, _, cx| { let v: Vec<usize> = d.code.used_by()[i].iter().map(|u| *u as usize).collect(); d.code.add(v); cx.notify() }))))
                .when(c.scope && !crumbs.is_empty(), |e| { let dir = crumbs.last().map(|x| x.1.trim_end_matches('/').to_string()).unwrap_or_default(); e.child(act("leave-out", "Leave folder out").on_click(cx.listener(move |d, _, _, cx| { let dir = dir.clone(); d.index_as(move |r| if !r.exclude.contains(&dir) { r.exclude.push(dir) }, cx) }))) })
                .child(self.chip("impact".into(), "Impact".into(), c.impact).h(px(28.)).aria_label("Show what a change of this file reaches").on_click(cx.listener(|d, _, _, cx| { d.code.impact = !d.code.impact; cx.notify() }))))
            .into_any_element()
    }

    pub fn codebase(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let c = &self.code;
        let g = c.graph();
        let links: usize = g.files.iter().map(|f| f.uses.len()).sum();
        let folder = c.root.file_name().unwrap_or_default().to_string_lossy().into_owned();
        let left = [(g.counts.left_out, "left out"), (g.counts.restricted, "restricted"), (g.counts.unreadable, "unreadable")].into_iter().filter(|x| x.0 > 0).map(|(n, w)| format!("{n} {w}")).collect::<Vec<_>>().join(", ");
        let used = c.traced();
        div().flex().flex_1().min_h_0()
            .child(div().relative().flex().flex_1().min_w_0().child(self.space(false, cx))
                .child(div().absolute().top(px(16.)).left(px(20.)).child(self.map_tools(cx)))
                .child(div().absolute().left(px(20.)).bottom(px(14.)).flex().items_center().gap(px(16.)).text_size(px(12.)).text_color(rgb(MUTED))
                    .children([(ORANGE, "Your focus", true), (AMBER, "Used by Claude", true), (SOFT, "Suggested to Claude", false)].map(|(c, n, full)| div().flex_none().flex().items_center().gap(px(6.)).child(div().size(px(7.)).rounded_full().map(|e| if full { e.bg(rgb(c)) } else { e.border_1().border_color(rgb(c)) })).child(n)))))
            .child(div().w(px(320.)).flex_none().flex().flex_col().font_family(*SANS)
                .child(div().px(px(18.)).pt(px(16.)).pb(px(4.)).flex().items_center().gap(px(8.))
                    .child(div().flex_1().min_w_0().child(div().truncate().font_family(*DISPLAY).text_size(px(18.)).font_weight(FontWeight::SEMIBOLD).child(folder)))
                    .child(self.chip("scope".into(), "Index".into(), self.code.scope).aria_label("Choose what the index holds").on_click(cx.listener(|d, _, _, cx| { d.code.scope = !d.code.scope; cx.notify() })))
                    .child(self.chip("folder".into(), "Folder".to_string(), c.chosen.is_some()).on_click(cx.listener(|_, _, _, cx| {
                        let pick = cx.prompt_for_paths(gpui::PathPromptOptions { files: false, directories: true, multiple: false, prompt: Some("Show this project".into()) });
                        cx.spawn(async move |this, cx| { if let Ok(Ok(Some(v))) = pick.await && let Some(p) = v.into_iter().next() { this.update(cx, |d, cx| { d.code.chosen = Some(p.clone()); d.open_code(p, cx) }).ok(); } }).detach();
                    })))
                    .child(self.chip("touched".into(), format!("Used {used}"), c.only_touched).on_click(cx.listener(|d, _, _, cx| { d.code.only_touched = !d.code.only_touched; d.code.cursor = 0; d.refresh_code(cx) }))))
                .child(div().flex_none().px(px(18.)).pb(px(8.)).truncate().text_size(px(12.)).text_color(rgb(MUTED)).child(format!("{} files, {links} imports{}", g.files.len(), if left.is_empty() { left } else { format!(", {left}") })))
                .when(c.scope, |e| e.child(self.scope_card(cx)))
                .child(div().id("files").role(Role::ListBox).aria_label("Files").flex_1().min_h_0().py(px(4.)).map(|e| if c.rows.is_empty() && c.narrowed { e.child(div().px(px(18.)).text_size(px(13.)).text_color(rgb(MUTED)).child(if c.only_touched { "Claude has not used a file of this project in this session." } else { "No file matches. Try another word of the task." })) }
                    else { e.child(uniform_list("file-rows", c.rows.len(), cx.processor(|d: &mut Self, r: std::ops::Range<usize>, _, cx| r.map(|i| d.file_row(i, cx)).collect::<Vec<_>>())).track_scroll(&c.list).size_full()) }))
                .children(c.selected().map(|i| self.file_info(i, cx))))
    }
    fn index_as(&mut self, change: impl FnOnce(&mut crate::graph::Rules), cx: &mut Context<Self>) {
        let mut r = self.code.graph().rules.clone();
        change(&mut r);
        match crate::serve::set_rules(self.code.root(), r) {
            Ok(()) => { if let Some(p) = &self.code.project { p.0.relist(); } self.code.loading = true; self.say("Reading the project again with this choice.", false, cx) }
            Err(e) => self.say(format!("Could not save the choice: {e}"), true, cx),
        }
        cx.notify();
    }
    /// What the index of this project holds, for the map and for Claude.
    fn scope_card(&self, cx: &mut Context<Self>) -> impl IntoElement {
        use crate::graph::Reach::*;
        let r = &self.code.graph().rules;
        div().flex_none().mx(px(18.)).mb(px(8.)).flex().flex_col().gap(px(8.))
            .child(div().id("reach").role(Role::RadioGroup).aria_label("What the index holds").flex().flex_wrap().gap(px(5.)).children([(Source, "Source only"), (Project, "Project"), (Generated, "And generated"), (Dependencies, "And dependencies"), (Everything, "Everything")].map(|(v, n)| self.chip(format!("reach-{n}").into(), n.into(), r.reach == v).role(Role::RadioButton).aria_label(n).on_click(cx.listener(move |d, _, _, cx| d.index_as(|r| r.reach = v, cx))))))
            .child(div().text_size(px(12.)).line_height(px(17.)).text_color(rgb(MUTED)).child(match r.reach { Source => "Code only: no assets, no documents.", Project => "All files of the project. Generated files and dependencies stay out.", Generated => "Build output too. The index gets larger.", Dependencies => "Installed packages too. This can take minutes.", Everything => "Every file there is. This can take minutes. Secrets are listed by name only." }))
            .when(!r.exclude.is_empty(), |e| e.child(div().flex().flex_wrap().gap(px(5.)).children(r.exclude.iter().map(|x| { let n = x.clone(); self.chip(format!("out-{x}").into(), format!("{x} left out"), false).role(Role::Button).aria_label(format!("Index {x} again")).on_click(cx.listener(move |d, _, _, cx| { let n = n.clone(); d.index_as(move |r| r.exclude.retain(|e| *e != n), cx) })) }))))
    }
    /// Go to a file by its path in the project.
    pub fn find_file(&mut self, p: &str, cx: &mut Context<Self>) { if let Some(i) = self.code.graph().index(p) { self.pick_file(i, cx); self.code.by_hand(); self.code.fly(i, 2.4); } }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn zooming_holds_the_place_under_the_pointer() {
        let b = Bounds::new(point(px(10.), px(20.)), size(px(800.), px(600.)));
        let (mut c, p) = (Camera::default(), [0.3, -0.2, 0.5]);
        let at = c.project(p, b).0;
        c.zoom_at(at, b, 3.);
        assert!(dist(c.project(p, b).0, at) < 0.01 && c.zoom == 3.);
        assert!(dist(c.on(p, 2., b).project(p, b).0, b.center()) < 0.01);
    }
}
