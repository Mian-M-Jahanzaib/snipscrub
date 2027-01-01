# Contributing

SnipScrub is in early development, so the shape of things still changes week to week. Before starting on something big, open an issue so we can agree on it first.

## Setup

1. Windows 10 or 11.
2. Install [Rust](https://rustup.rs) 1.92 or later and the Visual Studio C++ Build Tools ("Desktop development with C++").
3. Clone the repo, then run the checks:

```
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all -- --check
```

GitHub runs them too, on every pull request.

## Build it

The app needs [Node](https://nodejs.org) 22.18 or later, too. For reading text, it also needs ONNX Runtime 1.17 or later: download `onnxruntime-win-x64-<version>.zip` from the [ONNX Runtime releases](https://github.com/microsoft/onnxruntime/releases), and copy its `lib\onnxruntime.dll` to `target\release`, next to what you build.

```
cd app
npm ci
npm run tauri build
```

That makes `target\release\snipscrub-app.exe`. While it runs, its icon is next to the clock, or behind the small arrow there. More about the app, and about its installer: [app/CONTEXT.md](app/CONTEXT.md).

There's a command-line tool, too. This writes a copy with everything it found painted over, and leaves the original as it is. `scan` in place of `clean` only lists what it finds.

```
cargo build --release
target\release\snipscrub clean path\to\screenshot.png --out path\to\cleaned.png
```

[AGENTS.md](AGENTS.md) maps the repo, and every folder's `CONTEXT.md` explains what that folder does.

## Ground rules

- **No real personal data, anywhere.** Not in test images, issues, screenshots or examples. Use fake values.
- **Mistakes in what it finds:** a [report](docs/report-a-mistake.md) with a made-up example helps as much as code.
- **No network code.** SnipScrub must never make a network request. A pull request that adds one won't be merged.
- **Never blur.** Redaction is always a solid fill.

## License

By contributing, you agree that your contributions are licensed under the [Apache License 2.0](LICENSE), like the rest of the project.
