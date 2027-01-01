# 0039 - An installer has the app quit and waits for its files

- Status: accepted
- Date: 2027-01-01

## Context

SnipScrub always runs, so an update has to end it first. Tauri's installer asks Windows which programs have the app's file open, has all of them ended, and gives up if one stays: "Failed to kill SnipScrub. Please close it first then try again".

On a PC with an ARM processor, that goes wrong shortly after the app's first start. Windows translates programs made for x64, and has their files open for that moment. So SnipScrub had ended, but wasn't updated and didn't run anymore, and the uninstaller sometimes left the program's file behind. Worse, GitHub's ARM machines often stood still then, and that came from asking Windows about the file: of 20 machines that ended the app again and again, the ten that asked stood still within minutes, and the ten that didn't went on.

## Decision

The installer and the uninstaller tell the app to quit, with an event that it listens for (`app/src-tauri/src/only_copy.rs`). Then they wait until nothing has one of its files open, for 30 seconds at most (`app/src-tauri/installer.nsh`). Tauri's own step comes after that, and finds nothing left to end.

- The app quits as it does from its menu, so it takes its icon away.
- If it doesn't quit, or if a file is still in use after 30 seconds, Tauri's step decides, as before.

## Consequences

- On most PCs the files are free at once, and nothing takes longer.
- GitHub checks the installer on Windows Server 2022 too now, which has the taskbar and the windows of Windows 10. Its ARM machine first needs somebody to click through Windows' setup, so that one isn't part of the checks. `app/scripts/check-installer.ps1` passed there when this was decided.
