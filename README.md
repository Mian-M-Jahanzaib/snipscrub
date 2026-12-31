# SnipScrub

Hides API keys, passwords, emails and other secrets in your screenshots, automatically, before you paste them anywhere. Runs entirely on your PC.

> **Status: early development.** There's nothing to install yet, but you can [build it from source](#build-from-source): the command-line tool cleans screenshots, and the tray app swaps new ones for clean ones, on the clipboard and in the Screenshots folder, says so, and lets you change what's covered or undo it. An installer is still to come. Progress lives in [docs/plan.md](docs/plan.md).

## The problem

You screenshot your terminal for a bug report and forget the `.env` file is in view. You paste a dashboard into a team chat and a customer's email is in the corner. Screenshot tools can blur things, but only if you notice them first, and only inside their own editor.

## How it will work

1. Take a screenshot the way you already do: Win+Shift+S, PrtScn, or any other tool.
2. SnipScrub reads it on your PC, finds secrets and personal info, and swaps your clipboard to a copy with those parts covered. If your tool also saves a file in the Screenshots folder, that's swapped too, and the original goes to a folder of its own.
3. A small notification lets you review each covered item or undo.

If you paste without looking, what you paste is already covered.

## What v0.1 will catch

- API keys and tokens, private keys, JWTs
- Passwords in `.env` files, code, commands and messages, and database URLs with passwords in them
- Emails, phone numbers, card numbers, IP addresses
- Any words you add to your own list (your name, your company, client names)

Names, addresses and faces come after v0.1.

## Design rules

- **Nothing leaves your PC.** SnipScrub makes no network requests at all.
- **Covered means gone.** Pixels are replaced with a solid color and the image is re-encoded from scratch. No blur (blurred and pixelated text can sometimes be recovered) and no hidden layers.
- **Checked before you get it.** Every redacted image is scanned again to confirm the covered text can't be read.

## Build from source

You need Windows 10 or 11, [Rust](https://rustup.rs) 1.92 or later and the Visual Studio C++ Build Tools. Reading text also needs ONNX Runtime 1.17 or later: download `onnxruntime-win-x64-<version>.zip` from the [ONNX Runtime releases](https://github.com/microsoft/onnxruntime/releases) and copy its `lib\onnxruntime.dll` next to the built program.

```
cargo build --release
copy <unzipped folder>\lib\onnxruntime.dll target\release\
cargo run --release -p snipscrub -- clean path\to\screenshot.png --out path\to\cleaned.png
```

That writes a copy with everything it found painted over, and leaves the original as it is. `scan` in place of `clean` only lists what it finds.

The tray app also needs [Node](https://nodejs.org) 22.18 or later. `npm ci` and `npm run tauri build` in the `app` folder make `target\release\snipscrub-app.exe`. While it runs, look for its icon behind the `^` next to the clock.

## License

Apache 2.0. See [LICENSE](LICENSE) and [NOTICE](NOTICE).

Made by [Mian M. Jahanzaib](https://mian-m-jahanzaib.github.io).
