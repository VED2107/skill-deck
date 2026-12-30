# Measurements

One laptop: Core i5-10300H, 16 GB, Windows 11 with Defender on, 30 December 2026. Run them yourself: `tests/measure.py`, `tests/bench`, `tests/map.py`, `tests/show.py`, `tests/remote.py`.

## Program

| | 1.0.0 | 2.0 |
|---|---|---|
| Start until the window is there, median | 312 ms | 326 ms |
| Shortcut until the window is there, median | 14 ms | 15 ms |
| Memory with the window open | 69 MB | 67 MB |
| Memory in the background | 44 MB | 44 MB |
| Program | 11.8 MB | 13.5 MB |

## Index and search

| Project | Files | First reading | Nothing changed | One file changed | A name | A task |
|---|---|---|---|---|---|---|
| ripgrep | 231 | 0.24 s | | | | 0.4 ms |
| Base UI | 3,083 | 1.3 s | 0.5 s | 8 ms | 0.7 ms | 2.1 ms |
| Django | 7,135 | 3.9 s | 1.9 s | 3 ms | 0.1 ms | 1.9 ms |
| VS Code | 21,775 | 79 s | 2.7 s | 70 ms | 3.3 ms | 7.1 ms |
| Made up | 50,000 | 5.6 s | 2.0 s | 13 ms | 10 ms | 13 ms |

The first reading of VS Code was right after cloning, with Defender checking each file. The goal of 1 ms for a name holds up to a few thousand files, not beyond. 100,000 files were not measured.

## Does the search find the right file?

300 commits of each project: the subject of the commit is the question, the files it changed are the answer. Right file among the first five:

| Project | 1.0.0 | 2.0 |
|---|---|---|
| Base UI | 42% | 81% |
| Django | 29% | 79% |
| ripgrep | 49% | 83% |

## Does it help Claude?

Real headless sessions with Haiku, six questions about a private project of 509 files that the model cannot know, same warm prompt cache for both:

| | Map off | Map first |
|---|---|---|
| Right answers | 6 of 6 | 6 of 6 |
| Steps (tool calls) | 26 | 17 |
| Tokens sent | 631,508 | 541,489 |
| Cost | $0.0159 | $0.0144 |

This is small, and single questions differ a lot: one took more tokens with the map. For a well-known public project (ripgrep) the map did not save anything, because the model already knows it. The app therefore shows what the map did, and says that savings in your session are not measured.

## Which skills Claude sees

107 skills, real sessions: 3,016 tokens of descriptions as usual, 656 with one skill **selected first**, 60 with **selected only**.

## Writing to a session elsewhere

Send until the answer was there: 3.6 s, of which up to 0.7 s is the wait for the bridge. Stop until the session was idle: 0.5 s.
