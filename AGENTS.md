# Working on Twenty

Twenty is a macOS-only Tauri 2 app: a Rust timer core, a small Swift/AppKit
bridge, and a static HTML/CSS/JS interface. Keep it small. There's no
frontend framework, no database, no async runtime, and that's the design, not
a gap waiting to be filled.

## Start here

Read these before changing behavior:

- `src-tauri/src/lib.rs` owns timer state, scheduling, tray actions, and
  window lifetime.
- `src-tauri/native/Sources/TwentyNative/TwentyNative.swift` owns sleep/wake
  observation and the AppKit-only overlay behavior.
- `src/main.js` and `src/overlay.js` render the snapshots Rust emits.
- `src-tauri/tauri.conf.json` controls bundling and the local ad-hoc
  signature.

The lockfiles (`src-tauri/Cargo.lock`, `bun.lock`) are the source of truth
for versions. Before touching Tauri, AppKit, or any plugin integration, check
the current upstream docs rather than trusting APIs you remember from another
release.

## Commands

Install and run from the repo root:

```sh
bun install
bun run tauri dev
```

To exercise a full cycle by hand, use short durations:

```sh
TWENTY_WORK_SECS=5 TWENTY_BREAK_SECS=3 bun run tauri dev
```

Rust checks run from `src-tauri`:

```sh
cargo fmt --check
cargo test
cargo clippy --lib -- -D warnings
```

Release build, from the repo root:

```sh
bun run tauri build --bundles app
codesign --verify --deep --strict src-tauri/target/release/bundle/macos/Twenty.app
```

Don't hand-edit either lockfile. Let Cargo or Bun resolve versions, then read
the diff to see what you actually got.

## Invariants worth protecting

- `TIMER` is the authoritative state. Both webviews render snapshots; neither
  keeps its own countdown.
- Never hold the timer mutex across a Tauri window API call. On macOS, window
  queries can dispatch synchronously to the main thread and deadlock against
  a command waiting on the same mutex.
- Pause applies to work time only. A paused break would pin an unclosable
  overlay to the screen indefinitely.
- System sleep and display sleep freeze both phases. Keep the event codes in
  Rust and Swift in sync.
- The main window is disposable. Closing it should release WebKit, hide the
  Dock icon, and leave the native timer and tray running.
- The overlay is created for a break and destroyed when it ends. It has to
  stay above fullscreen apps and have no normal way to close it.
- Login registration is release-only. A dev run must not point the installed
  app's LaunchAgent at a build-directory executable.
- Keep `bundle.macOS.signingIdentity` set to `"-"` unless a real Developer ID
  signing and notarization pipeline replaces it.

## Making changes

Keep Rust functions narrow and don't reorder the locks. Timer changes get
state machine tests before they get wired to the UI. The Swift bridge is
different: sleep/wake and fullscreen behavior only happen on real hardware,
and `cargo test` can't see them, so exercise those paths on a Mac by hand.

The frontend respects the system color scheme and reduced-motion setting.
Keep the break overlay dark in both appearances, keep keyboard focus styles
intact, and don't add a dependency for something browser APIs already do
well.

Before handing off a release build: run the checks above, click through one
shortened work/break cycle, verify the bundle signature, and launch the
`/Applications` copy once to confirm `~/Library/LaunchAgents/Twenty.plist`
points at the installed executable.
