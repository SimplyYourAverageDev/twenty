# twenty()

Twenty is a small macOS menu-bar app for the 20-20-20 rule. Work for 20
minutes and it covers your screen for 20 seconds, which is your cue to look
at something 20 feet away. Close the window and it drops out of the Dock but
keeps ticking in the menu bar. It pauses while the Mac or the display is
asleep, and it starts on its own when you sign in.

The window follows the system appearance. The break overlay is always dark,
whatever the system is doing.

## What it does

- The timer runs natively in the menu bar, so no WebKit window has to stay
  open for the countdown to keep going.
- The break overlay covers the menu bar, the Dock, every Space, and whatever
  fullscreen app you're in.
- System sleep and display sleep freeze the countdown, and it resumes from
  the same second.
- First launch installs a per-user LaunchAgent pointing at the app you
  installed.
- You can pause work time or take a break early from the window or the tray.

The overlay has no close button and ignores the keyboard, on purpose. Your
normal app controls are under the overlay during a break, so if you truly
need out, `pkill -9 -x twenty` is the escape hatch.

## Install

There's no signed release; you build it locally. You need Rust, Bun, and the
Xcode command line tools:

```sh
xcode-select --install
bun install
bun run tauri build --bundles app
```

That produces `src-tauri/target/release/bundle/macos/Twenty.app`. Copy it to
`/Applications` and open it once. The first launch writes
`~/Library/LaunchAgents/Twenty.plist`, and from then on Twenty starts at
login.

Builds get a full ad-hoc signature, which is enough to keep Apple silicon
happy with a locally built binary. It isn't a Developer ID signature and
nothing is notarized, so the result isn't something you can hand out to other
people.

## Develop

```sh
bun install
bun run tauri dev
```

To watch a whole work/break cycle without waiting 20 minutes, override the
durations (in seconds):

```sh
TWENTY_WORK_SECS=5 TWENTY_BREAK_SECS=3 bun run tauri dev
```

The Rust checks run from `src-tauri`:

```sh
cargo fmt --check
cargo test
cargo clippy --lib -- -D warnings
```

## How it's built

The timer and the window lifecycle live in `src-tauri/src/lib.rs`. A
background thread wakes once a second while a window is visible, sleeps until
the next phase change when the app is menu-bar-only, and doesn't wake at all
while the timer is paused or the machine is asleep.

`src-tauri/native` is a tiny Swift package linked into the Rust binary with
`swift-rs`. It listens for macOS sleep notifications and handles the AppKit
behavior Tauri doesn't expose: screen-saver window level, appearing on every
Space, and stripping the close control from the overlay.

`src` is plain HTML, CSS, and JavaScript, and that's deliberate. No
framework, no build step; Tauri bundles the files as they are.

## Current limits

- A break only covers the screen macOS considers the main one. Anything on
  your other displays stays usable.
- The timer lives in memory, so quitting or restarting the app starts a fresh
  20-minute work period.
- Builds are ad-hoc signed and meant for your own machine until a Developer
  ID pipeline exists.
