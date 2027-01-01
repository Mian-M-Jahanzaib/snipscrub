# 0036 - One installer, with everything in it

- Status: accepted
- Date: 2027-01-01

## Context

Until now, whoever wanted SnipScrub had to build it and to copy a DLL of ONNX Runtime next to it. Most people want to download one file, open it and be done.

That DLL also needs four files of Microsoft's C++ runtime. They aren't part of Windows: other programs bring them. On a new PC, SnipScrub wouldn't start.

## Decision

`npm run installer` makes `SnipScrub_<version>_x64-setup.exe`, with the installer Tauri has for Windows (NSIS).

- **It asks nothing.** Opening it installs the app and starts it, and a few seconds later SnipScrub's window says that it's on. Most installers have pages for a folder, for shortcuts and so on, and nearly everybody just clicks through them. Whoever wants another folder can say `/D=<folder>`, and `/S` installs it without showing anything.
- **It's for the user who runs it**, and goes to `%LOCALAPPDATA%\SnipScrub`. So it doesn't ask for an administrator. SnipScrub is in the Start menu then, but not on the desktop, as it starts with Windows ([0035](0035-it-starts-with-windows.md)).
- **It has everything the app needs**: ONNX Runtime, and the C++ runtime's files next to it. Nobody has to install something else first. Only WebView2, which is part of Windows 11, may be missing on Windows 10. Then the installer gets it from Microsoft. That's the installer's only connection, and the app still never makes one ([0007](0007-no-network-access.md)).
- **An update is a newer installer.** It closes the app, replaces it and starts it again. One without a window, as winget does it, only does that if the app ran before: otherwise nothing would be hidden until the next sign-in.
- **Removing it** is up to Windows' settings, as for any app. The uninstaller offers to delete the settings too, and never touches pictures.
- **The licenses** of ONNX Runtime and of every library in the app are in the folder `licenses` next to it, as they ask for. `npm run licenses` collects them from the libraries' own folders, and fails if a new one has none.

GitHub makes the installer for every change, runs it, and checks the installed app, updates and the removal (`app/scripts/check-installer.ps1`).

## Consequences

- It isn't signed yet, so Windows warns people who download it. Free signing for open-source projects is on the plan.
- It's for x64. PCs with an ARM processor run that too, but slower.
- The C++ runtime's files come from the Visual Studio on the PC that makes the installer, and get updates with a new version of SnipScrub only.
