//! What the bridge writes down about a session while it works: lookups, files used, context. Only names, times and counts; never prompts or file contents.
use crate::core::{data, load, norm, save};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::io;

#[derive(Deserialize, Clone, Default, PartialEq, Debug)]
#[serde(default)]
pub struct Event { pub at: u64, pub kind: String, pub files: Vec<String>, pub query: String, pub ms: f64, pub tokens: u64, pub symbols: usize, pub considered: usize, pub state: String, pub root: String, pub note: String }
impl Event {
    /// Full path of a file the event names, with forward slashes and in lower case.
    pub fn full(&self, f: &str) -> String { let f = norm(f); if f.contains(':') { f } else { format!("{}/{f}", norm(&self.root).trim_end_matches('/')) } }
    pub fn is_lookup(&self) -> bool { matches!(self.kind.as_str(), "hint" | "query") }
}

/// Session ids come from file names; one with a path in it is not ours.
fn of<T: serde::de::DeserializeOwned + Default>(folder: &str, id: &str) -> T { if id.is_empty() || id.contains(['/', '\\', ':', '.']) { return T::default(); } load(&format!("{folder}/{id}.json")) }
pub fn events(id: &str) -> Vec<Event> { of("activity", id) }
pub fn context(id: &str) -> Context { of("context", id) }
pub fn listing(id: &str) -> Listing { of("listing", id) }
/// Forget what was written down about a session.
pub fn forget(id: &str) { if !id.contains(['/', '\\', ':', '.']) { for d in ["activity", "context", "listing", "touched"] { let _ = std::fs::remove_file(data().join(format!("{d}/{id}.json"))); } } }

/// Claude Code's own figures for a session's context, as `/context` shows them.
#[derive(Deserialize, Clone, Default, PartialEq, Debug)]
#[serde(default)]
pub struct Context { pub at: u64, pub tokens: Option<u64>, pub window: u64, pub model: Option<String>, pub rows: Vec<Row>, pub skills: Vec<Part>, #[serde(rename = "skillTokens")] pub skill_tokens: u64, pub tools: Vec<Part>, pub cost: Option<f64> }
#[derive(Deserialize, Clone, Default, PartialEq, Debug)]
#[serde(default)]
pub struct Row { pub name: String, pub tokens: u64, pub kind: Option<String> }
#[derive(Deserialize, Clone, Default, PartialEq, Debug)]
#[serde(default)]
pub struct Part { pub name: String, pub tokens: u64, pub source: Option<String>, pub server: Option<String> }

/// How many skill descriptions Claude was shown, and the size of that list before and after.
#[derive(Deserialize, Clone, Default, PartialEq, Debug)]
#[serde(default)]
pub struct Listing { pub show: String, pub before: u64, pub after: u64, pub all: usize, pub kept: usize, pub shortened: usize, pub hidden: usize, pub at: u64 }

// ---- Whether Claude uses the map by itself ----

#[derive(Serialize, Deserialize, Clone, Copy, Default, PartialEq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Mode { #[default] Off, /** Places are added to each prompt. */ First, /** And searching by hand waits for a first lookup. */ Strict }
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug)]
pub enum Reach { Session, Project, All }
#[derive(Serialize, Deserialize, Clone, Default, PartialEq, Debug)]
#[serde(default)]
pub struct Modes { #[serde(skip_serializing_if = "Option::is_none")] pub all: Option<Mode>, pub projects: BTreeMap<String, Mode>, pub sessions: BTreeMap<String, Mode> }
impl Modes {
    /// The mode in force and the setting it comes from. The bridge reads the same file in the same order.
    pub fn of(&self, session: &str, root: &str) -> (Mode, Option<Reach>) {
        if let Some(m) = self.sessions.get(session) { return (*m, Some(Reach::Session)); }
        if let Some(m) = self.projects.get(norm(root).trim_end_matches('/')) { return (*m, Some(Reach::Project)); }
        self.all.map_or((Mode::Off, None), |m| (m, Some(Reach::All)))
    }
    /// Set it for one reach. Narrower settings that would hide the new one are dropped, so what was pressed is what happens.
    pub fn set(&mut self, m: Mode, reach: Reach, session: &str, root: &str) {
        let root = norm(root).trim_end_matches('/').to_string();
        match reach {
            Reach::Session => { self.sessions.insert(session.into(), m); }
            Reach::Project => { self.sessions.remove(session); self.projects.insert(root, m); }
            Reach::All => { self.sessions.remove(session); self.projects.remove(&root); self.all = Some(m); }
        }
    }
    /// Settings for sessions that no longer exist are dropped on the way.
    pub fn store(&mut self, open: &[&str]) -> io::Result<()> { self.sessions.retain(|k, _| open.contains(&k.as_str())); save("codebase.json", self) }
}
pub fn modes() -> Modes { load("codebase.json") }

// ---- What the map did in a session ----

#[derive(Default, Clone, PartialEq, Debug)]
pub struct Sums { pub lookups: usize, pub answered: usize, /** Lookups of which Claude then opened a file. */ pub followed: usize, pub returned: usize, pub opened: usize, pub symbols: usize, pub tokens: u64, pub searches: usize, /** Median, in milliseconds. */ pub ms: f64, pub reads: usize, pub edits: usize }

pub fn sums(events: &[Event]) -> Sums {
    let mut s = Sums::default();
    let mut times = vec![];
    let mut open: Vec<(HashSet<String>, bool)> = vec![];
    let (mut returned, mut opened) = (HashSet::new(), HashSet::new());
    for e in events {
        match e.kind.as_str() {
            "hint" | "query" => {
                s.lookups += 1; s.symbols += e.symbols; s.tokens += e.tokens; times.push(e.ms);
                let f: HashSet<String> = e.files.iter().map(|f| e.full(f)).collect();
                if !f.is_empty() { s.answered += 1; returned.extend(f.iter().cloned()); open.push((f, false)); }
            }
            "search" => s.searches += 1,
            k @ ("read" | "edit" | "create") => {
                if k == "read" { s.reads += 1 } else { s.edits += 1 }
                for f in e.files.iter().map(|f| e.full(f)) {
                    for o in open.iter_mut().filter(|o| o.0.contains(&f)) { o.1 = true; }
                    if returned.contains(&f) { opened.insert(f); }
                }
            }
            _ => {}
        }
    }
    times.sort_by(f64::total_cmp);
    (s.returned, s.opened, s.followed, s.ms) = (returned.len(), opened.len(), open.iter().filter(|o| o.1).count(), times.get(times.len() / 2).copied().unwrap_or(0.));
    s
}

/// What last happened to a file. Later kinds of work count over earlier ones only by time, except that a change stays a change.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Trace { Suggested, Read, Changed }
/// Every file the session touched or was pointed to, by full path in lower case, with when.
pub fn traces(events: &[Event], until: u64) -> HashMap<String, (Trace, u64)> {
    let mut m: HashMap<String, (Trace, u64)> = HashMap::new();
    for e in events.iter().filter(|e| e.at <= until) {
        let t = match e.kind.as_str() { "hint" | "query" => Trace::Suggested, "read" => Trace::Read, "edit" | "create" => Trace::Changed, _ => continue };
        for f in &e.files { let v = m.entry(e.full(f)).or_insert((t, e.at)); if t as u8 >= v.0 as u8 { *v = (t, e.at); } }
    }
    m
}

/// Files two or more sessions changed lately. A warning, not a verdict: they may have changed different lines.
pub fn conflicts(of: &[(String, Vec<Event>)], since: u64) -> Vec<(String, Vec<String>)> {
    let mut by: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (name, ev) in of { for (f, (_, _)) in traces(ev, u64::MAX).into_iter().filter(|(_, (t, at))| *t == Trace::Changed && *at >= since) { by.entry(f).or_default().push(name.clone()); } }
    by.into_iter().filter(|(_, v)| v.len() > 1).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn e(at: u64, kind: &str, files: &[&str]) -> Event { Event { at, kind: kind.into(), files: files.iter().map(|s| s.to_string()).collect(), root: "C:/P".into(), ms: at as f64, tokens: 10, ..Default::default() } }
    #[test] fn sums_count_only_what_happened() {
        let v = [e(1, "hint", &["a.ts", "b.ts"]), e(2, "read", &["C:\\P\\A.ts"]), e(3, "query", &[]), e(4, "search", &[]), e(5, "query", &["c.ts"]), e(6, "failed", &["C:\\P\\c.ts"]), e(7, "edit", &["C:\\P\\z.ts"])];
        let s = sums(&v);
        assert_eq!((s.lookups, s.answered, s.followed, s.returned, s.opened, s.searches, s.reads, s.edits, s.tokens, s.ms), (3, 2, 1, 3, 1, 1, 1, 1, 30, 3.));
        let t = traces(&v, 6);
        assert_eq!((t["c:/p/a.ts"], t["c:/p/b.ts"].0, t.get("c:/p/z.ts")), ((Trace::Read, 2), Trace::Suggested, None));
        assert_eq!(conflicts(&[("one".into(), v.to_vec()), ("two".into(), vec![e(9, "create", &["C:/P/Z.ts"]), e(9, "read", &["C:/P/a.ts"])])], 5), [("c:/p/z.ts".to_string(), vec!["one".to_string(), "two".into()])]);
    }
    #[test] fn the_pressed_mode_is_the_one_in_force() {
        let mut m = Modes::default();
        assert_eq!(m.of("s", "C:\\P"), (Mode::Off, None));
        m.set(Mode::Off, Reach::Session, "s", "C:\\P");
        m.set(Mode::First, Reach::Project, "s", "C:\\P\\");
        assert_eq!((m.of("s", "c:/p"), m.of("s", "c:/q").0), ((Mode::First, Some(Reach::Project)), Mode::Off));
        m.set(Mode::Strict, Reach::All, "s", "C:/P");
        assert_eq!(m.of("s", "c:/p"), (Mode::Strict, Some(Reach::All)));
        assert_eq!(serde_json::to_string(&m).unwrap(), r#"{"all":"strict","projects":{},"sessions":{}}"#);
    }
}
