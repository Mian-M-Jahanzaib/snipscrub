# 0023 - Settings are a file on this PC, and asking first leaves the clipboard alone

- Status: accepted
- Date: 2026-12-31

## Context

The app is to have an "Ask me first" mode ([0003](0003-auto-hide-by-default.md)), and to hold the user's own words ([0013](0013-names-give-secrets-away.md)). That left open where settings are kept, how the user changes them, and what happens to a picture while the app waits for an answer.

## Decision

**Where they are**

- In one file, `settings.json`, in the app's folder under `%LOCALAPPDATA%`. What's there stays on this PC. In some companies, Windows takes the folder next to it, `Roaming`, along to other PCs.
- As plain text. The words are private, but whoever gets to read this file can read the user's other files too. And this way the user can look into it, or take it along to another PC.
- A new file is written next to the old one, and then takes its place. So there's a whole one at any time.
- If the file can't be read, the app doesn't start. It says why, and where the file is. Otherwise users would think that their words are hidden.

**How to change them**

- In a dialog in the window. A change is saved at once, and counts from the next picture on.
- The words are one text with one per line, so a whole list can be pasted. `snipscrub scan --words` reads the same kind of list.
- The page may ask the app for two things more than in [0022](0022-the-window-only-gets-painted-pixels.md): the settings, and to change them.
- The menu of the text box only has what's needed to edit text. The web view would also offer to share the page, print it, and take dictation. It doesn't check the spelling or remember what's typed either.

**Ask me first**

- A picture with something private in it stays on the clipboard as it is, whatever the quick first look finds ([0021](0021-copied-pictures-are-swapped.md)). The window opens by itself, comes to the front, and shows what would be hidden. The clipboard only changes with **Copy**.
- The same goes for a picture that can't be checked. The window says why.
- If there's nothing private in it, nothing happens.

**What the window and the icon say**

- As long as the original is on the clipboard, the window asks: "Hide 5 things?". That's also so after the user has brought the original back.
- The icon only talks about what's on the clipboard now. When something else is copied, it says nothing until that's checked.

## Results

- With "Ask me first", a small screenshot is checked and in the window one to two seconds after it's copied, and the clipboard is untouched until **Copy**.
- What's typed into the dialog leaves no trace in the web view's folder: not while the window is open, not after it's closed, and not after the app has ended.
- 100 made-up screenshots, each with four of its own words on the list: they were hidden in all 423 places. Nothing else was hidden because of that, and none of the pictures failed the check afterwards.

## Consequences

- With "Ask me first", a paste before the user has answered gives the original. The dialog says so.
- The window comes up in the middle of whatever the user is doing. Once there are notifications ([0003](0003-auto-hide-by-default.md)), one of those could ask instead.
- New words don't change the picture in the window. To find them there, the app would have to check it again, and what the user has changed in it by then would be lost. Drawing a box is quicker.
