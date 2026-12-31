# 0021 - Copied pictures are swapped as soon as something private is found

- Status: accepted
- Date: 2026-12-31

## Context

A screenshot with something private in it is swapped for a clean one before anybody pastes it ([0003](0003-auto-hide-by-default.md)). Cleaning one takes half a second, and sometimes two. That left open what a paste gives until then, which copies the app looks at, what happens if it can't check one, and where the original goes.

## Decision

**What it looks at**

- Every picture that's copied, whatever program does it. Windows tells the app about each change of the clipboard. A picture that's there already when the app starts counts too.
- Not if the picture only stands in for something else. Cells of a spreadsheet are copied as text and as a picture of them, and shapes of a slide as shapes and as a picture. Nobody who pastes those into another sheet or slide wants the picture. So the app leaves alone what has text with it, or the format Office programs use for shapes.

**What it does**

- Reading a picture starts with a quick pass over all of it. When there's something private, the rules nearly always find something in that already. The original is taken off the clipboard right then, so until the clean one is ready, a paste gives nothing.
- The clean one is put there as a PNG file and as a bitmap, for programs that know only one of them. Nothing else of the original stays.
- If nothing private is found, the clipboard isn't touched, even if there are areas that look like text nobody could read. In a photo those are leaves or patterns. Next to something private they're painted over, as in the command ([0015](0015-look-again-until-nothing-shows.md)).
- A picture that can't be checked is taken off, and the icon says why. If the app can't read at all, it doesn't start.
- Whatever has been copied in the meantime stays. Before it changes anything, the app opens the clipboard and looks for a newer copy once more: as long as it's open, nobody else can change it.

**The original**

- It's kept in memory only, and only until the next copy. "Bring back the original" in the icon's menu puts it back.

**The tests**

- They never touch the clipboard of whoever runs them. In Windows each window station has a clipboard of its own, and the user's windows are all on one. A test makes another and runs there, in a program of its own.

## Results

With 40 generated screenshots, copied one after the other. 34 of them had something private in them.

| After the copy | median | slowest |
|---|---|---|
| the original is gone | 64 ms | 214 ms |
| the clean one is there | 515 ms | 2118 ms |

- The quick pass was enough to find something in 108 of 109 other screenshots with something private in them.
- 1,680 generated screenshots have 241 areas that nobody could read. One of them held a labeled value, on a screenshot where the rules found others.
- In the 36 pictures that come with Windows, in up to five sizes, the rules find nothing. 60 of these 173 have areas that look like text nobody can read.
- The app takes 46 MB of memory after it has started, and about 90 MB while it's checking pictures. Two minutes after the last one it lets go of the line model, and takes about 50 MB again.

## Consequences

- For the first tenth of a second or two, a paste still gives the original. No person is that fast, but a program can be: Windows' clipboard history and other clipboard managers get the original at the same time as the app does ([0006](0006-warn-about-original-copies.md)).
- Somebody who pastes right away may get nothing and have to paste again. If the app promised the clean picture and handed it over once it's ready, the paste would wait instead. Windows has a way to do that, which M3 is to try.
- A picture that's copied as a file, as in Explorer, isn't looked at. Neither is one that's copied out of an Office document, which copies it like a shape.
- If two copies of the app run, one hides the original again that the other brings back. M3 makes sure there's only one.
