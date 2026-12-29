<p align="center"><picture><source media="(prefers-color-scheme: dark)" srcset="assets/mark-on-dark.svg"><img src="assets/mark-on-light.svg" height="56" alt=""></picture></p>
<h1 align="center">Skill Deck</h1>
<p align="center"><b>Every Claude Code skill you have. One shortcut.</b></p>
<p align="center"><a href="https://github.com/VED2107/skill-deck/actions/workflows/ci.yml"><img src="https://github.com/VED2107/skill-deck/actions/workflows/ci.yml/badge.svg" alt="Checks"></a> <a href="https://github.com/VED2107/skill-deck/releases/latest"><img src="https://img.shields.io/github/v/release/VED2107/skill-deck" alt="Newest version"></a> <a href="LICENSE"><img src="https://img.shields.io/github/license/VED2107/skill-deck" alt="MIT licence"></a></p>
<p align="center"><a href="https://skilldeck.snowbros.me"><b>Website and demo</b></a> · <a href="https://github.com/VED2107/skill-deck/releases/latest/download/SkillDeckSetup.exe"><b>Download for Windows</b></a> · <a href="https://skilldeck.snowbros.me/docs">Documentation</a></p>

![Skill Deck: describe the work, tick the skills that fit, apply them, change model and effort](docs/images/demo.gif)

Claude Code skills pile up: your own, those from plugins, whole collections. Installed is not the same as remembered. Skill Deck is a native Windows app that finds all of them, suggests the ones that fit what you are about to do, and hands your choice to the Claude Code session you are working in.

- **Ctrl+Shift+K** opens it over any program. `/deck` opens it from Claude Code.
- **Search or describe.** Type a name, or a sentence about the work. Each suggestion shows the words that matched. There is no AI in it, and nothing is uploaded.
- **Apply while Claude works.** Claude gets the skills at its next step or with your next prompt, and the app shows when each one was really loaded.
- **Every session on its own.** Skills, effort and codebase focus belong to one session. Favorites and presets are shared.
- **Model and effort** of a running session, from the same bar.
- **Codebase in 3D.** See the project, mark where Claude should start, and give Claude a lookup tool that answers with paths and line numbers.
- **Updates itself** when you press Update.

![The codebase map of Base UI, a public repository](website/src/shots/codemap.png)

## Install

You need 64-bit Windows and [Claude Code](https://code.claude.com). Tested on Windows 11. Run [`SkillDeckSetup.exe`](https://github.com/VED2107/skill-deck/releases/latest/download/SkillDeckSetup.exe); it needs no administrator rights. Sessions connect when they start, so restart the ones that are open.

This is a beta and the installer is not code signed yet: Windows will say the publisher is unknown. Every release lists its SHA-256 and has a [build attestation](SECURITY.md).

[Update, remove, troubleshoot](https://skilldeck.snowbros.me/install) · [Known limits](https://skilldeck.snowbros.me/docs) · [Changelog](CHANGELOG.md)

## Privacy

No account, no analytics. Skills, prompts and code are not sent anywhere by the app. What you apply goes to Claude as part of your own session. Once a day the app asks GitHub for the newest version number, which Settings can turn off. [Details](https://skilldeck.snowbros.me/privacy)

## How it works

The app is Rust with [GPUI](https://gpui.rs). A small Claude Code plugin in [`bridge/`](bridge) runs inside each session. They talk through files in `%LOCALAPPDATA%\SkillDeck`: the app writes a selection, and the plugin adds it to Claude's context with Claude Code's own hooks. Nothing is typed into the terminal, and skill files are read but never run.

## Questions people ask

**How do I see all my Claude Code skills in one place?** Install Skill Deck and press Ctrl+Shift+K. It lists personal, project and plugin skills, and skills inside nested collections that Claude Code does not load by itself.

**How do I use a skill in a session that is already running?** Tick it and press Apply. Claude gets it at its next step; there is no restart.

**Does it work with the Claude Code plugins I have?** Yes. It reads what is installed and changes none of it.

**Mac or Linux?** Not yet. [Say so](https://github.com/VED2107/skill-deck/discussions) if you want it.

If Skill Deck saves you time, a star helps other people find it.

## Take part

Ideas, bug reports and pull requests are welcome: see [CONTRIBUTING.md](CONTRIBUTING.md). Report security problems [privately](SECURITY.md).

[MIT licence](LICENSE). Built by [Ved Chauhan](https://ved.snowbros.me) at [Snowbros](https://snowbros.me). Skill Deck is independent and is not made or endorsed by Anthropic. The skills in the screenshots are made up; the map shows [Base UI](https://github.com/mui/base-ui) (MIT, © Material-UI SAS).
