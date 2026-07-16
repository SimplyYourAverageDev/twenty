# twenty()

A minimalist 20-20-20 reminder for macOS: every 20 minutes, a full-screen
overlay takes the display for exactly 20 seconds while you look at something
20 feet away. Warm, code-inspired, built with Tauri 2 + a Swift bridge.

## How it works

- Twenty launches as a menu-bar-only app with no Dock icon or webviews. Choose
  **Open Twenty** from the menu-bar menu to create the timer window and show its
  Dock icon; closing it destroys its WebKit instance and removes the Dock icon
  while the native timer keeps running.
- At zero, the break overlay covers the entire screen — menu bar and Dock
  included, on every Space, above fullscreen apps. It has no close button,
  ignores Cmd+W, blocks Cmd+Q, and dismisses itself after 20 awake seconds.
- When the laptop sleeps (system sleep or displays off), the timer pauses;
  it resumes where it left off on wake. Swift observes
  `NSWorkspace.willSleepNotification` / `didWakeNotification` (and the
  screen variants) and feeds them to the Rust core.
- `[pause]` pauses the work countdown. It never applies to a break — a
  paused break would leave the unclosable overlay on screen forever.

## Architecture

- `src-tauri/native/` — Swift package (`TwentyNative`): sleep/wake observer,
  overlay window styling (`.screenSaver` level, all-Spaces collection
  behavior, closable style stripped). Linked into the Rust binary by
  `swift-rs` in `build.rs`.
- `src-tauri/src/lib.rs` — the authoritative timer state machine, adaptive
  background scheduler, tray icon, window rules, and UI events. The scheduler
  updates once per second while a window is visible, sleeps until the next
  phase boundary with no UI open, and stops waking entirely while paused/asleep.
  Both webviews are created on demand and destroyed as soon as they close.
- `src/` — static frontend, no bundler: `index.html` (timer window) and
  `overlay.html` (break screen).

## Develop

```sh
bun install
bun run tauri dev
```

Shorten the cycle while testing (seconds):

```sh
TWENTY_WORK_SECS=45 TWENTY_BREAK_SECS=10 bun run tauri dev
```

Unit tests for the state machine: `cargo test` in `src-tauri/`.

## Build

```sh
bun run tauri build
```

Produces `src-tauri/target/release/bundle/macos/Twenty.app` (and a .dmg
alongside it). Drag it to /Applications.

## Escape hatch

The overlay is meant to be unclosable, but nothing is hidden from you:
`pkill -9 Twenty` from a terminal always works, and the menu-bar icon has
a Quit item whenever you're not mid-break.
