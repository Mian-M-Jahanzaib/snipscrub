# 0011 - The window is local and leaves nothing behind

- Status: accepted
- Date: 2026-12-31

## Context

The app's window is a web view: Tauri shows it with WebView2, the Edge engine that comes with Windows. Such an engine can load pages, scripts and fonts from the web, keeps a folder on disk, and does things of its own. Left on its defaults, it connected to Microsoft within four seconds of the placeholder window opening, though nothing in the app asked for it: once through its own network code and once, from the second run on, to sign in with the Windows account. That breaks [0007](0007-no-network-access.md). And from M3 on the window shows screenshots before anything in them is covered, which must never be saved.

## Decision

- **No web view until it's needed.** There's none until the user opens the window, and closing the window ends it. Idle, the app is one small process.
- **Nothing from outside.** The page is built into the program, and the content-security policy lets it load nothing else. Its fonts are the system's. It can call no Rust code until a capability file allows a command.
- **Three arguments keep the engine off the network:**
  - `--disable-background-networking` tells it not to try.
  - `--host-resolver-rules` makes every host name unknown except `localhost`, which `tauri dev` loads the page from.
  - `--disable-features=msOneAuthWAM,msForceOneAuthWAM` turns off the sign-in with the Windows account. That code has its own way to the network, which the rule above doesn't reach, and it takes both features to stop it.
- **Private mode.** Browsing data stays in memory.
- **A check.** `npm run check` in `app/` drives the built app like a user would, and fails if the app or its web view opens a connection.

## Results

Connections made by the app and its web view while the window was open, on Windows 11 with WebView2 159:

| Engine arguments | New engine folder | Folder used before |
|---|---|---|
| Tauri's defaults | 1, after 2 to 3 s | not measured alone |
| the first two | 0 | 1, after 3 to 4 s |
| all three | 0 in 10 minutes | 0 in 10 minutes |

Ten other features of the engine that have to do with signing in made no difference.

With no window open, the app uses about 13 MB of memory and has no web view processes. After the window had been open, the engine's folder in `%LOCALAPPDATA%` held 7 MB, mostly compiled graphics shaders: no history, nothing in its cache, and neither the page's address nor its text in any file.

## Consequences

- WebView2 updates itself, and the names of its features aren't documented, so an update can bring connections back without a change here. Run the check before each release. If one comes back that no argument stops, the window has to move off the web view, to a toolkit that draws its own.
- Setting any argument replaces the ones Tauri passes, so `main.rs` repeats Tauri's. They turn SmartScreen off, among others.
- The host rule doesn't stop connections to bare IP addresses. The policy keeps the page from making any, and the app has no networking code.
- The engine always starts a crash reporter; `--disable-crash-reporter` and `--disable-breakpad` don't stop it. A crash report can hold what the window showed, and Windows may send it to Microsoft, depending on the user's diagnostics setting. So before the window shows a screenshot (M3), the app has to create the engine's environment itself, with custom crash reporting on, which keeps the reports on the PC, and delete them.
- In M3, search the engine's folder again with a screenshot in the window, looking for its pixels.
