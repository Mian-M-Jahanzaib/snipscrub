# 0024 - The window says where else the original is

- Status: accepted
- Date: 2026-12-31

## Context

By the time a screenshot is hidden, Windows may have put the original in other places too. SnipScrub warns about them and leaves them alone ([0006](0006-warn-about-original-copies.md)). That left open which places it looks at, how sure it has to be, and where it says so.

## Decision

**Where it says so**

- In the review window, in a few lines under what's hidden, as long as something is. Nothing pops up: with the clipboard history on, that would come with every screenshot, and soon nobody would read it.

**What it looks at**

- The Screenshots folder, wherever the user has moved it. Windows' own tools save there by themselves. A file is the original if it's a picture of the same size and was made within ten seconds of the copy. Then the window has a button that opens the folder with that file selected.
- OneDrive, if that folder is in one of its own. Then it says that the file is uploaded.
- Whether Windows' clipboard history is on, and whether it goes to the user's other devices. Windows tells any program that asks. The app doesn't look into the history, so it only says that the original may be there, and how to delete it.
- It looks when the window shows the picture, three seconds later, as a file can take a moment, and whenever the user comes back to the window. So the lines are gone once the file is deleted.

**What the page gets**

- Only a yes or no for each place, and never a file's name or path. It can ask for two things more than in [0022](0022-the-window-only-gets-painted-pixels.md) and [0023](0023-settings-are-a-file-on-this-pc.md): where the original of the picture it shows may be, and to open that folder.

## Results

- With 5,000 files in the folder, a look takes 15 ms.

## Consequences

- Other places stay unmentioned: the folders of other screenshot tools, other clipboard managers, and other programs that upload files.
- Who never opens the window doesn't see it. Once there are notifications ([0003](0003-auto-hide-by-default.md)), the first one could say it too.
- Windows lets a program delete single things from the clipboard history. If the lines in the window don't help enough, that would be the next step, and a change to [0006](0006-warn-about-original-copies.md).
