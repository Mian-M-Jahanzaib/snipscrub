# 0029 - Other programs finish copying first

- Status: accepted
- Date: 2026-12-31

## Context

Many programs copy in two steps. First they only announce a picture, and others can ask them for it from then on. Right after that they hand it over, so that it stays on the clipboard when they end. Pictures copied with .NET always come like that.

Windows told the app about the first step, and it asked for the picture at once. While it waited for that, it had the clipboard open, so the other program couldn't take the second step. And that program didn't answer, as it was waiting for the clipboard. After a second it gave up, and its user saw an error. If a program waits only ten milliseconds between the two steps, this happened every time.

The second step also fails if the picture isn't there anymore, because the app has already taken it off.

Besides, some programs copy the same picture twice. The Snipping Tool does that on some PCs.

## Decision

- Before the app opens the clipboard, it sends the program that copied last an empty message, and waits for the answer. A program that's in the middle of copying only answers when it's through with both steps.
- Some don't answer for longer, such as a script that goes on with something else. After 50 ms, the app looks whether the second step is over: until then, Windows keeps a note on the clipboard that says which window to ask. If it's still there, the app closes the clipboard and asks for an answer again.
- After a second, it leaves the picture alone, and takes another look a second later. So a program that hangs never keeps the others from using the clipboard.
- If the picture that was swapped last is copied once more, the clean one takes its place at once. It isn't checked again, and the notice stays as it is. After an **Undo**, it's checked like any other.

## Results

A screenshot with passwords, copied by another program while the app watches:

| | before | now |
|---|---|---|
| the two steps are 10 ms apart (WPF) | an error, each time | fine |
| the two steps are 0.7 s apart | an error | fine |
| the second step comes at once (Windows Forms) | fine on one PC, an error on another | fine |
| the original is gone after | 42 ms | 45 ms |
| the original is gone after, if it's copied again | 41 ms | 5 ms |

## Consequences

- As long as a program that has only announced a picture doesn't answer, the app can't check it. Nobody can paste it either.
- A program may still answer first and take the second step much later. If the picture has been swapped by then, that step fails.
- Windows' note about which window to ask isn't documented. If it changes, the app may no longer wait for a script that copies, but it would still wait for programs with windows.
