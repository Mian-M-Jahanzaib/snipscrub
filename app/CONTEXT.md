# app - the tray app

One job: run SnipScrub in the notification area, where it swaps every screenshot with something private in it for a clean one, on the clipboard and in the Screenshots folder, says so in a small notice, and shows the last one in a window, where the user can change what's hidden.

## Inputs

- The pictures somebody copies to the clipboard, and new ones in Windows' Screenshots folder. They go through the pipeline in [crates/core](../crates/core/CONTEXT.md).
- `onnxruntime.dll` next to the built app, as for the read step: see [crates/core/CONTEXT.md](../crates/core/CONTEXT.md). Without it the app doesn't start, and says so.
- Reference: [docs/decisions/0001](../docs/decisions/0001-tauri-and-rust.md) (why Tauri and Rust), [0007](../docs/decisions/0007-no-network-access.md) (why nothing here connects to a network), [0011](../docs/decisions/0011-the-window-is-local-and-leaves-nothing-behind.md) (what the window may load and store), [0021](../docs/decisions/0021-copied-pictures-are-swapped.md) (what happens to a copied picture), [0022](../docs/decisions/0022-the-window-only-gets-painted-pixels.md) (what the window gets, and where pictures are saved), [0023](../docs/decisions/0023-settings-are-a-file-on-this-pc.md) (where the settings are, and what "Ask me first" does), [0024](../docs/decisions/0024-the-window-says-where-else-the-original-is.md) (what it says about other copies of the original), [0025](../docs/decisions/0025-a-quick-paste-waits-for-the-clean-picture.md) (what a paste gives before the clean picture is ready), [0026](../docs/decisions/0026-pictures-are-checked-at-full-speed.md) (why a check asks for full speed), [0027](../docs/decisions/0027-the-notice-is-a-window-of-its-own.md) (what the notice says, and why it's not one of Windows' own), [0028](../docs/decisions/0028-saved-screenshots-are-checked-too.md) (what happens to a screenshot that's only saved), [0029](../docs/decisions/0029-other-programs-finish-copying-first.md) (how the app and a program that copies stay out of each other's way), [0032](../docs/decisions/0032-a-saved-screenshot-shows-what-the-clipboard-shows.md) (what happens to the file of a screenshot), [0041](../docs/decisions/0041-a-deleted-screenshot-is-forgotten.md) (and when the user deletes it), [0033](../docs/decisions/0033-each-of-the-users-words-has-a-field.md) (how the user's own words are typed), [0035](../docs/decisions/0035-it-starts-with-windows.md) (when it starts, and what the first start shows), [0036](../docs/decisions/0036-one-installer-with-everything-in-it.md) (what the installer does), [0037](../docs/decisions/0037-a-package-for-the-microsoft-store.md) (what the package for the Store is), [0039](../docs/decisions/0039-an-installer-waits-for-the-files.md) (how an update ends the app), [0044](../docs/decisions/0044-newer-versions-come-from-the-store.md) (where newer versions come from, and the links in the window).

Do NOT load: `crates/cli/`, `eval/`, or what's generated: `node_modules/`, `dist/`, `src-tauri/gen/`, `src-tauri/permissions/`.

## What's here

| Path | What it does |
|---|---|
| `src-tauri/src/main.rs` | puts the parts together, and keeps the app in the tray when the window closes |
| `src-tauri/src/tray.rs` | the tray icon and its menu |
| `src-tauri/src/icon.rs` | gets the icon in the sizes Windows shows it in |
| `src-tauri/src/window.rs` | opens the window with the last picture, or shows the one there is; every web view of the app is made here |
| `src-tauri/src/notice.rs` | the notice: when there's one, where it sits, and what its buttons do |
| `src-tauri/src/engine.rs` | sets up the web view's engine: off the network, with its crash reports deleted |
| `src-tauri/src/watch.rs` | the watch on the clipboard: has each picture checked, and swaps it or takes it off |
| `src-tauri/src/saved.rs` | the watch on the Screenshots folder: says which files are new |
| `src-tauri/src/files.rs` | has those files checked, and keeps them in line with what's on the clipboard |
| `src-tauri/src/replace.rs` | puts a clean picture in a file's place, and brings the original back |
| `src-tauri/src/track.rs` | tells whether a file was deleted, or only moved |
| `src-tauri/src/recycle.rs` | puts a file in the Recycle Bin, and takes the same one out again |
| `src-tauri/src/clipboard.rs` | reads the picture on the clipboard, and puts another in its place |
| `src-tauri/src/promise.rs` | makes a paste wait for the clean picture |
| `src-tauri/src/check.rs` | cleans a picture for the watch, and lists what was found in it |
| `src-tauri/src/marks.rs` | what's marked in a picture: what was found, and what the user wants hidden |
| `src-tauri/src/names.rs` | what the user calls the things the rules find |
| `src-tauri/src/review.rs` | what the page of the window may ask for: the last picture, its pixels, a copy, a saved file, an example |
| `src-tauri/src/save.rs` | saves a picture that has no file yet to `Pictures\SnipScrub` |
| `src-tauri/src/elsewhere.rs` | finds out where else the original of a picture may be |
| `src-tauri/src/settings.rs` | keeps what the user has set |
| `src-tauri/src/autostart.rs` | has Windows start the app when the user signs in |
| `src-tauri/src/about.rs` | says which version this is, and opens the web pages the window links to in the user's browser |
| `src-tauri/src/only_copy.rs` | makes sure that only one copy of the app runs, and has it quit when the installer asks for it |
| `src-tauri/src/apart.rs` | for tests only: runs one on a clipboard of its own |
| `src-tauri/tauri.conf.json` | the app's name and id, where the page is, and the content-security policy |
| `src-tauri/installer.conf.json` | what goes into the installer |
| `src-tauri/installer.nsh` | what it does beyond what Tauri's installers do |
| `store/AppxManifest.xml` | what the package for the Microsoft Store says about the app |
| `src-tauri/example.png` | the example: a screenshot of a made-up e-mail |
| `src-tauri/capabilities/` | which commands a page may call: `main.json` for the window, `notice.json` for the notice |
| `src/main.tsx` | shows one of the two pages, both in React |
| `src/App.tsx` | the window's page: shows the last picture, and new ones as they come |
| `src/Review.tsx` | the list of what's hidden, and the buttons |
| `src/Sheet.tsx` | the picture: clicking on boxes, drawing one, zooming |
| `src/Elsewhere.tsx` | the lines about where else the original may be |
| `src/Settings.tsx` | the dialog with the settings |
| `src/About.tsx` | the lines that say that it can miss something, and which version this is |
| `src/Words.tsx` | the list of the user's own words in there |
| `src/Notice.tsx` | the notice's page |
| `src/geometry.ts` | works out what's where in a picture; `test/` checks it |
| `src/api.ts` | calls the commands in `review.rs`, `settings.rs`, `autostart.rs`, `about.rs`, `tray.rs` and `notice.rs` |
| `scripts/make-icons.mjs` | draws the icon into `src-tauri/icons/` (`npm run icons`), and the Store's pictures of it |
| `scripts/licenses.mjs` | collects the licenses of all libraries in the app (`npm run licenses`) |
| `licenses/` | the license texts that libraries leave out of their packages |
| `scripts/check-app.ps1` | drives the built app through its icon, its menu and the notice, and watches for network connections (`npm run check`) |
| `scripts/check-installer.ps1` | installs the app, checks it, updates it and removes it, on a PC where nobody uses it (`npm run check-installer`) |
| `scripts/make-package.ps1` | makes the package for the Microsoft Store (`npm run package`) |
| `scripts/check-package.ps1` | the same as `check-installer.ps1` for that package (`npm run check-package`) |
| `scripts/testing.ps1`, `scripts/windows-sdk.ps1` | what several of them need |

What happens in the app:

1. An installed copy starts when the user signs in, with no window, only the tray icon. It watches before the icon is there, as Windows only adds that once the taskbar answers. New icons sit behind the `^` arrow next to the clock until the user drags them out. Only the very first start opens the window, which says that SnipScrub is on, and that it starts with Windows. As long as there's no picture to show, it offers to copy an example ([0038](../docs/decisions/0038-the-first-window-has-an-example.md)).
2. A copied picture is checked. If a first quick look finds something private, it's taken off the clipboard at once, and the clean one is put there when it's ready. Whoever pastes before that waits for it, but no longer than four seconds. A picture that can't be checked is taken off too, and so is one whose check takes longer than a minute.
3. A notice at the bottom left of the screen says what was hidden, for ten seconds, without taking the focus. **Review** opens the window, and **Undo** puts the original back, which stays in memory until the next copy. The icon says how much was hidden too, when the mouse is over it, and **Bring back the original** in its menu does the same as Undo.
4. The same happens to the file, if the screenshot was saved too, or only saved: two seconds later, a clean one has its place in the Screenshots folder, and the original is in the folder `Originals` in there. Undo brings that back too. The settings say what's kept: both, only the clean one, or only the original. If the user deletes that file, the app forgets the screenshot, and takes it off the clipboard, unless the settings say otherwise ([0041](../docs/decisions/0041-a-deleted-screenshot-is-forgotten.md)).
5. Right-click shows the menu, which also has **Open SnipScrub** and **Quit**. Left-click opens the window too.
6. The window shows the last picture. A click on a box shows what's under it or hides it again, and dragging draws a box. **Copy** (Ctrl+C) puts that on the clipboard, **Save** (Ctrl+S) in the screenshot's file, or in a new one in `Pictures\SnipScrub`, and Ctrl+Z takes back the last change. Ctrl and the mouse wheel zoom. The window also says where the original is, and whether it may be in Windows' clipboard history.
7. The gear next to **Save** opens the settings: the user's own words, which are hidden too, what's kept of a saved screenshot, what happens when they delete one, whether the app starts with Windows, and **Ask me first**. With that, a picture stays as it is, and the window opens to ask what to hide.
8. Closing the window destroys its web view and leaves the app in the tray. Only Quit ends it, in the menu or in the settings. The window also closes if the web view crashes, and the report about that is deleted.
9. Starting the app again opens the window of the copy that's running, and the new one ends.

## Run

Needs Rust 1.92, Node 22.18 or later, and WebView2, which comes with Windows 11. In this folder:

```
npm ci
npm run tauri dev
npm run tauri build
```

`dev` runs a debug build that takes the page from a server on this PC (`localhost:1420`) and reloads it as you edit `src/`. `build` puts the page inside the program and writes `target\release\snipscrub-app.exe` in the repo's root folder.

`npm run installer` makes an installer of that, in `target\release\bundle\nsis`. It needs `onnxruntime.dll`, `LICENSE` and `ThirdPartyNotices.txt` from the ONNX Runtime ZIP in `target\onnxruntime`. The first time, Tauri downloads NSIS, into `target\.tauri`. After that, `npm run package` makes the package for the Microsoft Store, in `target\store`, with the tools of the Windows SDK.

Both are for trying things. What people get always comes from GitHub's run: a program has the folder names of the PC in it that built it, and so the name of whoever uses that PC.

Plain `cargo build` in the root folder leaves the app out. Asked for the app (`-p snipscrub-app`), Cargo makes a build that still looks for the page on that server, so only use it to check that the code compiles.

## Outputs

- The Screenshots folder: clean pictures in place of the ones Windows saved there, with these in the folder `Originals` or in the Recycle Bin.
- `Pictures\SnipScrub`: pictures the user saves that have no file there. An original never gets there.
- `target\release\snipscrub-app.exe`, and its installer in `target\release\bundle\nsis`.
- On the user's PC, in `%LOCALAPPDATA%\io.github.mian-m-jahanzaib.snipscrub`: `settings.json`, and the web view engine's folder. If Windows starts the app, also a value called `SnipScrub` in the registry key `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`. Nothing the window shows is saved there ([0011](../docs/decisions/0011-the-window-is-local-and-leaves-nothing-behind.md)).

## Adding to it

- A package that makes network requests is never added, neither an npm one nor a Tauri plugin ([0007](../docs/decisions/0007-no-network-access.md)).
- A test that needs the clipboard goes into `apart`, so it never touches the one of whoever runs it.
- A command for a page is listed in three places: `invoke_handler` in `main.rs`, `build.rs`, and the page's file in `src-tauri/capabilities/`. Anything else it calls is refused.
- The page never gets a pixel that's hidden. Painting is done in Rust, with `burn` ([0022](../docs/decisions/0022-the-window-only-gets-painted-pixels.md)).

## Check

`npm test` and `cargo test -p snipscrub-app` pass; with `SNIPSCRUB_ONNXRUNTIME` set, `cargo test -p snipscrub-app -- --include-ignored` passes too, which copies a screenshot with a password on it. After `npm run tauri build`, `npm run check` ends with "all good": the icon appears, its menu opens the window, the window shows its page and opens no network connection, closing it leaves the app in the tray, starting the app again opens it again, and Quit ends it.

`npm run check -- -All` also tries the example, copies pictures with a password on them, saves one in the Screenshots folder for a moment, takes a screenshot with Win+PrtScn, and clicks on the notice. That replaces what's on the clipboard and moves the mouse, so it's mostly for GitHub, which runs it on every push.
