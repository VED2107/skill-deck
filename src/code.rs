//! The Codebase view: the current project as a 3D map of files and imports. Drag turns it, the wheel zooms, a click picks a file.
use crate::graph::{self, Graph};
use crate::ui::{AMBER, BASE, DISPLAY, Deck, IVORY, LINE, MONO, MUTED, ORANGE, PANEL, RAISED, SANS, SOFT, button, dist, dot, fact, mono, quiet, tokens};
use gpui::{
    AnyElement, Bounds, Context, FontWeight, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, PathBuilder, Pixels, Point, Role, ScrollStrategy, ScrollEvent, TextRun, font, UniformListScrollHandle, canvas, div,
    point, prelude::*, px, rgb, rgba, uniform_list,
};
use std::{cell::Cell, collections::HashSet, path::PathBuf, rc::Rc, sync::Arc};

/// Lines beyond this add nothing the eye can follow, and cost time while turning.
const MAX_LINES: usize = 2600;

#[derive(Default)]
pub struct Code {
    root: PathBuf,
    graph: Arc<Graph>,
    used_by: Arc<Vec<Vec<u32>>>,
    at: Arc<Vec<[f32; 3]>>,
    folders: Arc<Vec<(String, [f32; 3], f32)>>,
    pub loading: bool,
    yaw: f32,
    pitch: f32,
    zoom: f32,
    hover: Option<usize>,
    pub cursor: usize,
    pub rows: Vec<usize>,
    /// The search or the "read by Claude" filter is narrowing the list.
    narrowed: bool,
    pub only_touched: bool,
    /// Full paths Claude is told to start from: the map may show another project than the session's folder.
    pub focus: Vec<String>,
    /// Full paths, in lower case, of the files Claude has read or changed in this session.
    pub touched: HashSet<String>,
    /// The folder the user chose instead of the one Claude works in.
    pub chosen: Option<PathBuf>,
    drag: Option<(Point<Pixels>, bool)>,
    bounds: Rc<Cell<Bounds<Pixels>>>,
    list: UniformListScrollHandle,
}

impl Code {
    fn selected(&self) -> Option<usize> { self.rows.get(self.cursor).copied() }

    /// Screen position, and depth from 0 (far) to 1 (near).
    fn project(&self, p: [f32; 3], b: Bounds<Pixels>) -> (Point<Pixels>, f32) {
        let ((sy, cy), (sx, cx)) = (self.yaw.sin_cos(), self.pitch.sin_cos());
        let (x, z) = (p[0] * cy + p[2] * sy, p[2] * cy - p[0] * sy);
        let (y, z) = (p[1] * cx - z * sx, z * cx + p[1] * sx);
        let k = 2.6 / (2.6 - z) * self.zoom * f32::from(b.size.width.min(b.size.height)) * 0.43;
        (b.center() + point(px(x * k), px(y * k)), ((z + 1.) / 2.).clamp(0., 1.))
    }

    fn hit(&self, p: Point<Pixels>) -> Option<usize> {
        let b = self.bounds.get();
        let near = |i: &usize| { let (q, z) = self.project(self.at[*i], b); (dist(q, p), z, *i) };
        let shown: HashSet<usize> = self.rows.iter().copied().collect();
        (0..self.at.len()).filter(|i| !self.narrowed || shown.contains(i)).map(|i| near(&i)).filter(|x| x.0 < 11.).max_by(|a, b| (a.1 - a.0 * 0.05).total_cmp(&(b.1 - b.0 * 0.05))).map(|x| x.2)
    }

    pub fn filter(&mut self, q: &str) {
        let q = q.trim();
        self.narrowed = !q.is_empty() || self.only_touched;
        self.rows = if q.is_empty() {
            // Without a search, the files most others depend on come first.
            let mut v: Vec<usize> = (0..self.graph.files.len()).collect();
            v.sort_by_key(|i| (std::cmp::Reverse(self.used_by[*i].len()), *i));
            v
        } else { self.graph.search(q).into_iter().map(|x| x.1).collect() };
        if self.only_touched { let mut v = std::mem::take(&mut self.rows); v.retain(|i| self.used(&self.graph.files[*i].path)); self.rows = v; }
        self.cursor = self.cursor.min(self.rows.len().saturating_sub(1));
    }
    pub fn step(&mut self, d: isize) {
        if self.rows.is_empty() { return; }
        self.cursor = self.cursor.saturating_add_signed(d).min(self.rows.len() - 1);
        self.list.scroll_to_item(self.cursor, ScrollStrategy::Nearest);
    }
    pub fn path_at_cursor(&self) -> Option<String> { self.selected().map(|i| self.graph.files[i].path.clone()) }
    fn full(&self, rel: &str) -> String { format!("{}/{rel}", self.root.to_string_lossy().replace('\\', "/").trim_end_matches('/')) }
    fn focused(&self, rel: &str) -> bool { self.focus.contains(&self.full(rel)) }
    fn used(&self, rel: &str) -> bool { !self.touched.is_empty() && self.touched.contains(&self.full(rel).to_lowercase()) }
    pub fn toggle(&mut self, rel: String) { let path = self.full(&rel); if let Some(i) = self.focus.iter().position(|f| *f == path) { self.focus.remove(i); } else { self.focus.push(path); } }
}

fn shade(c: u32, k: f32) -> u32 {
    let mix = |s: u32| { let (a, b) = ((BASE >> s & 255) as f32, (c >> s & 255) as f32); ((a + (b - a) * k) as u32) << s };
    mix(16) | mix(8) | mix(0)
}

impl Deck {
    /// Read the project of the current session if it is not the one shown.
    pub fn open_code(&mut self, root: PathBuf, cx: &mut Context<Self>) {
        if root.as_os_str().is_empty() || self.code.loading { return; }
        if self.code.root != root { self.code = Code { root: root.clone(), zoom: 1., yaw: 0.6, pitch: -0.35, list: self.code.list.clone(), touched: std::mem::take(&mut self.code.touched), focus: std::mem::take(&mut self.code.focus), chosen: self.code.chosen.take(), ..Default::default() }; }
        self.code.loading = true;
        cx.spawn(async move |this, cx| {
            let r = root.clone();
            let (g, by, at) = cx.background_spawn(async move { let g = graph::open(&r); let (by, at) = (g.used_by(), g.layout()); (g, by, at) }).await;
            this.update(cx, |d, cx| {
                d.code.loading = false;
                if d.code.root != root { return; }
                (d.code.graph, d.code.used_by, d.code.at, d.code.folders) = (Arc::new(g), Arc::new(by), Arc::new(at.0), Arc::new(at.1));
                d.refresh_code(cx);
            }).ok();
        }).detach();
        cx.notify();
    }
    pub fn refresh_code(&mut self, cx: &mut Context<Self>) { let q = self.query(); self.code.filter(&q); cx.notify(); }

    fn pick_file(&mut self, i: usize, cx: &mut Context<Self>) {
        if let Some(r) = self.code.rows.iter().position(|r| *r == i) { self.code.cursor = r; self.code.list.scroll_to_item(r, ScrollStrategy::Center); }
        cx.notify();
    }

    fn space(&self, cx: &mut Context<Self>) -> AnyElement {
        let c = &self.code;
        let store = c.bounds.clone();
        let (here, sel) = (c.hover.or(c.selected()), c.selected());
        let near: HashSet<usize> = here.iter().flat_map(|i| c.graph.files[*i].uses.iter().chain(&c.used_by[*i]).map(|u| *u as usize)).collect();
        let shown: HashSet<usize> = if c.narrowed { c.rows.iter().copied().collect() } else { HashSet::new() };
        let narrowed = c.narrowed;
        let (graph, at, folders) = (c.graph.clone(), c.at.clone(), c.folders.clone());
        let cam = Code { yaw: c.yaw, pitch: c.pitch, zoom: c.zoom, ..Default::default() };
        let looks: Vec<(u32, f32)> = graph.files.iter().enumerate().map(|(i, f)| {
            let r = 1.6 + (c.used_by[i].len() as f32).sqrt() * 0.75;
            let col = if c.focused(&f.path) { ORANGE } else if c.used(&f.path) { AMBER } else if near.contains(&i) || here == Some(i) { IVORY } else { 0x8d8477 };
            (col, r.min(8.))
        }).collect();
        let label = here.map(|i| graph.files[i].path.clone());
        div().id("space").role(Role::Region).aria_label("Codebase map. The list beside it holds the same files.").relative().flex_1().min_w_0().min_h_0().overflow_hidden().cursor_grab()
            .on_mouse_down(MouseButton::Left, cx.listener(|d, e: &MouseDownEvent, _, cx| { d.code.drag = Some((e.position, false)); cx.notify() }))
            .on_mouse_move(cx.listener(|d, e: &MouseMoveEvent, _, cx| match d.code.drag {
                Some((from, moved)) if e.pressed_button == Some(MouseButton::Left) => {
                    if !moved && dist(from, e.position) < 4. { return; }
                    let v = e.position - from;
                    d.code.yaw += f32::from(v.x) * 0.008;
                    d.code.pitch = (d.code.pitch + f32::from(v.y) * 0.008).clamp(-1.5, 1.5);
                    d.code.drag = Some((e.position, true));
                    cx.notify();
                }
                _ => { d.code.drag = None; let h = d.code.hit(e.position); if h != d.code.hover { d.code.hover = h; cx.notify(); } }
            }))
            .on_mouse_up(MouseButton::Left, cx.listener(|d, e: &MouseUpEvent, _, cx| {
                if let Some((_, false)) = d.code.drag.take() && let Some(i) = d.code.hit(e.position) { if e.click_count > 1 { let p = d.code.graph.files[i].path.clone(); d.code.toggle(p); } d.pick_file(i, cx); }
            }))
            .on_scroll(cx.listener(|d, e: &ScrollEvent, _, cx| { let y = f32::from(e.delta.pixel_delta(px(40.)).y); d.code.zoom = (d.code.zoom * (y * 0.0025).exp()).clamp(0.4, 9.); cx.notify() }))
            .child(canvas(move |b, _, _| store.set(b), move |b, _, window, cx| {
                let q: Vec<(Point<Pixels>, f32)> = at.iter().map(|p| cam.project(*p, b)).collect();
                let live = |i: usize| !narrowed || shown.contains(&i);
                // Lines in three depth bands, each one path: far less work than a path a line.
                let every = (graph.files.iter().map(|f| f.uses.len()).sum::<usize>() / MAX_LINES).max(1);
                let mut bands = [PathBuilder::stroke(px(0.7)), PathBuilder::stroke(px(0.8)), PathBuilder::stroke(px(1.))];
                let mut strong = PathBuilder::stroke(px(1.3));
                let (mut n, mut used, mut any) = (0, [false; 3], false);
                for (i, f) in graph.files.iter().enumerate() {
                    for u in &f.uses {
                        let u = *u as usize;
                        n += 1;
                        if here == Some(i) || here == Some(u) { strong.move_to(q[i].0); strong.line_to(q[u].0); any = true; continue; }
                        if n % every != 0 || !live(i) || !live(u) { continue; }
                        let k = (((q[i].1 + q[u].1) * 1.5) as usize).min(2);
                        bands[k].move_to(q[i].0);
                        bands[k].line_to(q[u].0);
                        used[k] = true;
                    }
                }
                for ((p, yes), a) in bands.into_iter().zip(used).zip([0x22, 0x38, 0x55]) { if yes && let Ok(p) = p.build() { window.paint_path(p, rgba((0x6d6458 << 8) | a)); } }
                if any && let Ok(p) = strong.build() { window.paint_path(p, rgba((IVORY << 8) | 0x99)); }
                let mut order: Vec<usize> = (0..q.len()).collect();
                order.sort_by(|a, b| q[*a].1.total_cmp(&q[*b].1));
                for i in order {
                    let (p, z) = q[i];
                    if !b.contains(&p) { continue; }
                    let (col, r) = looks[i];
                    let k = if live(i) { 0.38 + 0.62 * z } else { 0.14 };
                    let r = r * (0.7 + 0.6 * z) * cam.zoom.sqrt();
                    if sel == Some(i) { window.paint_quad(dot(p, r + 4.5, AMBER)); window.paint_quad(dot(p, r + 3., BASE)); }
                    window.paint_quad(dot(p, r, shade(col, k)));
                }
                // Folder names, largest first; one that would cover another waits until the map is turned.
                let mut names: Vec<_> = folders.iter().map(|(n, c, r)| { let (p, z) = cam.project(*c, b); let s = f32::from(b.size.width.min(b.size.height)) * 0.43 * cam.zoom * 2.6 / (2.6 - (z * 2. - 1.)); (z, p, s * r, n) }).collect();
                names.sort_by(|a, b| b.2.total_cmp(&a.2));
                let mut taken: Vec<Bounds<Pixels>> = vec![];
                for (z, p, r, n) in names {
                    let parts: Vec<&str> = n.split('/').filter(|s| !s.is_empty()).collect();
                    let short = match parts.as_slice() { [] => "project folder".to_string(), [.., a, "src" | "lib"] => (*a).to_string(), [.., a, "src" | "lib", b] => format!("{a}/{b}"), [.., a, b] => format!("{a}/{b}"), [a] => (*a).to_string() };
                    let run = TextRun { len: short.len(), font: font(*SANS), color: rgb(shade(SOFT, if narrowed { 0.45 } else { 0.5 + 0.5 * z })).into(), background_color: None, underline: None, strikethrough: None };
                    let line = window.text_system().shape_line(short.into(), px(12.), &[run], None);
                    let area = Bounds::new(point(p.x - line.width / 2., p.y + px(r + 6.)), gpui::size(line.width, px(16.)));
                    if !b.contains(&area.origin) || !b.contains(&(area.bottom_right() + point(px(0.), px(34.)))) || taken.iter().any(|t| t.intersects(&area)) { continue; }
                    let _ = line.paint(area.origin, px(16.), gpui::TextAlign::Left, None, window, cx);
                    taken.push(area);
                }
            }).size_full())
            .child(div().absolute().left(px(20.)).bottom(px(14.)).right(px(20.)).flex().items_center().gap(px(14.)).text_size(px(12.)).text_color(rgb(MUTED))
                .children([(ORANGE, "Your focus"), (AMBER, "Used by Claude"), (0x8d8477, "File")].map(|(c, n)| div().flex_none().flex().items_center().gap(px(6.)).child(div().size(px(7.)).rounded_full().bg(rgb(c))).child(n)))
                .child(div().flex_1()).when_some(label, |e, l| e.child(div().min_w_0().truncate().font_family(*MONO).text_color(rgb(SOFT)).child(l))))
            .when(c.graph.files.is_empty(), |e| e.child(div().absolute().inset_0().flex().flex_col().items_center().justify_center().gap(px(6.)).child(if c.loading { "Reading the project" } else { "No files in this folder" }).when(!c.loading, |e| e.child(div().text_size(px(13.)).text_color(rgb(MUTED)).child("The map follows the project Claude works in. To see another one, choose its folder.")))))
            .into_any_element()
    }

    fn file_row(&self, ix: usize, cx: &mut Context<Self>) -> AnyElement {
        let i = self.code.rows[ix];
        let f = &self.code.graph.files[i];
        let (on, here) = (self.code.focused(&f.path), ix == self.code.cursor);
        let (dir, name) = f.path.rsplit_once('/').unwrap_or(("", &f.path));
        let path = f.path.clone();
        div().id(("file", ix)).role(Role::ListBoxOption).aria_label(format!("{}, used by {} files", f.path, self.code.used_by[i].len())).aria_selected(on).when(here, |e| e.aria_active_descendant()).h(px(42.)).w_full().px(px(8.))
            .child(div().flex().items_center().gap(px(9.)).size_full().px(px(8.)).rounded(px(7.)).cursor_pointer().when(here, |e| e.bg(rgb(RAISED))).when(!here, |e| e.hover(|s| s.bg(rgba(0xffffff06))))
                .child(div().flex_none().size(px(7.)).rounded_full().map(|e| if on { e.bg(rgb(ORANGE)) } else if self.code.used(&f.path) { e.bg(rgb(AMBER)) } else { e.border_1().border_color(rgb(MUTED)) }))
                .child(div().flex_1().min_w_0().flex().flex_col().child(div().truncate().text_size(px(13.)).text_color(rgb(IVORY)).child(name.to_string())).child(div().truncate().text_size(px(11.)).text_color(rgb(MUTED)).child(if dir.is_empty() { "project folder".into() } else { dir.to_string() })))
                .child(mono(self.code.used_by[i].len().to_string()).flex_none()))
            .on_click(cx.listener(move |d, e: &gpui::ClickEvent, _, cx| { d.code.cursor = ix; if e.click_count() > 1 { d.code.toggle(path.clone()); } cx.notify() })).into_any_element()
    }

    pub fn codebase(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let c = &self.code;
        let links: usize = c.graph.files.iter().map(|f| f.uses.len()).sum();
        let folder = c.root.file_name().unwrap_or_default().to_string_lossy().into_owned();
        let size = if c.graph.total > c.graph.files.len() { format!("{} of {} files, {links} imports", c.graph.files.len(), c.graph.total) } else { format!("{} files, {links} imports", c.graph.files.len()) };
        let side = div().w(px(292.)).flex_none().flex().flex_col().border_l_1().border_color(rgb(LINE)).bg(rgb(PANEL)).font_family(*SANS);
        let info = c.selected().map(|i| {
            let f = &c.graph.files[i];
            let on = c.focused(&f.path);
            let (path, dir) = (f.path.clone(), f.path.rsplit_once('/').map(|x| x.0.to_string()));
            let links = |title: &'static str, v: &[u32], cx: &mut Context<Self>| {
                let more = v.len().saturating_sub(5);
                div().flex().flex_col().gap(px(1.)).when(!v.is_empty(), |e| e.child(div().text_size(px(12.)).text_color(rgb(MUTED)).child(format!("{title} {}", v.len()))).children(v.iter().take(5).map(|u| {
                    let u = *u as usize;
                    let p = c.graph.files[u].path.clone();
                    div().id((title, u)).role(Role::Link).aria_label(p.clone()).tab_stop(true).focusable().cursor_pointer().truncate().text_size(px(12.)).text_color(rgb(SOFT)).focus_visible(|s| s.text_color(rgb(AMBER))).hover(|s| s.text_color(rgb(IVORY))).child(p.rsplit('/').take(2).collect::<Vec<_>>().into_iter().rev().collect::<Vec<_>>().join("/"))
                        .on_click(cx.listener(move |d, _, _, cx| d.pick_file(u, cx)))
                })).when(more > 0, |e| e.child(div().text_size(px(12.)).text_color(rgb(MUTED)).child(format!("and {more} more")))))
            };
            div().id("file-info").flex_none().max_h(px(300.)).overflow_y_scroll().p(px(16.)).border_t_1().border_color(rgb(LINE)).flex().flex_col().gap(px(10.))
                .child(div().font_family(*DISPLAY).font_weight(FontWeight::SEMIBOLD).text_size(px(15.)).truncate().child(f.path.rsplit('/').next().unwrap_or("").to_string()))
                .child(div().flex().flex_col().gap(px(4.)).child(fact("Size", if f.lines > 0 { format!("{}, about {} tokens", f.size(), tokens(f.tokens as u64)) } else { f.size() }))
                    .when(!f.symbols.is_empty(), |e| e.child(fact("Defines", f.symbols.iter().take(5).map(|s| s.0.as_str()).collect::<Vec<_>>().join(", ") + if f.symbols.len() > 5 { " and more" } else { "" }))))
                .child(links("Used by", &c.used_by[i], cx)).child(links("Imports", &f.uses, cx))
                .child(div().flex().gap(px(8.))
                    .child(quiet(button("focus-file", if on { "Remove file from focus" } else { "Add file to focus" })).flex_1().child(if on { "Remove focus" } else { "Focus file" }).on_click(cx.listener(move |d, _, _, cx| { d.code.toggle(path.clone()); cx.notify() })))
                    .when_some(dir, |e, dir| { let dir = format!("{dir}/"); let on = c.focused(&dir); e.child(quiet(button("focus-folder", if on { "Remove folder from focus" } else { "Add folder to focus" })).flex_1().child(if on { "Remove folder" } else { "Focus folder" }).on_click(cx.listener(move |d, _, _, cx| { d.code.toggle(dir.clone()); cx.notify() }))) }))
        });
        div().flex().flex_1().min_h_0()
            .child(self.space(cx))
            .child(side.child(div().px(px(16.)).py(px(12.)).flex().items_center().gap(px(8.)).border_b_1().border_color(rgb(LINE))
                    .child(div().flex_1().min_w_0().child(div().truncate().text_size(px(13.)).font_weight(FontWeight::SEMIBOLD).child(folder)).child(div().text_size(px(11.)).text_color(rgb(MUTED)).child(size)))
                    .child(self.chip("folder".into(), "Folder".to_string(), c.chosen.is_some()).on_click(cx.listener(|_, _, _, cx| {
                        let pick = cx.prompt_for_paths(gpui::PathPromptOptions { files: false, directories: true, multiple: false, prompt: Some("Show this project".into()) });
                        cx.spawn(async move |this, cx| { if let Ok(Ok(Some(v))) = pick.await && let Some(p) = v.into_iter().next() { this.update(cx, |d, cx| { d.code.chosen = Some(p.clone()); d.open_code(p, cx) }).ok(); } }).detach();
                    })))
                    .child(self.chip("touched".into(), format!("Used {}", c.graph.files.iter().filter(|f| c.used(&f.path)).count()), c.only_touched).on_click(cx.listener(|d, _, _, cx| { d.code.only_touched = !d.code.only_touched; d.code.cursor = 0; d.refresh_code(cx) }))))
                .child(div().id("files").role(Role::ListBox).aria_label("Files").flex_1().min_h_0().py(px(6.)).child(uniform_list("file-rows", c.rows.len(), cx.processor(|d: &mut Self, r: std::ops::Range<usize>, _, cx| r.map(|i| d.file_row(i, cx)).collect::<Vec<_>>())).track_scroll(&c.list).size_full()))
                .children(info))
    }
}
