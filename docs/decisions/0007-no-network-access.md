# 0007 - No network access, ever

- Status: accepted
- Date: 2026-12-30

## Context

SnipScrub handles exactly the images people least want to leak. A privacy tool that sends screenshots to a server, even for "better detection", defeats its own purpose, and it must work offline.

## Decision

SnipScrub makes no network requests: no cloud AI, no telemetry, no crash reporting, no update checks. Anything it needs (rules now, models later) ships inside the installer.

## Consequences

- Users can verify the promise by reading the code, and later a CI check will fail if a networking library enters the build.
- Updates are the user's choice: download a new version, or use a package manager like winget.
