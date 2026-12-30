//! `--serve`: keeps the index of the projects one Claude Code session works in, and answers the bridge over its own input and output.
//! One JSON object a line, each way. No port and no window; it ends when the session closes its input.
use crate::find::{Answer, Finder, Near};
use crate::graph::{self, Graph, Progress, Rules};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, atomic::Ordering::Relaxed};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const LONGEST: usize = 64 * 1024;

#[derive(Deserialize, Default)]
#[serde(default)]
struct Ask { id: u64, root: String, op: String, query: String, below: String, limit: usize, budget: usize, focus: Vec<String>, touched: Vec<String>, /** How long the caller can wait for an index that is not ready, in milliseconds. */ wait: u64 }
#[derive(Serialize, Default)]
struct Reply { id: u64, text: String, files: Vec<String>, symbols: usize, considered: usize, ms: f64, tokens: usize, /** ready, updating, indexing or failed. */ state: &'static str, indexed: usize, source: usize, /** When the index was last known to match the disk, in milliseconds since 1970. */ checked: u64 }

pub struct Index { pub graph: Graph, pub finder: Finder }
#[derive(Default)]
struct State { index: Option<Arc<Index>>, changed: HashSet<String>, relist: bool, busy: bool, hurry: bool, checked: u64, failed: bool, dirty: bool, last: Option<Instant> }
/// One project's index, kept up to date with the disk. Claude's lookups and the map in the window both read it.
pub struct Project { pub root: PathBuf, state: Mutex<State>, news: Condvar, pub progress: Progress }

pub fn now() -> u64 { SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64) }

/// What to index in a project, as the user set it in the app.
pub fn rules(root: &Path) -> Rules {
    let all: HashMap<String, Rules> = crate::core::load("projects.json");
    all.get(&crate::core::norm(&root.to_string_lossy())).cloned().unwrap_or_default()
}

pub fn set_rules(root: &Path, r: Rules) -> std::io::Result<()> {
    let mut all: HashMap<String, Rules> = crate::core::load("projects.json");
    all.insert(crate::core::norm(&root.to_string_lossy()), r);
    crate::core::save("projects.json", &all)
}

/// A folder that can be a project: not a drive, not the user's home, not something on the network.
fn allowed(root: &Path) -> bool {
    let s = root.to_string_lossy();
    root.is_absolute() && root.is_dir() && root.parent().is_some() && !s.starts_with(r"\\") && !s.starts_with("//") && crate::core::norm(&s) != crate::core::norm(&crate::core::home().to_string_lossy())
}

impl Project {
    pub fn start(root: PathBuf) -> Arc<Project> {
        let p = Arc::new(Project { root, state: Mutex::new(State { relist: true, busy: true, ..Default::default() }), news: Condvar::new(), progress: Progress::default() });
        let (w, at, k) = (Arc::downgrade(&p), p.root.clone(), p.clone());
        // Watching starts first, so a change made while the index is built is not missed.
        std::thread::spawn(move || crate::watch::watch(&at, |paths| w.upgrade().filter(|p| !p.progress.stop.load(Relaxed)).map(|p| p.note(paths)).is_some()));
        std::thread::spawn(move || k.work());
        p
    }
    /// Files changed on disk; `None` when Windows lost count.
    fn note(&self, paths: Option<Vec<String>>) {
        let mut s = self.state.lock().unwrap();
        match paths { Some(v) => s.changed.extend(v.into_iter().filter(|p| graph::watched(p))), None => s.relist = true }
        if !s.changed.is_empty() || s.relist { s.last = Some(Instant::now()); self.news.notify_all(); }
    }
    fn work(&self) {
        let old = graph::stored(&self.root);
        if !old.files.is_empty() { let finder = Finder::new(&old); self.state.lock().unwrap().index = Some(Arc::new(Index { graph: old, finder })); self.news.notify_all(); }
        // New paths that git turned out to ignore, such as a log: they do not cause another listing.
        let mut ignored: HashSet<String> = HashSet::new();
        let mut first = true;
        loop {
            let mut s = self.state.lock().unwrap();
            loop {
                if self.progress.stop.load(Relaxed) { return; }
                if !s.relist && s.changed.is_empty() { s.busy = false; self.news.notify_all(); s = self.news.wait(s).unwrap(); continue; }
                s.busy = true;
                // Editors and builds write in bursts. Wait for a pause, unless someone is asking.
                let quiet = s.last.map_or(Duration::MAX, |t| t.elapsed());
                if s.hurry || quiet >= Duration::from_millis(250) { break; }
                s = self.news.wait_timeout(s, Duration::from_millis(250) - quiet).unwrap().0;
            }
            let (relist, changed, before) = (std::mem::take(&mut s.relist), std::mem::take(&mut s.changed), s.index.clone());
            drop(s);
            let at = now();
            let changed: Vec<String> = changed.into_iter().filter(|p| { if p.ends_with(".gitignore") { ignored.clear(); } !ignored.contains(p) }).collect();
            if !relist && changed.is_empty() { self.state.lock().unwrap().checked = at; continue; }
            let mut g = before.as_ref().map(|i| i.graph.clone()).unwrap_or_default();
            // A folder that appears or goes away is reported by its own name; only a listing knows what is in it.
            let known = !relist && !changed.iter().any(|p| p.ends_with(".gitignore")) && g.update(&changed);
            let g = if known { Some(g) } else { graph::build(&self.root, &rules(&self.root), g, &self.progress) };
            let Some(g) = g else { return };
            if !known { ignored.extend(changed.into_iter().filter(|p| g.index(p).is_none())); if ignored.len() > 20_000 { ignored.clear(); } }
            let same = before.as_ref().is_some_and(|i| i.graph == g);
            let index = if same { before } else { let finder = Finder::new(&g); Some(Arc::new(Index { graph: g, finder })) };
            let mut s = self.state.lock().unwrap();
            s.dirty |= !same;
            (s.index, s.checked) = (index, at);
            if first && s.dirty { let i = s.index.clone(); s.dirty = false; drop(s); if let Some(i) = i { let _ = graph::store(&i.graph); } first = false; } else { drop(s); }
            self.news.notify_all();
        }
    }
    /// The index, after waiting for changes already seen on disk. The flag says whether it is up to date.
    fn index(&self, wait: Duration) -> (Option<Arc<Index>>, bool, u64) {
        let end = Instant::now() + wait;
        let mut s = self.state.lock().unwrap();
        s.hurry = true;
        self.news.notify_all();
        while (s.busy || s.relist || !s.changed.is_empty()) && Instant::now() < end { s = self.news.wait_timeout(s, end - Instant::now()).unwrap().0; }
        s.hurry = false;
        let fresh = !(s.busy || s.relist || !s.changed.is_empty());
        (s.index.clone(), fresh, if fresh { now() } else { s.checked })
    }
    /// The index as it is now, without waiting, and whether it matches the disk.
    pub fn peek(&self) -> (Option<Arc<Index>>, bool) { let s = self.state.lock().unwrap(); (s.index.clone(), !(s.busy || s.relist || !s.changed.is_empty())) }
    /// List the project again, after its rules changed.
    pub fn relist(&self) { self.state.lock().unwrap().relist = true; self.news.notify_all(); }
    pub fn close(&self) { self.progress.stop.store(true, Relaxed); self.news.notify_all(); self.save(); }
    fn save(&self) { let mut s = self.state.lock().unwrap(); if std::mem::take(&mut s.dirty) && let Some(i) = s.index.clone() { drop(s); let _ = graph::store(&i.graph); } }
}

/// Paths the caller names, as places in the index. Folders end with a slash and stand for all they hold.
fn chosen(g: &Graph, paths: &[String]) -> HashSet<usize> {
    let root = crate::core::norm(&g.root.to_string_lossy());
    let inside: Vec<String> = paths.iter().filter_map(|p| { let folder = p.ends_with(['/', '\\']); let p = crate::core::norm(p); let r = p.strip_prefix(&root).map(|r| r.trim_start_matches('/').to_string()).or_else(|| (!p.contains(':')).then(|| p.clone()))?; Some(if folder { r + "/" } else { r }) }).collect();
    if inside.is_empty() { return HashSet::new(); }
    let (dirs, files): (Vec<&String>, Vec<&String>) = inside.iter().partition(|p| p.ends_with('/'));
    let files: HashSet<&String> = files.into_iter().collect();
    g.files.iter().enumerate().filter(|(_, f)| { let p = f.path.to_lowercase(); files.contains(&p) || dirs.iter().any(|d| p.starts_with(d.as_str())) }).map(|x| x.0).collect()
}

fn reply(projects: &mut HashMap<String, Arc<Project>>, a: &Ask) -> Reply {
    let t = Instant::now();
    let root = PathBuf::from(a.root.replace('/', "\\"));
    if !allowed(&root) { return Reply { id: a.id, state: "failed", text: format!("{} is not a project folder.", a.root), ..Default::default() }; }
    let p = projects.entry(crate::core::norm(&a.root)).or_insert_with(|| Project::start(root)).clone();
    if a.op == "warm" { return Reply { id: a.id, state: "indexing", ..Default::default() }; }
    // The user may have changed what to index in the app meanwhile.
    if a.op == "rules" || p.peek().0.is_some_and(|i| i.graph.rules != rules(&p.root)) { p.relist(); }
    let (index, fresh, checked) = p.index(Duration::from_millis(a.wait.min(60_000)));
    let state = match (&index, fresh) { (Some(_), true) => "ready", (Some(_), false) => "updating", _ if p.state.lock().unwrap().failed => "failed", _ => "indexing" };
    let Some(i) = index else {
        let (done, total) = (p.progress.done.load(Relaxed), p.progress.total.load(Relaxed));
        return Reply { id: a.id, state, indexed: done, text: format!("The project is still being indexed ({done} of {total} files). Use Grep and Glob for now."), ms: t.elapsed().as_secs_f64() * 1e3, ..Default::default() };
    };
    let g = &i.graph;
    let near = Near { focus: chosen(g, &a.focus), touched: chosen(g, &a.touched), below: a.below.replace('\\', "/") };
    let q: String = a.query.chars().take(4000).collect();
    let ask = Instant::now();
    let r = match a.op.as_str() {
        "status" => Answer::default(),
        "hint" => i.finder.hint(g, &q, &near, a.budget.clamp(200, 4000)),
        op => i.finder.answer(g, op, &q, &near, a.limit.clamp(1, 40), a.budget.clamp(400, 12_000)),
    };
    let mut text = r.text;
    if state == "updating" && a.op != "status" && !text.is_empty() { text += "The index is being updated; files changed in the last moments may be missing.\n"; }
    Reply { id: a.id, state, files: r.files, symbols: r.symbols, considered: r.considered, ms: ask.elapsed().as_secs_f64() * 1e3, tokens: text.len().div_ceil(4), text, indexed: g.files.len(), source: g.counts.source, checked }
}

pub fn run() {
    let mut projects: HashMap<String, Arc<Project>> = HashMap::new();
    let mut input = std::io::stdin().lock();
    let mut line = vec![];
    loop {
        line.clear();
        match std::io::Read::take(&mut input, LONGEST as u64).read_until(b'\n', &mut line) { Ok(n) if n > 0 => {} _ => break }
        // A line past the limit is not one of ours: end instead of reading its rest as the next question.
        if line.last() != Some(&b'\n') { break; }
        let r = serde_json::from_slice::<Ask>(&line).map_or_else(|e| Reply { state: "failed", text: e.to_string(), ..Default::default() }, |a| reply(&mut projects, &a));
        let mut out = std::io::stdout().lock();
        if serde_json::to_writer(&mut out, &r).is_err() || out.write_all(b"\n").and_then(|_| out.flush()).is_err() { break; }
    }
    for p in projects.values() { p.close(); }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graph::tests::at;
    fn ask(p: &mut HashMap<String, Arc<Project>>, root: &Path, op: &str, query: &str) -> Reply { reply(p, &Ask { id: 7, root: root.to_string_lossy().into(), op: op.into(), query: query.into(), limit: 8, budget: 2400, wait: 10_000, ..Default::default() }) }
    #[test] fn answers_follow_the_disk() {
        let (d, _) = at(&[("src/login.ts", "export function refreshSession() {\n}\n"), ("src/chart.ts", "export function draw() {}")]);
        let mut p = HashMap::new();
        let r = ask(&mut p, &d, "find", "refreshSession");
        assert!(r.id == 7 && r.state == "ready" && r.text.starts_with("src/login.ts") && r.text.contains("refreshSession :1-2"), "{}", r.text);
        let soon = |p: &mut HashMap<String, Arc<Project>>, q: &str, want: bool| { let end = Instant::now() + Duration::from_secs(5); loop { let r = ask(p, &d, "find", q); if r.files.is_empty() != want { return true; } if Instant::now() > end { return false; } std::thread::sleep(Duration::from_millis(20)); } };
        std::fs::write(d.join("src/chart.ts"), "export function paintBars() {}").unwrap();
        assert!(soon(&mut p, "paintBars", true), "changed file");
        std::fs::create_dir_all(d.join("new/deep")).unwrap();
        std::fs::write(d.join("new/deep/zebra.ts"), "export const zebraStripes = 1").unwrap();
        assert!(soon(&mut p, "zebraStripes", true), "new file in a new folder");
        std::fs::rename(d.join("new/deep/zebra.ts"), d.join("new/deep/horse.ts")).unwrap();
        assert!(soon(&mut p, "horse.ts", true) && ask(&mut p, &d, "find", "zebraStripes").files == ["new/deep/horse.ts"], "renamed file");
        std::fs::remove_file(d.join("src/login.ts")).unwrap();
        assert!(soon(&mut p, "refreshSession", false), "deleted file");
        assert!(ask(&mut p, &d.join("missing"), "find", "x").state == "failed" && ask(&mut p, Path::new("C:\\"), "find", "x").state == "failed" && ask(&mut p, &crate::core::home(), "find", "x").state == "failed");
        let _ = std::fs::remove_dir_all(d);
    }
}
