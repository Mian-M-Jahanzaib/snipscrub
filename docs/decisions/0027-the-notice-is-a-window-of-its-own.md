# 0027 - The notice is a window of its own

- Status: accepted
- Date: 2026-12-31

## Context

When something was hidden in a copied picture, the user has to hear about it, with **Review** and **Undo** at hand ([0003](0003-auto-hide-by-default.md)). So far, only the icon said so, when the mouse was over it, and Windows keeps new icons behind an arrow.

Windows has notifications for this, but they fit badly. Windows 11 shows [one normal notification at a time](https://support.microsoft.com/en-us/servicing/os/windows-11/2022/03/march-28-2022-kb5011563-os-build-22000-593-preview), says Microsoft, and right after Win+Shift+S that's the one of the Snipping Tool. Afterwards they're kept in a list, where Undo would soon have nothing left to undo. And a program without an installer has to add itself to the registry first.

## Decision

The app shows a small window of its own.

**What it says**

- How many things were hidden, and of which kinds. **Review** opens the window with the picture, **Undo** puts the original back, and a cross closes it.
- If a picture couldn't be checked, that it was taken off the clipboard, and why. The buttons are the same.
- Nothing, if there's nothing private in a picture, if the user is asked first ([0023](0023-settings-are-a-file-on-this-pc.md)), or if the window with the picture is in front already.

**How it behaves**

- It never takes the focus, and it's not on the taskbar or in Alt+Tab. Who takes a screenshot is about to switch to another program and paste it there.
- It sits at the bottom left of the screen the mouse is on. Windows shows its own notifications at the bottom right, and they would cover it.
- It goes away after ten seconds. That's twice as long as Windows' own, since some only see that too much is hidden once they have pasted the picture. If the user has set a longer time for notifications in Windows, that counts. While the mouse is over it, it stays.
- It goes as soon as something else is copied: then there's nothing to undo.

**What its page gets**

- It's a web view like the other window, with the same rules: no network, and nothing left on disk ([0011](0011-the-window-is-local-and-leaves-nothing-behind.md)).
- It can ask for two things and no more: what to say, and what the user wants. It gets the names of what was found, and never a pixel.

## Results

On a laptop that runs on battery:

- It's there 0.4 seconds after the clean picture, and one second after it the first time.
- While it's open, it takes 135 MB of memory. Making one takes 1.3 seconds of processor time, and the check before that 2.6. Three seconds after it's closed, all its processes are gone.
- With a second picture copied at 59 different moments while the notice for the first one was being made, the right one was there each time.
- In 90 seconds with 15 notices, the app and the web views opened no network connection.

## Consequences

- Do Not Disturb doesn't keep it away, and it also shows over programs that fill the screen. It answers something the user has just done, so that seems fine. If it bothers people, there has to be a setting that turns it off.
- The keyboard can't reach it. The icon's menu has the same two things, and Win+B leads there.
- It shows up in recordings of the screen, with the kinds of things that were hidden, but never the things.
