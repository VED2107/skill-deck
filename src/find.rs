//! Finds the files a task is about. Everything here is counting on this PC: no model and no network.
//! Names, definitions and the words in each file are matched, rare words count most, and imports pull related files up.
use crate::graph::{Graph, Role};
use crate::parse::{Kind, Symbol, hash, pieces, stem};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt::Write;

// Where a word was seen in a file; the low five bits say how often it is in the text.
const FOLDER: u8 = 0x20;
const NAME: u8 = 0x40;
const DEFINED: u8 = 0x80;

/// Words that belong together in programs. A task that says "login" is also about sessions and tokens, with less weight.
const RELATED: [&str; 26] = [
    "login logout signin signout signup auth authenticate session token cookie credential password oauth jwt middleware refresh", "permission role access policy guard authorize acl", "payment checkout billing invoice subscription stripe price order cart",
    "database db sql query schema migration model table repository orm prisma", "cache memo store ttl invalidate", "upload file attachment storage bucket blob", "email mail smtp notification message", "search filter query index rank",
    "navigation nav menu sidebar header route router link", "modal dialog popup popover overlay drawer sheet", "button click press toggle switch", "form input field validate submit", "style theme color css token dark palette", "animation motion transition spring easing",
    "test spec mock fixture assert", "deploy release build ci pipeline workflow", "config setting option preference environment env", "error exception failure crash retry fallback", "log logger trace telemetry metric", "api endpoint route handler controller request response",
    "websocket socket realtime stream subscribe event", "user account profile member", "image photo picture thumbnail avatar", "table grid list row column", "download export save", "translate locale language i18n intl",
];
const STOP: &str = " the and for with this that from not are was has have will can all any but out our its you your they them when where which what how why who please want need should could would just only also into onto over after before then than there here some more most very fix bug issue problem add implement update change make create remove improve find locate show tell explain look check see get use using used work working works broken wrong correctly properly instead still like one two new old lets let me my it is in on of to at be do does doing did don an as by if or so we i a thing things code file files project codebase repo repository app defined define definition implemented import imported imports directly line ";

/// Words of an instruction or of small talk. They count a little, in case the task is about them, and never make an answer on their own.
const WEAK: &str = " answer reply respond name names path paths function functions method methods class line lines list word words five four three first last whether decide happen happens call called start begin end put set thank thanks good great nice ok okay yes no sure perfect cool continue go ahead commit push pull merge run rerun again explain detail details write read give take keep really actually currently now today user users click clicked page screen ";
/// Folders that show how to use the code instead of being it.
const SHOWN: [&str; 12] = ["docs", "doc", "examples", "example", "demo", "demos", "experiments", "samples", "fixtures", "benchmarks", "stories", "playground"];

pub struct Finder { posts: HashMap<u32, Vec<(u32, u8)>>, pub used_by: Vec<Vec<u32>> }

pub struct Term { hash: u32, weight: f32, /** Position of the word in the question; related words share none. */ direct: Option<usize> }
/// What makes a file more likely than its words alone.
#[derive(Default)]
pub struct Near { pub focus: HashSet<usize>, pub touched: HashSet<usize>, /** Only files below this folder. */ pub below: String }
#[derive(Clone, Debug)]
pub struct Hit { pub file: usize, pub score: f32, /** Share of the question's words this file has. */ pub cover: f32, /** A word of the question is in its name or in something it defines. */ pub named: bool }

pub fn is_test(p: &str) -> bool { let p = p.to_lowercase(); p.contains(".test.") || p.contains(".spec.") || p.contains("_test.") || p.split('/').any(|s| matches!(s, "test" | "tests" | "__tests__" | "spec" | "e2e") || s.starts_with("test_")) }

/// The words of a question, each with its weight: names written as in the code first, then plain words, then related ones.
pub fn terms(q: &str) -> Vec<Term> {
    let (mut v, mut seen): (Vec<Term>, HashSet<u32>) = (vec![], HashSet::new());
    let mut add = |h: u32, weight: f32, direct: Option<usize>| if seen.insert(h) { v.push(Term { hash: h, weight, direct }); };
    let mut n = 0;
    let mut plain: Vec<String> = vec![];
    let mut before: Option<char> = None;
    for w in q.split(|c: char| !(c.is_alphanumeric() || matches!(c, '_' | '$' | '-'))).map(|w| w.trim_matches(['-', '$'])).filter(|w| w.len() > 1).take(400) {
        let p = pieces(w);
        // An identifier as a whole is far rarer, and so far more telling, than its parts.
        if p.len() > 1 { add(hash(&p.concat().to_lowercase()), 2.5, Some(n)); n += 1; }
        for x in p {
            let x = x.to_lowercase();
            // Two words often become one short name: "memory map" is mmap, "regular expression" no.
            if let Some(c) = before { add(hash(&stem(&format!("{c}{x}"))), 1.6, None); }
            before = x.chars().next().filter(|_| x.len() > 3 && x.is_ascii());
            if x.len() > 1 && !STOP.contains(&format!(" {x} ")) && !x.bytes().all(|b| b.is_ascii_digit()) { let s = stem(&x); if WEAK.contains(&format!(" {x} ")) { add(hash(&s), 0.3, None); } else { add(hash(&s), 1., Some(n)); n += 1; } plain.push(s); }
        }
    }
    for g in RELATED { let g: Vec<String> = g.split(' ').map(stem).collect(); if g.iter().any(|w| plain.contains(w)) { for w in &g { add(hash(w), 0.22, None); } } }
    v
}

impl Finder {
    pub fn new(g: &Graph) -> Self {
        let mut posts: HashMap<u32, Vec<(u32, u8)>> = HashMap::new();
        for (i, f) in g.files.iter().enumerate().filter(|(_, f)| !matches!(f.role, Role::Dependency | Role::Generated)) {
            let mut here: HashMap<u32, u8> = f.words.iter().copied().collect();
            let mut add = |s: &str, at: u8| {
                let p = pieces(s);
                for w in &p { if w.len() > 1 { *here.entry(hash(&stem(w))).or_default() |= at; } }
                if p.len() > 1 { *here.entry(hash(&p.concat().to_lowercase())).or_default() |= at; }
            };
            let (dir, name) = f.path.rsplit_once('/').unwrap_or(("", &f.path));
            for d in dir.split('/') { add(d, FOLDER); }
            add(name.split('.').next().unwrap_or(name), NAME);
            for s in &f.symbols { add(&s.name, DEFINED); }
            for (h, k) in here { posts.entry(h).or_default().push((i as u32, k)); }
        }
        Finder { posts, used_by: g.used_by() }
    }

    fn rarity(&self, g: &Graph, h: u32) -> f32 { let n = g.counts.source.max(20) as f32; self.posts.get(&h).map_or(0., |p| ((n + 1.) / (p.len() as f32 + 0.5)).ln().max(0.05)) }

    /// Files that fit a question, best first.
    pub fn rank(&self, g: &Graph, q: &str, near: &Near) -> Vec<Hit> {
        let ts = terms(q);
        let asked = ts.iter().filter(|t| t.direct.is_some()).count().max(1) as f32;
        let tests = ts.iter().any(|t| [hash("test"), hash("spec")].contains(&t.hash) && t.direct.is_some());
        let mut score = vec![0f32; g.files.len()];
        let mut cover = vec![0u16; g.files.len()];
        let mut named = vec![false; g.files.len()];
        for t in &ts {
            let rare = self.rarity(g, t.hash) * t.weight;
            for (i, k) in self.posts.get(&t.hash).into_iter().flatten() {
                let (i, n) = (*i as usize, (*k & 31) as f32);
                score[i] += rare * (n / (n + 2.) + if k & NAME > 0 { 2.2 } else { 0. } + if k & DEFINED > 0 { 1.8 } else { 0. } + if k & FOLDER > 0 { 0.8 } else { 0. });
                if t.direct.is_some() { cover[i] += 1; named[i] |= k & (NAME | DEFINED) > 0; }
            }
        }
        // A path written out in the question is an answer by itself.
        for w in q.split(|c: char| c.is_whitespace() || matches!(c, '"' | '\'' | '`' | '(' | ')' | ',' | ':' | '@')).map(|w| w.trim_end_matches(['.', '?', '!']).trim_start_matches("./")).filter(|w| w.len() > 3 && w.contains(['.', '/', '\\'])) {
            let w = w.replace('\\', "/").to_lowercase();
            for (i, f) in g.files.iter().enumerate() { let p = f.path.to_lowercase(); if p == w || p.strip_suffix(&w).is_some_and(|r| r.ends_with('/')) { score[i] += 60.; named[i] = true; cover[i] = cover[i].max(1); } }
        }
        let below = near.below.trim_matches('/');
        for (i, f) in g.files.iter().enumerate() {
            if score[i] <= 0. { continue; }
            if !below.is_empty() && !(f.path == below || f.path.strip_prefix(below).is_some_and(|r| r.starts_with('/'))) { score[i] = 0.; continue; }
            score[i] *= 0.35 + 0.65 * (cover[i] as f32 / asked).min(1.);
            if f.role != Role::Source { score[i] *= 0.5; }
            if !tests && is_test(&f.path) { score[i] *= 0.55; }
            if !f.path.split('/').rev().skip(1).all(|d| !SHOWN.contains(&d)) && !ts.iter().any(|t| t.direct.is_some() && SHOWN.iter().any(|d| hash(&stem(d)) == t.hash)) { score[i] *= 0.6; }
            if near.focus.contains(&i) { score[i] *= 1.5; }
            if near.touched.contains(&i) { score[i] *= 1.15; }
        }
        let best = |score: &[f32]| { let mut v: Vec<usize> = (0..score.len()).filter(|i| score[*i] > 0.).collect(); let by = |a: &usize, b: &usize| score[*b].total_cmp(&score[*a]).then(a.cmp(b)); if v.len() > 400 { v.select_nth_unstable_by(400, by); v.truncate(400); } v.sort_unstable_by(by); v };
        // What the best files import, or are imported by, is more likely to matter.
        let seeds: Vec<(usize, f32)> = best(&score).into_iter().take(10).map(|i| (i, score[i])).collect();
        for (i, s) in seeds {
            let around: Vec<usize> = g.files[i].uses.iter().chain(&self.used_by[i]).map(|u| *u as usize).collect();
            let share = 0.14 * s / (1. + (around.len() as f32).ln().max(0.));
            for j in around { if score[j] > 0. { score[j] += share.min(score[j]); } }
        }
        best(&score).into_iter().map(|i| Hit { file: i, score: score[i], cover: (cover[i] as f32 / asked).min(1.), named: named[i] }).collect()
    }

    /// Whether a ranking is worth showing without being asked: names must match, not only words in the text.
    pub fn sure(&self, hits: &[Hit], q: &str) -> bool {
        let asked = terms(q).iter().filter(|t| t.direct.is_some()).count();
        hits.first().is_some_and(|h| h.named && h.score > 7. && asked > 0 && (asked < 3 || h.cover * asked as f32 >= 1.9))
    }

    /// The definitions of a file that fit the question; without any, the ones around the lines that mention it.
    pub fn places<'a>(&self, g: &'a Graph, file: usize, q: &str, most: usize) -> Vec<&'a Symbol> {
        let f = &g.files[file];
        let ts = terms(q);
        let weigh = |h: u32| ts.iter().find(|t| t.hash == h).map_or(0., |t| t.weight * self.rarity(g, h));
        let mut v: Vec<(f32, &Symbol)> = f.symbols.iter().filter_map(|s| {
            let p = pieces(&s.name);
            let w = p.iter().map(|w| weigh(hash(&stem(w)))).sum::<f32>() + if p.len() > 1 { weigh(hash(&p.concat().to_lowercase())) } else { 0. };
            (w > 0.8).then_some((w / (1. + 0.12 * p.len() as f32), s))
        }).collect();
        if v.is_empty() && !f.symbols.is_empty() && let Ok(text) = std::fs::read_to_string(g.root.join(&f.path)) {
            let mut by: HashMap<usize, f32> = HashMap::new();
            for (n, line) in text.lines().enumerate().filter(|(_, l)| l.len() < 1000) {
                let w: f32 = line.split(|c: char| !c.is_alphanumeric()).filter(|w| w.len() > 2).flat_map(pieces).map(|w| weigh(hash(&stem(w)))).sum();
                if w > 0. && let Some(s) = f.symbols.iter().enumerate().filter(|(_, s)| s.line <= n as u32 + 1 && n as u32 + 1 <= s.end).min_by_key(|(_, s)| s.end - s.line) { *by.entry(s.0).or_default() += w; }
            }
            v = by.into_iter().map(|(i, w)| (w / (1. + (f.symbols[i].end - f.symbols[i].line) as f32 / 80.), &f.symbols[i])).collect();
        }
        v.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.line.cmp(&b.1.line)));
        // Overloads and re-declarations count once, as the longest of them.
        let mut out: Vec<&Symbol> = vec![];
        for (_, s) in v { match out.iter_mut().find(|o| o.name == s.name && o.of == s.of) { Some(o) => if s.end - s.line > o.end - o.line { *o = s; }, None => out.push(s) } }
        out.truncate(most);
        out
    }

    pub fn tests(&self, g: &Graph, file: usize) -> Vec<usize> {
        let stem_of = |p: &str| p.rsplit('/').next().unwrap_or(p).split('.').next().unwrap_or("").trim_start_matches("test_").trim_end_matches("_test").to_lowercase();
        let (own, dir) = (stem_of(&g.files[file].path), g.files[file].path.split('/').next().unwrap_or(""));
        let mut v: Vec<usize> = self.used_by[file].iter().map(|u| *u as usize).filter(|u| is_test(&g.files[*u].path)).collect();
        // The same name proves less than an import, so it only counts in the same top folder, and never for names every folder has.
        if !["index", "mod", "main", "lib", "page", "route", "types", "utils"].contains(&own.as_str()) { v.extend(self.posts.get(&hash(&stem(pieces(&own).first().unwrap_or(&"")))).into_iter().flatten().filter(|x| x.1 & NAME > 0).map(|x| x.0 as usize).filter(|i| *i != file && is_test(&g.files[*i].path) && stem_of(&g.files[*i].path) == own && (g.files[*i].path.starts_with(dir) || g.files[*i].path.starts_with("test")))); }
        v.sort_unstable();
        v.dedup();
        v.retain(|i| *i != file);
        v
    }

    /// Files that depend on this one, with how many imports lie between.
    pub fn impact(&self, file: usize, depth: usize) -> Vec<(usize, usize)> {
        let (mut seen, mut out, mut edge) = (HashSet::from([file]), vec![], vec![file]);
        for d in 1..=depth { edge = edge.iter().flat_map(|i| &self.used_by[*i]).map(|u| *u as usize).filter(|u| seen.insert(*u)).collect(); edge.sort_unstable(); out.extend(edge.iter().map(|i| (*i, d))); }
        out
    }

    /// Lines that mention a name exactly, outside the line that defines it. A match on text: another thing can have the same name.
    pub fn mentions(&self, g: &Graph, name: &str, most: usize) -> (Vec<(usize, Vec<u32>)>, bool) {
        let mut sets: Vec<HashSet<u32>> = pieces(name).iter().filter(|p| p.len() > 2).filter_map(|p| self.posts.get(&hash(&stem(p)))).map(|v| v.iter().map(|x| x.0).collect()).collect();
        sets.sort_by_key(HashSet::len);
        let Some((first, rest)) = sets.split_first() else { return (vec![], true) };
        let mut files: Vec<u32> = first.iter().filter(|i| rest.iter().all(|s| s.contains(i))).copied().filter(|i| g.files[*i as usize].role == Role::Source).collect();
        files.sort_unstable();
        let all = files.len() <= 400;
        let mut v = vec![];
        // A cold disk must not hold Claude up: say what was found by then, and that there may be more.
        let end = std::time::Instant::now() + std::time::Duration::from_millis(600);
        for i in files.into_iter().take(400) {
            if std::time::Instant::now() > end { return (v, false); }
            let f = &g.files[i as usize];
            let Ok(t) = std::fs::read_to_string(g.root.join(&f.path)) else { continue };
            let part = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || c == '_');
            let lines: Vec<u32> = t.lines().enumerate().filter(|(n, l)| l.match_indices(name).any(|(a, _)| !part(l[..a].chars().next_back()) && !part(l[a + name.len()..].chars().next())) && !f.symbols.iter().any(|s| s.name == name && s.line == *n as u32 + 1)).map(|(n, _)| n as u32 + 1).collect();
            if !lines.is_empty() { v.push((i as usize, lines)); }
            if v.len() >= most { return (v, false); }
        }
        (v, all)
    }
}

// ---- What Claude reads ----

fn mark(s: &Symbol) -> String {
    let name = if s.of.is_empty() { s.name.clone() } else { format!("{}.{}", s.of, s.name) };
    if s.kind == Kind::Route { format!("{name} :{}", s.line) } else if s.end > s.line { format!("{name} :{}-{}", s.line, s.end) } else { format!("{name} :{}", s.line) }
}
/// Names come from files nobody has checked, so they stay on one line and short.
fn plain(s: &str) -> String { s.chars().map(|c| if c.is_control() { ' ' } else { c }).take(240).collect() }

#[derive(Default, Debug)]
pub struct Answer { pub text: String, /** Files named in the answer, best first. */ pub files: Vec<String>, pub symbols: usize, /** Files that had anything to do with the question. */ pub considered: usize }

impl Finder {
    fn names(&self, g: &Graph, v: &[usize], n: usize) -> String {
        let mut s = v.iter().take(n).map(|i| plain(&g.files[*i].path)).collect::<Vec<_>>().join(", ");
        if v.len() > n { let _ = write!(s, " and {} more", v.len() - n); }
        s
    }
    fn file_named(&self, g: &Graph, q: &str) -> Option<usize> {
        let q = q.trim().replace('\\', "/");
        g.index(&q).or_else(|| { let mut v: Vec<usize> = g.files.iter().enumerate().filter(|(_, f)| f.path.to_lowercase().strip_suffix(&q.to_lowercase()).is_some_and(|r| r.is_empty() || r.ends_with('/'))).map(|x| x.0).collect(); v.sort_by_key(|i| g.files[*i].path.len()); v.first().copied() })
    }

    /// The best places for a task, one line a file. Added to a prompt without being asked, so it is short and stays silent when unsure.
    pub fn hint(&self, g: &Graph, q: &str, near: &Near, budget: usize) -> Answer {
        let hits = self.rank(g, q, near);
        let mut a = Answer { considered: hits.len(), ..Default::default() };
        if !self.sure(&hits, q) { return a; }
        let floor = hits[0].score * 0.4;
        for h in hits.iter().take_while(|h| h.score >= floor).take(6) {
            let ss = self.places(g, h.file, q, 3);
            let line = format!("{}{}\n", plain(&g.files[h.file].path), if ss.is_empty() { String::new() } else { format!(" {}", ss.iter().map(|s| plain(&mark(s))).collect::<Vec<_>>().join(", ")) });
            if a.text.len() + line.len() > budget { break; }
            a.text += &line;
            a.symbols += ss.len();
            a.files.push(g.files[h.file].path.clone());
        }
        // The tests of the best file, when they are not in the list already.
        let t: Vec<usize> = self.tests(g, hits[0].file).into_iter().filter(|i| !a.files.contains(&g.files[*i].path)).collect();
        if !t.is_empty() && a.text.len() + 120 < budget { let _ = writeln!(a.text, "tests: {}", self.names(g, &t, 2)); a.files.extend(t.iter().take(2).map(|i| g.files[*i].path.clone())); }
        a
    }

    pub fn answer(&self, g: &Graph, op: &str, q: &str, near: &Near, limit: usize, budget: usize) -> Answer {
        let mut a = Answer::default();
        let q = q.trim();
        match op {
            "refs" => {
                let name = q.rsplit(['.', ':', ' ']).next().unwrap_or(q);
                let (v, all) = self.mentions(g, name, limit.max(12));
                for (i, f) in g.files.iter().enumerate() { for s in f.symbols.iter().filter(|s| s.name == name).take(3) { if a.files.len() < 6 { let _ = writeln!(a.text, "defined in {} {}", plain(&f.path), plain(&mark(s))); a.files.push(g.files[i].path.clone()); a.symbols += 1; } } }
                for (i, lines) in &v { let _ = writeln!(a.text, "{} :{}{}", plain(&g.files[*i].path), lines.iter().take(6).map(u32::to_string).collect::<Vec<_>>().join(", :"), if lines.len() > 6 { format!(" and {} more", lines.len() - 6) } else { String::new() }); a.files.push(g.files[*i].path.clone()); }
                a.considered = v.len();
                if a.text.is_empty() { let _ = writeln!(a.text, "No source file mentions {name:?}."); }
                else { let _ = writeln!(a.text, "Matched by name{}.", if all { "" } else { "; there are more files" }); }
            }
            "impact" | "outline" => {
                let Some(i) = self.file_named(g, q).or_else(|| self.rank(g, q, near).first().filter(|h| h.named).map(|h| h.file)) else { a.text = format!("No file matches {q:?}. Give a path from the project folder."); return a };
                let f = &g.files[i];
                a.files.push(f.path.clone());
                let _ = writeln!(a.text, "{} ({})", plain(&f.path), f.size());
                if op == "outline" {
                    for s in f.symbols.iter().take(120) { let _ = writeln!(a.text, "  {}", plain(&mark(s))); a.symbols += 1; if a.text.len() > budget { let _ = writeln!(a.text, "  and {} more", f.symbols.len() - a.symbols); break; } }
                    let uses: Vec<usize> = f.uses.iter().map(|u| *u as usize).collect();
                    if !uses.is_empty() { let _ = writeln!(a.text, "imports: {}", self.names(g, &uses, 12)); }
                    if !f.broken.is_empty() { let _ = writeln!(a.text, "imports not found: {}", plain(&f.broken.join(", "))); }
                } else {
                    let v = self.impact(i, 3);
                    a.considered = v.len();
                    if v.is_empty() { let _ = writeln!(a.text, "No file of the project imports it."); }
                    for d in 1..=3 { let at: Vec<usize> = v.iter().filter(|x| x.1 == d && !is_test(&g.files[x.0].path)).map(|x| x.0).collect(); if !at.is_empty() { let _ = writeln!(a.text, "{} ({}): {}", ["", "imports it directly", "through one file", "through two files"][d], at.len(), self.names(g, &at, limit.max(8))); a.files.extend(at.iter().take(limit.max(8)).map(|i| g.files[*i].path.clone())); } }
                    let routes: Vec<String> = v.iter().map(|x| x.0).chain([i]).flat_map(|i| g.files[i].symbols.iter().filter(|s| s.kind == Kind::Route)).map(|s| s.name.clone()).take(12).collect();
                    if !routes.is_empty() { let _ = writeln!(a.text, "routes: {}", plain(&routes.join(", "))); }
                }
                let t = self.tests(g, i);
                if !t.is_empty() { let _ = writeln!(a.text, "tests: {}", self.names(g, &t, 6)); }
            }
            "changed" => {
                let v = crate::graph::changed(&g.root);
                a.considered = v.len();
                if v.is_empty() { a.text = "Git reports no uncommitted changes.".into(); }
                for p in v.iter().take(limit.max(20)) { let _ = writeln!(a.text, "{}", plain(p)); a.files.push(p.clone()); }
                if v.len() > a.files.len() { let _ = writeln!(a.text, "and {} more", v.len() - a.files.len()); }
            }
            _ if q.is_empty() => {
                let mut dirs: BTreeMap<String, (usize, u32)> = BTreeMap::new();
                for f in &g.files { let d: Vec<&str> = f.path.split('/').collect(); let e = dirs.entry(d[..(d.len() - 1).min(2)].join("/")).or_default(); e.0 += 1; e.1 += f.lines; }
                let _ = writeln!(a.text, "{} files, {} of them source. Folders (files, source lines):", g.files.len(), g.counts.source);
                let mut d: Vec<_> = dirs.into_iter().collect();
                d.sort_by_key(|x| std::cmp::Reverse((x.1.1, x.1.0)));
                for (k, (n, l)) in d.iter().take(20) { let _ = writeln!(a.text, "{}/ {n}, {l}", if k.is_empty() { "." } else { k }); }
                let mut hubs: Vec<usize> = (0..g.files.len()).filter(|i| !self.used_by[*i].is_empty()).collect();
                hubs.sort_by_key(|i| std::cmp::Reverse(self.used_by[*i].len()));
                if !hubs.is_empty() { let _ = writeln!(a.text, "Most imported:"); }
                for i in hubs.iter().take(12) { let _ = writeln!(a.text, "{} ({} importers)", plain(&g.files[*i].path), self.used_by[*i].len()); a.files.push(g.files[*i].path.clone()); }
                a.considered = g.files.len();
            }
            _ => {
                let hits = self.rank(g, q, near);
                a.considered = hits.len();
                if hits.is_empty() { a.text = format!("Nothing in {} files matches {q:?}. Use Grep for text inside files.", g.files.len()); return a; }
                for (n, h) in hits.iter().take(limit).enumerate() {
                    let f = &g.files[h.file];
                    let mut o = String::new();
                    let ss = self.places(g, h.file, q, 5);
                    let _ = writeln!(o, "{} ({})", plain(&f.path), f.size());
                    if !ss.is_empty() { let _ = writeln!(o, "  {}", ss.iter().map(|s| plain(&mark(s))).collect::<Vec<_>>().join(", ")); }
                    // Relationships only for the best few: the rest can be asked for.
                    if n < 3 {
                        let (uses, by): (Vec<usize>, Vec<usize>) = (f.uses.iter().map(|u| *u as usize).collect(), self.used_by[h.file].iter().map(|u| *u as usize).filter(|u| !is_test(&g.files[*u].path)).collect());
                        if !uses.is_empty() { let _ = writeln!(o, "  imports: {}", self.names(g, &uses, 5)); }
                        if !by.is_empty() { let _ = writeln!(o, "  used by: {}", self.names(g, &by, 5)); }
                        let t = self.tests(g, h.file);
                        if !t.is_empty() { let _ = writeln!(o, "  tests: {}", self.names(g, &t, 3)); }
                    }
                    if n > 0 && a.text.len() + o.len() > budget { break; }
                    a.text += &o;
                    a.symbols += ss.len();
                    a.files.push(f.path.clone());
                }
                if hits.len() > a.files.len() { let _ = writeln!(a.text, "{} weaker matches not shown.", hits.len() - a.files.len()); }
            }
        }
        a
    }
}
