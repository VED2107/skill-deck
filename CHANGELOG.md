# Changelog

## [2.0.0](https://github.com/VED2107/skill-deck/compare/v1.0.0...v2.0.0) (2026-12-30)


### ⚠ BREAKING CHANGES

* sessions that are open during the update have to be restarted to connect.

### Features

* Skill Deck 2.0, see and steer every Claude Code session ([#17](https://github.com/VED2107/skill-deck/issues/17)) ([092973a](https://github.com/VED2107/skill-deck/commit/092973a1cd02c30bc4f38b8bd028d59e11e4297b))


### Bug Fixes

* build website images ahead of time ([#14](https://github.com/VED2107/skill-deck/issues/14)) ([96c5eb3](https://github.com/VED2107/skill-deck/commit/96c5eb3259f3421f3940a586c9619bcdecf99ffb))

## 1.0.0 (2026-12-29)

The first public version of Skill Deck: every Claude Code skill you have, behind one shortcut.

### Find

* Every skill on the PC in one window: personal, plugin and project skills, and those inside nested collections that Claude Code does not load by itself
* Ctrl+Shift+K over any program, or `/deck` inside Claude Code
* Search by name, or describe the work: each suggestion shows the words that matched
* Filters by kind and source, favorites, presets, and a constellation of the whole library

### Apply

* Tick skills and hand them to the next prompt, one session, one project or all projects, also while Claude is working
* See each skill move from Queued to Delivered to Loaded
* Several sessions side by side, each with its own skills
* Change the model and the effort of a running session

### Codebase

* A 3D map of the project with every file in it, built on your PC, to mark where Claude should start
* A lookup tool that lets Claude ask the map and answers with paths and line numbers

### Setup

* One installer, no administrator rights, nothing else to install besides Claude Code
* Updates from inside the app, checked against the published SHA-256
* Removes itself completely from Windows Settings

### Good to know

* Tested on Windows 11. The installer is not code signed yet, so Windows shows the publisher as unknown
