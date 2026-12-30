# 0003 - Hide automatically, then offer review and undo

- Status: accepted
- Date: 2026-12-30

## Context

People often paste a screenshot within a second of taking it. If SnipScrub waited for the user to review before changing anything, a fast paste would send the original.

## Decision

When a new screenshot contains something sensitive, SnipScrub immediately replaces the clipboard image with the redacted version, then shows a notification with **Review** and **Undo**. An "Ask me first" mode is available in settings.

## Consequences

- Safe by default: ignoring the notification still means pasting the redacted image.
- A wrong detection (a false alarm) costs the user one click on Undo.
- Speed matters: the scan has to finish before most pastes. This drives the order of work inside the pipeline (fast rules before anything slow).
