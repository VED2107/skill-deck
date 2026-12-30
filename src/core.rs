//! Discovery, recommendations, presets and delivery files. No UI, and nothing here runs a skill: files are only read.
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::Value;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::{env, fs, io};

/// Only the start of a skill file is needed for its name and description.
const HEAD: u64 = 16 * 1024;

/// Claude Code's own folder, which `CLAUDE_CONFIG_DIR` can move.
pub fn claude_dir() -> PathBuf {
    env::var_os("CLAUDE_CONFIG_DIR").filter(|_| env::var_os("SKILL_DECK_HOME").is_none()).map(PathBuf::from).unwrap_or_else(|| home().join(".claude"))
}
pub fn home() -> PathBuf {
    env::var_os("SKILL_DECK_HOME").or_else(|| env::var_os("USERPROFILE")).map(PathBuf::from).unwrap_or_default()
}
pub fn data() -> PathBuf {
    env::var_os("SKILL_DECK_DATA").map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env::var_os("LOCALAPPDATA").unwrap_or_default()).join("SkillDeck"))
}
pub fn norm(p: &str) -> String {
    p.replace('\\', "/").trim_end_matches('/').to_lowercase()
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Status {
    /// Claude can load it.
    Ready,
    /// The author reserved it for a person typing `/name`.
    Manual,
    /// Its plugin is turned off.
    Off,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Skill {
    pub id: String,
    pub name: String,
    pub description: String,
    pub source: String,
    pub category: String,
    pub path: PathBuf,
    /// Loadable with the Skill tool; otherwise Claude is told to read the file.
    pub native: bool,
    pub status: Status,
    /// Rough context cost of loading it: about four bytes a token.
    pub tokens: u64,
    words: Vec<String>,
}

pub const CATEGORIES: [&str; 13] = [
    "Design", "Motion", "Frontend", "Mobile", "Backend & data", "Security", "Testing & review", "DevOps",
    "Planning & workflow", "Writing & docs", "Media", "AI & agents", "Integrations",
];

/// First match wins, so narrow subjects come before broad ones.
fn categorize(name: &str, text: &str) -> &'static str {
    const RULES: [(&str, &[&str]); 12] = [
        ("Security", &["security", "codeguard", "auditor", "vulnerab"]),
        ("Motion", &["animat", "motion", "keyframe", "transitions", "interaction"]),
        ("Media", &["video", "imagegen", "image-", "audio", "hyperframes", "media", "gif", "brag"]),
        ("Mobile", &["mobile", "kotlin", "swift", "react-native", "expo", "android"]),
        ("Backend & data", &["database", "postgres", "mysql", "vitess", "neki", "api-", "backend", "python", "migration"]),
        ("DevOps", &["terraform", "deploy", "ci-cd", "vercel-cli", "ops-", "langsmith", "optimize"]),
        ("Testing & review", &["test", "review", "debug", "verification", "qa", "audit", "diagnos"]),
        ("Design", &["design", "taste", "brand", "logo", "impeccable", "-ui", "ui-", "minimalist", "brutalist", "theme", "banner", "canvas", "slides", "figma", "typograph", "typeface"]),
        ("Frontend", &["react", "shadcn", "frontend", "next", "web-", "webapp", "artifact"]),
        ("AI & agents", &["mcp", "agent", "skill", "claude", "ctx-", "context-mode", "graphify", "mentor"]),
        ("Writing & docs", &["writ", "docx", "pdf", "pptx", "xlsx", "doc", "content", "changelog", "comms", "resume", "contract", "article"]),
        ("Planning & workflow", &["gsd-", "plan", "brainstorm", "branch", "worktree", "ponytail", "caveman", "commit", "superpowers"]),
    ];
    // Only at the start of a word: "immediate" is not about media, "preview" is not a review.
    let starts = |hay: &str, k: &str| hay.match_indices(k).any(|(i, _)| k.starts_with('-') || !hay[..i].ends_with(char::is_alphanumeric));
    let hit = |hay: &str| RULES.iter().find(|(_, keys)| keys.iter().any(|k| starts(hay, k))).map(|r| r.0);
    if name.starts_with("gsd-") { return "Planning & workflow"; }
    hit(&name.to_lowercase()).or_else(|| hit(&text.to_lowercase())).unwrap_or("Planning & workflow")
}

/// The top-level `key: value` lines of a YAML header, including folded and literal blocks.
fn frontmatter(text: &str) -> HashMap<String, String> {
    let mut out = HashMap::new();
    let mut lines = text.trim_start_matches('\u{feff}').lines();
    if lines.next().map(str::trim_end) != Some("---") { return out; }
    let mut key = String::new();
    for line in lines {
        if line.trim_end() == "---" { break; }
        if !line.starts_with([' ', '\t']) && let Some((k, v)) = line.split_once(':') {
            key = k.trim().to_string();
            let v = v.trim();
            let v = if matches!(v, ">" | "|" | ">-" | "|-" | ">+" | "|+") { "" } else { v };
            out.insert(key.clone(), v.to_string());
        } else if let Some(v) = out.get_mut(&key) {
            if !v.is_empty() { v.push(' '); }
            v.push_str(line.trim());
        }
    }
    for v in out.values_mut() {
        let t = v.trim();
        if t.len() > 1 && (t.starts_with('"') && t.ends_with('"') || t.starts_with('\'') && t.ends_with('\'')) {
            *v = t[1..t.len() - 1].replace("\\\"", "\"").replace("''", "'");
        }
    }
    out
}

/// Skill text is untrusted: keep it on one line, free of control and direction-changing characters, and short.
fn clean(s: &str, max: usize) -> String {
    let s: String = s.chars()
        .map(|c| if c.is_control() || matches!(c, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2069}') { ' ' } else { c })
        .collect();
    s.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(max).collect()
}

fn words(s: &str) -> Vec<String> {
    const STOP: &str = " the and for with use when user this that from any your you skill skills asks into not are its all has have how what will can should make build create using used want need add new app project code file files work ";
    let mut w: Vec<String> = s.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| w.len() > 2)
        .map(|w| if w.len() > 4 { w.strip_suffix("ing").or(w.strip_suffix('s')).unwrap_or(w) } else { w }.to_string())
        .filter(|w| !STOP.contains(&format!(" {w} "))).collect();
    w.sort_unstable();
    w.dedup();
    w
}

fn json(p: &Path) -> Value {
    fs::read(p).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or(Value::Null)
}

fn read_skill(file: &Path, native_name: Option<String>, source: &str, category: Option<&'static str>) -> Option<Skill> {
    use io::Read;
    let f = fs::File::open(file).ok()?;
    let len = f.metadata().ok()?.len();
    let mut buf = Vec::new();
    f.take(HEAD).read_to_end(&mut buf).ok()?;
    let fm = frontmatter(&String::from_utf8_lossy(&buf));
    let stem = if file.file_name()? == "SKILL.md" { file.parent()?.file_name()? } else { file.file_stem()? }.to_string_lossy().into_owned();
    let name = clean(native_name.as_deref().unwrap_or(&stem), 80);
    let description = clean(fm.get("description").map_or("", |s| s), 1200);
    let manual = fm.get("disable-model-invocation").is_some_and(|v| v == "true");
    let short = name.rsplit(':').next().unwrap_or(&name).to_string();
    Some(Skill {
        // A plugin's folder carries its version, so its path changes with every update; the name does not.
        id: native_name.clone().filter(|n| n.contains(':')).unwrap_or_else(|| norm(&file.to_string_lossy())),
        category: category.unwrap_or_else(|| categorize(&short, &description)).into(),
        words: words(&format!("{short} {description}")),
        name, description, source: source.into(), path: file.to_path_buf(), native: native_name.is_some(),
        status: if manual { Status::Manual } else { Status::Ready },
        tokens: len / 4,
    })
}

fn subdirs(p: &Path) -> Vec<PathBuf> {
    let mut v: Vec<_> = fs::read_dir(p).into_iter().flatten().flatten().map(|e| e.path())
        .filter(|p| p.is_dir() && !p.file_name().is_some_and(|n| n.to_string_lossy().starts_with('.'))).collect();
    v.sort();
    v
}

/// The last scan, so the window opens with content while `discover` runs again behind it.
pub fn cached() -> Vec<Skill> { load("index.json") }

/// Every installed skill. `project` adds that folder's own skills.
pub fn discover(project: Option<&Path>) -> Vec<Skill> {
    let h = home();
    let claude = claude_dir();
    let settings = json(&claude.join("settings.json"));
    // Skills hidden from the model cannot be loaded with the Skill tool, but their files can still be read.
    let hidden = |n: &str| matches!(settings["skillOverrides"][n].as_str(), Some("user-invocable-only" | "off"));
    let mut jobs: Vec<(PathBuf, Option<String>, String, Option<&'static str>, bool)> = Vec::new();
    let mut add = |dir: &Path, native: Option<String>, source: &str, cat, on| {
        let f = dir.join("SKILL.md");
        if f.is_file() { jobs.push((f, native, source.to_string(), cat, on)); true } else { false }
    };
    if let Some(p) = project.filter(|p| norm(&p.to_string_lossy()) != norm(&h.to_string_lossy())) {
        for d in subdirs(&p.join(".claude/skills")) {
            let n = d.file_name().unwrap().to_string_lossy().into_owned();
            add(&d, Some(n).filter(|n| !hidden(n)), "This project", None, true);
        }
    }
    let snow: HashSet<String> = subdirs(&h.join(".snowbros/skills")).iter().map(|d| d.file_name().unwrap().to_string_lossy().into_owned()).collect();
    for d in subdirs(&claude.join("skills")) {
        let n = d.file_name().unwrap().to_string_lossy().into_owned();
        let source = if n.starts_with("gsd-") { "GSD" } else if snow.contains(&n) { "Snowbros" } else { "Personal" };
        if add(&d, Some(n.clone()).filter(|n| !hidden(n)), source, None, true) { continue; }
        // A folder of skills: Claude Code does not load these itself.
        let (source, cat) = match n.as_str() {
            "composio-skills" => ("Composio", Some("Integrations")),
            "synced" => ("claude.ai", None),
            _ => (n.as_str(), None),
        };
        for d in subdirs(&d) {
            if !add(&d, None, source, cat, true) {
                for d in subdirs(&d) { add(&d, None, source, cat, true); }
            }
        }
    }
    for d in subdirs(&h.join(".snowbros/skills")) {
        if !claude.join("skills").join(d.file_name().unwrap()).join("SKILL.md").is_file() { add(&d, None, "Snowbros", None, true); }
    }
    let on = |id: &str| settings["enabledPlugins"][id].as_bool().unwrap_or(false);
    let installed = json(&claude.join("plugins/installed_plugins.json"));
    let plugins = installed["plugins"].as_object().cloned().unwrap_or_default();
    for (id, v) in &plugins {
        let Some((name, market)) = id.split_once('@') else { continue };
        // The same plugin from another marketplace is on: this copy is only a duplicate.
        if !on(id) && plugins.keys().any(|o| o != id && on(o) && o.split('@').next() == Some(name)) { continue; }
        let Some(root) = v[0]["installPath"].as_str().map(PathBuf::from) else { continue };
        let known = json(&claude.join("plugins/marketplaces").join(market).join(".claude-plugin/marketplace.json"));
        let listed: Vec<PathBuf> = known["plugins"].as_array().into_iter().flatten().filter(|e| e["name"] == name)
            .flat_map(|e| e["skills"].as_array().into_iter().flatten()).filter_map(|s| s.as_str())
            .filter(|s| !s.contains("..")).map(|s| root.join(s.trim_start_matches("./"))).collect();
        for d in if listed.is_empty() { subdirs(&root.join("skills")) } else { listed } {
            let n = format!("{name}:{}", d.file_name().unwrap_or_default().to_string_lossy());
            add(&d, Some(n), &format!("Plugin: {name}"), None, on(id));
        }
    }
    for e in fs::read_dir(claude.join("commands")).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "md")) {
        let n = e.file_stem().unwrap().to_string_lossy().into_owned();
        jobs.push((e, Some(n), "Commands".into(), None, true));
    }
    // Opening about a thousand small files is waiting, not computing, so a few threads help.
    let mut skills: Vec<Skill> = std::thread::scope(|s| {
        let hs: Vec<_> = jobs.chunks(jobs.len().div_ceil(6).max(1)).map(|c| s.spawn(move || {
            c.iter().filter_map(|(f, n, src, cat, on)| {
                let mut k = read_skill(f, n.clone(), src, *cat)?;
                if !on { k.status = Status::Off; }
                Some(k)
            }).collect::<Vec<_>>()
        })).collect();
        hs.into_iter().flat_map(|h| h.join().unwrap_or_default()).collect()
    });
    let mut seen = HashSet::new();
    skills.retain(|s| seen.insert(s.id.clone()));
    skills
}

// ---- Sessions ----

#[derive(Clone, Debug, PartialEq)]
pub struct Session { pub id: String, pub name: String, pub cwd: PathBuf, pub status: String, pub updated: u64, pub connected: bool, pub model: String, pub models: Vec<String>, pub effort: String, pub effort_picked: bool, pub efforts: Vec<String>, pub pid: u32, /** Its bridge takes messages from here. */ pub remote: bool }

/// Live interactive sessions, most recently used first. Claude Code records them itself; `connected` ones have the bridge.
pub fn sessions(alive: impl Fn(u32) -> bool) -> Vec<Session> {
    let mut out: Vec<Session> = fs::read_dir(claude_dir().join("sessions")).into_iter().flatten().flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "json"))
        .filter_map(|e| {
            let v = json(&e.path());
            if v["kind"] != "interactive" || !alive(v["pid"].as_u64()? as u32) { return None; }
            let id = v["sessionId"].as_str().filter(|i| safe_id(i))?.to_string();
            let cwd = PathBuf::from(v["cwd"].as_str()?);
            let folder = cwd.file_name().unwrap_or_default().to_string_lossy().into_owned();
            let bridge = json(&data().join(format!("sessions/{id}.json")));
            Some(Session {
                model: clean(bridge["model"].as_str().unwrap_or(""), 60),
                models: bridge["models"].as_array().into_iter().flatten().filter_map(|m| m.as_str()).map(|m| clean(m, 60)).collect(),
                effort: clean(bridge["effort"].as_str().unwrap_or(""), 20),
                effort_picked: bridge["picked"].is_string(),
                efforts: bridge["efforts"].as_array().into_iter().flatten().filter_map(|m| m.as_str()).map(|m| clean(m, 20)).collect(),
                name: clean(v["name"].as_str().unwrap_or(&folder), 60), cwd,
                pid: v["pid"].as_u64().unwrap_or(0) as u32,
                status: v["status"].as_str().unwrap_or("idle").into(),
                updated: v["promptedAt"].as_u64().or(v["updatedAt"].as_u64()).unwrap_or(0),
                connected: bridge.is_object(), remote: bridge["remote"] == true, id,
            })
        }).collect();
    out.sort_by_key(|s| std::cmp::Reverse(s.updated));
    out
}

/// Session ids become file names, so nothing but a plain id may pass.
fn safe_id(id: &str) -> bool {
    !id.is_empty() && id.len() < 80 && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}

// ---- Delivery ----

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Scope { Prompt, Session, Project, All }

/// What Claude is told about the skills that were not picked: everything, only their names, or nothing.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Show { #[default] Standard, Focused, Isolated }

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Pick { pub id: String, pub name: String, pub path: String, pub native: bool }
impl From<&Skill> for Pick {
    fn from(s: &Skill) -> Self {
        Pick { id: s.id.clone(), name: s.name.clone(), path: s.path.to_string_lossy().replace('\\', "/"), native: s.native }
    }
}
#[derive(Serialize, Deserialize)]
struct Queue { token: String, scope: Scope, skills: Vec<Pick>, #[serde(default)] focus: Vec<String>, #[serde(default)] show: Show }
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Defaults { #[serde(default, skip_serializing_if = "Option::is_none")] pub all: Option<Vec<Pick>>, #[serde(default)] pub projects: BTreeMap<String, Vec<Pick>> }
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Delivered { pub show: Show, pub token: String, pub skills: Vec<Pick>, pub loaded: Vec<Loaded> }
#[derive(Clone, Debug, Deserialize)]
pub struct Loaded { pub id: String }

pub fn load<T: DeserializeOwned + Default>(name: &str) -> T {
    fs::read(data().join(name)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}
/// Write beside the target, then rename, so a reader never sees half a file.
pub fn save(name: &str, v: &impl Serialize) -> io::Result<()> {
    write(&data().join(name), &serde_json::to_vec_pretty(v)?)
}
pub fn write(p: &Path, bytes: &[u8]) -> io::Result<()> {
    fs::create_dir_all(p.parent().unwrap())?;
    // Several copies of the program can write the same file.
    let tmp = p.with_extension(format!("{}.tmp", std::process::id()));
    fs::write(&tmp, bytes)?;
    fs::rename(&tmp, p).inspect_err(|_| { let _ = fs::remove_file(&tmp); })
}

/// How hard Claude thinks in one session: a level the bridge listed, or `default` for Claude Code's own setting.
pub fn set_effort(s: &Session, effort: &str) -> io::Result<()> { save(&format!("effort/{}.json", s.id), &serde_json::json!({ "effort": effort })) }
/// Ask a session to switch its model. The bridge accepts only a name Claude Code itself offers.
pub fn set_model(s: &Session, model: &str) -> io::Result<()> { save(&format!("model/{}.json", s.id), &serde_json::json!({ "model": model })) }

/// Queue a selection. Prompt and session scopes reach one session; the others also become a default for later sessions.
pub fn queue(session: Option<&Session>, scope: Scope, token: &str, skills: Vec<Pick>, focus: Vec<String>, show: Show) -> io::Result<()> {
    if matches!(scope, Scope::Project | Scope::All) {
        let mut d: Defaults = load("defaults.json");
        let some = !skills.is_empty();
        if scope == Scope::All {
            d.all = some.then(|| skills.clone());
        } else {
            let s = session.ok_or_else(|| io::Error::other("Choose a session to set its project's default"))?;
            let root = norm(&project_root(&s.cwd).to_string_lossy());
            if some { d.projects.insert(root, skills.clone()); } else { d.projects.remove(&root); }
        }
        save("defaults.json", &d)?;
    }
    let Some(s) = session else {
        return if scope == Scope::All { Ok(()) } else { Err(io::Error::other("No connected session")) };
    };
    let scope = if scope == Scope::Prompt { scope } else { Scope::Session };
    save(&format!("queue/{}.json", s.id), &Queue { token: token.into(), scope, skills, focus, show })
}
/// Give a session a message, or stop its turn with `None`. Its bridge takes the file within a second, and ignores an old one.
pub fn say(id: &str, text: Option<&str>) -> io::Result<()> {
    if !safe_id(id) { return Err(io::Error::other("not a session")); }
    let at = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64);
    save(&format!("say/{id}.json"), &serde_json::json!({ "text": text.map(|t| t.chars().take(20_000).collect::<String>()), "stop": text.is_none(), "at": at }))
}
/// A selection for a session that is about to start under this id.
pub fn queue_new(id: &str, skills: Vec<Pick>, focus: Vec<String>, show: Show) -> io::Result<()> { save(&format!("queue/{id}.json"), &Queue { token: "start".into(), scope: Scope::Session, skills, focus, show }) }
/// Ids waiting for the session's next prompt.
pub fn queued(id: &str) -> Option<Vec<String>> {
    let v = json(&data().join(format!("queue/{id}.json")));
    Some(v["skills"].as_array()?.iter().filter_map(|s| s["id"].as_str().map(Into::into)).collect())
}
pub fn queued_focus(id: &str) -> Option<Vec<String>> {
    Some(json(&data().join(format!("queue/{id}.json")))["focus"].as_array()?.iter().filter_map(|s| s.as_str().map(Into::into)).collect())
}
pub fn queued_show(id: &str) -> Option<Show> { serde_json::from_value(json(&data().join(format!("queue/{id}.json")))["show"].clone()).ok() }
/// Files Claude read or changed in a session, oldest first, with forward slashes. The bridge records them.
pub fn touched(id: &str) -> Vec<String> {
    json(&data().join(format!("touched/{id}.json"))).as_array().into_iter().flatten().filter_map(|p| p.as_str()).map(|p| p.replace('\\', "/")).collect()
}
/// The project a session works on: the one with the file Claude used last, else the session's own folder.
pub fn working_root(cwd: &Path, touched: &[String]) -> PathBuf {
    let h = norm(&home().to_string_lossy());
    let of = |f: &String| {
        let up: Vec<&Path> = Path::new(f).ancestors().skip(1).filter(|p| norm(&p.to_string_lossy()) != h && !p.to_string_lossy().contains("/.claude")).collect();
        up.iter().find(|p| p.join(".git").exists()).or_else(|| up.iter().rev().find(|p| ["package.json", "Cargo.toml", "pyproject.toml", "go.mod", "pubspec.yaml"].iter().any(|m| p.join(m).is_file()))).map(|p| p.to_path_buf())
    };
    touched.iter().rev().take(30).find_map(of).unwrap_or_else(|| project_root(cwd))
}
pub fn delivered(id: &str) -> Option<Delivered> {
    let n = format!("state/{id}.json");
    data().join(&n).exists().then(|| load(&n))
}

// ---- Project and recommendations ----

pub fn project_root(cwd: &Path) -> PathBuf {
    cwd.ancestors().find(|p| p.join(".git").exists()).unwrap_or(cwd).to_path_buf()
}

/// What the project is made of, from a few well-known files. Nothing is executed.
pub fn stack(cwd: &Path) -> Vec<&'static str> {
    let root = project_root(cwd);
    let mut t = Vec::new();
    let mut dirs = vec![cwd.to_path_buf(), root.clone()];
    dirs.extend(subdirs(&root).into_iter().filter(|d| !d.ends_with("node_modules")).take(12));
    for d in dirs {
        let pkg = json(&d.join("package.json"));
        let dep = |n: &str| ["dependencies", "devDependencies"].iter().any(|k| pkg[*k][n].is_string());
        let has = |f: &str| d.join(f).exists();
        for (tag, yes) in [
            ("Next.js", dep("next")), ("React", dep("react")), ("React Native", dep("react-native")), ("Expo", dep("expo")),
            ("Tailwind", dep("tailwindcss")), ("shadcn", has("components.json")), ("Motion", dep("motion") || dep("framer-motion") || dep("gsap")),
            ("TypeScript", has("tsconfig.json")), ("Postgres", dep("pg") || dep("postgres") || dep("@supabase/supabase-js")), ("Vercel", has("vercel.json") || has(".vercel")),
            ("Vitest", dep("vitest")), ("Playwright", dep("@playwright/test")), ("Rust", has("Cargo.toml")), ("Python", has("pyproject.toml") || has("requirements.txt")),
            ("Flutter", has("pubspec.yaml")), ("Kotlin", has("build.gradle.kts")), ("Swift", has("Package.swift")), ("Terraform", has("main.tf")), ("Docker", has("Dockerfile")),
        ] { if yes && !t.contains(&tag) { t.push(tag); } }
    }
    t
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, PartialOrd, Ord)]
pub enum Label { Essential, Recommended, Optional, Redundant, Conflicting, Unavailable }
#[derive(Clone, Debug)]
pub struct Advice { pub label: Label, pub why: String }

/// Skills that each set the whole visual direction: two at once pull the work apart.
const DIRECTIONS: [&str; 7] = ["minimalist-ui", "industrial-brutalist-ui", "high-end-visual-design", "apple-design", "gpt-taste", "stitch-design-taste", "design-taste-frontend"];

fn short(n: &str) -> &str { n.rsplit(':').next().unwrap_or(n) }
fn family(n: &str) -> &str {
    let n = short(n).trim_start_matches("c0x12c-");
    n.rsplit_once("-v").filter(|(_, v)| v.chars().all(|c| c.is_ascii_digit())).map_or(n, |x| x.0)
}

/// Rank skills for a goal and a stack. Words that few skills use count most; a clear reason comes with each label.
pub fn recommend(skills: &[Skill], goal: &str, stack: &[&str], picked: &[String]) -> HashMap<String, Advice> {
    let goal_words = words(goal);
    let stack_words = words(&stack.join(" "));
    let mut df: HashMap<&str, f32> = HashMap::new();
    for s in skills { for w in &s.words { *df.entry(w).or_default() += 1.0; } }
    let n = skills.len().max(1) as f32;
    let score = |s: &Skill, ws: &[String]| -> (f32, Vec<String>) {
        let name = s.name.to_lowercase();
        let mut hits: Vec<(f32, &String)> = ws.iter().filter(|w| s.words.binary_search(w).is_ok())
            .map(|w| ((n / df[w.as_str()]).ln().max(0.1) * if name.contains(w.as_str()) { 2.5 } else { 1.0 }, w)).collect();
        hits.sort_by(|a, b| b.0.total_cmp(&a.0));
        (hits.iter().map(|h| h.0).sum(), hits.iter().take(3).map(|h| h.1.clone()).collect())
    };
    let mut ranked: Vec<(f32, &Skill, String)> = skills.iter().filter_map(|s| {
        let (g, gw) = score(s, &goal_words);
        let (p, pw) = score(s, &stack_words);
        // Hundreds of near-identical service connectors only count when the goal names the service.
        if s.source == "Composio" && !goal_words.iter().any(|w| s.name.to_lowercase().contains(w.as_str())) { return None; }
        let total = g + p * if goal_words.is_empty() { 1.0 } else { 0.35 };
        let why = match (gw.is_empty(), pw.is_empty()) {
            (false, _) => format!("Matches your goal: {}", gw.join(", ")),
            (true, false) => format!("Fits this project: {}", pw.join(", ")),
            _ => return None,
        };
        (total > 2.0).then_some((total, s, why))
    }).collect();
    ranked.sort_by(|a, b| b.0.total_cmp(&a.0).then_with(|| a.1.name.cmp(&b.1.name)));
    let best = ranked.iter().find(|r| r.1.status == Status::Ready).map_or(0.0, |r| r.0);
    let mut out: HashMap<String, Advice> = HashMap::new();
    let mut families: HashMap<&str, &str> = HashMap::new();
    let mut direction: Option<&str> = None;
    // What the user already picked decides what is redundant or conflicting with it.
    for s in skills.iter().filter(|s| picked.contains(&s.id)) {
        families.insert(family(&s.name), &s.name);
        if DIRECTIONS.contains(&short(&s.name)) { direction = Some(&s.name); }
    }
    let mut essential = 0;
    for (score, s, why) in ranked.into_iter().take(40) {
        let is_picked = picked.contains(&s.id);
        let is_direction = DIRECTIONS.contains(&short(&s.name));
        let label = if s.status != Status::Ready {
            let why = if s.status == Status::Off { "Its plugin is turned off".into() } else { format!("Only you can start it: type /{}", s.name) };
            out.insert(s.id.clone(), Advice { label: Label::Unavailable, why });
            continue;
        } else if let Some(o) = families.get(family(&s.name)).filter(|o| **o != s.name) {
            out.insert(s.id.clone(), Advice { label: Label::Redundant, why: format!("Covers the same ground as {o}") });
            continue;
        } else if let Some(o) = direction.filter(|o| is_direction && *o != s.name && !is_picked) {
            out.insert(s.id.clone(), Advice { label: Label::Conflicting, why: format!("Sets a different visual direction than {o}") });
            continue;
        } else if score >= best * 0.75 && essential < 3 { essential += 1; Label::Essential }
        else if score >= best * 0.42 { Label::Recommended } else { Label::Optional };
        families.insert(family(&s.name), &s.name);
        if is_direction && direction.is_none() { direction = Some(&s.name); }
        out.insert(s.id.clone(), Advice { label, why });
    }
    // A clash inside the selection is worth a warning even when the goal does not mention it.
    let chosen: Vec<&Skill> = skills.iter().filter(|s| picked.contains(&s.id) && DIRECTIONS.contains(&short(&s.name))).collect();
    if let [first, rest @ ..] = &chosen[..] {
        for s in rest { out.insert(s.id.clone(), Advice { label: Label::Conflicting, why: format!("Sets a different visual direction than {}", first.name) }); }
    }
    out
}

/// Filter chips, in display order. "UI" spans every category that shapes an interface.
pub const FILTERS: [(&str, &[&str]); 13] = [
    ("UI", &["Design", "Motion", "Frontend", "Mobile"]), ("Design", &["Design"]), ("Motion", &["Motion"]), ("Frontend", &["Frontend"]), ("Mobile", &["Mobile"]),
    ("Backend", &["Backend & data"]), ("Security", &["Security"]), ("Testing", &["Testing & review"]), ("DevOps", &["DevOps"]), ("Planning", &["Planning & workflow"]),
    ("Writing", &["Writing & docs"]), ("Media", &["Media"]), ("AI", &["AI & agents"]),
];

/// Splits `#ui dark dashboard` into chips and plain text. A tag also matches a source, as in `#snowbros`; unknown tags stay text.
pub fn split_tags(q: &str, sources: &[String]) -> (Vec<String>, String) {
    let (mut tags, mut text) = (vec![], vec![]);
    for w in q.split_whitespace() {
        let known = w.strip_prefix('#').filter(|t| !t.is_empty()).and_then(|t| {
            let t = t.to_lowercase();
            FILTERS.iter().map(|f| f.0.to_string()).chain(sources.iter().cloned()).find(|n| n.to_lowercase().replace("plugin: ", "").starts_with(&t))
        });
        match known { Some(t) => tags.push(t), None => text.push(w) }
    }
    (tags, text.join(" "))
}

/// Kinds widen each other and sources widen each other; a kind and a source together narrow the list.
pub fn passes(s: &Skill, tags: &[String], ready_only: bool) -> bool {
    let kind = |t: &str| FILTERS.iter().find(|f| f.0 == t);
    let (kinds, sources): (Vec<&String>, Vec<&String>) = tags.iter().partition(|t| kind(t).is_some());
    (!ready_only || s.status == Status::Ready)
        && (kinds.is_empty() || kinds.iter().any(|t| kind(t).unwrap().1.contains(&s.category.as_str())))
        && (sources.is_empty() || sources.iter().any(|t| **t == s.source))
}

/// Search as you type: every word must appear; a match in the name ranks first.
pub fn search(skills: &[Skill], q: &str) -> Vec<usize> {
    let q = q.to_lowercase();
    let ws: Vec<&str> = q.split_whitespace().collect();
    let mut v: Vec<(u8, usize)> = skills.iter().enumerate().filter_map(|(i, s)| {
        let n = s.name.to_lowercase();
        let ok = ws.iter().all(|w| n.contains(w) || s.source.to_lowercase().contains(w) || s.category.to_lowercase().contains(w) || s.description.to_lowercase().contains(w));
        ok.then(|| (if short(&n).starts_with(&q) { 0 } else if ws.iter().all(|w| n.contains(w)) { 1 } else { 2 }, i))
    }).collect();
    v.sort_by_key(|x| x.0);
    v.into_iter().map(|x| x.1).collect()
}

// ---- Presets ----

pub const PRESETS: [(&str, &[&str]); 19] = [
    ("Premium landing page", &["design-taste-frontend", "emil-design-eng", "animate", "animation-performance"]),
    ("Award-level site", &["top-design", "design-motion-principles", "animation-performance"]),
    ("Product UI polish", &["impeccable", "emil-design-eng", "vercel-web-design-guidelines"]),
    ("Redesign", &["redesign-existing-projects", "design-taste-frontend", "vercel-web-design-guidelines"]),
    ("Design system", &["design-system", "ui-styling", "shadcn-shadcn"]),
    ("Brand and logo", &["brand", "logo-design", "brandkit"]),
    ("Motion", &["animate", "animation-vocabulary", "improve-animations", "animation-performance"]),
    ("React and Next.js", &["vercel-react-best-practices", "vercel-composition-patterns", "vercel-react-view-transitions"]),
    ("Mobile app", &["mobile-native", "vercel-react-native-skills", "animate-expo"]),
    ("Backend API", &["c0x12c-backend-api-design", "c0x12c-api-endpoint-creator", "c0x12c-testing-strategies"]),
    ("Database", &["ps-postgres", "memory-safe-migration", "c0x12c-database-patterns"]),
    ("Security review", &["codeguard", "codeguard-security-review", "c0x12c-security-checklist"]),
    ("Bug hunt", &["systematic-debugging", "test-driven-development", "verification-before-completion"]),
    ("Feature, end to end", &["brainstorming", "writing-plans", "test-driven-development", "verification-before-completion"]),
    ("Code review", &["requesting-code-review", "ponytail:ponytail-review", "verification-before-completion"]),
    ("Small and fast", &["ponytail:ponytail", "caveman"]),
    ("Infrastructure", &["c0x12c-terraform-best-practices", "c0x12c-ci-cd-patterns", "c0x12c-terraform-security-audit"]),
    ("Launch video", &["brag", "hyperframes", "hyperframes-animation"]),
    ("Documents", &["document-skills:docx", "document-skills:pdf", "document-skills:xlsx"]),
];

/// The ids of a preset's skills that are installed and usable now.
pub fn preset_ids(skills: &[Skill], names: &[impl AsRef<str>]) -> Vec<String> {
    names.iter().filter_map(|n| skills.iter().find(|s| s.name == n.as_ref() && s.status == Status::Ready)).map(|s| s.id.clone()).collect()
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Config { pub hotkey: String, pub favorites: Vec<String>, pub presets: BTreeMap<String, Vec<String>>, pub reduce_motion: bool, pub updates: bool, /** Projects the app started sessions in, newest first. */ pub folders: Vec<String>, /** Longest wait between two starts, in seconds. */ pub launch_gap: u64 }
impl Default for Config {
    fn default() -> Self { Config { hotkey: "Ctrl+Shift+K".into(), favorites: vec![], presets: BTreeMap::new(), reduce_motion: false, updates: true, folders: vec![], launch_gap: 20 } }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn skill(name: &str, desc: &str) -> Skill {
        Skill { id: name.into(), name: name.into(), description: desc.into(), source: "Personal".into(), category: categorize(name, desc).into(), path: name.into(),
            native: true, status: Status::Ready, tokens: 1, words: words(&format!("{name} {desc}")) }
    }
    #[test] fn categories_match_whole_words() {
        assert_eq!(categorize("polish", "until it feels immediate"), "Planning & workflow");
        assert_eq!(categorize("add-project", "a preview card"), "Planning & workflow");
        assert_eq!((categorize("code-review", ""), categorize("shadcn-ui", ""), categorize("x", "Animate a list")), ("Testing & review", "Design", "Motion"));
    }
    #[test] fn frontmatter_forms() {
        let f = frontmatter("\u{feff}---\r\nname: x\r\ndescription: >-\r\n  one\r\n  two: three\r\nq: \"a \\\"b\\\"\"\r\n---\r\nbody: no");
        assert_eq!((f["description"].as_str(), f["q"].as_str(), f.contains_key("body")), ("one two: three", "a \"b\"", false));
        assert!(frontmatter("no header").is_empty());
    }
    #[test] fn untrusted_text_is_neutralized() { assert_eq!(clean("a\u{202e}b\n\x1b[31mc", 99), "a b [31mc"); }
    #[test] fn ids_cannot_escape_the_folder() { assert!(safe_id("b887ac05-0c16") && !safe_id("../x") && !safe_id("a/b") && !safe_id("")); }
    #[test] fn labels() {
        // Enough unrelated skills for a rare word to mean something.
        let filler = (0..60).map(|i| skill(&format!("filler{i}"), "unrelated"));
        let mut s = vec![skill("animate", "Build an animation from scratch"), skill("ps-postgres", "Postgres tuning"),
            skill("minimalist-ui", "Clean interface design"), skill("apple-design", "Fluid interface design"), skill("taste-v1", "interface look"), skill("taste", "interface look")];
        s.extend(filler);
        s[1].status = Status::Off;
        let r = recommend(&s, "animation for the interface with postgres", &[], &["minimalist-ui".into(), "taste".into()]);
        assert_eq!(r["animate"].label, Label::Essential);
        assert_eq!(r["ps-postgres"].label, Label::Unavailable);
        assert_eq!(r["apple-design"].label, Label::Conflicting);
        assert_eq!(r["taste-v1"].label, Label::Redundant);
        assert!(recommend(&s, "", &[], &[]).is_empty());
    }
    #[test] fn name_matches_first() {
        let s = vec![skill("x", "about motion"), skill("motion", "y")];
        assert_eq!(search(&s, "motion"), [1, 0]);
    }
    #[test] fn filters_combine() {
        let src = ["Snowbros".to_string(), "Plugin: ponytail".into()];
        assert_eq!(split_tags("#ui dark #snow #nope", &src), (vec!["UI".into(), "Snowbros".into()], "dark #nope".into()));
        let mut a = skill("animate", "motion");
        assert!(passes(&a, &["UI".into()], true) && passes(&a, &["Security".into(), "Motion".into()], true));
        assert!(!passes(&a, &["Security".into()], false) && !passes(&a, &["UI".into(), "Snowbros".into()], false));
        a.status = Status::Off;
        assert!(!passes(&a, &[], true) && passes(&a, &[], false));
    }
    /// Reads this machine's real skills; run with `--ignored`.
    #[test] #[ignore] fn real_machine() {
        let t = std::time::Instant::now();
        let s = discover(None);
        let ms = t.elapsed().as_millis();
        let t = std::time::Instant::now(); discover(None); println!("warm scan {} ms", t.elapsed().as_millis());
        let b = serde_json::to_vec(&s).unwrap(); let t = std::time::Instant::now();
        assert_eq!(serde_json::from_slice::<Vec<Skill>>(&b).unwrap(), s); println!("cached index {} KB, parsed in {} us", b.len() / 1024, t.elapsed().as_micros());
        let mut by: BTreeMap<&str, usize> = BTreeMap::new();
        for k in &s { *by.entry(&k.source).or_default() += 1; }
        println!("{} skills in {ms} ms {by:?}", s.len());
        let mut c: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
        for k in s.iter().filter(|k| k.source != "Composio" && k.source != "GSD") { c.entry(&k.category).or_default().push(&k.name); }
        for (k, v) in c { println!("{k}: {}", v.join(" ")); }
        let mut missing = vec![];
        for (p, names) in PRESETS { for n in names { if preset_ids(&s, &[*n]).is_empty() { missing.push((p, *n)); } } }
        assert!(missing.is_empty(), "presets name skills that are not installed: {missing:?}");
        for goal in ["premium landing page with smooth animation", "fix a slow postgres query", "review my code for security problems"] {
            let r = recommend(&s, goal, &["Next.js", "React"], &[]);
            let mut v: Vec<_> = r.iter().map(|(id, a)| (a.label, s.iter().find(|k| &k.id == id).unwrap().name.clone())).collect();
            v.sort(); println!("{goal}: {:?}", &v[..v.len().min(9)]);
        }
    }
}
