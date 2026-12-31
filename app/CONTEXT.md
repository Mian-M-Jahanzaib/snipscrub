# app - the tray app

One job: run SnipScrub in the notification area, where it swaps every copied screenshot with something private in it for a clean one. Its window is a placeholder so far: the notification and the review window are still to come ([docs/plan.md](../docs/plan.md), M3).

## Inputs

- The pictures somebody copies to the clipboard. They go through the pipeline in [crates/core](../crates/core/CONTEXT.md).
- `onnxruntime.dll` next to the built app, as for the read step: see [crates/core/CONTEXT.md](../crates/core/CONTEXT.md). Without it the app doesn't start, and says so.
- Reference: [docs/decisions/0001](../docs/decisions/0001-tauri-and-rust.md) (why Tauri and Rust), [0007](../docs/decisions/0007-no-network-access.md) (why nothing here connects to a network), [0011](../docs/decisions/0011-the-window-is-local-and-leaves-nothing-behind.md) (what the window may load and store), [0021](../docs/decisions/0021-copied-pictures-are-swapped.md) (what happens to a copied picture).

Do NOT load: `crates/cli/`, `eval/`, or what's generated: `node_modules/`, `dist/`, `src-tauri/gen/`.

## What's here

| Path | What it does |
|---|---|
| `src-tauri/src/main.rs` | the tray icon and its menu, staying in the tray when the window closes, and cleaning a picture for the watch |
| `src-tauri/src/window.rs` | opens the window, or shows the one there is |
| `src-tauri/src/engine.rs` | sets up the web view's engine: off the network, with its crash reports deleted |
| `src-tauri/src/watch.rs` | the watch on the clipboard: has each picture checked, and swaps it or takes it off |
| `src-tauri/src/clipboard.rs` | reads the picture on the clipboard, and puts another in its place |
| `src-tauri/src/only_copy.rs` | makes sure that only one copy of the app runs |
| `src-tauri/src/apart.rs` | for tests only: runs one on a clipboard of its own |
| `src-tauri/tauri.conf.json` | the app's name and id, where the page is, and the content-security policy |
| `src/` | the window's page, in React and TypeScript |
| `scripts/make-icons.mjs` | draws the placeholder icon into `src-tauri/icons/` (`npm run icons`) |
| `scripts/check-app.ps1` | drives the built app through its icon and menu, and watches for network connections (`npm run check`) |

What happens in the app:

1. It starts with no window, only the tray icon. New icons sit behind the `^` arrow next to the clock until the user drags them out.
2. A copied picture is checked. If a first quick look finds something private, it's taken off the clipboard at once, and the clean one is put there when it's ready. A picture that can't be checked is taken off too.
3. The icon says how much was hidden when the mouse is over it. The original stays in memory until the next copy: **Bring back the original** in the menu puts it back.
4. Right-click shows the menu, which also has **Open SnipScrub** and **Quit**. Left-click opens the window too.
5. Closing the window destroys its web view and leaves the app in the tray. Only Quit ends it. The window also closes if the web view crashes, and the report about that is deleted.
6. Starting the app again opens the window of the copy that's running, and the new one ends.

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
- A test that needs the clipboard goes into `apart`, so it never touches the one of whoever runs it.
- The page can't call any Rust code yet. When it needs to, allow just that command, in a file in `src-tauri/capabilities/`.

## Check

`cargo test -p snipscrub-app` passes; with `SNIPSCRUB_ONNXRUNTIME` set, `cargo test -p snipscrub-app -- --include-ignored` passes too, which copies a screenshot with a password on it. After `npm run tauri build`, `npm run check` ends with "all good": the icon appears, its menu opens the window, the window shows its page and opens no network connection, closing it leaves the app in the tray, starting the app again opens it again, and Quit ends it. The check needs a desktop with a taskbar, so it can't run in CI.
