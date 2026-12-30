# 0001 - Build the app with Tauri 2 and a Rust core

- Status: accepted
- Date: 2026-12-30

## Context

SnipScrub runs in the background all day, listens for clipboard changes, and calls the Windows OCR engine. Electron would keep a full Chromium and Node runtime running even with no window open, and it has no clipboard-change event or OCR binding, so it would need native code anyway. The developer knows JavaScript and TypeScript well and Rust not yet.

## Decision

Tauri 2 for the app. Rust for everything that touches Windows or pixels (clipboard, OCR, detection, redaction), in a library crate the app and the command-line tool both use. React for the review window.

## Consequences

- The app can idle with no web view loaded; the review window opens only when needed.
- Microsoft's `windows` crate covers the clipboard and OCR APIs directly.
- Rust is a learning curve. If it blocks progress during the first milestone, the React UI moves to Electron unchanged and only the background part is rewritten.
- The core library also builds a command-line tool and could later support macOS or Linux.
