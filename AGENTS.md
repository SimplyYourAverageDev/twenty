# Working on Twenty

Twenty is a macOS-only Tauri 2 app with a Rust timer core, a small Swift/AppKit
bridge, and a static HTML/CSS/JavaScript interface. Keep it small. The lack of
a frontend framework, persistent database, and async runtime is deliberate.

## Start here

Read these files before changing behavior:

- `src-tauri/src/lib.rs` owns timer state, scheduling, tray actions, and window
  lifetime.
- `src-tauri/native/Sources/TwentyNative/TwentyNative.swift` owns sleep/wake
  observation and the AppKit-only overlay behavior.
- `src/main.js` and `src/overlay.js` render snapshots emitted by Rust.
- `src-tauri/tauri.conf.json` controls bundling and the local ad-hoc signature.

Pinned versions in `src-tauri/Cargo.lock` and `bun.lock` are the source of
truth. Check the current upstream documentation before changing Tauri, AppKit,
or plugin integrations; do not rely on remembered APIs from another release.

## Commands

Install and run from the repository root:

```sh
bun install
bun run tauri dev
```

Use short durations when manually exercising a full cycle:

```sh
TWENTY_WORK_SECS=5 TWENTY_BREAK_SECS=3 bun run tauri dev
```

Run Rust checks from `src-tauri`:

```sh
cargo fmt --check
cargo test
cargo clippy --lib -- -D warnings
```

Build the app from the repository root:

```sh
bun run tauri build --bundles app
codesign --verify --deep --strict src-tauri/target/release/bundle/macos/Twenty.app
```

Do not hand-edit either lockfile. Let Cargo or Bun update it, then inspect the
resolved versions in the diff.

## Invariants worth protecting

- `TIMER` is the authoritative state. Both webviews receive snapshots and must
  not maintain their own countdowns.
- Never hold the timer mutex while calling a Tauri window API. On macOS, window
  queries may synchronously dispatch to the main thread and deadlock with a
  command that is waiting for the same mutex.
- A user pause applies only to work. A paused break would leave an unclosable
  overlay on screen indefinitely.
- Sleep and display sleep freeze both phases. Keep the event codes in Rust and
  Swift in sync.
- The main window is disposable. Closing it should release WebKit, hide the
  Dock icon, and leave the native timer and tray running.
- The overlay is created only for a break and destroyed afterward. It must stay
  above fullscreen apps and remain impossible to close through normal UI.
- Login registration is release-only. A development run must not replace the
  installed application's LaunchAgent with a build-directory executable.
- Keep `bundle.macOS.signingIdentity` set to `"-"` unless a real Developer ID
  signing and notarization pipeline replaces it.

## Making changes

Keep Rust functions narrow and preserve the current lock ordering. Add state
machine tests for timer behavior before wiring it to the UI. For changes in the
Swift bridge, test sleep/wake and fullscreen behavior on a real Mac; those paths
cannot be proven by Rust unit tests.

The frontend uses system color-scheme and reduced-motion preferences. Keep the
break overlay dark in both appearances, preserve keyboard focus styles, and do
not add a frontend dependency for work that plain browser APIs handle clearly.

Before handing off a release build, run the checks above, exercise one complete
shortened work/break cycle, verify the bundle signature, and launch the copy in
`/Applications` once to confirm `~/Library/LaunchAgents/Twenty.plist` names that
installed executable.
