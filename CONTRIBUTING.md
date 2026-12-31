# Contributing

SnipScrub is in early development, so the shape of things still changes week to week. Before starting on something big, open an issue so we can agree on it first.

## Setup

1. Windows 10 or 11.
2. Install [Rust](https://rustup.rs) and the Visual Studio C++ Build Tools ("Desktop development with C++").
3. Clone the repo, then run the checks:

```
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all -- --check
```

GitHub runs them too, on every pull request. The tray app also needs [Node](https://nodejs.org) 22.12 or later: see [app/CONTEXT.md](app/CONTEXT.md).

[AGENTS.md](AGENTS.md) maps the repo, and every folder's `CONTEXT.md` explains what that folder does.

## Ground rules

- **No real personal data, anywhere.** Not in test images, issues, screenshots or examples. Use fake values.
- **No network code.** SnipScrub must never make a network request. A pull request that adds one won't be merged.
- **Never blur.** Redaction is always a solid fill.

## License

By contributing, you agree that your contributions are licensed under the [Apache License 2.0](LICENSE), like the rest of the project.
