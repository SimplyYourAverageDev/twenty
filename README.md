# twenty()

Twenty is a small macOS menu-bar app for the 20-20-20 rule. After 20 minutes
of work, it puts a 20-second break over the screen so you can look at something
20 feet away. It stays out of the Dock when its window is closed, pauses while
the Mac or display is asleep, and starts automatically when you sign in.

The interface follows the system appearance. Breaks always use a dark,
distraction-free overlay.

## What it does

- Keeps the timer alive in the menu bar without leaving a WebKit window open.
- Covers the menu bar, Dock, every Space, and fullscreen apps during a break.
- Freezes the countdown through system sleep and display sleep, then resumes
  from the same second.
- Registers a per-user LaunchAgent on startup, pointing to the installed app.
- Lets you pause work time or start a break early from the window or menu bar.

The break overlay deliberately has no close button and ignores keyboard input.
Normal app controls are covered during a break, but `pkill -9 -x twenty`
remains available as an escape hatch.

## Install

Twenty currently ships as a local macOS build. You need Rust, Bun, and the
Xcode command-line tools:

```sh
xcode-select --install
bun install
bun run tauri build --bundles app
```

The app is written to
`src-tauri/target/release/bundle/macos/Twenty.app`. Copy it to `/Applications`
and open it once; that first launch creates `~/Library/LaunchAgents/Twenty.plist`
so Twenty starts at the next login.

Release bundles use a complete ad-hoc signature. That makes local builds
self-consistent on Apple silicon, but it is not a Developer ID signature or
notarization for public distribution.

## Develop

```sh
bun install
bun run tauri dev
```

For a short manual test cycle, override both durations in seconds:

```sh
TWENTY_WORK_SECS=5 TWENTY_BREAK_SECS=3 bun run tauri dev
```

Run the Rust checks from `src-tauri`:

```sh
cargo fmt --check
cargo test
cargo clippy --lib -- -D warnings
```

## How it is put together

The timer and window lifecycle live in `src-tauri/src/lib.rs`. Its background
thread wakes once a second while a window is visible, sleeps until the next
phase boundary when the app is menu-bar-only, and stops waking while the timer
is paused or the machine is asleep.

`src-tauri/native` is a small Swift package linked into the Rust binary with
`swift-rs`. It observes macOS sleep notifications and applies the AppKit window
behavior Tauri does not expose: screen-saver window level, all-Space coverage,
and removal of the closable style.

`src` is intentionally plain HTML, CSS, and JavaScript. There is no frontend
build step or framework; Tauri bundles those files directly.

## Current limits

- A break covers the screen selected by macOS as the main screen, not every
  connected display.
- Timer progress is kept in memory, so quitting or restarting Twenty begins a
  fresh 20-minute work period.
- Builds are ad-hoc signed and are intended for local use until a Developer ID
  release pipeline is added.
