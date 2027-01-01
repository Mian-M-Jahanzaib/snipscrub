# 0044 - Newer versions come from the Store, and the app stays offline

- Status: accepted
- Date: 2027-01-01

## Context

Whoever has SnipScrub should get better versions without having to look for them. Tauri has an updater for that, but with it the app would go online. That it never does ([0007](0007-no-network-access.md)) is what people can check, and why they can let it look at their screenshots.

## Decision

- From the Microsoft Store ([0037](0037-a-package-for-the-microsoft-store.md)), Windows gets newer versions by itself. Once it's there, that's the one to recommend.
- The app from GitHub doesn't look for newer versions. Its settings say which version it is, with a link to the newest. 90 days after it was built, the window says that it's a few months old. The build script writes down the day, so that needs no network either.
- A second link leads to the page that says how to report a mistake. Both open in the user's browser, and only on a click. Their addresses are fixed in the app, so nothing from a screenshot can get out with them.
- The installer is called `SnipScrub-Setup.exe` in every release, so the same link always gives the newest.

## Consequences

- Somebody with the app from GitHub who never opens its window doesn't hear about newer versions.
- The browser downloads a new installer, so Windows warns about it again as long as it isn't signed.
- If many people stay on old versions, a switch in the settings could allow the app to look for new ones. It would be off at first, and the README couldn't say anymore that the app has no code for going online.
