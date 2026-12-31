# 0032 - A saved screenshot shows what the clipboard shows

- Status: accepted
- Date: 2027-01-01

## Context

Windows' own tools save most screenshots in the Screenshots folder, besides copying them. So far, these files stayed as they were, and the app only said where they are ([0006](0006-warn-about-original-copies.md), [0024](0024-the-window-says-where-else-the-original-is.md), [0028](0028-saved-screenshots-are-checked-too.md)).

That's half a job. People share the files too, and right after "SnipScrub hid 5 things" there was one with all five in it. The clean picture was only on the clipboard, and gone with the next copy, unless the user opened the window and saved it.

## Decision

**What stays on the PC**

The user chooses what's kept of a saved screenshot with something private in it:

- **Both**, which is the default. A clean one takes the file's place, and the original moves to the folder `Originals` in there. Nothing is lost if something was hidden by mistake, and whatever is in the Screenshots folder itself has been cleaned.
- **Only the clean one.** The original goes to the Recycle Bin.
- **Only the original.** The file stays as Windows saved it. The window has a button that replaces it all the same.

A screenshot with nothing private in it always stays as it is.

**The file follows the clipboard**

- If the original comes back to the clipboard, with **Undo** or from the icon's menu, it comes back to its file too. If the user changes what's hidden and chooses **Copy**, the file changes along.
- **Save** writes to that file. Only a picture that has none, or whose original is all the user keeps, goes to `Pictures\SnipScrub`.
- That's so until something else is copied. Then both files stay the way they are.
- With "Ask me first", nothing happens to the file before **Copy** or **Save**.
- If the screenshot was only saved, all this goes without the clipboard, and the notice says "SnipScrub hid 5 things" as for a copied one.

**Which file it is**

- The one with the same pixels as the copied picture. Size and time alone could be another screenshot's. A color may be off by two of 255, as programs round differently.
- Every other new file gets a check of its own, so the second to last screenshot is cleaned too if the last one came right after it. The user only hears about one that wasn't copied, as in 0028.

**How a file is replaced**

- The clean one is complete before anything else changes, and gets the name and the dates of the original, so it's where the user looks for it. If anything goes wrong, everything is as it was.
- Nothing is deleted for good. If the drive has no Recycle Bin, the original stays, and the notice says so.
- No other file is overwritten. If there's one by that name, this one gets a number.
- If the user has changed, moved or deleted the file by now, it's theirs, and the app leaves it alone.
- If another program has it open, the app tries again for three seconds. After that, the notice says that the saved screenshot still shows everything, and why. The app tries once more when the next one is saved.

**How the Recycle Bin is used**

- Windows does that itself (`IFileOperation`), and says where the file went. So the app can take the same one out again, and never looks at what else is in there.

This changes 0006, which left files alone, and with it what [0022](0022-the-window-only-gets-painted-pixels.md), 0024 and 0028 say about them.

## Results

- The file is a clean one 2.1 seconds after it was saved. For two of these, the app waits for the file to be complete, and for the picture to be copied. **Undo** brings the original back in 0.2 seconds.
- Taking a file to the Recycle Bin loads twelve more parts of Windows into the app, and none from another company. No network connection was opened.
- On GitHub's Windows machine, with the real keys: after Win+PrtScn, the file and the clipboard show the same, and so they do after **Undo**.

## Consequences

- In the first two seconds, the file shows everything. Whoever attaches it to a message that fast shares the original.
- What was made of the original by then isn't touched: the small preview Windows keeps of it, and what OneDrive has uploaded. OneDrive also uploads the folder `Originals`. The window says so.
- Only files that are new while the app runs are replaced. For older ones, there's `snipscrub clean`.
- A file with something else in it by the same name, or one that's edited later, isn't checked again.
