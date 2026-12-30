//! What one source file defines, imports and talks about. A scanner, not a compiler: it blanks comments and strings, then follows
//! brackets (indentation for Python), so line ranges are exact for well-formed code. It never guesses types or overloads.
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Kind { Function, Type, Value, Route }
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Symbol {
    pub name: String,
    pub line: u32,
    pub end: u32,
    pub kind: Kind,
    /// The class, trait or module it sits in; empty at the top level.
    pub of: String,
}
#[derive(Default)]
pub struct Parsed { pub imports: Vec<String>, pub symbols: Vec<Symbol>, pub words: Vec<(u32, u8)> }

const MOST: usize = 400;
/// Different words kept for one file, the most frequent first.
const WORDS: usize = 200;

fn js(ext: &str) -> bool { matches!(ext, "ts" | "tsx" | "js" | "jsx" | "mjs" | "cjs" | "mts" | "cts" | "vue" | "svelte") }

/// The same text with comments and the inside of strings replaced by spaces. Every byte keeps its place.
fn blank(text: &str, ext: &str) -> String {
    let b = text.as_bytes();
    let (n, mut o) = (b.len(), b.to_vec());
    let (py, sql, js, rs) = (ext == "py", ext == "sql", js(ext), ext == "rs");
    let at = |i: usize| b.get(i).copied().unwrap_or(0);
    let line_end = |i: usize| memfind(b, i, b"\n").unwrap_or(n);
    /// The end of a template literal that starts at `i`, with `${}` parts inside it.
    fn template(b: &[u8], mut i: usize) -> usize {
        i += 1;
        while i < b.len() {
            match b[i] {
                b'\\' => i += 2,
                b'`' => return i + 1,
                b'$' if b.get(i + 1) == Some(&b'{') => {
                    let mut depth = 1;
                    i += 2;
                    while i < b.len() && depth > 0 {
                        match b[i] { b'{' => { depth += 1; i += 1 } b'}' => { depth -= 1; i += 1 } b'`' => i = template(b, i), _ => i += 1 }
                    }
                }
                _ => i += 1,
            }
        }
        b.len()
    }
    let (mut i, mut before) = (0, b'\n');
    while i < n {
        let (c, start) = (b[i], i);
        let (from, to) = match c {
            b'/' if !py && !sql && ext != "css" && at(i + 1) == b'/' => (start, line_end(i)),
            b'/' if !py && at(i + 1) == b'*' => (start, memfind(b, i + 2, b"*/").map_or(n, |e| e + 2)),
            b'#' if py => (start, line_end(i)),
            b'-' if sql && at(i + 1) == b'-' => (start, line_end(i)),
            b'"' | b'\'' if py && at(i + 1) == c && at(i + 2) == c => (start, memfind(b, i + 3, &[c; 3]).map_or(n, |e| e + 3)),
            b'"' if rs && (before == b'r' || before == b'#') && raw(b, i).is_some() => { let hashes = raw(b, i).unwrap(); let mut end = vec![b'"']; end.resize(hashes + 1, b'#'); (start, memfind(b, i + 1, &end).map_or(n, |e| e + end.len())) }
            b'\'' if rs => {
                // A character, or a lifetime, which has no closing quote.
                let close = if at(i + 1) == b'\\' { (i + 3..(i + 14).min(n)).find(|k| b[*k] == c) } else { (i + 2..(i + 6).min(n)).find(|k| b[*k] == c) };
                match close { Some(e) if at(i + 1) == b'\\' || text.get(i + 1..e).is_some_and(|s| s.chars().count() == 1) => (start, e + 1), _ => (start, start) }
            }
            b'`' if js => (start, template(b, i)),
            b'`' if ext == "go" => (start, memfind(b, i + 1, b"`").map_or(n, |e| e + 1)),
            b'"' | b'\'' => {
                let mut k = i + 1;
                while k < n && b[k] != c && (b[k] != b'\n' || rs || sql) { k += if b[k] == b'\\' && !sql { 2 } else { 1 }; }
                (start, k + 1)
            }
            b'/' if js && matches!(before, b'(' | b',' | b'=' | b':' | b'[' | b'!' | b'&' | b'|' | b'?' | b'{' | b';' | b'\n') => {
                let (mut k, mut set, end) = (i + 1, false, line_end(i));
                while k < end && (b[k] != b'/' || set) { match b[k] { b'\\' => k += 1, b'[' => set = true, b']' => set = false, _ => {} } k += 1; }
                if k < end { (start, k + 1) } else { (start, start) }
            }
            _ => (start, start),
        };
        if to <= from { if !c.is_ascii_whitespace() { before = c; } i += 1; continue; }
        let to = to.min(n);
        for x in &mut o[from..to] { if *x != b'\n' { *x = b' '; } }
        // A blanked string still counts as a value for the next character.
        if !matches!(c, b'/' | b'#' | b'-') { o[from] = b'"'; before = b'"'; }
        i = to;
    }
    String::from_utf8(o).unwrap_or_else(|e| String::from_utf8_lossy(&e.into_bytes()).into_owned())
}
fn raw(b: &[u8], quote: usize) -> Option<usize> {
    let hashes = b[..quote].iter().rev().take_while(|c| **c == b'#').count();
    (b[..quote - hashes].last() == Some(&b'r')).then_some(hashes)
}
fn memfind(b: &[u8], from: usize, what: &[u8]) -> Option<usize> { b.get(from..)?.windows(what.len()).position(|w| w == what).map(|i| i + from) }

fn ident(s: &str) -> Option<String> {
    let s: String = s.trim_start().chars().take_while(|c| c.is_alphanumeric() || matches!(c, '_' | '$')).collect();
    s.starts_with(|c: char| !c.is_ascii_digit()).then_some(s)
}
/// The text between the first pair of quotes.
fn quoted(s: &str) -> Option<&str> {
    let i = s.find(['"', '\'', '`'])?;
    let rest = &s[i + 1..];
    rest.find(s.as_bytes()[i] as char).map(|j| &rest[..j])
}

type Word = (&'static str, Kind, bool);
use Kind::*;
/// Keyword, what it defines, and whether definitions inside it count.
fn keywords(ext: &str) -> &'static [Word] {
    match ext {
        "rs" => &[("fn", Function, false), ("struct", Type, false), ("enum", Type, false), ("union", Type, false), ("trait", Type, true), ("mod", Type, true), ("type", Type, false), ("const", Value, false), ("static", Value, false), ("macro_rules!", Function, false)],
        "go" => &[("func", Function, false), ("type", Type, false)],
        "kt" | "swift" | "dart" | "java" | "cs" | "c" | "h" | "cpp" | "hpp" => &[
            ("enum class", Type, true), ("class", Type, true), ("interface", Type, true), ("enum", Type, false), ("struct", Type, true), ("record", Type, true), ("object", Type, true), ("protocol", Type, true),
            ("extension", Type, true), ("mixin", Type, true), ("namespace", Type, true), ("typealias", Type, false), ("typedef", Type, false), ("fun", Function, false), ("func", Function, false), ("val", Value, false), ("var", Value, false), ("let", Value, false),
        ],
        _ => &[("function*", Function, false), ("function", Function, false), ("class", Type, true), ("interface", Type, false), ("enum", Type, false), ("type", Type, false), ("namespace", Type, true), ("const", Value, false), ("let", Value, false), ("var", Value, false)],
    }
}
const MODIFIERS: [&str; 34] = [
    "export", "default", "declare", "public", "private", "protected", "internal", "abstract", "final", "sealed", "async", "unsafe", "override", "virtual", "readonly", "open", "data", "inline", "suspend", "partial", "extern",
    "pub", "pub(crate)", "pub(super)", "late", "external", "factory", "get", "set", "inner", "companion", "mutating", "constexpr", "static",
];

struct Found { name: String, kind: Kind, inside: bool, of: Option<String> }

/// The definition a line starts, if it starts one. `class` is the name of the type around it.
fn declares(line: &str, ext: &str, class: Option<&str>) -> Option<Found> {
    let mut t = line.trim_start();
    if ext == "rs" && let Some(r) = t.strip_prefix("static ") { return Some(Found { name: ident(r.trim_start_matches("mut "))?, kind: Value, inside: false, of: None }); }
    if ext == "rs" && (t.starts_with("impl ") || t.starts_with("impl<")) {
        let mut r = &t[4..];
        if r.starts_with('<') { let mut d = 0; let e = r.char_indices().find(|(i, c)| { match c { '<' => d += 1, '>' if !r[..*i].ends_with(['-', '=']) => d -= 1, _ => {} } d == 0 })?; r = &r[e.0 + 1..]; }
        let r = r.split_once(" for ").map_or(r, |x| x.1);
        let path = r.trim_start().trim_start_matches(['&', '(']).split(['<', '{', ' ']).next()?;
        return Some(Found { name: String::new(), kind: Type, inside: true, of: ident(path.rsplit("::").next()?) });
    }
    let whole = t;
    // `get(` and `set(` are names, not modifiers, so a modifier needs a space behind it.
    while let Some(m) = MODIFIERS.iter().find(|m| t.strip_prefix(**m).is_some_and(|r| r.starts_with(' '))) { t = t[m.len()..].trim_start(); }
    if ext == "rs" && let Some(r) = t.strip_prefix("const ") && let r = r.trim_start_matches("unsafe ") && r.starts_with("fn ") { t = r; }
    for (word, kind, inside) in keywords(ext) {
        let Some(r) = t.strip_prefix(word).filter(|r| r.starts_with([' ', '\t', '<']) || r.is_empty() && *word == "object") else { continue };
        if *kind == Value && class.is_some() && ext != "rs" || *word == "mod" && r.trim_end().ends_with(';') { return None; }
        if ext == "go" && *word == "func" && let Some((who, rest)) = r.trim_start().strip_prefix('(').and_then(|r| r.split_once(')')) {
            return Some(Found { name: ident(rest)?, kind: Function, inside: false, of: ident(who.split_whitespace().last()?.trim_start_matches('*')) });
        }
        // `fun <T> name` and `fun Receiver.name` in Kotlin.
        let r = if ext == "kt" && *kind == Function { let r = r.trim_start(); let r = if r.starts_with('<') { r.split_once('>').map_or(r, |x| x.1) } else { r }; r.split('(').next().unwrap_or(r).rsplit('.').next().unwrap_or(r) } else { r };
        // A C line such as `struct point make(int x) {` defines the function, and `struct x *p;` nothing.
        if matches!(ext, "c" | "h" | "cpp" | "hpp") && r.contains('(') && !r.contains(':') { break; }
        if matches!(ext, "c" | "h" | "cpp" | "hpp") && t.trim_end().ends_with(';') { return None; }
        return Some(Found { name: ident(r)?, kind: *kind, inside: *inside, of: None });
    }
    // Functions without a keyword: `int main(…) {`, and methods inside a class.
    if matches!(ext, "rs" | "go" | "kt" | "swift" | "css" | "scss") || (js(ext) && class.is_none()) { return None; }
    let end = t.trim_end();
    if end.ends_with(';') || end.ends_with(',') { return None; }
    let head = &t[..t.find('(')?];
    if js(ext) && let Some((name, _)) = head.split_once('=') { return (t.contains("=>") || end.ends_with('(')).then(|| ident(name)).flatten().map(|name| Found { name, kind: Function, inside: false, of: None }); }
    // Type parameters go: `List<String> names<T>` is `List names`.
    let mut depth = 0;
    let head: String = head.chars().filter(|c| match c { '<' => { depth += 1; false } '>' => { depth -= 1; false } _ => depth == 0 }).collect();
    let head = head.trim_end();
    if head.contains(['=', '"', '{', '}', '.', '!', '?', ')', '@', '#']) && !(ext == "cpp" && head.contains("::")) { return None; }
    let last = head.rsplit([' ', '*', '&', ':']).next().map(|s| s.trim_start_matches(['#', '~']))?;
    let name = ident(last).filter(|n| n.len() == last.len())?;
    const NOT: [&str; 26] = ["if", "for", "while", "switch", "return", "new", "else", "catch", "throw", "await", "yield", "case", "delete", "typeof", "super", "do", "assert", "constructor", "using", "lock", "foreach", "when", "with", "sizeof", "defined", "assert_eq"];
    if NOT.contains(&name.as_str()) || NOT.iter().any(|w| head.strip_prefix(w).is_some_and(|r| r.starts_with(' '))) { return None; }
    let typed = head.len() > last.len() || whole.len() != t.len();
    let of = head.rsplit_once("::").and_then(|(a, _)| ident(a.rsplit([' ', ':', '*', '&']).next()?));
    (js(ext) || typed || class == Some(&name)).then_some(Found { name, kind: Function, inside: false, of })
}

fn braces(clean: &str, ext: &str) -> Vec<Symbol> {
    struct Scope { inside: bool, name: String, symbol: Option<usize>, parens: i32 }
    struct Open { symbol: Option<usize>, kind: Kind, inside: bool, name: String, parens: i32 }
    let (mut out, mut stack): (Vec<Symbol>, Vec<Scope>) = (vec![], vec![]);
    let (mut open, mut parens, mut last): (Option<Open>, i32, u32) = (None, 0, 0);
    for (n, line) in clean.lines().enumerate() {
        let (n, t) = (n as u32 + 1, line.trim());
        if t.is_empty() { continue; }
        if let Some(o) = &open && o.parens == parens && !t.starts_with(['{', ':', '=', '|', '&', '.', '?', '+', ',', ')', '>', '<']) && !["where", "throws", "->", "extends", "implements", "with", "const", "override", "noexcept"].iter().any(|w| t.starts_with(w)) && o.kind != Value {
            // A declaration without a body, such as an abstract method.
            if let Some(s) = o.symbol { out[s].end = last; }
            open = None;
        }
        if open.is_none() && stack.last().is_none_or(|s| s.inside) && parens == stack.last().map_or(0, |s| s.parens) && out.len() < MOST {
            let class = stack.iter().rev().find(|s| !s.name.is_empty()).map(|s| s.name.as_str());
            if let Some(f) = declares(line, ext, class) {
                let of = f.of.clone().or(class.map(Into::into)).unwrap_or_default();
                let symbol = (!f.name.is_empty()).then(|| { out.push(Symbol { name: f.name.clone(), line: n, end: n, kind: f.kind, of: if f.name.is_empty() { String::new() } else { of } }); out.len() - 1 });
                open = Some(Open { symbol, kind: f.kind, inside: f.inside, name: if f.name.is_empty() { f.of.unwrap_or_default() } else { f.name }, parens });
            }
        }
        for c in t.bytes() {
            match c {
                b'(' | b'[' => parens += 1,
                b')' | b']' => parens = (parens - 1).max(stack.last().map_or(0, |s| s.parens)),
                b'{' => {
                    let body = open.take_if(|o| o.parens == parens);
                    stack.push(match body { Some(o) => Scope { inside: o.inside, name: o.name, symbol: o.symbol, parens }, None => Scope { inside: false, name: String::new(), symbol: None, parens } });
                }
                b'}' => if let Some(s) = stack.pop() { parens = s.parens; if let Some(i) = s.symbol { out[i].end = n; } },
                b';' => if let Some(o) = open.take_if(|o| o.parens == parens) && let Some(s) = o.symbol { out[s].end = n; },
                _ => {}
            }
        }
        // JavaScript and others end a statement with the line.
        if let Some(o) = &open && o.parens == parens && o.kind != Function && !t.ends_with(['=', ',', '|', '&', '?', ':', '+', '.', '<']) && !t.ends_with("=>") && (o.kind == Value || js(ext) && !o.inside && t.contains('=')) {
            if let Some(s) = o.symbol { out[s].end = n; }
            open = None;
        }
        last = n;
    }
    for i in stack.iter().filter_map(|s| s.symbol) { out[i].end = last; }
    out
}

fn python(clean: &str) -> Vec<Symbol> {
    let (mut out, mut stack): (Vec<Symbol>, Vec<(usize, Option<usize>)>) = (vec![], vec![]);
    let (mut parens, mut last) = (0i32, 0u32);
    for (n, line) in clean.lines().enumerate() {
        let (n, t) = (n as u32 + 1, line.trim());
        if t.is_empty() { continue; }
        if parens == 0 {
            let indent = line.len() - line.trim_start().len();
            while let Some((_, s)) = stack.pop_if(|s| indent <= s.0) { if let Some(s) = s { out[s].end = last; } }
            let class = stack.last().and_then(|s| s.1).filter(|s| out[*s].kind == Type).map(|s| out[s].name.clone());
            let def = t.strip_prefix("async ").unwrap_or(t).strip_prefix("def ").map(|r| (r, Function)).or_else(|| t.strip_prefix("class ").map(|r| (r, Type)));
            if (stack.is_empty() || class.is_some()) && out.len() < MOST {
                if let Some((name, kind)) = def.and_then(|(r, k)| Some((ident(r)?, k))) { out.push(Symbol { name, line: n, end: n, kind, of: class.unwrap_or_default() }); stack.push((indent, Some(out.len() - 1))); }
                else if indent == 0 && let Some((name, _)) = t.split_once('=') && let name = name.split(':').next().unwrap_or("").trim() && name.len() > 1 && name.bytes().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == b'_') { out.push(Symbol { name: name.into(), line: n, end: n, kind: Value, of: String::new() }); }
            } else if def.is_some() { stack.push((indent, None)); }
        }
        for c in t.bytes() { match c { b'(' | b'[' | b'{' => parens += 1, b')' | b']' | b'}' => parens = (parens - 1).max(0), _ => {} } }
        last = n;
    }
    for s in stack.iter().filter_map(|s| s.1) { out[s].end = last; }
    out
}

fn sql(text: &str, clean: &str) -> Vec<Symbol> {
    let mut out: Vec<Symbol> = vec![];
    let mut open = false;
    for (n, (line, c)) in text.lines().zip(clean.lines()).enumerate() {
        let (n, low) = (n as u32 + 1, c.trim_start().to_ascii_lowercase());
        if low.starts_with("create ") && out.len() < MOST {
            let ws: Vec<&str> = low.split_whitespace().collect();
            if let Some(k) = ws.iter().position(|w| matches!(*w, "table" | "view" | "function" | "procedure" | "type" | "trigger" | "policy" | "index")) {
                let skip = ws[k + 1..].iter().take_while(|w| matches!(**w, "if" | "not" | "exists" | "concurrently")).count();
                let raw: Vec<&str> = line.split_whitespace().collect();
                if let Some(name) = raw.get(k + 1 + skip).and_then(|w| ident(w.split('(').next()?.trim_matches(['"', '`', '[', ']']).rsplit(['.', '"']).find(|s| !s.is_empty())?)) {
                    out.push(Symbol { name, line: n, end: n, kind: if matches!(ws[k], "function" | "procedure" | "trigger") { Function } else { Type }, of: String::new() });
                    open = true;
                }
            }
        }
        if open { out.last_mut().unwrap().end = n; if c.contains(';') { open = false; } }
    }
    out
}

/// Web addresses a file answers: `app.get("/users")`, `@router.post("/x")`.
fn routes(text: &str, clean: &str, out: &mut Vec<Symbol>) {
    for (n, (line, c)) in text.lines().zip(clean.lines()).enumerate() {
        if line.len() > 400 { continue; }
        for verb in ["get", "post", "put", "patch", "delete"] {
            let Some(i) = c.find(&format!(".{verb}(")) else { continue };
            let who = c[..i].rsplit(|c: char| !c.is_alphanumeric() && c != '_').next().unwrap_or("").to_lowercase();
            if !["app", "router", "server", "api", "route", "fastify", "bp", "blueprint", "r"].iter().any(|w| who == *w || w.len() > 2 && who.ends_with(w)) { continue; }
            if let Some(path) = line.get(i..).and_then(quoted).filter(|p| p.starts_with('/') && p.len() < 120) { out.push(Symbol { name: format!("{} {path}", verb.to_uppercase()), line: n as u32 + 1, end: n as u32 + 1, kind: Route, of: String::new() }); }
        }
    }
}
/// The address a Next.js file answers, from its place in the project.
fn next_route(path: &str) -> Option<String> {
    let (dir, file) = path.rsplit_once('/')?;
    if !matches!(file.split('.').next(), Some("page" | "route")) { return None; }
    let at = if dir == "app" || dir == "src/app" { "" } else { dir.split_once("/app/").map(|x| x.1).or(dir.strip_prefix("app/"))? };
    Some(format!("/{}", at.split('/').filter(|s| !s.is_empty() && !(s.starts_with('(') && s.ends_with(')')) && !s.starts_with('@')).collect::<Vec<_>>().join("/")))
}

fn imports(text: &str, clean: &str, ext: &str) -> Vec<String> {
    let mut v = vec![];
    // Rust paths can span lines; everything else fits on the line that names the file.
    if ext == "rs" {
        for (i, _) in clean.match_indices("use ").chain(clean.match_indices("mod ")) {
            let start = clean[..i].rfind('\n').map_or(0, |x| x + 1);
            if !["", "pub", "pub(crate)", "pub(super)"].contains(&clean[start..i].trim()) { continue; }
            let Some(stmt) = clean[i..].split(';').next().filter(|s| s.len() < 3000) else { continue };
            if let Some(m) = stmt.strip_prefix("mod ") { if !m.contains('{') && let Some(m) = ident(m) { v.push(format!("mod {m}")); } continue; }
            let path: String = stmt[4..].split_whitespace().take_while(|w| *w != "as").collect();
            let (base, list) = path.split_once('{').unwrap_or((&path, ""));
            v.push(base.trim_end_matches("::").to_string());
            for w in list.split([',', '{', '}']).filter(|w| w.starts_with(|c: char| c.is_ascii_lowercase()) && *w != "self") { v.push(format!("{base}{w}")); }
        }
        // Paths written out in the code itself.
        for (i, _) in clean.match_indices("crate::") { if !clean[..i].ends_with(['{', ',']) { let p: String = clean[i..].chars().take_while(|c| c.is_alphanumeric() || matches!(c, '_' | ':')).collect(); if !p.ends_with(':') { v.push(p); } } }
    } else {
        for (line, c) in text.lines().zip(clean.lines()) {
            if line.len() > 2000 { continue; }
            let t = c.trim_start();
            match ext {
                "py" => {
                    if let Some(r) = t.strip_prefix("from ") && let Some((m, names)) = r.split_once(" import ") {
                        let m = m.trim();
                        v.push(m.to_string());
                        // `from . import x` and `from pkg import module` name modules on the right.
                        for w in names.trim_matches(['(', ')']).split(',') { if let Some(w) = ident(w) { v.push(if m.ends_with('.') { format!("{m}{w}") } else { format!("{m}.{w}") }); } }
                    } else if let Some(r) = t.strip_prefix("import ") { v.extend(r.split(',').filter_map(|w| w.split_whitespace().next()).map(Into::into)); }
                }
                "java" | "kt" => if let Some(r) = t.strip_prefix("import ") { v.push(r.trim_start_matches("static ").trim_end_matches(';').split_whitespace().next().unwrap_or("").to_string()); },
                "go" => if (t.starts_with("import") || t.starts_with('"') || t.contains(" \"")) && let Some(q) = quoted(line).filter(|q| q.contains('/') && !q.contains(' ')) { v.push(q.to_string()); },
                "swift" | "cs" | "sql" => {}
                _ => {
                    // The keyword must survive blanking, so an import in a comment or a string does not count. The path itself is read from the original.
                    let at = ["from \"", "from\"", "import \"", "import(", "import\"", "require(", "@use \"", "@import \"", "#include ", "part \""].iter().find_map(|k| c.find(k)).or_else(|| (ext == "css" || ext == "scss").then(|| line.find("@import ").or_else(|| line.find("@use "))).flatten());
                    if let Some(q) = at.and_then(|i| line.get(i..)).and_then(quoted) { v.push(q.to_string()); }
                }
            }
        }
    }
    v.sort();
    v.dedup();
    v.retain(|s| !s.is_empty() && s.len() < 300);
    v
}

/// Only what is inside `<script>`, in place.
fn script(text: &str) -> String {
    let mut o: Vec<u8> = text.bytes().map(|b| if b == b'\n' { b } else { b' ' }).collect();
    let mut from = 0;
    while let Some(i) = text[from..].find("<script").map(|i| i + from) {
        let Some(a) = text[i..].find('>').map(|x| x + i + 1) else { break };
        let e = text[a..].find("</script").map_or(text.len(), |x| x + a);
        o[a..e].copy_from_slice(&text.as_bytes()[a..e]);
        from = e;
    }
    String::from_utf8(o).unwrap_or_default()
}

pub fn parse(path: &str, text: &str) -> Parsed {
    let ext = path.rsplit('.').next().unwrap_or("");
    let inner = matches!(ext, "vue" | "svelte").then(|| script(text));
    let source = inner.as_deref().unwrap_or(text);
    let clean = blank(source, ext);
    let mut symbols = match ext { "py" => python(&clean), "sql" => sql(source, &clean), "css" | "scss" => vec![], _ => braces(&clean, ext) };
    if js(ext) || ext == "py" { routes(source, &clean, &mut symbols); }
    if js(ext) && let Some(r) = next_route(path) { symbols.insert(0, Symbol { name: r, line: 1, end: 1, kind: Route, of: String::new() }); }
    Parsed { imports: imports(source, &clean, ext), symbols, words: content_words(text) }
}

// ---- Words ----

pub fn hash(w: &str) -> u32 { w.bytes().fold(0x811c_9dc5u32, |h, b| (h ^ b as u32).wrapping_mul(0x0100_0193)) }

/// One form for the variants of a word: caching, cached and cache; validation, validate and validator.
pub fn stem(w: &str) -> String {
    let mut s = w.to_lowercase();
    if !s.is_ascii() || s.len() < 4 { return s; }
    if let Some(r) = s.strip_suffix("ies").filter(|r| r.len() > 2) { s = format!("{r}y"); }
    else if s.ends_with('s') && !s.ends_with("ss") && !s.ends_with("us") && !s.ends_with("is") { s.pop(); }
    let double = |r: &str| { let b = r.as_bytes(); let k = b.len(); if k > 3 && b[k - 1] == b[k - 2] && !matches!(b[k - 1], b'l' | b's' | b'z') { r[..k - 1].to_string() } else { r.to_string() } };
    for end in ["ation", "ator", "ating", "ated", "ate"] { if let Some(r) = s.strip_suffix(end).filter(|r| r.len() > 3) { return r.to_string(); } }
    for end in ["ing", "ed"] { if let Some(r) = s.strip_suffix(end).filter(|r| r.len() > 2 && r.contains(['a', 'e', 'i', 'o', 'u'])) { s = double(r); break; } }
    if s.len() > 4 && s.ends_with('e') { s.pop(); }
    s
}

/// `refreshHTTPSession_id` as refresh, HTTP, Session, id.
pub fn pieces(s: &str) -> Vec<&str> {
    let (mut v, mut start) = (vec![], None);
    let c: Vec<(usize, char)> = s.char_indices().collect();
    for (k, (i, ch)) in c.iter().enumerate() {
        if !ch.is_alphanumeric() { if let Some(a) = start.take() { v.push(&s[a..*i]); } continue; }
        if let Some(a) = start {
            let (p, next) = (c[k - 1].1, c.get(k + 1).map(|x| x.1));
            if ch.is_uppercase() && (p.is_lowercase() || p.is_ascii_digit() || p.is_uppercase() && next.is_some_and(char::is_lowercase)) { v.push(&s[a..*i]); start = Some(*i); }
        } else { start = Some(*i); }
    }
    if let Some(a) = start { v.push(&s[a..]); }
    v
}

/// Words every program has. They say nothing about what a file is for.
const COMMON: &str = " the and for with this that from not are was has have will can new let var const function return import export default class type interface extends implements public private protected static void int string number boolean bool true false null undefined none self async await try catch throw else elif case break continue while switch struct enum impl pub use mod mut match where fn def pass raise except finally lambda print len str dict list div span classname href src px rgb ref ";
fn content_words(text: &str) -> Vec<(u32, u8)> {
    let mut n: HashMap<&str, u32> = HashMap::new();
    for token in text.split(|c: char| !c.is_alphanumeric()).filter(|t| t.len() > 2 && t.len() < 60) { for p in pieces(token) { if p.len() > 2 && !p.as_bytes()[0].is_ascii_digit() { *n.entry(p).or_default() += 1; } } }
    let mut by: HashMap<u32, u32> = HashMap::with_capacity(n.len());
    for (w, k) in n { let w = w.to_lowercase(); if !COMMON.contains(&format!(" {w} ")) { *by.entry(hash(&stem(&w))).or_default() += k; } }
    let mut v: Vec<(u32, u32)> = by.into_iter().collect();
    v.sort_unstable_by_key(|x| (std::cmp::Reverse(x.1), x.0));
    v.truncate(WORDS);
    v.into_iter().map(|(h, k)| (h, k.min(31) as u8)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn defs(path: &str, text: &str) -> Vec<String> { parse(path, text).symbols.iter().map(|s| format!("{}{}:{}-{}", if s.of.is_empty() { String::new() } else { format!("{}.", s.of) }, s.name, s.line, s.end)).collect() }

    #[test] fn typescript() {
        let t = "import {\n  A,\n} from './a'\n// function no() {\nexport async function load({ id }: P) {\n  const inner = 1\n  if (id) { return `x${ {a: '}'}.a }` }\n}\nexport const Card = (p) => {\n  return <div>don't {p}</div>\n}\nconst plain = 3\nexport class Store {\n  private n = 0\n  get size() { return this.n }\n  async save(x: number): Promise<void> {\n    if (x) {}\n  }\n  onClick = () => {\n  }\n}\ntype Id = string\nconst re = /[/{]/g\nfunction last() {}\n";
        assert_eq!(defs("a.tsx", t), ["load:5-8", "Card:9-11", "plain:12-12", "Store:13-21", "Store.size:15-15", "Store.save:16-18", "Store.onClick:19-20", "Type:0-0"].iter().take(7).map(|s| s.to_string()).chain(["Id:22-22".into(), "re:23-23".into(), "last:24-24".into()]).collect::<Vec<_>>());
        assert_eq!(parse("a.tsx", t).imports, ["./a"]);
        assert!(parse("a.ts", "// import x from './no'\nconst s = \"import y from './no'\"").imports.is_empty());
    }
    #[test] fn rust() {
        let t = "use crate::{core::{self, load}, win};\nuse super::x;\nmod one;\npub struct A<'a> { x: &'a str }\nimpl<'a> A<'a> {\n    pub fn go(&self) -> char {\n        let s = r#\"}\"#; '}'\n    }\n}\nimpl From<B> for A<'_> {\n    fn from(b: B) -> Self { todo!() }\n}\nstatic X: [u8; 2] = [1, 2];\n#[cfg(test)]\nmod tests {\n    #[test] fn t() {}\n    fn u() {}\n}\n";
        assert_eq!(defs("a.rs", t), ["A:4-4", "A.go:6-8", "A.from:11-11", "X:13-13", "tests:15-18", "tests.u:17-17"]);
        assert_eq!(parse("a.rs", t).imports, ["crate", "crate::core::", "crate::load", "crate::win", "mod one", "super::x"]);
    }
    #[test] fn python_and_friends() {
        assert_eq!(defs("a.py", "LIMIT = 3\nclass A:\n    \"\"\"def no(): \"\"\"\n    def f(\n        self,\n    ):\n        def inner(): pass\n        return 1\n\n    async def g(self): ...\ndef h():\n    pass\n@app.get(\"/users\")\ndef r(): pass\n"), ["LIMIT:1-1", "A:2-10", "A.f:4-8", "A.g:10-10", "h:11-12", "r:14-14", "GET /users:13-13"]);
        assert_eq!(defs("a.go", "package a\ntype S struct {\n  x int\n}\nfunc (s *S) Run(a int) error {\n  return nil\n}\nfunc main() {}\n"), ["S:2-4", "S.Run:5-7", "main:8-8"]);
        assert_eq!(defs("A.java", "public class A extends B {\n  private int n;\n  public A() {\n  }\n  @Override\n  public List<String> names(int a) {\n    foo(a);\n  }\n}"), ["A:1-9", "A.A:3-4", "A.names:6-8"]);
        assert_eq!(defs("a.cs", "namespace N\n{\n  class A\n  {\n    public int F(int x)\n    {\n      return x;\n    }\n  }\n}"), ["N:1-10", "N.A:3-9", "A.F:5-8"]);
        assert_eq!(defs("a.c", "int add(int a, int b);\nstatic int add(int a, int b)\n{\n  return a + b;\n}\nstruct p { int x; };"), ["add:2-5"]);
        assert_eq!(defs("a.sql", "create table if not exists public.users (\n  id int\n);\n-- create table no\nCREATE VIEW \"v\" AS select 1;"), ["users:1-3", "v:5-5"]);
        assert_eq!(defs("src/app/(shop)/cart/page.tsx", "export default function Page() {}"), ["/cart:1-1", "Page:1-1"]);
        assert_eq!(defs("a.vue", "<template>don't {</template>\n<script setup>\nconst a = 1\nfunction go() {\n}\n</script>"), ["a:3-3", "go:4-5"]);
    }
    #[test] fn words_and_stems() {
        assert_eq!(pieces("refreshHTTPSession_id2x"), ["refresh", "HTTP", "Session", "id2x"]);
        for (a, b) in [("caching", "cache"), ("logged", "log"), ("validation", "validator"), ("queries", "query"), ("authentication", "authenticate"), ("sessions", "session")] { assert_eq!(stem(a), stem(b), "{a} {b}"); }
        assert_eq!(stem("class"), "class");
    }
    #[test] fn odd_input_does_not_panic() {
        for t in ["", "'", "\"\\", "`${", "r#\"", "/*", "é'é\\", "}}}}((((", "\u{feff}fn \u{1f600}", "'\\é'", "impl<", "create table", "fun <T"] { for e in ["ts", "rs", "py", "go", "java", "kt", "cs", "c", "sql", "css", "vue", "svelte", "cpp"] { parse(&format!("a.{e}"), t); } }
    }
}
