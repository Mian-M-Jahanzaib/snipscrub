# 0035 - It starts with Windows, and shows itself the first time

- Status: accepted
- Date: 2027-01-01

## Context

SnipScrub hides nothing while it isn't running. Whoever relies on it and restarts the PC would share the next screenshot with everything in it, and notice too late.

It also started without a word: whoever opened it for the first time saw nothing, except for a new icon that Windows puts behind the arrow next to the clock. The only way to end it was that icon's menu, and the first user didn't find it.

## Decision

- **An installed copy starts when the user signs in.** It turns that on at its very first start, as installing a tray app means wanting it to run. A copy that nobody installed, such as one somebody built, doesn't. It's installed if the installer's `uninstall.exe` is next to it.
- **An update doesn't change that.** The installer offers to remove the old version first, and that takes the app off Windows' list. So an installed copy puts itself back at its next start, unless the user turned it off: `settings.json` remembers that.
- **A switch in the settings** turns it on and off, for every copy. It shows what Windows does: whoever turned the app off in the Task Manager, or in Windows' settings under Apps > Startup, sees it off here, too, and that stays so after an update.
- **The first start opens the window.** It says that SnipScrub is on, what to do (nothing special), and where its icon is. Later starts show nothing, as before. It's the first if there's no `settings.json` yet, and the app writes one then.
- **The settings have a Quit button**, as the icon's menu does.

Windows starts what's listed in the registry, in the user's `Run` key (`app/src-tauri/src/autostart.rs`). What the user turns off elsewhere stays on that list, with a note in another key. The switch takes that note into account, and removes it when the user turns the app on again here. For an app from the Microsoft Store, Windows keeps its own list instead: the package names a task, and the app asks Windows about it. There, what the user turned off in Windows' settings can only be turned on again in the same place, and the app says so.

No plugin is used for that: it's two registry values.

## Consequences

- Windows tells the user when an app adds itself to that list.
- The uninstaller has to take the app off the list, or Windows keeps looking for it.
- Whoever takes an installed copy off the list with another tool gets it back at its next start. The switch is there for that.
- Deleting `settings.json` makes the next start a first one again.
