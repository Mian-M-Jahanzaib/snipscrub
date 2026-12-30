# 0006 - Warn about original copies, don't chase them

- Status: accepted
- Date: 2026-12-30

## Context

Before SnipScrub sees a screenshot, Windows may already have copied the original: clipboard history (Win+V) keeps copied images and can sync them to other devices, Snipping Tool saves every capture to Pictures\Screenshots by default, and OneDrive may upload that folder.

## Decision

SnipScrub's job is to make the image being shared safe. For original copies it only warns the user and recommends how to clean up. It does not try to find and delete every copy.

## Consequences

- No risky deleting of user files, and no fragile dependence on undocumented Windows behavior.
- Users who want the originals gone have to act on the warning themselves.
