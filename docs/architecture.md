# How Skill Deck 2 works

The app is one Rust program with a [GPUI](https://gpui.rs) window. A small Claude Code plugin, the bridge, runs inside each session. They share a folder, `%LOCALAPPDATA%\SkillDeck`, and nothing else: no port, no server on the network, no account.

| Part | Files |
|---|---|
| Skills: find, rank, hand over | `src/core.rs`, `src/ui.rs` |
| Index of the project | `src/parse.rs` (reads code), `src/graph.rs` (files, imports, storage), `src/watch.rs` (changes) |
| Search and hints | `src/find.rs`, `src/serve.rs` |
| Map | `src/code.rs` |
| Session view, commands | `src/now.rs`, `src/live.rs` |
| Terminals, conversations, starts and recipes | `src/term.rs`, `src/talk.rs`, `src/work.rs` |
| Bridge | `bridge/hooks/register.ts` |

## Index

`git ls-files` lists the project, with nested repositories; a folder without Git is walked. Links and junctions are listed and never followed. Every file is in the index. Source files are read for definitions with line ranges, routes and imports, including `tsconfig` paths and workspace packages. Files that can hold secrets are listed by name and never opened. An import that cannot be resolved is counted as such, not guessed.

The reader is a scanner, not a full parser: exact for well-formed code, one pass, no extra libraries. The index is stored under `graphs/`, written to a temporary file first and thrown away if it is damaged or from another version. A Windows folder watch reports changes, and only changed files are read again.

`projects.json` holds what to include for each project (Codebase, Index).

## Retrieval

The bridge starts `skill-deck.exe --serve` once for each session and talks to it through its own pipes. With **Map first** it asks for the places that fit each prompt and adds at most six files, as paths and line ranges, to what Claude reads with that prompt. If the index is not ready within 0.7 seconds, or nothing fits well, it adds nothing. Claude can go on with the tool `codebase_map`: `find`, `refs`, `impact`, `outline`, `changed`. **Before search** refuses `Grep` and `Glob` until the map was asked in that turn. A shell command can still search, so this is guidance and not a boundary.

Ranking weighs rare words, names, paths, related words, imports and what the session already used. No model and no network are involved. A project root must be a real project folder: a drive, the home folder and network paths are refused.

## Which skills Claude sees

Claude Code builds a list of skill descriptions. The bridge shortens or filters that text for one session (**Selected first**, **Selected only**). **Selected only** also refuses the Skill tool for others. No settings file is written. Rules set by an administrator are applied by Claude Code before and after, as always.

## Sessions

Claude Code records its open sessions itself; the app reads that list. A session that runs elsewhere is shown from the conversation file Claude Code keeps. A message or a stop is written to `say/<session>.json`. The bridge takes it within a second and calls Claude Code's own `prompt.submit` or `turn.abort`. Requests older than a minute are dropped. No keys are sent to another program, and permission questions stay in the session's own window.

Terminals inside the app are Windows pseudo consoles, read by `alacritty_terminal`. Pasted text loses its control characters, and several lines are confirmed first when the program would run each of them. Programs in a terminal cannot reach the clipboard through escape codes.

A recipe holds names and choices only. Imported ones are checked field by field, unknown fields are refused, and nothing starts by itself.

## What is written down

For each session: paths of files Claude used and when, the size of its context, and how many skills were listed. No prompts, no answers, no source text, no terminal contents. "Forget this session" removes it.
