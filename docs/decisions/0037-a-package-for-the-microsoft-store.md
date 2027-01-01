# 0037 - A package for the Microsoft Store

- Status: accepted
- Date: 2027-01-01

## Context

An installer from GitHub reaches people who know GitHub, and until it's signed, Windows warns them about it. In the Microsoft Store, anyone can find an app, and install it with one click and no warning. Microsoft signs the packages there, for free. Its updates arrive by themselves, and from Microsoft, so the app still doesn't have to ask anyone ([0007](0007-no-network-access.md)).

The Store takes installers too, but only signed ones. Packages (MSIX) it signs itself.

## Decision

Both: the installer on GitHub ([0036](0036-one-installer-with-everything-in-it.md)), and a package in the Store. `npm run package` makes it, out of the program the installer has in it and the same files. The code stays open, and the Store's page links to it.

- It's for Windows 11. WebView2 is part of that, while older versions may lack it, and the Store can't add it. Windows 10 gets the installer.
- Windows starts the app in the package when the user signs in, as the package says so. The switch in the settings works there too ([0035](0035-it-starts-with-windows.md)).
- The Store doesn't take versions that begin with 0. So the first number is one higher there: 0.1.0 is 1.1.0.0.
- Who it's from is what the Partner Center says, once there's an account and the app has its name. Until then, `scripts/make-package.ps1` fills in something else.

GitHub makes it for every change, signs a copy with a certificate that's made up for that, installs it, and checks the app in it like the one from the installer (`app/scripts/check-package.ps1`).

## Consequences

- Each version goes to two places. Microsoft looks at the one for the Store first, which takes days at times.
- Windows keeps what the app in a package saves, its settings for example, in the package's own folder, and removes it with the app.
- Somebody who has both gets one of them running: the second ends, and the first opens its window.
