# SnipScrub

A Windows tray app that hides secrets and personal info in screenshots before you share them, 100% on your PC. This file is the map: it routes and holds no detail.

## Where things live

| Path | What it holds |
|---|---|
| `crates/core/` | the redaction pipeline as a library: read, detect, burn, verify |
| `crates/cli/` | the `snipscrub` command-line tool, a thin layer over core |
| `app/` | the tray app, in Tauri: Rust in `app/src-tauri/`, its window's page in React |
| `eval/` | accuracy checks against labeled screenshots |
| `.github/` | the checks GitHub runs on every push to `main` and every pull request, and the form for mistakes |
| `README.md` | the project's front page: the problem, what SnipScrub does about it, its results and what's next. How to use the app is in `docs/guide.md`, how to build it in `CONTRIBUTING.md` |
| `docs/plan.md` | milestones and what's next |
| `docs/decisions/` | one numbered file per decision (a shelf) |
| `_templates/` | blank starters: new shelf items are copies, not blank pages |

Every folder has a `CONTEXT.md`: what it reads, what it does, what it writes, how it's checked.

## Route by task

| If you want to | Start at | Done when |
|---|---|---|
| pick the next piece of work | [docs/plan.md](docs/plan.md) | you've taken the first open item |
| change how text is read | [crates/core/CONTEXT.md](crates/core/CONTEXT.md) | its check passes |
| change the command-line tool | [crates/cli/CONTEXT.md](crates/cli/CONTEXT.md) | its check passes |
| change or run the tray app | [app/CONTEXT.md](app/CONTEXT.md) | its check passes |
| measure accuracy | [eval/CONTEXT.md](eval/CONTEXT.md) | a report exists in `eval/output/` |
| record a decision | [_templates/decision.md](_templates/decision.md) | the copy is in `docs/decisions/` and linked from the plan |

## Rules that never bend

1. No network code. SnipScrub never sends anything anywhere: no HTTP clients, no telemetry, no update pings.
2. Redacting means replacing pixels with a solid color and re-encoding the image from scratch. Never blur or pixelate.
3. The app never saves an unredacted copy of anything: no caches, no temp files.
4. Real personal data never enters this repo, including test images, issues and examples.

## Build and check

```
cargo build --release
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
```

The first builds everything but the tray app, which is built with npm: see [app/CONTEXT.md](app/CONTEXT.md). Reading text needs `onnxruntime.dll` next to the built program: see [crates/core/CONTEXT.md](crates/core/CONTEXT.md).

The structure follows the Interpretable Context Methodology (ICM): small routing files, one job per folder, and a check at the end of every step.
