# 0038 - The first window has an example to try

- Status: accepted
- Date: 2027-01-01

## Context

After its first start, SnipScrub says that it's on ([0035](0035-it-starts-with-windows.md)). Most people will want to see that, and take a screenshot of whatever is there. If nothing private is in it, nothing happens, and rightly so. But then they still don't know whether it works, and hardly anybody has a screen full of passwords at hand.

## Decision

The window has a button, **Try it with an example**, as long as there's no picture to show. It copies a screenshot of a made-up e-mail with a login in it (`app/src-tauri/example.png`). From there on, it's a picture like any other: it goes through the same check, a clean one takes its place on the clipboard, and the window shows what was hidden.

- It shows the real thing. An animation, or a picture that's covered already, would look the same on a PC where the check doesn't work.
- It takes the place of what was on the clipboard, as anything that's copied does. So it only happens when somebody presses the button, and the button says so when the mouse is over it.
- The e-mail is a picture and not a text in the code, so nobody's scanner for leaked keys takes it for a real one.

## Consequences

- The program gets 21 KB bigger.
- `npm run check -- -All` tells whether the example still has five things to hide, after the rules have changed.
