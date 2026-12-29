//! The import graph of a project: which file uses which, and what each one defines. Every file is listed, only source files are read; runs only `git ls-files`.
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::{fs, os::windows::process::CommandExt, process::Command, time::UNIX_EPOCH};

const SOURCES: [&str; 25] = [
    "ts", "tsx", "js", "jsx", "mjs", "cjs", "mts", "cts", "vue", "svelte", "css", "scss", "py", "rs", "go", "java", "kt", "swift", "dart", "c", "h", "cpp", "hpp", "cs", "sql",
];
const SKIP: [&str; 10] = ["node_modules", "target", "dist", "build", "out", "vendor", "coverage", "__pycache__", "venv", ".next"];
/// shortcut: larger repositories show source files first, then the rest by path; raise it when the map stays readable and smooth beyond this.
const MAX_FILES: usize = 4000;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct File {
    pub path: String,
    pub lines: u32,
    pub tokens: u32,
    /// Name and line of each top-level definition.
    pub symbols: Vec<(String, u32)>,
    /// Indices of the files this one imports.
    pub uses: Vec<u32>,
    imports: Vec<String>,
    stamp: (u64, u64),
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Graph { pub root: PathBuf, pub files: Vec<File>, pub total: usize }

fn list(root: &Path) -> Vec<String> {
    let git = Command::new("git").args(["-c", "core.quotepath=off", "ls-files", "-z", "-t", "-co", "--exclude-standard"]).current_dir(root).env("GIT_OPTIONAL_LOCKS", "0").creation_flags(0x0800_0000).output();
    let mut v: Vec<String> = match git {
        Ok(o) if o.status.success() => String::from_utf8_lossy(&o.stdout).split('\0').filter(|l| !l.starts_with("S ")).filter_map(|l| l.get(2..)).map(Into::into).collect(), // S: left out by a sparse checkout
        _ => {
            let (mut v, mut todo) = (vec![], vec![root.to_path_buf()]);
            while let Some(d) = todo.pop() {
                for e in fs::read_dir(d).into_iter().flatten().flatten() {
                    let Ok(t) = e.file_type() else { continue };
                    if t.is_dir() && !e.file_name().to_string_lossy().starts_with('.') { todo.push(e.path()); }
                    else if t.is_file() && let Ok(p) = e.path().strip_prefix(root) { v.push(p.to_string_lossy().replace('\\', "/")); }
                }
                if v.len() > MAX_FILES * 20 { break; }
                todo.retain(|p| !SKIP.contains(&p.file_name().unwrap_or_default().to_string_lossy().as_ref()));
            }
            v
        }
    };
    v.retain(|p| !p.split('/').any(|s| SKIP.contains(&s)));
    v.sort();
    v.dedup();
    v
}

/// Files the map opens. Everything else, such as `.env`, documents and images, is listed by name and size only.
fn source(p: &str) -> bool { SOURCES.contains(&p.rsplit('.').next().unwrap_or("")) && !p.contains(".min.") && !p.ends_with(".d.ts") }

/// The text between the first pair of quotes.
fn quoted(s: &str) -> Option<&str> {
    let i = s.find(['"', '\'', '`'])?;
    let q = s.as_bytes()[i] as char;
    let rest = &s[i + 1..];
    rest.find(q).map(|j| &rest[..j])
}
fn ident(s: &str) -> Option<String> {
    let s: String = s.trim_start().chars().take_while(|c| c.is_alphanumeric() || *c == '_' || *c == '$').collect();
    (!s.is_empty()).then_some(s)
}

fn parse(path: &str, text: &str) -> (Vec<String>, Vec<(String, u32)>) {
    let ext = path.rsplit('.').next().unwrap_or("");
    let (mut imports, mut symbols) = (vec![], vec![]);
    let words: &[&str] = match ext {
        "py" => &["def ", "class ", "async def "],
        "rs" => &["fn ", "struct ", "enum ", "trait ", "type ", "const ", "static ", "macro_rules! "],
        "go" => &["func ", "type "],
        "css" | "scss" | "sql" | "h" | "c" => &[],
        _ => &["function* ", "function ", "class ", "interface ", "enum ", "type ", "const ", "let ", "struct ", "protocol ", "fun ", "func ", "object ", "record "],
    };
    for (n, line) in text.lines().enumerate() {
        if line.len() > 2000 { continue; }
        let t = line.trim_start();
        match ext {
            "py" => {
                if let Some(r) = t.strip_prefix("from ") && let Some((m, names)) = r.split_once(" import ") {
                    let m = m.trim();
                    imports.push(m.to_string());
                    // `from . import x` and `from pkg import module` name modules on the right.
                    for w in names.trim_matches(['(', ')']).split(',') { if let Some(w) = ident(w) { imports.push(if m.ends_with('.') { format!("{m}{w}") } else { format!("{m}.{w}") }); } }
                } else if let Some(r) = t.strip_prefix("import ") { imports.extend(r.split(',').filter_map(|w| w.split_whitespace().next()).map(Into::into)); }
            }
            "rs" => {
                let u = t.strip_prefix("pub ").or_else(|| t.strip_prefix("pub(crate) ")).unwrap_or(t);
                if let Some(m) = u.strip_prefix("mod ").and_then(|r| r.strip_suffix(';')) { imports.push(format!("mod {m}")); }
                else if let Some(r) = u.strip_prefix("use crate::") { imports.extend(r.trim_start_matches('{').split(',').filter_map(ident).map(|m| format!("crate {m}"))); }
            }
            "go" | "java" | "kt" | "swift" | "cs" | "sql" => {}
            _ => {
                let at = ["from ", "from\"", "from'", "import ", "import(", "import\"", "import'", "require(", "@use ", "#include "].iter().find_map(|k| t.find(k).map(|i| &t[i..]));
                if let Some(q) = at.and_then(quoted) { imports.push(q.to_string()); }
            }
        }
        // Top-level definitions only: they start at the margin.
        if t.len() == line.len() && symbols.len() < 200 {
            let mut u = t;
            for p in ["export ", "default ", "declare ", "public ", "pub(crate) ", "pub ", "abstract ", "final ", "data ", "sealed ", "async ", "unsafe ", "static "] { u = u.strip_prefix(p).unwrap_or(u); }
            if let Some(name) = words.iter().find_map(|w| u.strip_prefix(w)) {
                let name = if ext == "go" && name.starts_with('(') { name.split_once(')').map_or(name, |x| x.1) } else { name };
                if let Some(id) = ident(name) { symbols.push((id, n as u32 + 1)); }
            }
        }
    }
    (imports, symbols)
}

fn parent(p: &str) -> &str { p.rsplit_once('/').map_or("", |x| x.0) }
fn join(dir: &str, rel: &str) -> String {
    let mut v: Vec<&str> = dir.split('/').filter(|s| !s.is_empty()).collect();
    for s in rel.split('/') { match s { "" | "." => {} ".." => { v.pop(); } s => v.push(s) } }
    v.join("/")
}

struct Resolver<'a> { by: HashMap<&'a str, u32>, packages: Vec<(String, String)> }
impl Resolver<'_> {
    fn exact(&self, p: &str) -> Option<u32> {
        if let Some(i) = self.by.get(p) { return Some(*i); }
        // TypeScript imports may name the compiled `.js` file.
        let stem = p.strip_suffix(".js").or(p.strip_suffix(".jsx")).or(p.strip_suffix(".mjs")).unwrap_or(p);
        ["ts", "tsx", "js", "jsx", "mjs", "vue", "svelte", "css", "scss", "dart", "py", "rs"].iter().find_map(|e| self.by.get(format!("{stem}.{e}").as_str()))
            .or_else(|| ["index.ts", "index.tsx", "index.js", "index.jsx", "index.mjs", "__init__.py", "mod.rs"].iter().find_map(|e| self.by.get(format!("{p}/{e}").trim_start_matches('/')))).copied()
    }
    fn find(&self, from: &str, spec: &str) -> Option<u32> {
        let dir = parent(from);
        let ups = || std::iter::successors(Some(dir), |d| (!d.is_empty()).then(|| parent(d)));
        if from.ends_with(".rs") {
            let stem = from.rsplit('/').next()?.trim_end_matches(".rs");
            if let Some(m) = spec.strip_prefix("mod ") { return self.exact(&join(if matches!(stem, "main" | "lib" | "mod") { dir } else { from.trim_end_matches(".rs") }, m)); }
            let m = spec.strip_prefix("crate ")?;
            return ups().find(|d| self.by.contains_key(join(d, "main.rs").as_str()) || self.by.contains_key(join(d, "lib.rs").as_str())).and_then(|d| self.exact(&join(d, m)));
        }
        if from.ends_with(".py") {
            let dots = spec.chars().take_while(|c| *c == '.').count();
            let rest = spec[dots..].replace('.', "/");
            if dots > 0 { return self.exact(&join(ups().nth(dots - 1)?, &rest)); }
            return ups().find_map(|d| self.exact(&join(d, &rest)));
        }
        if spec.starts_with('.') { return self.exact(&join(dir, spec)); }
        if let Some(r) = spec.strip_prefix("@/").or(spec.strip_prefix("~/")) { return ups().find_map(|d| self.exact(&join(d, r)).or_else(|| self.exact(&join(d, &format!("src/{r}"))))); }
        if let Some((name, at)) = self.packages.iter().find(|(n, _)| spec == n || spec.strip_prefix(n.as_str()).is_some_and(|r| r.starts_with('/'))) {
            let rest = spec[name.len()..].trim_start_matches('/');
            return [format!("src/{rest}"), rest.to_string(), "src/index".into()].iter().find_map(|r| self.exact(&join(at, r)));
        }
        // CSS, C and Dart write paths beside the file without a leading dot.
        matches!(from.rsplit('.').next(), Some("css" | "scss" | "c" | "h" | "cpp" | "hpp" | "dart")).then(|| self.exact(&join(dir, spec))).flatten()
    }
}

/// Build the graph, reusing what `old` already parsed for files whose size and time are unchanged.
pub fn build(root: &Path, old: Graph) -> Graph {
    let mut paths = list(root);
    let total = paths.len();
    if total > MAX_FILES { paths.sort_by_key(|p| !source(p)); paths.truncate(MAX_FILES); paths.sort(); }
    let mut known: HashMap<String, File> = if old.root == root { old.files.into_iter().map(|f| (f.path.clone(), f)).collect() } else { HashMap::new() };
    let jobs: Vec<(String, Option<File>)> = paths.into_iter().map(|p| { let o = known.remove(&p); (p, o) }).collect();
    let mut files: Vec<File> = std::thread::scope(|s| {
        let hs: Vec<_> = jobs.chunks(jobs.len().div_ceil(6).max(1)).map(|c| s.spawn(move || c.iter().filter_map(|(p, o)| {
            let full = root.join(p);
            let m = fs::metadata(&full).ok().filter(|m| m.is_file())?;
            let stamp = (m.len(), m.modified().ok()?.duration_since(UNIX_EPOCH).ok()?.as_millis() as u64);
            if let Some(o) = o.as_ref().filter(|o| o.stamp == stamp) { return Some(File { uses: vec![], ..o.clone() }); }
            if !source(p) || m.len() > 600_000 { return Some(File { path: p.clone(), stamp, ..File::default() }); }
            let text = String::from_utf8_lossy(&fs::read(full).ok()?).into_owned();
            let (imports, symbols) = parse(p, &text);
            Some(File { path: p.clone(), lines: text.lines().count() as u32, tokens: (m.len() / 4) as u32, symbols, uses: vec![], imports, stamp })
        }).collect::<Vec<_>>())).collect();
        hs.into_iter().flat_map(|h| h.join().unwrap_or_default()).collect()
    });
    let mut dirs: HashSet<String> = HashSet::new();
    for f in &files { let mut d = parent(&f.path); while !d.is_empty() && dirs.insert(d.into()) { d = parent(d); } }
    let mut packages: Vec<(String, String)> = dirs.into_iter().filter_map(|d| {
        let v: serde_json::Value = serde_json::from_slice(&fs::read(root.join(&d).join("package.json")).ok()?).ok()?;
        Some((v["name"].as_str()?.to_string(), d))
    }).collect();
    packages.sort_by_key(|p| std::cmp::Reverse(p.0.len()));
    let uses: Vec<Vec<u32>> = {
        let r = Resolver { by: files.iter().enumerate().map(|(i, f)| (f.path.as_str(), i as u32)).collect(), packages };
        files.iter().enumerate().map(|(i, f)| { let mut v: Vec<u32> = f.imports.iter().filter_map(|s| r.find(&f.path, s)).filter(|t| *t != i as u32).collect(); v.sort_unstable(); v.dedup(); v }).collect()
    };
    for (f, u) in files.iter_mut().zip(uses) { f.uses = u; }
    Graph { root: root.into(), files, total }
}

fn cache_name(root: &Path) -> String {
    // FNV-1a: short and stable between versions of the program.
    let h = crate::core::norm(&root.to_string_lossy()).bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3));
    format!("graphs/{h:016x}.json")
}
/// The current graph; only changed files are read again.
pub fn open(root: &Path) -> Graph {
    let name = cache_name(root);
    let old: Graph = crate::core::load(&name);
    let new = build(root, old.clone());
    if new != old { let _ = crate::core::save(&name, &new); }
    new
}

impl File {
    /// Lines for files the map has read, otherwise the size on disk.
    pub fn size(&self) -> String {
        match self.stamp.0 { _ if self.lines > 0 => format!("{} lines", self.lines), b if b < 1000 => format!("{b} bytes"), b if b < 1_000_000 => format!("{} KB", b / 1000), b => format!("{:.1} MB", b as f64 / 1e6) }
    }
}
impl Graph {
    pub fn used_by(&self) -> Vec<Vec<u32>> {
        let mut v = vec![vec![]; self.files.len()];
        for (i, f) in self.files.iter().enumerate() { for u in &f.uses { v[*u as usize].push(i as u32); } }
        v
    }

    /// Files that fit a question, best first: exact definitions, then names, then folders.
    pub fn search(&self, q: &str) -> Vec<(u32, usize)> {
        let ws: Vec<String> = q.split(|c: char| !(c.is_alphanumeric() || matches!(c, '_' | '$' | '.' | '/' | '-'))).filter(|w| w.len() > 1).map(str::to_lowercase).collect();
        let mut v: Vec<(u32, usize)> = self.files.iter().enumerate().filter_map(|(i, f)| {
            let p = f.path.to_lowercase();
            let name = p.rsplit('/').next().unwrap_or(&p);
            let s: u32 = ws.iter().map(|w| {
                let sym = f.symbols.iter().map(|s| { let s = s.0.to_lowercase(); if s == *w { 12 } else if s.contains(w.as_str()) { 4 } else { 0 } }).max().unwrap_or(0);
                sym + if p == *w { 20 } else if name.contains(w.as_str()) { 5 } else if p.contains(w.as_str()) { 2 } else { 0 }
            }).sum();
            (s > 0).then_some((s, i))
        }).collect();
        v.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| self.files[a.1].path.len().cmp(&self.files[b.1].path.len())));
        v
    }

    /// The answer Claude gets: short, with file:line, never source text.
    pub fn answer(&self, q: &str) -> String {
        use std::fmt::Write;
        let by = self.used_by();
        let names = |v: &[u32], n: usize| {
            let mut s = v.iter().take(n).map(|i| self.files[*i as usize].path.as_str()).collect::<Vec<_>>().join(", ");
            if v.len() > n { let _ = write!(s, " and {} more", v.len() - n); }
            s
        };
        let mut o = String::new();
        if q.trim().is_empty() {
            let mut dirs: BTreeMap<String, (usize, u32)> = BTreeMap::new();
            for f in &self.files { let d = f.path.split('/').take(2).collect::<Vec<_>>(); let e = dirs.entry(if d.len() > 1 && f.path.matches('/').count() > 1 { d.join("/") } else { parent(&f.path).into() }).or_default(); e.0 += 1; e.1 += f.lines; }
            let _ = writeln!(o, "{} files{}. Folders (files, lines):", self.total, if self.total > self.files.len() { format!(", {} mapped", self.files.len()) } else { String::new() });
            let mut d: Vec<_> = dirs.into_iter().collect();
            d.sort_by_key(|x| std::cmp::Reverse(x.1.0));
            for (k, (n, l)) in d.iter().take(20) { let _ = writeln!(o, "{}/ {n}, {l}", if k.is_empty() { "." } else { k }); }
            let mut hubs: Vec<usize> = (0..self.files.len()).filter(|i| !by[*i].is_empty()).collect();
            hubs.sort_by_key(|i| std::cmp::Reverse(by[*i].len()));
            let _ = writeln!(o, "Most imported:");
            for i in hubs.iter().take(12) { let _ = writeln!(o, "{} ({} importers)", self.files[*i].path, by[*i].len()); }
            return o;
        }
        let hits = self.search(q);
        if hits.is_empty() { return format!("No file or top-level definition matches \"{}\" in {} mapped files. The map knows names, not file contents: use Grep for text.", q.trim(), self.files.len()); }
        let ws: Vec<String> = q.split_whitespace().map(str::to_lowercase).collect();
        for (_, i) in hits.iter().take(8) {
            let f = &self.files[*i];
            let _ = writeln!(o, "{} ({})", f.path, f.size());
            let mut sy: Vec<_> = f.symbols.iter().map(|s| (!ws.iter().any(|w| s.0.to_lowercase().contains(w.as_str())), s)).collect();
            sy.sort_by_key(|s| s.0);
            if !sy.is_empty() { let _ = writeln!(o, "  defines: {}{}", sy.iter().take(12).map(|(_, (n, l))| format!("{n}:{l}")).collect::<Vec<_>>().join(", "), if sy.len() > 12 { format!(" and {} more", sy.len() - 12) } else { String::new() }); }
            if !f.uses.is_empty() { let _ = writeln!(o, "  imports: {}", names(&f.uses, 6)); }
            if !by[*i].is_empty() { let _ = writeln!(o, "  used by: {}", names(&by[*i], 6)); }
        }
        if hits.len() > 8 { let _ = writeln!(o, "{} weaker matches not shown.", hits.len() - 8); }
        o
    }

    /// Folders as clusters: the largest are divided into their subfolders while the map stays readable.
    fn clusters(&self) -> Vec<(String, Vec<usize>)> {
        const MOST: usize = 22;
        let mut done: Vec<(String, Vec<usize>)> = vec![];
        let mut open = vec![(String::new(), (0..self.files.len()).collect::<Vec<_>>())];
        while let Some(k) = (0..open.len()).max_by_key(|k| open[*k].1.len()) {
            let (dir, files) = open.swap_remove(k);
            let mut parts: BTreeMap<String, Vec<usize>> = BTreeMap::new();
            for i in &files {
                let rest = self.files[*i].path[dir.len()..].trim_start_matches('/');
                parts.entry(rest.split_once('/').map_or(dir.clone(), |x| join(&dir, x.0))).or_default().push(*i);
            }
            let own = parts.remove(&dir);
            let more = parts.len() + own.is_some() as usize;
            if parts.is_empty() || (more > 1 && (files.len() < 10 || done.len() + open.len() + more > MOST)) { done.push((dir, files)); continue; }
            open.extend(parts);
            if let Some(f) = own { done.push((dir, f)); }
        }
        done.sort();
        done
    }

    /// A place in the unit ball for each file, and each folder's name, centre and radius. Folders that import each
    /// other sit close; the files most others depend on sit in the middle of theirs. Same input, same picture.
    pub fn layout(&self) -> (Vec<[f32; 3]>, Vec<(String, [f32; 3], f32)>) {
        let ball = |i: usize, n: usize| { let y = 1. - 2. * (i as f32 + 0.5) / n.max(1) as f32; let (r, a) = ((1. - y * y).sqrt(), i as f32 * 2.399_963); [r * a.cos(), y, r * a.sin()] };
        let len = |v: [f32; 3]| (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
        let (n, by, mut groups) = (self.files.len(), self.used_by(), self.clusters());
        let g = groups.len();
        let mut of = vec![0; n];
        for (k, (_, m)) in groups.iter().enumerate() { for i in m { of[*i] = k; } }
        let mut pull = vec![vec![0f32; g]; g];
        for (i, f) in self.files.iter().enumerate() { for u in &f.uses { let (a, b) = (of[i], of[*u as usize]); if a != b { pull[a][b] += 1.; pull[b][a] += 1.; } } }
        let r: Vec<f32> = groups.iter().map(|m| 0.05 + 0.46 * (m.1.len() as f32 / n as f32).cbrt()).collect();
        let mut c: Vec<[f32; 3]> = (0..g).map(|k| if g > 1 { ball(k, g).map(|v| v * 1.1) } else { [0.; 3] }).collect();
        for _ in 0..240 {
            for a in 0..g {
                let mut d = c[a].map(|v| -v * 0.012);
                for b in (0..g).filter(|b| *b != a) {
                    let v = [c[a][0] - c[b][0], c[a][1] - c[b][1], c[a][2] - c[b][2]];
                    let l = len(v).max(1e-3);
                    let room = r[a] + r[b] + 0.30;
                    let f = if l < room { (room - l) * 0.35 } else { -(l - room) * 0.02 * (1. + pull[a][b]).ln().min(3.) } / l;
                    for x in 0..3 { d[x] += v[x] * f; }
                }
                for x in 0..3 { c[a][x] += d[x]; }
            }
        }
        let far = (0..g).map(|k| len(c[k]) + r[k]).fold(1e-3, f32::max);
        let mut p = vec![[0f32; 3]; n];
        for (k, (_, m)) in groups.iter_mut().enumerate() {
            m.sort_by_key(|i| (std::cmp::Reverse(by[*i].len()), *i));
            for (j, i) in m.iter().enumerate() {
                let (b, out) = (ball(j, m.len()), r[k] * ((j as f32 + 0.5) / m.len() as f32).cbrt());
                for x in 0..3 { p[*i][x] = (c[k][x] + b[x] * out) / far; }
            }
        }
        (p, groups.into_iter().enumerate().map(|(k, (name, _))| (name, c[k].map(|v| v / far), r[k] / far)).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn at(files: &[(&str, &str)]) -> (PathBuf, Graph) {
        let d = std::env::temp_dir().join(format!("skill-deck-graph-{}-{}", std::process::id(), files.len()));
        let _ = fs::remove_dir_all(&d);
        for (p, t) in files { let f = d.join(p); fs::create_dir_all(f.parent().unwrap()).unwrap(); fs::write(f, t).unwrap(); }
        let g = build(&d, Graph::default());
        (d, g)
    }
    fn uses(g: &Graph, p: &str) -> Vec<String> { let f = g.files.iter().find(|f| f.path == p).unwrap_or_else(|| panic!("{p} missing")); f.uses.iter().map(|u| g.files[*u as usize].path.clone()).collect() }
    #[test] fn resolves_each_language() {
        let (d, g) = at(&[
            ("app/page.tsx", "import {\n  Card,\n} from \"@/components/card\"\nimport { x } from '@acme/util'\nexport default function Page() {}"), ("components/card.tsx", "import './card.css'\nexport const Card = 1"), ("components/card.css", ""),
            ("packages/util/package.json", "{\"name\":\"@acme/util\"}"), ("packages/util/src/index.ts", "export * from './deep.js'"), ("packages/util/src/deep.ts", ""), ("node_modules/x/index.js", ""),
            ("py/pkg/__init__.py", ""), ("py/pkg/a.py", "from . import b\nfrom pkg.c import D\nclass A: pass"), ("py/pkg/b.py", ""), ("py/pkg/c.py", ""),
            ("r/src/main.rs", "mod one;\nuse crate::two::T;"), ("r/src/one.rs", ""), ("r/src/two/mod.rs", "pub struct T;"),
        ]);
        assert_eq!(uses(&g, "app/page.tsx"), ["components/card.tsx", "packages/util/src/index.ts"]);
        assert_eq!(uses(&g, "components/card.tsx"), ["components/card.css"]);
        assert_eq!(uses(&g, "packages/util/src/index.ts"), ["packages/util/src/deep.ts"]);
        assert_eq!(uses(&g, "py/pkg/a.py"), ["py/pkg/__init__.py", "py/pkg/b.py", "py/pkg/c.py"]);
        assert_eq!(uses(&g, "r/src/main.rs"), ["r/src/one.rs", "r/src/two/mod.rs"]);
        assert!(!g.files.iter().any(|f| f.path.contains("node_modules")));
        let a = g.answer("Card");
        assert!(a.starts_with("components/card.tsx") && a.contains("Card:2") && a.contains("used by: app/page.tsx"), "{a}");
        // Unchanged files are reused, changed ones are read again.
        assert_eq!(build(&d, g.clone()), g);
        fs::write(d.join("components/card.tsx"), "export const Renamed = 1").unwrap();
        assert!(build(&d, g).answer("Renamed").contains("Renamed:1"));
        let _ = fs::remove_dir_all(d);
    }
    #[test] fn lists_every_file_and_reads_only_source() {
        let (d, g) = at(&[("REPORT.md", "import './a'"), (".env", "KEY=1\nB=2"), ("a.ts", "import d from './data.json'"), ("data.json", "{}"), ("node_modules/x.md", "")]);
        assert_eq!(g.files.iter().map(|f| f.path.as_str()).collect::<Vec<_>>(), [".env", "REPORT.md", "a.ts", "data.json"]);
        assert!(g.files.iter().all(|f| f.path == "a.ts" || (f.lines == 0 && f.imports.is_empty() && f.symbols.is_empty())));
        assert_eq!(uses(&g, "a.ts"), ["data.json"]);
        assert!(g.answer("report").starts_with("REPORT.md (12 bytes)"), "{}", g.answer("report"));
        let _ = fs::remove_dir_all(d);
    }
    #[test] fn layout_is_stable_and_bounded() {
        let (d, g) = at(&[("a.ts", "import './b'"), ("b.ts", ""), ("c/d.ts", "")]);
        let (p, folders) = g.layout();
        assert_eq!((p.clone(), folders.clone()), g.layout());
        assert_eq!(folders.iter().map(|f| f.0.as_str()).collect::<Vec<_>>(), [""]); // a handful of files stays one cluster
        assert!(p.iter().flatten().all(|v| v.is_finite() && v.abs() <= 1.0001));
        let _ = fs::remove_dir_all(d);
    }
    /// Real repositories, from SKILL_DECK_TEST_REPOS (separated by `;`); run with `--ignored`.
    #[test] #[ignore] fn real_graphs() {
        for r in std::env::var("SKILL_DECK_TEST_REPOS").unwrap_or_default().split(';').filter(|r| !r.is_empty()) {
            let t = std::time::Instant::now(); let g = build(Path::new(r), Graph::default()); let a = t.elapsed();
            let t = std::time::Instant::now(); let g2 = build(Path::new(r), g.clone()); let b = t.elapsed(); assert_eq!(g.files.len(), g2.files.len());
            let t = std::time::Instant::now(); g.layout(); let c = t.elapsed();
            let e: usize = g.files.iter().map(|f| f.uses.len()).sum();
            let missed: Vec<&String> = g.files.iter().flat_map(|f| f.imports.iter()).filter(|i| i.starts_with('.') || i.starts_with("@/")).collect();
            println!("{r}: {} of {} files, {e} links ({} local imports), first {a:?}, again {b:?}, layout {c:?}, overview {} bytes", g.files.len(), g.total, missed.len(), g.answer("").len());
        }
    }
}
