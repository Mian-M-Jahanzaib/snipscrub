# 0025 - A quick paste waits for the clean picture

- Status: accepted
- Date: 2026-12-31

## Context

As soon as something private is found in a copied picture, it's taken off the clipboard. Until the clean one was ready, a paste gave nothing ([0021](0021-copied-pictures-are-swapped.md)). On a laptop that runs on battery, that can take a few seconds, and who takes a screenshot often pastes it right away.

Windows lets a program promise data: it puts only the name of a format on the clipboard, and Windows asks it for the data once somebody pastes. The other program waits until then.

## Decision

- When the first look finds something private, the app promises a picture in place of the original. Whoever pastes now waits for the end of the check, and gets the clean one. If it was a false alarm, that's the original, and if the picture couldn't be checked, nothing.
- Once the check is over, the clean picture is put on the clipboard as before. So it's there for good, even if the app ends.
- A paste waits for four seconds at most, as the other program stands still meanwhile, and after five Windows says that it doesn't respond. If the check takes longer than that, the paste gives nothing, and the next one waits again.
- The promise has the mark that keeps things out of Windows' clipboard history. The history would ask for the picture at once, and while one program waits, no other can paste. The clean picture comes without the mark.
- With "Ask me first" ([0023](0023-settings-are-a-file-on-this-pc.md)), nothing is promised, as the picture stays where it is.

**Not every picture is promised as soon as it's copied.** That would close the gap before the first look is over, where a paste still gives the original. But most pictures have nothing private in them. They'd no longer stay untouched: what the other program had put there besides the picture would be gone. The Snipping Tool also seems to promise its pictures at first, and to write them to the clipboard a moment later, if that's still its own. Whether it complains if it isn't has to be tried first.

## Results

A screenshot with logins on it, pasted into Edge on a laptop that runs on battery:

| Pasted after the copy | before | now |
|---|---|---|
| 0.1 s | the original | the original |
| 0.3 s | nothing | the clean one, after 1.3 s |
| 0.7 s | nothing | the clean one, after 0.8 s |
| 1.5 s | nothing | the clean one, after 0.1 s |

- A .NET program gets the same.
- If the promise isn't kept, Windows lets the other program go after 30 seconds, and its paste gives nothing.

## Consequences

- The gap before the first look is over is what's left. On that laptop, the original was gone after 218 ms (median of 33 screenshots), and after 456 ms in nine of ten.
- Programs that collect what's copied, and don't know the mark, ask for the promised picture at once. Until they have it, a paste in another program gives nothing, as before.
