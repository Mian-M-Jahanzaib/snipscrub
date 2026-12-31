# app - the tray app

One job: run SnipScrub in the notification area and show its window. So far that's a tray icon and a placeholder window: the clipboard listener, auto-hide and the review window come in M3 ([docs/plan.md](../docs/plan.md)).

## Inputs

- Nothing from the user yet. It's built together with the pipeline in [crates/core](../crates/core/CONTEXT.md) but doesn't call it.
- Reference: [docs/decisions/0001](../docs/decisions/0001-tauri-and-rust.md) (why Tauri and Rust), [0007](../docs/decisions/0007-no-network-access.md) (why nothing here connects to a network), [0011](../docs/decisions/0011-the-window-is-local-and-leaves-nothing-behind.md) (what the window may load and store).

Do NOT load: `crates/cli/`, `eval/`, or what's generated: `node_modules/`, `dist/`, `src-tauri/gen/`.

## What's here

| Path | What it does |
|---|---|
| `src-tauri/src/main.rs` | the Rust side: the tray icon and its menu, opening the window, staying in the tray when it closes |
| `src-tauri/tauri.conf.json` | the app's name and id, where the page is, and the content-security policy |
| `src/` | the window's page, in React and TypeScript |
| `scripts/make-icons.mjs` | draws the placeholder icon into `src-tauri/icons/` (`npm run icons`) |
| `scripts/check-app.ps1` | drives the built app through its icon and menu, and watches for network connections (`npm run check`) |

What happens in the app:

1. It starts with no window, only the tray icon. New icons sit behind the `^` arrow next to the clock until the user drags them out.
2. Right-click shows the menu: **Open SnipScrub** and **Quit**. Left-click opens the window too.
3. Closing the window destroys its web view and leaves the app in the tray. Only Quit ends it.

## Run

Needs Rust 1.92, Node 22.12 or later, and WebView2, which comes with Windows 11. In this folder:

```
npm ci
npm run tauri dev
npm run tauri build
```

`dev` runs a debug build that takes the page from a server on this PC (`localhost:1420`) and reloads it as you edit `src/`. `build` puts the page inside the program and writes `target\release\snipscrub-app.exe` in the repo's root folder.

Plain `cargo build` in the root folder leaves the app out. Asked for the app (`-p snipscrub-app`), Cargo makes a build that still looks for the page on that server, so only use it to check that the code compiles.

## Outputs

- `target\release\snipscrub-app.exe`. There's no installer yet (M4), and `bundle` is off in `tauri.conf.json`: Tauri downloads its installer tools the first time it makes one.
- On the user's PC, once the window has been opened: `%LOCALAPPDATA%\io.github.mian-m-jahanzaib.snipscrub`, the web view engine's folder. Nothing the window shows is saved there ([0011](../docs/decisions/0011-the-window-is-local-and-leaves-nothing-behind.md)).

## Adding to it

- A package that makes network requests is never added, neither an npm one nor a Tauri plugin ([0007](../docs/decisions/0007-no-network-access.md)).
- The page can't call any Rust code yet. When it needs to, allow just that command, in a file in `src-tauri/capabilities/`.

## Check

`cargo test -p snipscrub-app` passes. After `npm run tauri build`, `npm run check` ends with "all good": the icon appears, its menu opens the window, the window shows its page and opens no network connection, closing it leaves the app in the tray, and Quit ends it. The check needs a desktop with a taskbar, so it can't run in CI.
