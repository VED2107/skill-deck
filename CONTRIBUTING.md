# Contributing

Bug reports, ideas and pull requests are welcome. For a larger change, open an issue first, so nobody builds something twice.

## Set up

You need Windows, [Rust](https://rustup.rs) (the version in `rust-toolchain.toml` installs itself) and, for the website, Node 24.

```
cargo run                     # the app, with your own skills
cargo test
cargo clippy -- -D warnings
cd website && npm ci && npm run dev
```

To work with sample skills instead of your own:

```
python demo/make.py C:/skill-deck-demo <process id of any running program>
SKILL_DECK_HOME=C:/skill-deck-demo/home SKILL_DECK_DATA=C:/skill-deck-demo/data SKILL_DECK_INSTANCE=dev cargo run
```

## Where things are

| Path | What it holds |
|---|---|
| `src/core.rs` | Finds skills, ranks them, writes the selection |
| `src/parse.rs`, `src/graph.rs`, `src/find.rs`, `src/serve.rs` | The codebase map: reading, index, search, and the process sessions ask |
| `src/code.rs`, `src/now.rs` | The map on screen, the Session view |
| `src/term.rs`, `src/talk.rs`, `src/work.rs` | Terminals, conversations, starts and recipes |
| `src/ui.rs`, `src/input.rs` | The window |
| `src/setup.rs`, `src/update.rs`, `src/win.rs` | Install, updates, Windows calls |
| `bridge/` | The Claude Code plugin that connects sessions |
| `website/` | skilldeck.snowbros.me |
| `tests/` | End-to-end tests against a real Claude Code. They use a little of your plan, so CI does not run them |

`website/src/lib/deck.ts` repeats the ranking rules for the demo. If you change `recommend` or `categorize`, change both; `npm test` compares them with recorded results.

## Rules the app keeps

- Skill files are untrusted text. They are read, never run.
- A message or a stop reaches a session only when the user presses Send or Stop, and only through Claude Code's plugin interface. The app never sends keys to another program.
- The app itself sends nothing about the user's skills, prompts or code anywhere. Prompts, answers and terminal contents are not written down.
- No administrator rights.

## Pull requests

1. Branch from `main` and keep to one change.
2. Give the pull request a [conventional title](https://www.conventionalcommits.org), such as `fix: keep favorites after a plugin update`. It becomes the commit message and the changelog line.
3. The checks must pass. Pull requests are squashed when merged.

## Releases

Nobody edits version numbers. A bot keeps a release pull request up to date; merging it builds the installer, publishes it, and offers it to every installed copy.
