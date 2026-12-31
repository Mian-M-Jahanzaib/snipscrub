# 0022 - The window only gets pixels that are painted over already

- Status: accepted
- Date: 2026-12-31

## Context

SnipScrub hides things by itself ([0003](0003-auto-hide-by-default.md)). Now and then it hides too much, or misses something. So the user needs to see the last screenshot, change what's hidden in it, and copy or save it. The window that shows it is a web view ([0011](0011-the-window-is-local-and-leaves-nothing-behind.md)): a big program made by somebody else, which gets to hold a picture that was private a moment ago. That left open what the page gets, what happens to the choice the user made, and where a saved picture goes.

## Decision

**The page**

- It never gets the original. It asks the app for the pixels of an area and says what's to be hidden, and the app paints with the code that paints everywhere else ([0005](0005-solid-fill-redaction.md)). So the window shows just what will be copied, pixel for pixel. What's under a box gets into the web view only if the user uncovers it.
- It can ask for five things and no more: what was found, pixels, a copy, a saved file, and to see that file in its folder. `src-tauri/capabilities/main.json` lists them.

**Changing what's hidden**

- Everything that was found is hidden at first, and listed by kind. A checkbox shows or hides a whole kind, a click on a box just that one. Dragging over the picture draws a box, which covers every pixel it touches.
- The clipboard only changes with **Copy**. The watch on the clipboard does that too, so the icon, its menu and the window always talk about the same picture ([0021](0021-copied-pictures-are-swapped.md)).
- What the user chose stays with the picture, in memory, until the next one is copied. So the window can be closed and opened again.
- A picture with nothing private in it isn't kept in memory. The window takes it from the clipboard when it needs it.
- When another picture is copied, the window shows that one. If there's something the user hasn't copied or saved yet, it only says that there's a newer one.

**Saving**

- Pictures are saved to a folder of their own, `Pictures\SnipScrub`, so everything in there can be shared. A file never takes the place of another.
- An original is never saved. The app compares what it's about to save with the original, and stops if they're the same.
- There's no dialog that asks for a name. Windows' own loads parts of other programs into the app, such as cloud drives, and those may use the network ([0007](0007-no-network-access.md)).

## Results

- What the window shows, what Copy puts on the clipboard and what Save writes are the same, pixel for pixel, also after showing, hiding and drawing things.
- The window is there 0.4 seconds after a click on the icon. It stays hidden until its page is loaded, otherwise it would flash white first. A picture that's copied while it's open shows up as soon as it's checked.
- In a 4K screenshot with 247 things in it, showing one of them takes 6 ms, and copying the picture 0.14 seconds.
- The page is refused every command that isn't one of the five, and its requests to the web fail.
- In 90 seconds with 23 screenshots in the window, one after the other, the app and the web view's six processes opened no network connection.
- Nothing of a screenshot stays on disk. One was shown for half a minute, with things uncovered and covered again, and copied. After that, the web view's folder held none of its pixels or text, and not even the names in the list. All that's in the folder can be packed into 73 KB, and that screenshot had 2.5 MB of noise in it, which nothing makes smaller.
- If the web view crashes, it writes a report that can hold the picture ([0011](0011-the-window-is-local-and-leaves-nothing-behind.md)). Made to crash on purpose, it wrote 6 to 22 MB, and the app had deleted that half a second later.
- While the window is open, the web view takes 290 MB of memory.

## Consequences

- What the user uncovers is in the web view's memory until the window is closed, which ends all its processes.
- Programs that record the screen see what the window shows. Windows could keep it out of recordings, but then nobody could make a screenshot of it either, say for a bug report. And the original was on the screen to begin with.
- If OneDrive looks after `Pictures`, it uploads what's saved there, like everything else in that folder. That's only ever a clean picture.
- Who wants a file with nothing hidden in it has to paste the picture into another program and save it there.
