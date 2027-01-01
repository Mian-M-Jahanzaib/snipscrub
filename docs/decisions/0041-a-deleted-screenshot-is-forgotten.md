# 0041 - A deleted screenshot is forgotten

- Status: accepted
- Date: 2027-01-01

## Context

Somebody took a screenshot, didn't want it after all, and deleted its file, also from the Recycle Bin. SnipScrub's window still showed it, and a paste still gave it, until the next copy. For a program that's there to keep things private, that's a surprise.

But others delete files just to tidy up, and paste the screenshot afterwards.

## Decision

Once the user deletes the file of their last screenshot, SnipScrub forgets that screenshot: a few seconds later, it's off the clipboard, out of the app's memory, and the window doesn't show it anymore. It doesn't matter whether there was something private in it. The settings have a switch for who wants to keep it on the clipboard.

- **Only what's gone counts as deleted.** A file in the Recycle Bin does, but not one with another name, or in another folder on the same drive. The app knows a file by the number Windows gives it there, which stays the same.
- **Nothing else goes.** If something else was copied since, that stays on the clipboard. If the user keeps both, the original stays in the folder `Originals`, as it's a file of theirs.

## Consequences

- Windows' clipboard history (Win+V) may still have the screenshot, if it's on. The settings say so. The app never looks into that ([0024](0024-the-window-says-where-else-the-original-is.md)).
- A file that's moved to another drive is a new one there, and the old one is gone. So the screenshot is forgotten then, too.
- On drives that can't find a file by its number, such as some USB sticks and network folders, the app doesn't notice.
