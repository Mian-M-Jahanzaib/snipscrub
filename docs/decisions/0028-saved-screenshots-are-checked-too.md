# 0028 - Screenshots that are only saved are checked too

- Status: accepted
- Date: 2026-12-31

## Context

The app watches the clipboard ([0021](0021-copied-pictures-are-swapped.md)). Windows' own tools also save most screenshots in the Screenshots folder, and people share those files: they attach them to a message or drop them on a web page.

Most of these files are copied too, so the app has checked the picture already, and the window says that the original is in the folder ([0024](0024-the-window-says-where-else-the-original-is.md)). But the Snipping Tool has a setting that turns copying off, and other programs may save there without copying. About such a screenshot, the app said nothing. In a tool like this one, that looks as if nothing private was in it.

## Decision

**What it does**

- The app watches the Screenshots folder, wherever the user has moved it. A picture that's made there and wasn't copied is checked.
- If there's something private in it, the notice ([0027](0027-the-notice-is-a-window-of-its-own.md)) says so: "5 private things in a saved screenshot". **Review** opens it in the window, where the user can copy or save a clean one.
- The file stays as it is. That's what [0006](0006-warn-about-original-copies.md) says, and what was found may be a false alarm. Nothing happens on the clipboard either, until the user copies the clean one.

**Which files count**

- Only files made after the app was started, and written there. One that's moved or copied into the folder, or that OneDrive brings from another PC, is older than its place in the folder.
- None that was copied too. That's a picture of the same size, copied less than ten seconds before or after, as in [0024](0024-the-window-says-where-else-the-original-is.md). If another picture was copied since, that one counts: the user is about to paste it.
- The app looks once nothing has changed in the folder for two seconds. Then the file is complete, and the picture is on the clipboard, if it's going to be.
- If several files come at once, the app checks the ten newest, one after the other, until it finds something private. There's one notice, and it's about that file.

**How it looks**

- Windows tells the app about changes in the folder, so there's nothing to do until something happens. Once a minute, it asks where the folder is, as Windows only makes it for the first screenshot, and the user can move it.
- These checks have a thread and a reader of their own, which are gone afterwards. So a copied picture never has to wait for a saved one.

## Results

- The notice is there about three seconds after the file, and four the first time.

## Consequences

- Other folders aren't watched, such as the ones of other screenshot tools, or the one for screenshots of games.
- A screenshot that Windows saves and copies still leaves its original in the folder. The app could put a clean copy next to it, or replace it when the user says so. Both would change [0006](0006-warn-about-original-copies.md), so that's a decision of its own.
