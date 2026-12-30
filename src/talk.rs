//! A session read as a conversation, wherever it runs: an IDE, another terminal or a tab here.
//! The text comes from the file Claude Code itself keeps. It is held in memory while shown and never copied anywhere.
//! Messages go through the bridge, which hands them to Claude Code's own plugin interface. Nothing is typed into another program.
use crate::core;
use crate::ui::{AMBER, BASE, DISPLAY, Deck, IVORY, LINE, MONO, MUTED, ORANGE, RAISED, RED, SOFT, button, model_name, quiet};
use gpui::{AnyElement, Context, FontWeight, HighlightStyle, Role, StyledText, Window, div, prelude::*, px, rgb};
use serde_json::Value;
use std::{fs, io::{Read, Seek, SeekFrom}, ops::Range, path::PathBuf};

/// How far back a conversation is read when it opens, and how much of it stays on screen.
const TAIL: u64 = 3 << 20;
const KEEP: usize = 90;

#[derive(Clone, Debug, PartialEq)]
pub enum Said { You(String), Claude(String), /** Tool steps in a row: what was done with what, and whether it failed. */ Did(Vec<(String, String, bool)>) }

#[derive(Default)]
pub struct Talk { of: String, file: Option<PathBuf>, at: u64, rest: Vec<u8>, pub said: Vec<Said>, ids: Vec<(String, usize, usize)> }

fn cut(s: &str, n: usize) -> String { let mut t: String = s.chars().take(n).collect(); if t.len() < s.len() { t.push('\u{2026}'); } t }
/// What the user wrote, without what programs add around it.
fn plain(s: &str) -> Option<String> {
    let mut s = s.to_string();
    for tag in ["system-reminder", "local-command-stdout", "command-message", "ide_opened_file", "ide_selection"] { while let (Some(a), Some(b)) = (s.find(&format!("<{tag}>")), s.find(&format!("</{tag}>"))) { if b < a { break; } s.replace_range(a..b + tag.len() + 3, ""); } }
    if let (Some(a), Some(b)) = (s.find("<command-name>"), s.find("</command-name>")) && a < b { return Some(s[a + 14..b].to_string()); }
    let s = s.trim();
    (!s.is_empty() && !s.starts_with("<task-notification") && !s.starts_with("Caveat: The messages below") && !s.starts_with("[Request interrupted")).then(|| cut(s, 6000))
}
/// A tool step in few words: the verb a person would use, and the file, command or question.
fn step(name: &str, input: &Value) -> (String, String) {
    let s = |k: &str| input[k].as_str().unwrap_or("").to_string();
    let file = |k: &str| { let p = s(k).replace('\\', "/"); p.rsplit('/').next().unwrap_or("").to_string() };
    let (verb, what) = match name {
        "Read" => ("Read", file("file_path")), "Edit" | "MultiEdit" => ("Changed", file("file_path")), "Write" => ("Wrote", file("file_path")), "NotebookEdit" => ("Changed", file("notebook_path")),
        "Bash" | "PowerShell" => ("Ran", if s("description").is_empty() { s("command") } else { s("description") }), "Grep" | "Glob" => ("Searched", s("pattern")), "Skill" => ("Loaded skill", s("skill")),
        "Agent" | "Task" => ("Asked an agent", s("description")), "WebFetch" => ("Opened", s("url")), "WebSearch" => ("Searched the web", s("query")), n if n.ends_with("codebase_map") => ("Asked the map", s("query")),
        n => ("Used", n.rsplit("__").next().unwrap_or(n).to_string()),
    };
    (verb.into(), cut(what.lines().next().unwrap_or(""), 90))
}

impl Talk {
    /// Follow another session, from the end of its conversation.
    pub fn open(&mut self, id: &str) { if self.of != id { *self = Talk { of: id.into(), ..Default::default() }; self.read(); } }
    /// Read what was added since the last time. Whether there was anything.
    pub fn read(&mut self) -> bool {
        if self.of.is_empty() || !self.of.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') { return false; }
        if self.file.is_none() { let name = format!("{}.jsonl", self.of); self.file = fs::read_dir(core::claude_dir().join("projects")).into_iter().flatten().flatten().map(|d| d.path().join(&name)).find(|p| p.is_file()); }
        let Some(mut f) = self.file.as_ref().and_then(|p| fs::File::open(p).ok()) else { return false };
        let size = f.metadata().map_or(0, |m| m.len());
        if size < self.at { (self.at, self.rest) = (0, vec![]); self.said.clear(); self.ids.clear(); }
        if size == self.at { return false; }
        let skip = self.at == 0 && size > TAIL;
        if skip { self.at = size - TAIL; }
        if f.seek(SeekFrom::Start(self.at)).is_err() { return false; }
        let mut b = std::mem::take(&mut self.rest);
        let Ok(n) = f.take(size - self.at).read_to_end(&mut b) else { return false };
        self.at += n as u64;
        // The last line may still be being written.
        let end = b.iter().rposition(|c| *c == b'\n').map_or(0, |i| i + 1);
        self.rest = b.split_off(end);
        let text = String::from_utf8_lossy(&b).into_owned();
        self.add(text.lines().skip(skip as usize))
    }
    fn add<'a>(&mut self, lines: impl Iterator<Item = &'a str>) -> bool {
        let mut any = false;
        for l in lines {
            // Most of the file is bookkeeping: look before parsing.
            if !(l.contains("\"type\":\"user\"") || l.contains("\"type\":\"assistant\"")) || l.contains("\"type\":\"api-request-blob\"") { continue; }
            let Ok(v) = serde_json::from_str::<Value>(l) else { continue };
            if v["isSidechain"] == true || v["isMeta"] == true || v["isCompactSummary"] == true { continue; }
            let c = &v["message"]["content"];
            let parts: Vec<Value> = match c { Value::String(s) => vec![serde_json::json!({ "type": "text", "text": s })], Value::Array(a) => a.clone(), _ => continue };
            for p in parts {
                match (v["type"].as_str(), p["type"].as_str()) {
                    (Some("user"), Some("text")) => if let Some(s) = plain(p["text"].as_str().unwrap_or("")) { self.said.push(Said::You(s)); any = true; },
                    (Some("assistant"), Some("text")) => { let s = p["text"].as_str().unwrap_or("").trim(); if !s.is_empty() { self.said.push(Said::Claude(cut(s, 12_000))); any = true; } }
                    (Some("assistant"), Some("tool_use")) => {
                        let (a, b) = step(p["name"].as_str().unwrap_or(""), &p["input"]);
                        if !matches!(self.said.last(), Some(Said::Did(_))) { self.said.push(Said::Did(vec![])); }
                        let at = self.said.len() - 1;
                        if let Some(Said::Did(d)) = self.said.last_mut() { d.push((a, b, false)); self.ids.push((p["id"].as_str().unwrap_or("").into(), at, d.len() - 1)); }
                        any = true;
                    }
                    (Some("user"), Some("tool_result")) if p["is_error"] == true => if let Some((_, i, j)) = self.ids.iter().rfind(|x| p["tool_use_id"] == x.0.as_str()) && let Some(Said::Did(d)) = self.said.get_mut(*i) { d[*j].2 = true; any = true; },
                    _ => {}
                }
            }
        }
        if self.said.len() > KEEP { let n = self.said.len() - KEEP; self.said.drain(..n); self.ids.retain_mut(|x| { if x.1 < n { return false; } x.1 -= n; true }); }
        any
    }
}

/// The little formatting that matters when reading: bold, code and headings. Returns the text without marks, and where they were.
fn marks(s: &str) -> (String, Vec<(Range<usize>, bool)>) {
    let (mut out, mut at) = (String::new(), vec![]);
    let mut rest = s;
    while let Some(i) = rest.find(['*', '`']) {
        let mark = if rest[i..].starts_with("**") { "**" } else if rest[i..].starts_with('`') { "`" } else { out.push_str(&rest[..i + 1]); rest = &rest[i + 1..]; continue };
        out.push_str(&rest[..i]);
        let after = &rest[i + mark.len()..];
        match after.find(mark) { Some(e) if e > 0 && !after[..e].contains("\n\n") => { let a = out.len(); out.push_str(&after[..e]); at.push((a..out.len(), mark == "`")); rest = &after[e + mark.len()..]; } _ => { out.push_str(mark); rest = after; } }
    }
    out.push_str(rest);
    (out, at)
}
fn prose(s: &str) -> AnyElement {
    let (t, at) = marks(s);
    StyledText::new(t).with_highlights(at.into_iter().map(|(r, code)| (r, if code { HighlightStyle { color: Some(rgb(0xe9c98f).into()), ..Default::default() } } else { HighlightStyle { font_weight: Some(FontWeight::SEMIBOLD), color: Some(rgb(IVORY).into()), ..Default::default() } }))).into_any_element()
}
/// Claude's answer as blocks: paragraphs, headings, lists, tables and code.
fn answer(s: &str) -> Vec<AnyElement> {
    let mut out = vec![];
    for (i, block) in s.split("```").enumerate() {
        if i % 2 == 1 { let code = block.split_once('\n').map_or(block, |x| x.1).trim_end(); out.push(div().px(px(14.)).py(px(10.)).rounded(px(8.)).bg(rgb(BASE)).font_family(*MONO).text_size(px(12.)).line_height(px(18.)).text_color(rgb(SOFT)).child(code.to_string()).into_any_element()); continue; }
        for p in block.split("\n\n").map(str::trim).filter(|p| !p.is_empty()) {
            if let Some(h) = p.lines().next().filter(|l| l.starts_with('#')) {
                out.push(div().pt(px(6.)).font_family(*DISPLAY).font_weight(FontWeight::SEMIBOLD).text_size(px(16.)).text_color(rgb(IVORY)).child(h.trim_start_matches('#').trim().replace("**", "")).into_any_element());
                let rest = p.lines().skip(1).collect::<Vec<_>>().join("\n");
                if !rest.trim().is_empty() { out.push(prose(&rest)); }
            } else if p.starts_with('|') {
                // The rule under a table's head says nothing here.
                let rows: Vec<Vec<String>> = p.lines().filter(|l| l.chars().any(|c| !matches!(c, '|' | '-' | ':' | ' '))).map(|l| l.trim().trim_matches('|').split('|').map(|c| c.trim().to_string()).collect()).collect();
                out.push(div().flex().flex_col().children(rows.into_iter().enumerate().map(|(n, r)| div().flex().gap(px(14.)).py(px(5.)).border_b_1().border_color(rgb(LINE)).text_size(px(13.)).when(n == 0, |e| e.text_color(rgb(MUTED))).children(r.into_iter().map(|c| div().flex_1().min_w_0().child(prose(&c)))))).into_any_element());
            } else if p.lines().all(|l| l.trim_start().starts_with(['-', '*', '+']) || l.trim_start().split_once(". ").is_some_and(|x| x.0.parse::<u8>().is_ok()) || l.starts_with("  ")) {
                out.push(div().flex().flex_col().gap(px(4.)).children(p.lines().map(|l| {
                    let t = l.trim_start();
                    let (dot, t) = match t.split_once(' ') { Some((d, r)) if matches!(d, "-" | "*" | "+") => ("\u{2022}".to_string(), r), Some((d, r)) if d.ends_with('.') && d.trim_end_matches('.').parse::<u8>().is_ok() => (d.to_string(), r), _ => (String::new(), t) };
                    div().flex().gap(px(8.)).pl(px((l.len() - l.trim_start().len()).min(6) as f32 * 6.)).child(div().flex_none().w(px(16.)).text_color(rgb(MUTED)).child(dot)).child(div().flex_1().min_w_0().child(prose(t)))
                })).into_any_element());
            } else { out.push(prose(p)); }
        }
    }
    out
}

impl Deck {
    /// Hand a message to the session on screen. Only the user's own click or Enter leads here.
    pub fn send(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (Some(id), text) = (self.work.reading.clone(), self.work.composer.as_ref().map_or(String::new(), |c| c.read(cx).content.trim().to_string())) else { return };
        if text.is_empty() { return; }
        match core::say(&id, Some(&text)) {
            Ok(()) => { if let Some(c) = &self.work.composer { c.update(cx, |i, cx| i.set("", window, cx)); } self.work.sent = Some((text, std::time::Instant::now())); self.work.feed.scroll_to_bottom(); }
            Err(e) => self.say(format!("Not sent: {e}"), true, cx),
        }
        cx.notify();
    }

    pub fn conversation(&self, id: &str, cx: &mut Context<Self>) -> AnyElement {
        let Some(s) = self.sessions.iter().find(|s| s.id == id) else { return div().p(px(24.)).text_color(rgb(MUTED)).child("This session has ended. You can take it up again with Resume.").into_any_element() };
        let busy = s.status == "busy";
        let ours = cx.default_global::<crate::term::Tabs>().all.iter().any(|t| t.pid == s.pid);
        let place = if ours { "in Skill Deck".to_string() } else { format!("in {}", self.work.host(s.pid)) };
        let last = self.work.talk.said.len().saturating_sub(1);
        let state = match (s.connected, busy) { (false, _) => "not connected", (_, true) => "working", _ => "waiting for you" };
        let waiting = self.work.sent.as_ref().filter(|x| x.1.elapsed().as_secs() < 90 && !self.work.talk.said.iter().rev().take(6).any(|y| matches!(y, Said::You(t) if *t == x.0)));
        let you = |t: &str| div().max_w(px(720.)).font_family(*DISPLAY).font_weight(FontWeight::MEDIUM).text_size(px(18.)).line_height(px(25.)).text_color(rgb(IVORY)).child(cut(t, 900));
        div().flex().flex_col().flex_1().min_w_0().min_h_0()
            .child(div().flex_none().px(px(24.)).pt(px(4.)).pb(px(14.)).child(div().truncate().font_family(*DISPLAY).font_weight(FontWeight::SEMIBOLD).text_size(px(28.)).line_height(px(35.)).child(s.name.clone()))
                .child(div().flex().items_center().gap(px(7.)).text_size(px(13.)).text_color(rgb(SOFT)).child(div().size(px(7.)).rounded_full().bg(rgb(if busy { AMBER } else { MUTED }))).child(format!("{}, {state}, {place}{}", s.cwd.file_name().unwrap_or_default().to_string_lossy(), if s.model.is_empty() { String::new() } else { format!(", {}", model_name(&s.model)) }))))
            .child(div().id("feed").role(Role::Log).aria_label("Conversation").flex_1().min_h_0().overflow_y_scroll().track_scroll(&self.work.feed).px(px(24.)).pb(px(20.)).flex().flex_col().gap(px(12.))
                .when(self.work.talk.said.is_empty(), |e| e.child(div().text_size(px(14.)).text_color(rgb(MUTED)).child("Nothing said yet. Write the first message below.")))
                .children(self.work.talk.said.iter().enumerate().map(|(i, x)| match x {
                    Said::You(t) => div().flex_none().pt(px(if i == 0 { 0. } else { 20. })).child(you(t)),
                    Said::Claude(t) => div().flex_none().max_w(px(720.)).flex().flex_col().gap(px(9.)).text_size(px(14.)).line_height(px(22.)).text_color(rgb(0xd9cfc0)).children(answer(t)),
                    Said::Did(v) => {
                        // A long run of steps shows its last few; what counts is where Claude is now.
                        let hide = v.len().saturating_sub(4);
                        div().flex_none().flex().flex_col().gap(px(3.)).text_size(px(12.5)).text_color(rgb(MUTED)).when(hide > 0, |e| e.child(format!("{hide} earlier steps"))).children(v.iter().enumerate().skip(hide).map(|(j, (verb, what, bad))| {
                            let now = busy && i == last && j + 1 == v.len();
                            div().flex().items_center().gap(px(8.)).child(div().flex_none().size(px(5.)).rounded_full().bg(rgb(if *bad { RED } else if now { AMBER } else { 0x5b5248 }))).child(div().flex_none().text_color(rgb(if now { AMBER } else { SOFT })).child(verb.clone())).child(div().min_w_0().truncate().child(if *bad { format!("{what} (failed)") } else { what.clone() }))
                        }))
                    }
                }))
                .when_some(waiting, |e, (t, _)| e.child(div().flex_none().pt(px(20.)).opacity(0.55).child(you(t)).child(div().text_size(px(12.)).text_color(rgb(MUTED)).child(if busy { "On its way. Claude reads it at its next step." } else { "On its way." })))))
            .child(div().flex_none().mx(px(20.)).mb(px(16.)).map(|e| if s.remote {
                e.flex().items_center().gap(px(8.)).pl(px(16.)).pr(px(8.)).h(px(50.)).rounded(px(12.)).bg(rgb(RAISED)).text_size(px(14.)).child(div().flex_1().min_w_0().overflow_hidden().children(self.work.composer.clone()))
                    .when(busy, |e| e.child(quiet(button("halt", "Stop Claude")).h(px(34.)).bg(rgb(0x3d3730)).child("Stop").on_click(cx.listener(|d, _, _, cx| { if let Some(i) = d.work.reading.clone() { match core::say(&i, None) { Ok(()) => d.say("Stopping. Claude keeps what it did so far.", false, cx), Err(e) => d.say(format!("Could not stop it: {e}"), true, cx) } } }))))
                    .child(button("send", "Send").h(px(34.)).px(px(16.)).bg(rgb(ORANGE)).text_color(rgb(BASE)).font_weight(FontWeight::SEMIBOLD).hover(|s| s.bg(rgb(0xe67a40))).active(|s| s.bg(rgb(0xc45720))).child("Send").on_click(cx.listener(|d, _, w, cx| d.send(w, cx))))
            } else { e.p(px(14.)).rounded(px(12.)).bg(rgb(RAISED)).text_size(px(13.)).text_color(rgb(SOFT)).child("You can read along. To write from here, restart this session once with claude --resume, so it gets the new bridge.") }))
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn a_conversation_is_read_as_it_grows() {
        let mut t = Talk::default();
        assert!(t.add([
            r#"{"type":"user","message":{"role":"user","content":"Fix it <system-reminder>secret plumbing</system-reminder>"}}"#,
            r#"{"type":"user","isMeta":true,"message":{"role":"user","content":"hidden"}}"#,
            r#"{"type":"assistant","message":{"content":[{"type":"thinking","thinking":"x"}]}}"#,
            r#"{"type":"assistant","message":{"content":[{"type":"tool_use","id":"a","name":"Read","input":{"file_path":"C:\\p\\a.rs"}}]}}"#,
            r#"{"type":"assistant","message":{"content":[{"type":"tool_use","id":"b","name":"Bash","input":{"command":"cargo test"}}]}}"#,
            r#"{"type":"user","message":{"content":[{"type":"tool_result","tool_use_id":"b","is_error":true,"content":"no"}]}}"#,
            r#"{"type":"assistant","isSidechain":true,"message":{"content":[{"type":"text","text":"agent"}]}}"#,
            r#"{"type":"assistant","message":{"content":[{"type":"text","text":"Done."}]}}"#, "{broken \"type\":\"user\"",
        ].into_iter()));
        assert_eq!(t.said, [Said::You("Fix it".into()), Said::Did(vec![("Read".into(), "a.rs".into(), false), ("Ran".into(), "cargo test".into(), true)]), Said::Claude("Done.".into())]);
        for i in 0..200 { t.add(std::iter::once(format!(r#"{{"type":"user","message":{{"content":"m{i}"}}}}"#).as_str())); }
        assert!(t.said.len() == KEEP && t.ids.is_empty());
    }
    #[test] fn marks_are_taken_out() {
        let (t, m) = marks("a **b** `c` 2 * 3 **open");
        assert_eq!((t.as_str(), m), ("a b c 2 * 3 **open", vec![(2..3, false), (4..5, true)]));
    }
}
