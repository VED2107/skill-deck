# Skill Deck 2.0: working checklist

Branch `skill-deck-2`, worktree `D:/PROJECTS/skill-deck-2`, build cache `CARGO_TARGET_DIR=D:/PROJECTS/skill-deck/target`.
Nothing here is pushed, released or deployed without Ved's approval.

## Decisions
- Retrieval first. Automatic, no manual selection: the bridge ranks files for every prompt with the local index and adds the best locations; `codebase_map` answers follow-ups.
- One `skill-deck --serve` child per session, opened by the bridge with `$.process.open`: index in memory, file watcher, JSON lines over its own pipes. No port, ends with the session.
- `src/parse.rs` is a scanner instead of tree-sitter: exact ranges for well-formed code, one pass, no C grammars in the program.
- Skill visibility uses the `prompt.attachment` hook on `skill_listing`: it covers plugin skills too and writes no settings file.
- Context figures come from `$.session.usage({ breakdown: 'summary' })`.
- Terminal: ConPTY through `alacritty_terminal`. Background sessions through `claude attach`.

## Baseline 1.0.0 (2026-12-30, this PC)
start to window 312 ms, shortcut to window 14 ms, memory open 69 MB / background 44 MB (working set), program 11.76 MB,
`--map` lookup: 60 ms (small) to 81 ms (509 files) with a warm cache, 1131 ms cold.

## Stages
- [ ] 2 Index: complete inventory, scopes, restricted files, watcher, ranges
- [ ] 3 Retrieval: server, ranking, automatic context, toggle, receipts, benchmark
- [ ] 4 Map: activity, Follow Claude, focus region, impact, detail levels
- [ ] 5 Skill visibility and context inspector
- [ ] 6 Sessions: create, attach, resume, states
- [ ] 7 Terminal
- [ ] 8 Recipes, timeline, conflicts
- [ ] 9 One visual language, keyboard, motion
- [ ] 10 Stress tests, docs, release candidate
