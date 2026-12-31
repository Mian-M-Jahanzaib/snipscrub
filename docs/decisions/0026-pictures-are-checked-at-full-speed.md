# 0026 - Pictures are checked at full speed, also on battery

- Status: accepted
- Date: 2026-12-31

## Context

On battery, Windows saves power by slowing down programs that have no window in front of the user. The app never has one when somebody takes a screenshot. So on a laptop that isn't plugged in, a check took three times as long as what was measured before ([0021](0021-copied-pictures-are-swapped.md)). The first look matters most: until it's over, a paste gives the original ([0025](0025-a-quick-paste-waits-for-the-clean-picture.md)).

## Decision

- While a picture is being checked, the app asks Windows to run it at full speed. Any program can do that for itself. After the check it's up to Windows again.
- The command-line tool and `snipscrub-eval` ask for it as long as they run, as somebody waits for them. It also makes times comparable.

## Results

33 screenshots with something private in them, copied one after the other on a laptop that runs on battery:

| After the copy | before: median | nine of ten | slowest | now: median | nine of ten | slowest |
|---|---|---|---|---|---|---|
| the original is gone | 206 ms | 405 ms | 1486 ms | 65 ms | 114 ms | 177 ms |
| the clean one is there | 1.6 s | 3.6 s | over 6 s | 0.5 s | 1.1 s | 2.3 s |

- That's as fast as when the laptop is plugged in.
- A 4K screen with 247 things to hide takes 4 seconds instead of 10.
- The command-line tool cleans a screenshot in a third of the time, too, and with the same result.

## Consequences

- The work is the same, but done faster, which takes more power for a shorter time. What that means for the battery wasn't measured. It's about a second of work for each screenshot.
- On battery, times measured before this can't be compared with later ones.
