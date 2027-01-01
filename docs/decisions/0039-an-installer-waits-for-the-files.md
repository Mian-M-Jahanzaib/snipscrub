# 0039 - An installer waits until nothing uses the app's files

- Status: accepted
- Date: 2027-01-01

## Context

SnipScrub always runs, so an update has to end it first. Tauri's installer has Windows end every program that has the app's file open, and stops if one of them stays: "Failed to kill SnipScrub. Please close it first then try again".

On a PC with an ARM processor, one of them can be Windows itself. Its service XtaCache translates programs made for x64, and has their files open for a moment after they start. So SnipScrub had ended, but wasn't updated and didn't run anymore. The uninstaller sometimes left the program's file behind for the same reason.

If the installer has administrator rights, it's worse: Windows then does end that service, and within minutes about one in three of GitHub's ARM machines stood still.

## Decision

The installer and the uninstaller end the app themselves, and then wait until nothing has one of its files open, for 30 seconds at most (`app/src-tauri/installer.nsh`). Tauri's own step comes after that, and finds nothing left to end.

- Windows asks the app to end, as it does when somebody signs out. So the app still takes its icon away. Only if it doesn't answer for half a minute is it stopped.
- Windows is told to leave its own service alone.
- If a file is still in use after 30 seconds, Tauri's step decides, as before.

## Consequences

- On most PCs the files are free at once, and nothing takes longer.
- GitHub checks the installer on Windows Server 2022 too now, which has the taskbar and the windows of Windows 10. Its ARM machine first needs somebody to click through Windows' setup, so that one isn't part of the checks. `app/scripts/check-installer.ps1` passed there when this was decided.
