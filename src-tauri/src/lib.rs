use std::ffi::c_void;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Condvar, Mutex, OnceLock};
use std::time::{Duration, Instant};

use serde::Serialize;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{
    AppHandle, Emitter, Manager, RunEvent, TitleBarStyle, WebviewUrl, WebviewWindowBuilder,
    WindowEvent,
};
use tauri_plugin_autostart::{MacosLauncher, ManagerExt};

// Event codes sent by the Swift power observer. Keep in sync with TwentyNative.swift.
const SYSTEM_WILL_SLEEP: i32 = 0;
const SYSTEM_DID_WAKE: i32 = 1;
const SCREENS_DID_SLEEP: i32 = 2;
const SCREENS_DID_WAKE: i32 = 3;

extern "C" {
    fn start_power_observer(callback: extern "C" fn(i32));
    fn style_overlay_window(ns_window: *mut c_void);
    fn present_overlay_fullscreen(ns_window: *mut c_void);
}

/// Work/break lengths, overridable for quick manual testing
/// (e.g. `TWENTY_WORK_SECS=5 bun run tauri dev`).
fn work_secs() -> u64 {
    duration_from_env("TWENTY_WORK_SECS", 20 * 60)
}

fn break_secs() -> u64 {
    duration_from_env("TWENTY_BREAK_SECS", 20)
}

fn duration_from_env(var: &str, default: u64) -> u64 {
    std::env::var(var)
        .ok()
        .and_then(|v| v.parse().ok())
        .filter(|&secs| secs > 0)
        .unwrap_or(default)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
enum Phase {
    Work,
    Break,
}

struct Timer {
    phase: Phase,
    remaining: u64,
    user_paused: bool,
    system_asleep: bool,
    screens_asleep: bool,
    breaks_completed: u32,
}

impl Timer {
    const fn new() -> Self {
        Self {
            phase: Phase::Work,
            // Real value set in `run()` once env overrides can be read.
            remaining: 20 * 60,
            user_paused: false,
            system_asleep: false,
            screens_asleep: false,
            breaks_completed: 0,
        }
    }

    fn asleep(&self) -> bool {
        self.system_asleep || self.screens_asleep
    }

    /// Whether the countdown should advance this second. Sleep always
    /// freezes time. User pause only applies to the work phase: a paused
    /// break would leave the unclosable overlay on screen forever.
    fn ticking(&self) -> bool {
        match self.phase {
            Phase::Work => !self.asleep() && !self.user_paused,
            Phase::Break => !self.asleep(),
        }
    }

    #[cfg(test)]
    fn advance_by(&mut self, seconds: u64) -> Option<Phase> {
        if !self.ticking() {
            return None;
        }
        self.elapse_by(seconds)
    }

    fn elapse_by(&mut self, seconds: u64) -> Option<Phase> {
        self.remaining = self.remaining.saturating_sub(seconds);
        (self.remaining == 0).then_some(self.phase)
    }

    fn snapshot(&self) -> Snapshot {
        Snapshot {
            phase: self.phase,
            remaining: self.remaining,
            total: match self.phase {
                Phase::Work => work_secs(),
                Phase::Break => break_secs(),
            },
            paused: self.user_paused,
            asleep: self.asleep(),
            breaks_completed: self.breaks_completed,
        }
    }
}

#[derive(Clone, Serialize)]
struct Snapshot {
    phase: Phase,
    remaining: u64,
    total: u64,
    paused: bool,
    asleep: bool,
    breaks_completed: u32,
}

static TIMER: Mutex<Timer> = Mutex::new(Timer::new());
static APP: OnceLock<AppHandle> = OnceLock::new();
static TICKER_WAKE: Condvar = Condvar::new();
static TICKER_WAIT: Mutex<()> = Mutex::new(());
static TICKER_GENERATION: AtomicU64 = AtomicU64::new(0);

fn wake_ticker() {
    TICKER_GENERATION.fetch_add(1, Ordering::Relaxed);
    TICKER_WAKE.notify_one();
}

fn window_is_visible(app: &AppHandle, label: &str) -> bool {
    app.get_webview_window(label)
        .and_then(|window| window.is_visible().ok())
        .unwrap_or(false)
}

fn ui_is_visible(app: &AppHandle) -> bool {
    window_is_visible(app, "main") || window_is_visible(app, "overlay")
}

fn emit_snapshot(app: &AppHandle) {
    let snapshot = TIMER.lock().unwrap().snapshot();
    for label in ["main", "overlay"] {
        if window_is_visible(app, label) {
            let _ = app.emit_to(label, "tick", &snapshot);
        }
    }
}

/// Called by Swift (on the main thread) whenever the machine or its
/// displays sleep or wake. While anything is asleep the ticker skips
/// decrements, so no work or break time elapses.
extern "C" fn on_power_event(code: i32) {
    let Some(app) = APP.get() else { return };
    {
        let mut timer = TIMER.lock().unwrap();
        match code {
            SYSTEM_WILL_SLEEP => timer.system_asleep = true,
            SYSTEM_DID_WAKE => timer.system_asleep = false,
            SCREENS_DID_SLEEP => timer.screens_asleep = true,
            SCREENS_DID_WAKE => timer.screens_asleep = false,
            _ => return,
        }
    }
    wake_ticker();
    emit_snapshot(app);
}

fn begin_break(app: &AppHandle) {
    {
        let mut timer = TIMER.lock().unwrap();
        timer.phase = Phase::Break;
        timer.remaining = break_secs();
        // Starting a break implicitly resumes: a pause taken during work
        // must never freeze the break countdown.
        timer.user_paused = false;
    }
    wake_ticker();
    show_overlay(app);
    emit_snapshot(app);
}

fn end_break(app: &AppHandle) {
    {
        let mut timer = TIMER.lock().unwrap();
        timer.phase = Phase::Work;
        timer.remaining = work_secs();
        timer.breaks_completed += 1;
    }
    wake_ticker();
    destroy_overlay(app);
    emit_snapshot(app);
}

fn show_overlay(app: &AppHandle) {
    let app = app.clone();
    let _ = app.clone().run_on_main_thread(move || {
        if TIMER.lock().unwrap().phase != Phase::Break {
            return;
        }

        let overlay =
            WebviewWindowBuilder::new(&app, "overlay", WebviewUrl::App("overlay.html".into()))
                .title("Break")
                .visible(false)
                .decorations(false)
                .closable(false)
                .minimizable(false)
                .maximizable(false)
                .resizable(false)
                .always_on_top(true)
                .visible_on_all_workspaces(true)
                .skip_taskbar(true)
                .shadow(false)
                .build();

        if let Ok(overlay) = overlay {
            let ptr = overlay.ns_window().expect("overlay must have an NSWindow");
            unsafe {
                style_overlay_window(ptr);
            }
            let _ = overlay.show();
            unsafe {
                present_overlay_fullscreen(ptr);
            }
        }
        wake_ticker();
    });
}

fn destroy_overlay(app: &AppHandle) {
    let app = app.clone();
    let _ = app.clone().run_on_main_thread(move || {
        if let Some(overlay) = app.get_webview_window("overlay") {
            let _ = overlay.destroy();
        }
        wake_ticker();
    });
}

fn show_main(app: &AppHandle) {
    #[cfg(target_os = "macos")]
    if app.set_dock_visibility(true).is_err() {
        return;
    }

    let main = if let Some(main) = app.get_webview_window("main") {
        main
    } else {
        let Ok(main) = WebviewWindowBuilder::new(app, "main", WebviewUrl::App("index.html".into()))
            .title("Twenty")
            .inner_size(340.0, 440.0)
            .resizable(false)
            .maximizable(false)
            .fullscreen(false)
            .title_bar_style(TitleBarStyle::Overlay)
            .hidden_title(true)
            .build()
        else {
            #[cfg(target_os = "macos")]
            let _ = app.set_dock_visibility(false);
            return;
        };
        main
    };

    let _ = main.show();
    let _ = main.set_focus();
    wake_ticker();
    emit_snapshot(app);
}

fn spawn_ticker(app: AppHandle) {
    std::thread::spawn(move || loop {
        let generation = TICKER_GENERATION.load(Ordering::Relaxed);
        let (ticking, remaining) = {
            let timer = TIMER.lock().unwrap();
            (timer.ticking(), timer.remaining)
        };
        // `is_visible` synchronously dispatches to the main thread on macOS.
        // Never call it while holding TIMER: commands on the main thread also
        // lock TIMER before emitting state, which would deadlock both threads.
        let wait = if !ticking {
            None
        } else if ui_is_visible(&app) {
            Some(Duration::from_secs(1))
        } else {
            Some(Duration::from_secs(remaining))
        };

        let wait_started = Instant::now();
        let guard = TICKER_WAIT.lock().unwrap();
        if generation != TICKER_GENERATION.load(Ordering::Relaxed) {
            continue;
        }
        let max_wait = match wait {
            Some(duration) => {
                drop(TICKER_WAKE.wait_timeout(guard, duration).unwrap());
                duration
            }
            None => {
                drop(TICKER_WAKE.wait(guard).unwrap());
                continue;
            }
        };
        let elapsed_seconds = max_wait.as_secs().min(wait_started.elapsed().as_secs());
        if elapsed_seconds == 0 {
            continue;
        }

        // The wait began while the timer was running. Account for that time
        // even when a visibility, pause, or sleep event interrupted the wait.
        let finished_phase = TIMER.lock().unwrap().elapse_by(elapsed_seconds);
        match finished_phase {
            Some(Phase::Work) => begin_break(&app),
            Some(Phase::Break) => end_break(&app),
            None => emit_snapshot(&app),
        }
    });
}

#[tauri::command]
fn get_state() -> Snapshot {
    TIMER.lock().unwrap().snapshot()
}

#[tauri::command]
fn toggle_pause(app: AppHandle) {
    {
        let mut timer = TIMER.lock().unwrap();
        // Pausing mid-break would defeat the point of the overlay.
        if timer.phase == Phase::Break {
            return;
        }
        timer.user_paused = !timer.user_paused;
    }
    wake_ticker();
    emit_snapshot(&app);
}

#[tauri::command]
fn break_now(app: AppHandle) {
    if TIMER.lock().unwrap().phase == Phase::Break {
        return;
    }
    begin_break(&app);
}

fn setup_tray(app: &tauri::App) -> tauri::Result<()> {
    let open = MenuItem::with_id(app, "open", "Open Twenty", true, None::<&str>)?;
    let break_now = MenuItem::with_id(app, "break_now", "Break now", true, None::<&str>)?;
    let separator = PredefinedMenuItem::separator(app)?;
    let quit = MenuItem::with_id(app, "quit", "Quit Twenty", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&open, &break_now, &separator, &quit])?;

    TrayIconBuilder::new()
        .icon(tauri::image::Image::from_bytes(include_bytes!(
            "../icons/tray.png"
        ))?)
        .icon_as_template(true)
        .menu(&menu)
        .show_menu_on_left_click(true)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "open" => show_main(app),
            "break_now" => {
                if TIMER.lock().unwrap().phase != Phase::Break {
                    begin_break(app);
                }
            }
            "quit" => app.exit(0),
            _ => {}
        })
        .build(app)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn timer_in(phase: Phase, remaining: u64) -> Timer {
        let mut timer = Timer::new();
        timer.phase = phase;
        timer.remaining = remaining;
        timer
    }

    #[test]
    fn work_counts_down_and_finishes() {
        let mut timer = timer_in(Phase::Work, 2);
        assert_eq!(timer.advance_by(1), None);
        assert_eq!(timer.remaining, 1);
        assert_eq!(timer.advance_by(1), Some(Phase::Work));
    }

    #[test]
    fn background_countdown_advances_in_one_batch() {
        let mut timer = timer_in(Phase::Work, 20 * 60);
        assert_eq!(timer.advance_by(20 * 60), Some(Phase::Work));
        assert_eq!(timer.remaining, 0);
    }

    #[test]
    fn interrupted_wait_records_time_before_the_state_change() {
        let mut timer = timer_in(Phase::Work, 120);
        timer.user_paused = true;

        assert_eq!(timer.elapse_by(60), None);
        assert_eq!(timer.remaining, 60);
    }

    #[test]
    fn user_pause_freezes_work() {
        let mut timer = timer_in(Phase::Work, 5);
        timer.user_paused = true;
        assert_eq!(timer.advance_by(1), None);
        assert_eq!(timer.remaining, 5);
    }

    #[test]
    fn user_pause_never_freezes_a_break() {
        // The regression that left the unclosable overlay stuck on screen:
        // pause during work, then start a break.
        let mut timer = timer_in(Phase::Break, 2);
        timer.user_paused = true;
        assert_eq!(timer.advance_by(1), None);
        assert_eq!(timer.remaining, 1);
        assert_eq!(timer.advance_by(1), Some(Phase::Break));
    }

    #[test]
    fn sleep_freezes_both_phases() {
        for phase in [Phase::Work, Phase::Break] {
            let mut timer = timer_in(phase, 5);
            timer.system_asleep = true;
            assert_eq!(timer.advance_by(1), None);
            assert_eq!(timer.remaining, 5);

            let mut timer = timer_in(phase, 5);
            timer.screens_asleep = true;
            assert_eq!(timer.advance_by(1), None);
            assert_eq!(timer.remaining, 5);
        }
    }

    #[test]
    fn wake_resumes_counting() {
        let mut timer = timer_in(Phase::Break, 5);
        timer.system_asleep = true;
        assert_eq!(timer.advance_by(1), None);
        timer.system_asleep = false;
        assert_eq!(timer.advance_by(1), None);
        assert_eq!(timer.remaining, 4);
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    TIMER.lock().unwrap().remaining = work_secs();

    tauri::Builder::default()
        .plugin(tauri_plugin_autostart::init(
            MacosLauncher::LaunchAgent,
            None,
        ))
        .invoke_handler(tauri::generate_handler![get_state, toggle_pause, break_now])
        .setup(|app| {
            APP.set(app.handle().clone()).ok();

            // A dev run must not replace the installed app's login entry with
            // a short-lived executable under target/debug.
            if !cfg!(debug_assertions) {
                app.autolaunch().enable()?;
            }

            // `skipTaskbar` is unsupported on macOS. Hiding the Dock icon at
            // the application level keeps Twenty available only from its
            // menu-bar item, even while one of its windows is visible.
            #[cfg(target_os = "macos")]
            app.handle().set_dock_visibility(false)?;

            unsafe {
                start_power_observer(on_power_event);
            }

            setup_tray(app)?;
            spawn_ticker(app.handle().clone());
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                // Destroying the main webview releases WebKit while the native
                // timer and tray continue running.
                api.prevent_close();
                if window.label() == "main" {
                    let _ = window.destroy();
                    #[cfg(target_os = "macos")]
                    let _ = window.app_handle().set_dock_visibility(false);
                    wake_ticker();
                }
            }
        })
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        .run(|_app, event| {
            if let RunEvent::ExitRequested {
                api, code: None, ..
            } = event
            {
                // With no persistent windows, the native tray process must
                // outlive Tauri's automatic last-window exit request.
                api.prevent_exit();
            }
        });
}
