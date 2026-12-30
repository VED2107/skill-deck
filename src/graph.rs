//! The index of a project: every file, and for source files what each defines, imports and is about. The map draws it and Claude searches it.
//! Every file is listed; only source files are read; the only program it runs is `git ls-files`.
use crate::parse::{self, Symbol};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed};
use std::{fs, os::windows::process::CommandExt, process::Command, time::UNIX_EPOCH};

/// Raised when the stored form or the scanner changes, so an old index is built again instead of trusted.
const VERSION: u32 = 2;
const SOURCES: [&str; 25] = [
    "ts", "tsx", "js", "jsx", "mjs", "cjs", "mts", "cts", "vue", "svelte", "css", "scss", "py", "rs", "go", "java", "kt", "swift", "dart", "c", "h", "cpp", "hpp", "cs", "sql",
];
const DEPENDENCIES: [&str; 8] = ["node_modules", "vendor", "venv", ".venv", "site-packages", "Pods", "bower_components", ".yarn"];
const OUTPUT: [&str; 16] = ["target", "dist", "build", "out", "coverage", "__pycache__", ".next", ".nuxt", ".turbo", ".cache", ".gradle", ".dart_tool", ".svelte-kit", ".pytest_cache", ".mypy_cache", ".output"];
/// Larger source files are almost always generated or data.
const LARGEST: u64 = 600_000;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Role { Source, #[default] Asset, /** Listed by name only: it may hold a secret. */ Restricted, Generated, Dependency, /** A link or junction. It is never followed. */ Link }

/// How much of the disk belongs to the index.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Reach { Source, #[default] Project, Generated, Dependencies, Everything }
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Rules { pub reach: Reach, /** Folders or files left out: a path from the project folder, a name, or `*.ending`. */ pub exclude: Vec<String> }
impl Rules {
    fn drops(&self, p: &str) -> bool {
        self.exclude.iter().map(|e| e.trim().trim_matches('/')).filter(|e| !e.is_empty()).any(|e| match e.strip_prefix('*') {
            Some(end) => p.ends_with(end),
            None => p == e || p.strip_prefix(e).is_some_and(|r| r.starts_with('/')) || !e.contains('/') && p.split('/').any(|s| s == e),
        })
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct File {
    pub path: String,
    pub role: Role,
    pub lines: u32,
    pub tokens: u32,
    pub symbols: Vec<Symbol>,
    /// Indices of the files this one imports.
    pub uses: Vec<u32>,
    /// Imports that name a file of this project which is not there.
    pub broken: Vec<String>,
    imports: Vec<String>,
    /// Hashes of the words in the text, with how often each occurs.
    pub words: Vec<(u32, u8)>,
    /// Size, and time of the last change in milliseconds.
    pub stamp: (u64, u64),
}
/// What was found, counted while listing.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Counts { pub source: usize, pub restricted: usize, pub links: usize, /** Folders and files left out because git ignores them or they hold dependencies or output. */ pub left_out: usize, pub unreadable: usize }
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Graph { version: u32, pub root: PathBuf, pub rules: Rules, pub files: Vec<File>, pub counts: Counts }

/// Shared with whoever waits for a build.
#[derive(Default)]
pub struct Progress { pub done: AtomicUsize, pub total: AtomicUsize, pub stop: AtomicBool }

fn git(root: &Path, args: &[&str]) -> Option<String> {
    let o = Command::new("git").args(["-c", "core.quotepath=off", "-c", "core.longpaths=true", "-c", "core.fsmonitor=false"]).args(args).current_dir(root).env("GIT_OPTIONAL_LOCKS", "0").creation_flags(0x0800_0000).output().ok()?;
    o.status.success().then(|| String::from_utf8_lossy(&o.stdout).into_owned())
}
/// Files with uncommitted changes, as git reports them.
pub fn changed(root: &Path) -> Vec<String> {
    let Some(s) = git(root, &["status", "--porcelain", "-z", "--no-renames", "-uall"]) else { return vec![] };
    s.split('\0').filter_map(|l| l.get(3..)).map(Into::into).collect()
}

fn role(p: &str) -> Role {
    let name = p.rsplit('/').next().unwrap_or(p).to_lowercase();
    let ext = name.rsplit_once('.').map_or("", |x| x.1);
    let secret = (name.starts_with(".env") && !["example", "sample", "template"].contains(&ext)) || matches!(ext, "pem" | "key" | "pfx" | "p12" | "jks" | "keystore" | "kdbx" | "ppk" | "asc" | "crt" | "cer" | "der")
        || matches!(name.as_str(), ".npmrc" | ".pypirc" | ".netrc" | "_netrc" | ".git-credentials" | ".htpasswd" | "id_rsa" | "id_dsa" | "id_ecdsa" | "id_ed25519" | "auth.json" | "token.json" | "tokens.json")
        || (matches!(ext, "json" | "yaml" | "yml" | "toml" | "ini" | "txt" | "xml" | "") && ["credential", "secret", "service-account", "service_account"].iter().any(|w| name.contains(w)));
    if secret { return Role::Restricted; }
    let folders = || p.split('/').rev().skip(1);
    if folders().any(|s| DEPENDENCIES.contains(&s)) { return Role::Dependency; }
    if folders().any(|s| OUTPUT.contains(&s)) { return Role::Generated; }
    if SOURCES.contains(&ext) && !name.contains(".min.") && !name.ends_with(".d.ts") { Role::Source } else { Role::Asset }
}

/// Whether a change at this path can matter: not in git's own folder, in dependencies or in build output.
pub fn watched(p: &str) -> bool { !p.is_empty() && !p.split('/').any(|s| s == ".git" || DEPENDENCIES.contains(&s) || OUTPUT.contains(&s)) }

/// Every file below `root` that the rules cover, with its role. Links are listed, never followed.
fn list(root: &Path, rules: &Rules, counts: &mut Counts) -> Vec<(String, Role)> {
    let mut v: Vec<(String, Role)> = vec![];
    // Folders still to look at, and whether git answers for them.
    let mut todo: Vec<String> = vec![String::new()];
    let wide = rules.reach > Reach::Project;
    while let Some(at) = todo.pop() {
        let dir = if at.is_empty() { root.to_path_buf() } else { root.join(&at) };
        let full = |p: &str| if at.is_empty() { p.to_string() } else { format!("{at}/{p}") };
        let own = dir.join(".git").exists() || (at.is_empty() && git(&dir, &["rev-parse", "--is-inside-work-tree"]).is_some_and(|s| s.trim() == "true"));
        // What git tracks belongs to the project, whatever its folder is called.
        let mut tracked: HashSet<String> = HashSet::new();
        if own && let Some(s) = git(&dir, &["ls-files", "-z", "-t", "-co", "--exclude-standard"]) {
            for l in s.split('\0') {
                let Some(p) = l.get(2..) else { continue };
                match &l[..1] {
                    "S" => {} // left out by a sparse checkout
                    "?" if p.ends_with('/') => todo.push(full(p.trim_end_matches('/'))), // a repository inside this one
                    "?" => { let r = role(p); if matches!(r, Role::Dependency | Role::Generated) { counts.left_out += 1; } else if !wide { v.push((full(p), r)); } }
                    _ => { let r = role(p); let p = full(p); if wide { tracked.insert(p.clone()); } v.push((p.clone(), if matches!(r, Role::Generated) { role(p.rsplit('/').next().unwrap_or("")) } else { r })); }
                }
            }
            if !wide {
                counts.left_out += git(&dir, &["ls-files", "-z", "-o", "-i", "--exclude-standard", "--directory"]).map_or(0, |s| s.split('\0').filter(|l| !l.is_empty()).count());
                continue;
            }
        }
        let mut walk = vec![at.clone()];
        while let Some(d) = walk.pop() {
            let Ok(entries) = fs::read_dir(root.join(&d)) else { counts.unreadable += 1; continue };
            for e in entries.flatten() {
                let name = e.file_name().to_string_lossy().into_owned();
                let p = if d.is_empty() { name.clone() } else { format!("{d}/{name}") };
                let Ok(t) = e.file_type() else { counts.unreadable += 1; continue };
                if t.is_symlink() { v.push((p, Role::Link)); }
                else if t.is_dir() {
                    if name == ".git" || rules.drops(&p) { continue; }
                    let r = if DEPENDENCIES.contains(&name.as_str()) { Role::Dependency } else if OUTPUT.contains(&name.as_str()) { Role::Generated } else { Role::Asset };
                    if r == Role::Dependency && rules.reach < Reach::Dependencies || r == Role::Generated && !wide { counts.left_out += 1; continue; }
                    if !wide && e.path().join(".git").exists() { todo.push(p); } else { walk.push(p); }
                } else if !tracked.contains(&p) { let r = role(&p); v.push((p, r)); }
            }
        }
    }
    v.retain(|(p, r)| !rules.drops(p) && (rules.reach != Reach::Source || *r == Role::Source));
    v.sort_unstable();
    v.dedup_by(|a, b| a.0 == b.0);
    v
}

fn parent(p: &str) -> &str { p.rsplit_once('/').map_or("", |x| x.0) }
fn join(dir: &str, rel: &str) -> String {
    let mut v: Vec<&str> = dir.split('/').filter(|s| !s.is_empty()).collect();
    for s in rel.split('/') { match s { "" | "." => {} ".." => { v.pop(); } s => v.push(s) } }
    v.join("/")
}
fn ups(dir: &str) -> impl Iterator<Item = &str> { std::iter::successors(Some(dir), |d| (!d.is_empty()).then(|| parent(d))) }

/// JSON as configuration files write it: with comments and trailing commas.
fn relaxed(text: &str) -> Option<serde_json::Value> {
    let (mut o, mut c, mut quoted) = (String::with_capacity(text.len()), text.trim_start_matches('\u{feff}').chars().peekable(), false);
    while let Some(x) = c.next() {
        match x {
            '\\' if quoted => { o.push(x); o.extend(c.next()); continue; }
            '"' => quoted = !quoted,
            '/' if !quoted && c.peek() == Some(&'/') => { while c.peek().is_some_and(|x| *x != '\n') { c.next(); } continue; }
            '/' if !quoted && c.peek() == Some(&'*') => { c.next(); let mut p = ' '; for x in c.by_ref() { if p == '*' && x == '/' { break; } p = x; } continue; }
            '}' | ']' if !quoted => { let t = o.trim_end().len(); if o[..t].ends_with(',') { o.truncate(t - 1); } }
            _ => {}
        }
        o.push(x);
    }
    serde_json::from_str(&o).ok()
}

enum Import { Files(Vec<u32>), Missing, Outside }
/// Turns what a file imports into files of this project, with the project's own configuration.
struct Resolver<'a> {
    by: HashMap<&'a str, u32>,
    /// Files by name, for languages that import by package path.
    named: HashMap<&'a str, Vec<u32>>,
    files: &'a [File],
    /// Name and folder of each workspace package, longest name first; the same for Go modules, crates and Dart packages.
    packages: Vec<(String, String)>, go: Vec<(String, String)>, crates: Vec<(String, String)>, dart: Vec<(String, String)>,
    /// `paths` of each tsconfig: the folder it governs, then pattern start, pattern end and targets.
    aliases: Vec<(String, Vec<(String, String, Vec<String>)>)>,
}
impl<'a> Resolver<'a> {
    fn new(root: &Path, files: &'a [File]) -> Self {
        let mut r = Resolver { by: HashMap::with_capacity(files.len()), named: HashMap::new(), files, packages: vec![], go: vec![], crates: vec![], dart: vec![], aliases: vec![] };
        let read = |p: &str| fs::metadata(root.join(p)).ok().filter(|m| m.len() < 400_000).and_then(|_| fs::read_to_string(root.join(p)).ok());
        for (i, f) in files.iter().enumerate() {
            r.by.insert(&f.path, i as u32);
            let name = f.path.rsplit('/').next().unwrap_or("");
            if matches!(name.rsplit('.').next(), Some("java" | "kt" | "h" | "hpp" | "go")) { r.named.entry(name).or_default().push(i as u32); }
            if f.role == Role::Dependency { continue; }
            let dir = parent(&f.path).to_string();
            let line = |t: &str, k: &str| t.lines().find_map(|l| l.strip_prefix(k).map(|v| v.trim().trim_matches(['=', ' ', '"', '\'']).to_string()));
            match name {
                "package.json" => if let Some(n) = read(&f.path).and_then(|t| relaxed(&t)).and_then(|v| Some(v["name"].as_str()?.to_string())) { r.packages.push((n, dir)); },
                "go.mod" => if let Some(n) = read(&f.path).and_then(|t| line(&t, "module ")) { r.go.push((n, dir)); },
                "Cargo.toml" => if let Some(n) = read(&f.path).and_then(|t| line(t.split("[package]").nth(1)?, "name")) { r.crates.push((n.replace('-', "_"), dir)); },
                "pubspec.yaml" => if let Some(n) = read(&f.path).and_then(|t| line(&t, "name:")) { r.dart.push((n, dir)); },
                "tsconfig.json" | "jsconfig.json" => {
                    let (mut at, mut left) = (f.path.clone(), 4);
                    // Settings can come from another file of the project.
                    while left > 0 && let Some(v) = read(&at).and_then(|t| relaxed(&t)) {
                        left -= 1;
                        let here = parent(&at).to_string();
                        if let Some(paths) = v["compilerOptions"]["paths"].as_object() {
                            let base = join(&here, v["compilerOptions"]["baseUrl"].as_str().unwrap_or("."));
                            r.aliases.push((dir.clone(), paths.iter().map(|(k, t)| { let (a, b) = k.split_once('*').unwrap_or((k, "\0")); (a.into(), b.into(), t.as_array().into_iter().flatten().filter_map(|t| t.as_str()).map(|t| if t.starts_with('.') || !base.is_empty() { join(&base, t) } else { t.into() }).collect()) }).collect()));
                            break;
                        }
                        match v["extends"].as_str().filter(|e| e.starts_with('.')) { Some(e) => at = join(&here, &if e.ends_with(".json") { e.to_string() } else { format!("{e}.json") }), None => break }
                    }
                }
                _ => {}
            }
        }
        for v in [&mut r.packages, &mut r.go, &mut r.crates, &mut r.dart] { v.sort_by_key(|p| std::cmp::Reverse(p.0.len())); }
        r.aliases.sort_by_key(|a| std::cmp::Reverse(a.0.len()));
        r
    }
    fn exact(&self, p: &str) -> Option<u32> {
        if let Some(i) = self.by.get(p) { return Some(*i); }
        // TypeScript imports may name the compiled `.js` file.
        let stem = p.strip_suffix(".js").or(p.strip_suffix(".jsx")).or(p.strip_suffix(".mjs")).unwrap_or(p);
        ["ts", "tsx", "js", "jsx", "mjs", "cjs", "mts", "d.ts", "vue", "svelte", "css", "scss", "dart", "py", "rs"].iter().find_map(|e| self.by.get(format!("{stem}.{e}").as_str()))
            .or_else(|| ["index.ts", "index.tsx", "index.js", "index.jsx", "index.mjs", "__init__.py", "mod.rs"].iter().find_map(|e| self.by.get(format!("{p}/{e}").trim_start_matches('/')))).copied()
    }
    /// The file whose path ends with `end`, the one with the shortest path when there are several.
    fn ending(&self, end: &str) -> Option<u32> {
        self.named.get(end.rsplit('/').next()?)?.iter().filter(|i| self.files[**i as usize].path.strip_suffix(end).is_some_and(|r| r.is_empty() || r.ends_with('/'))).min_by_key(|i| self.files[**i as usize].path.len()).copied()
    }
    fn find(&self, from: &str, spec: &str) -> Import {
        let (dir, ext) = (parent(from), from.rsplit('.').next().unwrap_or(""));
        let local = |hit: Option<u32>| hit.map_or(Import::Missing, |i| Import::Files(vec![i]));
        let maybe = |hit: Option<u32>| hit.map_or(Import::Outside, |i| Import::Files(vec![i]));
        match ext {
            "rs" => {
                let stem = from.rsplit('/').next().unwrap_or("").trim_end_matches(".rs");
                let top = matches!(stem, "main" | "lib" | "mod");
                let children = if top { dir.to_string() } else { from.trim_end_matches(".rs").to_string() };
                if let Some(m) = spec.strip_prefix("mod ") { return local(self.exact(&join(&children, m))); }
                let mut parts: Vec<&str> = spec.split("::").filter(|s| !s.is_empty()).collect();
                if parts.is_empty() { return Import::Outside; }
                let head = parts.remove(0);
                let base = match head {
                    "crate" => match ups(dir).find(|d| self.by.contains_key(join(d, "main.rs").as_str()) || self.by.contains_key(join(d, "lib.rs").as_str())) { Some(d) => d.to_string(), None => return Import::Outside },
                    "self" => children,
                    "super" => { let mut d = if top { parent(dir) } else { dir }; while parts.first() == Some(&"super") { parts.remove(0); d = parent(d); } d.to_string() }
                    name => match self.crates.iter().find(|c| c.0 == name) { Some((_, d)) => join(d, "src"), None => return Import::Outside },
                };
                // The deepest module the path names; what follows is an item inside it.
                maybe((1..=parts.len()).rev().find_map(|k| self.exact(&join(&base, &parts[..k].join("/")))).or_else(|| ["lib.rs", "main.rs", "mod.rs"].iter().find_map(|f| self.by.get(join(&base, f).as_str()).copied())))
            }
            "py" => {
                let dots = spec.chars().take_while(|c| *c == '.').count();
                let rest = spec[dots..].replace('.', "/");
                // `from .x import name` also names `.x.name`, which is often not a module: that is no broken import.
                if dots > 0 { return maybe(ups(dir).nth(dots - 1).and_then(|d| self.exact(&join(d, &rest)))); }
                maybe(ups(dir).find_map(|d| self.exact(&join(d, &rest)).or_else(|| self.exact(&join(d, &format!("src/{rest}"))))))
            }
            "go" => match self.go.iter().find(|(n, _)| spec == n || spec.strip_prefix(n.as_str()).is_some_and(|r| r.starts_with('/'))) {
                None => Import::Outside,
                Some((name, at)) => { // a Go import names a folder
                    let d = join(at, &spec[name.len()..]);
                    let v: Vec<u32> = self.named.iter().filter(|(n, _)| n.ends_with(".go") && !n.ends_with("_test.go")).flat_map(|(_, v)| v).filter(|i| parent(&self.files[**i as usize].path) == d).copied().collect();
                    if v.is_empty() { Import::Missing } else { Import::Files(v) }
                }
            },
            "java" | "kt" => {
                let p = spec.trim_end_matches(".*").replace('.', "/");
                maybe([p.as_str(), parent(&p)].iter().filter(|p| !p.is_empty()).find_map(|p| ["java", "kt"].iter().find_map(|e| self.ending(&format!("{p}.{e}")))))
            }
            "c" | "h" | "cpp" | "hpp" => maybe(self.by.get(join(dir, spec).as_str()).copied().or_else(|| self.ending(spec.trim_start_matches("../").trim_start_matches("./")))),
            "dart" => match spec.strip_prefix("package:").and_then(|s| s.split_once('/')) {
                Some((name, rest)) => self.dart.iter().find(|d| d.0 == name).map_or(Import::Outside, |(_, d)| local(self.exact(&join(d, &format!("lib/{rest}"))))),
                None if spec.contains(':') => Import::Outside,
                None => local(self.exact(&join(dir, spec))),
            },
            _ => {
                let spec = spec.split(['?', '#']).next().filter(|s| !s.is_empty()).unwrap_or(spec);
                if spec.starts_with('.') { return local(self.exact(&join(dir, spec))); }
                for (_, rules) in self.aliases.iter().filter(|(d, _)| d.is_empty() || dir == d || dir.strip_prefix(d.as_str()).is_some_and(|r| r.starts_with('/'))) {
                    for (a, b, to) in rules {
                        let mid = if b == "\0" { (spec == a).then_some("") } else { spec.strip_prefix(a.as_str()).and_then(|r| r.strip_suffix(b.as_str())) };
                        let Some(mid) = mid else { continue };
                        if let Some(i) = to.iter().find_map(|t| self.exact(&join("", &t.replace('*', mid)))) { return Import::Files(vec![i]); }
                        // `*` matches packages too, so only a real prefix proves the file should be here.
                        if a.len() > 1 { return Import::Missing; }
                    }
                }
                if let Some(r) = spec.strip_prefix("@/").or(spec.strip_prefix("~/")) { return local(ups(dir).find_map(|d| self.exact(&join(d, r)).or_else(|| self.exact(&join(d, &format!("src/{r}")))))); }
                if let Some((name, at)) = self.packages.iter().find(|(n, _)| spec == n || spec.strip_prefix(n.as_str()).is_some_and(|r| r.starts_with('/'))) {
                    let rest = spec[name.len()..].trim_start_matches('/');
                    return maybe([format!("src/{rest}"), rest.to_string(), "src/index".into(), "index".into()].iter().filter(|r| !r.is_empty()).find_map(|r| self.exact(&join(at, r))));
                }
                // Stylesheets name files beside them without a leading dot.
                maybe(matches!(ext, "css" | "scss").then(|| self.exact(&join(dir, spec))).flatten())
            }
        }
    }
    fn links(&self, i: usize) -> (Vec<u32>, Vec<String>) {
        let f = &self.files[i];
        let (mut uses, mut broken) = (vec![], vec![]);
        for s in &f.imports { match self.find(&f.path, s) { Import::Files(v) => uses.extend(v), Import::Missing => broken.push(s.clone()), Import::Outside => {} } }
        uses.retain(|t| *t != i as u32);
        uses.sort_unstable();
        uses.dedup();
        (uses, broken)
    }
}

/// Look at one file: its size and time and, if it is a source file that changed, its text.
fn read(root: &Path, p: &str, role: Role, old: Option<&File>) -> Result<File, std::io::Error> {
    let full = root.join(p);
    let m = fs::symlink_metadata(&full)?;
    let stamp = (m.len(), m.modified()?.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64));
    // A link may lead out of the project, so only the link itself is recorded.
    let role = if m.is_symlink() { Role::Link } else { role };
    if m.is_dir() { return Err(std::io::ErrorKind::IsADirectory.into()); }
    if let Some(o) = old.filter(|o| o.stamp == stamp && o.role == role) { return Ok(File { uses: vec![], broken: vec![], ..o.clone() }); }
    if role != Role::Source || m.len() > LARGEST { return Ok(File { path: p.into(), role, stamp, ..File::default() }); }
    let text = String::from_utf8_lossy(&fs::read(full)?).into_owned();
    let d = parse::parse(p, &text);
    Ok(File { path: p.into(), role, lines: text.lines().count() as u32, tokens: (m.len() / 4) as u32, symbols: d.symbols, imports: d.imports, words: d.words, stamp, ..File::default() })
}

fn threads() -> usize { std::thread::available_parallelism().map_or(4, |n| n.get()).clamp(2, 8) }

/// Build the index, reusing what `old` already read of files whose size and time are unchanged. `None` when it was stopped.
pub fn build(root: &Path, rules: &Rules, old: Graph, seen: &Progress) -> Option<Graph> {
    let mut counts = Counts::default();
    let mut todo = list(root, rules, &mut counts);
    let mut known: HashMap<String, File> = if old.root == root && old.version == VERSION { old.files.into_iter().map(|f| (f.path.clone(), f)).collect() } else { HashMap::new() };
    // A folder below a link or junction can lead anywhere, so nothing under one is opened.
    let mut folders: HashMap<String, bool> = HashMap::new();
    fn linked(root: &Path, d: &str, seen: &mut HashMap<String, bool>) -> bool {
        if d.is_empty() { return false; }
        if let Some(l) = seen.get(d) { return *l; }
        let l = linked(root, parent(d), seen) || fs::symlink_metadata(root.join(d)).is_ok_and(|m| m.is_symlink());
        seen.insert(d.into(), l);
        l
    }
    let mut files: Vec<File> = vec![];
    while !todo.is_empty() {
        todo.retain(|(p, _)| !linked(root, parent(p), &mut folders));
        seen.total.fetch_add(todo.len(), Relaxed);
        let jobs: Vec<(String, Role, Option<File>)> = std::mem::take(&mut todo).into_iter().map(|(p, r)| { let o = known.remove(&p); (p, r, o) }).collect();
        // Small pieces taken in turn: one slow folder does not leave the other threads idle.
        let next = AtomicUsize::new(0);
        let parts: Vec<(Vec<File>, Vec<String>, usize)> = std::thread::scope(|s| {
            let hs: Vec<_> = (0..threads()).map(|_| s.spawn(|| {
                let (mut out, mut nested, mut bad) = (vec![], vec![], 0);
                while let Some(c) = jobs.chunks(64).nth(next.fetch_add(1, Relaxed)) {
                    if seen.stop.load(Relaxed) { break; }
                    for (p, r, o) in c {
                        match read(root, p, *r, o.as_ref()) {
                            Ok(f) => out.push(f),
                            Err(e) if e.kind() == std::io::ErrorKind::IsADirectory => nested.push(p.clone()), // a submodule
                            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {} // deleted, but git still tracks it
                            Err(_) => { bad += 1; out.push(File { path: p.clone(), role: *r, ..File::default() }); }
                        }
                    }
                    seen.done.fetch_add(c.len(), Relaxed);
                }
                (out, nested, bad)
            })).collect();
            hs.into_iter().map(|h| h.join().unwrap_or_default()).collect()
        });
        if seen.stop.load(Relaxed) { return None; }
        for (f, nested, bad) in parts {
            files.extend(f);
            counts.unreadable += bad;
            for d in nested { if !root.join(&d).join(".git").exists() { continue; } for (p, r) in list(&root.join(&d), rules, &mut counts) { let p = format!("{d}/{p}"); if !rules.drops(&p) { todo.push((p, r)); } } }
        }
    }
    files.sort_unstable_by(|a, b| a.path.cmp(&b.path));
    files.dedup_by(|a, b| a.path == b.path);
    let links: Vec<(Vec<u32>, Vec<String>)> = { let r = Resolver::new(root, &files); (0..files.len()).map(|i| r.links(i)).collect() };
    for (f, (u, b)) in files.iter_mut().zip(links) { f.uses = u; f.broken = b; }
    for f in &files { match f.role { Role::Source => counts.source += 1, Role::Restricted => counts.restricted += 1, Role::Link => counts.links += 1, _ => {} } }
    Some(Graph { version: VERSION, root: root.into(), rules: rules.clone(), files, counts })
}

impl Graph {
    pub fn index(&self, path: &str) -> Option<usize> { self.files.binary_search_by(|f| f.path.as_str().cmp(path)).ok() }
    /// Read a few known files again. `false` when one of them is new or gone, which needs a new listing.
    pub fn update(&mut self, paths: &[String]) -> bool {
        let mut again = vec![];
        for p in paths {
            let Some(i) = self.index(p) else {
                // Windows reports a folder as changed when something in it did; the file itself is reported as well.
                let start = format!("{p}/");
                if self.files.get(self.files.partition_point(|f| f.path < start)).is_some_and(|f| f.path.starts_with(&start)) && self.root.join(p).is_dir() { continue; }
                return false;
            };
            let Ok(f) = read(&self.root, p, self.files[i].role, Some(&self.files[i])) else { return false };
            if f.stamp != self.files[i].stamp { self.files[i] = f; again.push(i); }
        }
        if again.is_empty() { return true; }
        // A changed manifest can move the imports of any file.
        let all = again.iter().any(|i| matches!(self.files[*i].path.rsplit('/').next(), Some("package.json" | "tsconfig.json" | "jsconfig.json" | "go.mod" | "Cargo.toml" | "pubspec.yaml")));
        let which: Vec<usize> = if all { (0..self.files.len()).collect() } else { again };
        let links: Vec<_> = { let r = Resolver::new(&self.root, &self.files); which.iter().map(|i| (*i, r.links(*i))).collect() };
        for (i, (u, b)) in links { self.files[i].uses = u; self.files[i].broken = b; }
        true
    }
}

impl File {
    /// Lines for files the map has read, otherwise the size on disk.
    pub fn size(&self) -> String {
        match self.stamp.0 { _ if self.role == Role::Restricted => "restricted".into(), _ if self.lines > 0 => format!("{} lines", self.lines), b if b < 1000 => format!("{b} bytes"), b if b < 1_000_000 => format!("{} KB", b / 1000), b => format!("{:.1} MB", b as f64 / 1e6) }
    }
}
impl Graph {
    pub fn used_by(&self) -> Vec<Vec<u32>> {
        let mut v = vec![vec![]; self.files.len()];
        for (i, f) in self.files.iter().enumerate() { for u in &f.uses { v[*u as usize].push(i as u32); } }
        v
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

fn cache_name(root: &Path) -> PathBuf {
    // FNV-1a: short and stable between versions of the program.
    let h = crate::core::norm(&root.to_string_lossy()).bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3));
    crate::core::data().join(format!("graphs/{h:016x}.json"))
}
/// The stored index, whatever its age. Empty when there is none, it is damaged, or another version wrote it.
pub fn stored(root: &Path) -> Graph {
    fs::read(cache_name(root)).ok().and_then(|b| serde_json::from_slice::<Graph>(&b).ok()).filter(|g| g.version == VERSION && g.root == root).unwrap_or_default()
}
pub fn store(g: &Graph) -> std::io::Result<()> { crate::core::write(&cache_name(&g.root), &serde_json::to_vec(g)?) }

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::find::{Finder, Near};
    pub fn at(files: &[(&str, &str)]) -> (PathBuf, Graph) {
        static N: AtomicUsize = AtomicUsize::new(0);
        let d = std::env::temp_dir().join(format!("skill-deck-graph-{}-{}", std::process::id(), N.fetch_add(1, Relaxed)));
        let _ = fs::remove_dir_all(&d);
        for (p, t) in files { put(&d, p, t); }
        let g = all(&d);
        (d, g)
    }
    fn put(d: &Path, p: &str, t: &str) { let f = d.join(p); fs::create_dir_all(f.parent().unwrap()).unwrap(); fs::write(f, t).unwrap(); }
    fn with(d: &Path, r: &Rules, old: Graph) -> Graph { build(d, r, old, &Progress::default()).unwrap() }
    fn all(d: &Path) -> Graph { with(d, &Rules::default(), Graph::default()) }
    fn uses(g: &Graph, p: &str) -> Vec<String> { g.files[g.index(p).unwrap_or_else(|| panic!("{p} missing"))].uses.iter().map(|u| g.files[*u as usize].path.clone()).collect() }
    fn paths(g: &Graph) -> Vec<&str> { g.files.iter().map(|f| f.path.as_str()).collect() }
    fn find(g: &Graph, q: &str) -> String { Finder::new(g).answer(g, "find", q, &Near::default(), 8, 4000).text }
    fn run(d: &Path, args: &[&str]) { assert!(Command::new("git").args(["-c", "user.name=t", "-c", "user.email=t@t", "-c", "core.autocrlf=false"]).args(args).current_dir(d).output().unwrap().status.success(), "git {args:?}"); }

    #[test] fn resolves_each_language() {
        let (d, g) = at(&[
            ("app/page.tsx", "import {\n  Card,\n} from \"@/components/card\"\nimport { x } from '@acme/util'\nexport default function Page() {}"), ("components/card.tsx", "import './card.css'\nexport const Card = 1"), ("components/card.css", ""),
            ("packages/util/package.json", "{\"name\":\"@acme/util\"}"), ("packages/util/src/index.ts", "export * from './deep.js'\nimport './gone'"), ("packages/util/src/deep.ts", ""), ("node_modules/x/index.js", ""),
            ("py/pkg/__init__.py", ""), ("py/pkg/a.py", "from . import b\nfrom pkg.c import D\nclass A: pass"), ("py/pkg/b.py", ""), ("py/pkg/c.py", ""),
            ("r/Cargo.toml", "[package]\nname = \"my-r\""), ("r/src/main.rs", "mod one;\nuse crate::two::T;"), ("r/src/one.rs", "use super::two::{T, deep::X};"), ("r/src/two/mod.rs", "pub mod deep;\npub struct T;"), ("r/src/two/deep.rs", ""), ("s/src/lib.rs", "use my_r::two::T;"),
            ("web/tsconfig.json", "{ // c\n \"compilerOptions\": { \"baseUrl\": \".\", \"paths\": { \"#lib/*\": [\"./lib/*\"], }, } }"), ("web/lib/a.ts", ""), ("web/x.ts", "import '#lib/a'\nimport '#lib/none'\nimport 'react'"),
            ("g/go.mod", "module ex.com/g\n"), ("g/main.go", "package main\nimport (\n  \"fmt\"\n  \"ex.com/g/in\"\n)"), ("g/in/a.go", "package in"), ("g/in/a_test.go", "package in"),
            ("j/src/com/x/A.java", "import com.x.y.B;\nclass A {}"), ("j/src/com/x/y/B.java", "class B {}"), ("f/pubspec.yaml", "name: shop"), ("f/lib/a.dart", "import 'package:shop/b.dart';\nimport 'dart:io';"), ("f/lib/b.dart", ""),
        ]);
        assert_eq!(uses(&g, "app/page.tsx"), ["components/card.tsx", "packages/util/src/index.ts"]);
        assert_eq!(uses(&g, "components/card.tsx"), ["components/card.css"]);
        assert_eq!(uses(&g, "packages/util/src/index.ts"), ["packages/util/src/deep.ts"]);
        assert_eq!(g.files[g.index("packages/util/src/index.ts").unwrap()].broken, ["./gone"]);
        assert_eq!(uses(&g, "py/pkg/a.py"), ["py/pkg/__init__.py", "py/pkg/b.py", "py/pkg/c.py"]);
        assert_eq!(uses(&g, "r/src/main.rs"), ["r/src/one.rs", "r/src/two/mod.rs"]);
        assert_eq!(uses(&g, "r/src/one.rs"), ["r/src/two/deep.rs", "r/src/two/mod.rs"]);
        assert_eq!(uses(&g, "s/src/lib.rs"), ["r/src/two/mod.rs"]);
        assert_eq!((uses(&g, "web/x.ts"), &g.files[g.index("web/x.ts").unwrap()].broken), (vec!["web/lib/a.ts".to_string()], &vec!["#lib/none".to_string()]));
        assert_eq!(uses(&g, "g/main.go"), ["g/in/a.go"]);
        assert_eq!(uses(&g, "j/src/com/x/A.java"), ["j/src/com/x/y/B.java"]);
        assert_eq!(uses(&g, "f/lib/a.dart"), ["f/lib/b.dart"]);
        assert!(!g.files.iter().any(|f| f.path.contains("node_modules")) && g.counts.left_out == 1);
        let a = find(&g, "Card");
        assert!(a.starts_with("components/card.tsx") && a.contains("Card :2") && a.contains("used by: app/page.tsx"), "{a}");
        // Unchanged files are reused, changed ones are read again.
        assert_eq!(with(&d, &g.rules.clone(), g.clone()), g);
        fs::write(d.join("components/card.tsx"), "export const Renamed = 1").unwrap();
        let mut h = g.clone();
        assert!(h.update(&["components/card.tsx".into()]) && find(&h, "Renamed").contains("Renamed :1") && uses(&h, "components/card.tsx").is_empty());
        assert!(!h.update(&["components/new.tsx".into()]), "a new file needs a new listing");
        fs::remove_file(d.join("components/card.tsx")).unwrap();
        assert!(!h.update(&["components/card.tsx".into()]) && with(&d, &g.rules.clone(), h).index("components/card.tsx").is_none());
        let _ = fs::remove_dir_all(d);
    }
    #[test] fn lists_every_file_and_reads_only_source() {
        let (d, g) = at(&[("REPORT.md", "import './a'"), (".env", "KEY=1\nB=2"), (".env.example", ""), ("keys/my-credentials.json", "{\"password\":\"hunter2\"}"), ("a.ts", "import d from './data.json'"), ("data.json", "{}"), ("node_modules/x.md", ""), (".github/ci.yml", ""), ("\u{e9}t\u{e9}/\u{65e5}\u{672c}.ts", "export const x = 1"), ("dist/a.js", "")]);
        assert_eq!(paths(&g), [".env", ".env.example", ".github/ci.yml", "REPORT.md", "a.ts", "data.json", "keys/my-credentials.json", "\u{e9}t\u{e9}/\u{65e5}\u{672c}.ts"]);
        assert!(g.files.iter().all(|f| f.role == Role::Source || (f.lines == 0 && f.imports.is_empty() && f.symbols.is_empty() && f.words.is_empty())));
        assert_eq!((uses(&g, "a.ts"), g.counts.restricted, g.counts.left_out), (vec!["data.json".to_string()], 2, 2));
        assert!(find(&g, "report").starts_with("REPORT.md (12 bytes)") && find(&g, "credentials").contains("(restricted)") && !serde_json::to_string(&g).unwrap().contains("hunter2"));
        // Each wider reach adds files, and exclusions take them away.
        let more = |reach, exclude: &[&str]| paths(&with(&d, &Rules { reach, exclude: exclude.iter().map(|s| s.to_string()).collect() }, Graph::default())).len();
        assert_eq!([more(Reach::Source, &[]), more(Reach::Project, &[]), more(Reach::Generated, &[]), more(Reach::Dependencies, &[]), more(Reach::Everything, &["keys", "*.md"])], [2, 8, 9, 10, 7]);
        let _ = fs::remove_dir_all(d);
    }
    #[test] fn git_decides_and_nested_repositories_count() {
        let (d, _) = at(&[(".gitignore", "*.log\n/build\n"), ("build/out.js", ""), ("src/build/keep.ts", "export function keep() {}"), ("x.log", ""), ("lib/inner/a.ts", ""), ("new.ts", "")]);
        run(&d, &["init", "-q"]);
        run(&d.join("lib/inner"), &["init", "-q"]);
        run(&d, &["add", "src", ".gitignore"]);
        let g = all(&d);
        assert_eq!(paths(&g), [".gitignore", "lib/inner/a.ts", "new.ts", "src/build/keep.ts"]);
        assert_eq!((g.files[3].role, g.counts.left_out), (Role::Source, 2));
        // A junction inside the project that leads out of it is listed and not entered.
        let (out, _) = at(&[("secret.ts", "export const leaked = 1")]);
        assert!(Command::new("cmd").args(["/c", "mklink", "/J"]).arg(d.join("way-out")).arg(&out).output().unwrap().status.success());
        for reach in [Reach::Project, Reach::Everything] { let g = with(&d, &Rules { reach, exclude: vec![] }, Graph::default()); assert!(!paths(&g).iter().any(|p| p.contains("secret")), "{reach:?} {:?}", paths(&g)); }
        fs::remove_dir(d.join("way-out")).unwrap();
        for d in [d, out] { let _ = fs::remove_dir_all(d); }
    }
    #[test] fn damaged_or_foreign_index_is_rebuilt() {
        let (d, g) = at(&[("a.ts", "export const a = 1")]);
        let p = cache_name(&d);
        store(&g).unwrap();
        assert_eq!(stored(&d), g);
        fs::write(&p, "{\"version\":1,\"root\":").unwrap();
        assert_eq!(stored(&d), Graph::default());
        store(&Graph { version: 0, ..g.clone() }).unwrap();
        assert_eq!((stored(&d), all(&d)), (Graph::default(), g));
        for p in [d, p] { let _ = fs::remove_dir_all(&p); let _ = fs::remove_file(p); }
    }
    #[test] fn layout_is_stable_and_bounded() {
        let (d, g) = at(&[("a.ts", "import './b'"), ("b.ts", ""), ("c/d.ts", "")]);
        let (p, folders) = g.layout();
        assert_eq!((p.clone(), folders.clone()), g.layout());
        assert_eq!(folders.iter().map(|f| f.0.as_str()).collect::<Vec<_>>(), [""]); // a handful of files stays one cluster
        assert!(p.iter().flatten().all(|v| v.is_finite() && v.abs() <= 1.0001));
        let _ = fs::remove_dir_all(d);
    }
}
