# <img src="app/src-tauri/icons/128x128.png" width="40" align="top" alt=""> SnipScrub

**Take a screenshot, paste it, and the passwords, keys and emails in it are already covered.** SnipScrub is a small Windows app that does this by itself, entirely on your PC.

![A screenshot is taken of a settings file full of keys. A small notice says "SnipScrub hid 6 things". The picture that's pasted into a chat has solid boxes over all of them.](docs/pictures/demo.gif)

## Install

Get the installer from the [latest release](https://github.com/Mian-M-Jahanzaib/snipscrub/releases/latest) (`SnipScrub_..._x64-setup.exe`) and open it. It asks nothing and needs no administrator. After that, take screenshots as you always do.

It isn't signed yet, so Windows may say "Windows protected your PC". If you trust it, click **More info**, then **Run anyway**. GitHub builds it from the code you see here, and each release has a link to that build.

You need Windows 10 or 11. To remove it, go to Windows' Settings > Apps. What's next is in the [plan](docs/plan.md).

## The problem

You screenshot your terminal for a bug report and forget the `.env` file is in view. You paste a dashboard into a team chat and a customer's email is in the corner. Screenshot tools can blur things, but only if you notice them first, and only inside their own editor.

## How it works

1. **Take a screenshot the way you already do:** Win+Shift+S, PrtScn, or any other tool that copies it.
2. **SnipScrub checks it on your PC.** If there's something private in it, a copy with those parts covered takes its place on the clipboard. If Windows saved the screenshot too, the same happens to the file, and the original goes to a folder of its own.
3. **A small notice says what was hidden.** *Undo* brings the original back. *Review* opens a window where you can show or hide each thing, and draw boxes of your own.

If you paste without looking, what you paste is already covered. If there's nothing private in a screenshot, nothing happens to it.

![The window shows the covered screenshot, next to a list of what was hidden: an email address, a password, a link with a password and three keys, each with a checkbox.](docs/pictures/window.png)

In the settings, you can add words of your own that are always hidden, such as your name or a client's. You can choose what becomes of the originals, or have SnipScrub ask first instead of hiding things right away. If you delete a screenshot, it goes off the clipboard too, unless you'd rather keep it there.

## What it hides

- **Passwords** in settings files, commands, code, tables and messages, and links with a login in them, such as database URLs
- **API keys and tokens** in more than 50 known formats, among them AWS, GitHub, Google, Slack and Stripe, and others by the name in front of them
- **Private keys**, web tokens (JWT), session cookies and the recovery keys of encrypted drives (BitLocker)
- **Codes for signing in**, such as `482913 is your verification code`
- **Personal info:** email addresses, phone numbers, IP addresses, the numbers of cards and bank accounts (IBAN), and some countries' ID numbers (Pakistan, US, Brazil)
- **Your own words**

Names, street addresses and faces come after v0.1. Names you put on your list are hidden already.

## How good it is

| Screenshots | What's private in them | Hidden | Half hidden | Still readable |
|---|---|---|---|---|
| 30 from the [ScreenLeak](https://github.com/screenpipe/screenleak) benchmark | 39 | 39 | 0 | 0 |
| 400 made-up ones it wasn't adjusted to | 3,368 | 3,325 | 14 | 29 |

Counted is what's on the list above, except for bank accounts, ID numbers, recovery keys and codes, which came later (their numbers are [here](docs/decisions/0042-account-numbers-and-codes-are-hidden-too.md) and [here](docs/decisions/0043-id-numbers-with-a-shape-of-their-own.md)). The 400 also have 1,411 things in them that only look private, such as dates, version numbers and order numbers, and one of those was hidden. A screenshot takes about 0.4 seconds on a laptop, and up to 2.6 if it's big and full of text. On battery, that's about three times as long. [How it's measured](eval/CONTEXT.md)

It reads text in the language of your Windows. Tried in eight of them with 48 more screenshots, it hid between 96% and 99% in English, German, Russian, Greek, Chinese, Japanese and Korean, and 94% in Arabic.

So it finds nearly everything, but not everything. **Look at what you share if it really matters.** What it can't do yet:

- If you paste within half a second after the screenshot, you may still get the original.
- Tiny or very pale text, and photos of a screen taken from the side, can hide something from it.
- Files are only checked in Windows' own Screenshots folder. What another tool copies is covered, but not the file it saves somewhere else.

## Design rules

- **Nothing leaves your PC.** SnipScrub makes no network requests at all: no account, no statistics, no check for updates. GitHub checks that for every change. See [PRIVACY.md](PRIVACY.md).
- **Covered means gone.** Pixels are replaced with a solid color and the image is re-encoded from scratch. No blur (blurred and pixelated text can sometimes be recovered) and no hidden layers.
- **Checked before you get it.** Every redacted image is scanned again to confirm the covered text can't be read.
- **No extra copies.** SnipScrub never makes a copy of an original. At most, it moves the file that Windows saved.

## Build from source

You need Windows 10 or 11, [Rust](https://rustup.rs) 1.92 or later, [Node](https://nodejs.org) 22.18 or later and the Visual Studio C++ Build Tools. Reading text also needs ONNX Runtime 1.17 or later: download `onnxruntime-win-x64-<version>.zip` from the [ONNX Runtime releases](https://github.com/microsoft/onnxruntime/releases) and copy its `lib\onnxruntime.dll` to `target\release`, next to what you build.

The app, as `target\release\snipscrub-app.exe`:

```
cd app
npm ci
npm run tauri build
```

While it runs, its icon is behind the `^` next to the clock.

There's a command-line tool, too. This writes a copy with everything it found painted over, and leaves the original as it is. `scan` in place of `clean` only lists what it finds.

```
cargo build --release
target\release\snipscrub clean path\to\screenshot.png --out path\to\cleaned.png
```

[CONTRIBUTING.md](CONTRIBUTING.md) says how to help, and [SECURITY.md](SECURITY.md) how to report a leak.

## License

Apache 2.0. See [LICENSE](LICENSE) and [NOTICE](NOTICE). The ScreenLeak benchmark is by its [own makers](https://github.com/screenpipe/screenleak), and its data is licensed CC BY 4.0. Everything in the pictures above is made up.

Made by [Mian M. Jahanzaib](https://mian-m-jahanzaib.github.io).
