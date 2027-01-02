# docs - plan and decisions

One job: hold the project's plan and the reasons behind its choices.

## What's here

| Path | What it is |
|---|---|
| `plan.md` | milestones in order, each with a status line and its open items |
| `guide.md` | for people who use the app: install it, use it, update it, remove it |
| `report-a-mistake.md` | for people who use the app: how to say what it missed without sending anything real |
| `pictures/` | the pictures of the README and the guide: what's in them is made up, but the notice, the window and the covered screenshot are the real app's. Windows' warning is drawn |
| `decisions/` | a shelf: one file per decision, numbered `NNNN-slug.md`, each a copy of `../_templates/decision.md` |

## Rules

- A decision file is never rewritten after it's accepted. To change course, add a new decision and mark the old one `superseded by`.
- `plan.md` links to decisions; it doesn't repeat them.

## Check

Every decision file has a `Status:` line, and every link in `plan.md` opens a file that exists.
