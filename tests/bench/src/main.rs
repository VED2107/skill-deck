//! cargo run --release -- quality <repository>...   how often the search finds the files a commit changed, asked with its subject
//! cargo run --release -- speed <repository>...     build, reload, update and query times
//! cargo run --release -- make <folder> <files>     a made-up project of that size
use deck::{find::{Finder, Near, is_test}, graph::{self, Graph, Progress, Role, Rules}};
use std::{fs, path::Path, process::Command, time::Instant};

/// The search of Skill Deck 1.0.0, for comparison.
fn old_search(g: &Graph, q: &str) -> Vec<usize> {
    let ws: Vec<String> = q.split(|c: char| !(c.is_alphanumeric() || matches!(c, '_' | '$' | '.' | '/' | '-'))).filter(|w| w.len() > 1).map(str::to_lowercase).collect();
    let mut v: Vec<(u32, usize)> = g.files.iter().enumerate().filter_map(|(i, f)| {
        let p = f.path.to_lowercase();
        let name = p.rsplit('/').next().unwrap_or(&p);
        let s: u32 = ws.iter().map(|w| {
            let sym = f.symbols.iter().filter(|s| s.of.is_empty()).map(|s| { let s = s.name.to_lowercase(); if s == *w { 12 } else if s.contains(w.as_str()) { 4 } else { 0 } }).max().unwrap_or(0);
            sym + if p == *w { 20 } else if name.contains(w.as_str()) { 5 } else if p.contains(w.as_str()) { 2 } else { 0 }
        }).sum();
        (s > 0).then_some((s, i))
    }).collect();
    v.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| g.files[a.1].path.len().cmp(&g.files[b.1].path.len())));
    v.into_iter().map(|x| x.1).collect()
}

fn quality(repo: &str, show: bool) {
    let root = Path::new(repo);
    let g = graph::build(root, &Rules::default(), Graph::default(), &Progress::default()).unwrap();
    let f = Finder::new(&g);
    let log = Command::new("git").args(["log", "--no-merges", "--no-renames", "-n", "1500", "--name-only", "--pretty=format:%x01%s"]).current_dir(root).output().unwrap();
    let log = String::from_utf8_lossy(&log.stdout).into_owned();
    let mut cases = vec![];
    for c in log.split('\u{1}').skip(1) {
        let mut l = c.lines();
        let subject = l.next().unwrap_or("").split(" (#").next().unwrap_or("").to_string();
        let truth: Vec<usize> = l.filter(|p| !p.is_empty()).filter_map(|p| g.index(p)).filter(|i| g.files[*i].role == Role::Source && !is_test(&g.files[*i].path)).collect();
        if (1..=6).contains(&truth.len()) && subject.split_whitespace().count() > 2 { cases.push((subject, truth)); }
    }
    cases.truncate(std::env::var("CASES").ok().and_then(|n| n.parse().ok()).unwrap_or(300));
    let score = |rank: &dyn Fn(&str) -> Vec<usize>| {
        let (mut hit, mut recall, mut mrr) = (0., 0., 0.);
        for (q, truth) in &cases {
            let v = rank(q);
            let top = &v[..v.len().min(8)];
            hit += truth.iter().any(|t| v.iter().take(5).any(|x| x == t)) as u8 as f64;
            recall += truth.iter().filter(|t| top.contains(t)).count() as f64 / truth.len() as f64;
            mrr += v.iter().position(|x| truth.contains(x)).map_or(0., |p| 1. / (p + 1) as f64);
        }
        let n = cases.len().max(1) as f64;
        format!("found in the first 5: {:>4.0}%  share of files in the first 8: {:>4.0}%  mean reciprocal rank {:.2}", hit / n * 100., recall / n * 100., mrr / n)
    };
    println!("{repo}: {} files, {} commits", g.files.len(), cases.len());
    println!("  1.0.0  {}", score(&|q| old_search(&g, q)));
    println!("  now    {}", score(&|q| f.rank(&g, q, &Near::default()).into_iter().map(|h| h.file).collect()));
    let (mut shown, mut right, mut bytes) = (0, 0, 0);
    for (q, truth) in &cases { let a = f.hint(&g, q, &Near::default(), 1200); if !a.files.is_empty() { shown += 1; bytes += a.text.len(); right += a.files.iter().any(|p| truth.contains(&g.index(p).unwrap())) as usize; } }
    println!("  added to prompts on its own: {shown} of {} times, with a right file {:.0}% of them, about {} tokens each", cases.len(), right as f64 / shown.max(1) as f64 * 100., bytes / shown.max(1) / 4);
    let idle = ["thanks, looks good", "continue", "yes do it", "commit and push", "what time is it", "write a haiku about rust", "run the tests again", "ok", "explain that again please", "why?"];
    let loud: Vec<&&str> = idle.iter().filter(|q| !f.hint(&g, q, &Near::default(), 1200).files.is_empty()).collect();
    println!("  silent for small talk: {} of {} {loud:?}", idle.len() - loud.len(), idle.len());
    if show { for (q, t) in cases.iter().take(12) { println!("--- {q}\n    truth {:?}\n{}", t.iter().map(|i| &g.files[*i].path).collect::<Vec<_>>(), f.hint(&g, q, &Near::default(), 700).text); } }
}

fn speed(repo: &str) {
    let root = Path::new(repo);
    let ms = |t: Instant| t.elapsed().as_secs_f64() * 1e3;
    let mid = |mut v: Vec<f64>| { v.sort_by(f64::total_cmp); (v[v.len() / 2], v[v.len() * 95 / 100]) };
    let t = Instant::now(); let g = graph::build(root, &Rules::default(), Graph::default(), &Progress::default()).unwrap(); let cold = ms(t);
    let t = Instant::now(); graph::store(&g).unwrap(); let save = ms(t);
    let t = Instant::now(); let mut g = graph::stored(root); let load = ms(t);
    let t = Instant::now(); let h = graph::build(root, &Rules::default(), g.clone(), &Progress::default()).unwrap(); let warm = ms(t); assert_eq!(h.files.len(), g.files.len());
    let t = Instant::now(); let f = Finder::new(&g); let index = ms(t);
    let size = serde_json::to_vec(&g).unwrap().len();
    let names: Vec<String> = g.files.iter().flat_map(|f| &f.symbols).step_by((g.files.iter().map(|f| f.symbols.len()).sum::<usize>() / 60).max(1)).map(|s| s.name.clone()).take(60).collect();
    let many = |q: &dyn Fn(&str)| mid(names.iter().map(|n| { let t = Instant::now(); q(n); ms(t) }).collect());
    let near = Near::default();
    let exact = many(&|n| { std::hint::black_box(f.rank(&g, n, &near)); });
    let task = many(&|n| { std::hint::black_box(f.hint(&g, &format!("Fix the {n} bug where the page logs users out after a refresh"), &near, 1200)); });
    let find = many(&|n| { std::hint::black_box(f.answer(&g, "find", n, &near, 8, 2400)); });
    let refs = many(&|n| { std::hint::black_box(f.answer(&g, "refs", n, &near, 8, 2400)); });
    let hub = (0..g.files.len()).max_by_key(|i| f.used_by[*i].len()).unwrap();
    let t = Instant::now(); let hit = f.impact(hub, 3).len(); let impact = ms(t);
    let one = g.files.iter().find(|f| f.role == Role::Source && f.lines > 50).unwrap().path.clone();
    let i = g.index(&one).unwrap(); g.files[i].stamp.1 += 1;
    let t = Instant::now(); assert!(g.update(&[one])); let update = ms(t);
    let t = Instant::now(); let places = g.layout().0.len(); let layout = ms(t);
    let symbols: usize = g.files.iter().map(|f| f.symbols.len()).sum();
    println!("{repo}: {} files, {} source, {symbols} definitions, {} imports, {} not found\n  first build {cold:.0} ms | unchanged {warm:.0} ms | save {save:.0} ms, {:.1} MB | load {load:.0} ms | search tables {index:.0} ms | one file changed {update:.1} ms | layout {layout:.0} ms of {places}\n  one name {:.2} ms (95%: {:.2}) | a task {:.2} ms (95%: {:.2}) | find answer {:.2} ({:.2}) | refs {:.1} ({:.1}) | impact {impact:.2} ms, {hit} files",
        g.files.len(), g.counts.source, g.files.iter().map(|f| f.uses.len()).sum::<usize>(), g.files.iter().map(|f| f.broken.len()).sum::<usize>(), size as f64 / 1e6, exact.0, exact.1, task.0, task.1, find.0, find.1, refs.0, refs.1);
}

fn make(dir: &str, n: usize) {
    const W: [&str; 24] = ["order", "cart", "session", "user", "price", "stock", "email", "queue", "report", "chart", "image", "token", "route", "theme", "invoice", "search", "cache", "audit", "export", "filter", "coupon", "address", "review", "shipping"];
    for i in 0..n {
        let (a, b, c) = (W[i % 24], W[i / 24 % 24], W[i / 576 % 24]);
        let d = Path::new(dir).join(format!("packages/{c}{}/src/{b}", i / 13824));
        if i % 24 == 0 || i < 24 { fs::create_dir_all(&d).unwrap(); }
        let cap = |s: &str| s[..1].to_uppercase() + &s[1..];
        let mut t = format!("import {{ {a}{} }} from './{}'\n", cap(W[(i + 1) % 24]), W[(i + 1) % 24]);
        for k in 0..6 { t += &format!("\n/** Handles the {a} of one {b}. */\nexport async function {a}{}{}(id: string, {c}: number) {{\n  const {b} = await load(id)\n  if (!{b}) return null\n  return {{ ...{b}, {c}, total: {c} * {k} }}\n}}\n", cap(b), cap(W[(i + k) % 24])); }
        fs::write(d.join(format!("{a}.ts")), t).unwrap();
    }
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    match a[0].as_str() {
        "quality" => for r in &a[1..] { if r != "-v" { quality(r, a.contains(&"-v".into())); } },
        "speed" => for r in &a[1..] { speed(r); },
        _ => make(&a[1], a[2].parse().unwrap()),
    }
}
