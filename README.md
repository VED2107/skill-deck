<p align="center"><picture><source media="(prefers-color-scheme: dark)" srcset="assets/mark-on-dark.svg"><img src="assets/mark-on-light.svg" height="56" alt=""></picture></p>
<h1 align="center">Skill Deck</h1>
<p align="center"><b>See what Claude sees.</b></p>
<p align="center"><a href="https://github.com/VED2107/skill-deck/actions/workflows/ci.yml"><img src="https://github.com/VED2107/skill-deck/actions/workflows/ci.yml/badge.svg" alt="Checks"></a> <a href="https://github.com/VED2107/skill-deck/releases/latest"><img src="https://img.shields.io/github/v/release/VED2107/skill-deck" alt="Newest version"></a> <a href="LICENSE"><img src="https://img.shields.io/github/license/VED2107/skill-deck" alt="MIT licence"></a></p>
<p align="center"><a href="https://skilldeck.snowbros.me"><b>Website and demo</b></a> · <a href="https://github.com/VED2107/skill-deck/releases/latest/download/SkillDeckSetup.exe"><b>Download for Windows</b></a> · <a href="https://skilldeck.snowbros.me/docs">Documentation</a></p>

![The Session view: what Claude is doing, the project as a map with Claude's route, a timeline and the context](website/src/shots/now.png)

Skill Deck is a native Windows app for Claude Code. It gives Claude the right skills and the right files, and gives you one place to see and steer every session, also the ones in your editor.

- **Every session, wherever it runs.** A session in VS Code, Cursor or another terminal is a tab. Read it as a conversation, write to it, stop it, change its model and effort.
- **Terminals inside.** Start up to six Claude Code sessions one after another, each in its own Git worktree if you like. Save the set-up as a recipe.
- **A map that finds files for Claude.** Turn it on once. Each prompt then goes along with the few places in your code that fit it, as paths and line numbers. It runs on your PC, without a model. [Measurements](docs/benchmarks.md)
- **See what Claude sees.** The files it used, in order, on a live map. A timeline you can drag. What fills its context.
- **Every skill, one shortcut.** **Ctrl+Shift+K** opens the deck over any program. Type a name or describe the work, tick what fits, apply it while Claude works. Choose whether Claude sees all skill descriptions or only yours.

![A session from another terminal as a conversation, with a message field, stop, and the live map](website/src/shots/talk.png)

## Install

You need 64-bit Windows and [Claude Code](https://code.claude.com). Tested on Windows 11. Run [`SkillDeckSetup.exe`](https://github.com/VED2107/skill-deck/releases/latest/download/SkillDeckSetup.exe); it needs no administrator rights. Sessions connect when they start, so restart the ones that are open, also after the update from 1.0.

The installer is not code signed yet: Windows will say the publisher is unknown. Every release lists its SHA-256 and has a [build attestation](SECURITY.md).

[Update, remove, troubleshoot](https://skilldeck.snowbros.me/install) · [Known limits](https://skilldeck.snowbros.me/docs) · [Changelog](CHANGELOG.md)

## Privacy

No account, no analytics. The app sends skills, prompts and code nowhere. What you apply or write, and the places the map finds, go to Claude as part of your own session. Once a day the app asks GitHub for the newest version number, which Settings can turn off. [Details](https://skilldeck.snowbros.me/privacy)

## How it works

The app is Rust with [GPUI](https://gpui.rs). A small Claude Code plugin in [`bridge/`](bridge) runs inside each session. They talk through files in `%LOCALAPPDATA%\SkillDeck`, and the plugin uses Claude Code's own hooks. Nothing is typed into another program, and skill files are read but never run. [Architecture](docs/architecture.md) · [State of 2.0](docs/2.0/STATUS.md)

## Questions people ask

**How do I see all my Claude Code skills in one place?** Install Skill Deck and press Ctrl+Shift+K. It lists personal, project and plugin skills, and skills inside nested collections that Claude Code does not load by itself.

**How do I use a skill in a session that is already running?** Tick it and press Apply. Claude gets it at its next step; there is no restart.

**Can I control a session in my editor?** Yes. Open Terminal, press its tab and write. When Claude asks for permission, answer in the editor.

**Does it work with the Claude Code plugins I have?** Yes. It reads what is installed and changes none of it.

**Mac or Linux?** Not yet. [Say so](https://github.com/VED2107/skill-deck/discussions) if you want it.

If Skill Deck saves you time, a star helps other people find it.

## Take part

Ideas, bug reports and pull requests are welcome: see [CONTRIBUTING.md](CONTRIBUTING.md). Report security problems [privately](SECURITY.md).

[MIT licence](LICENSE). Built by [Ved Chauhan](https://ved.snowbros.me) at [Snowbros](https://snowbros.me). Skill Deck is independent and is not made or endorsed by Anthropic. The skills in the screenshots are made up; the map shows [Base UI](https://github.com/mui/base-ui) (MIT, © Material-UI SAS).
