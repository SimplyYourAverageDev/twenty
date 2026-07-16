import AppKit

// Event codes passed to the Rust callback. Keep in sync with lib.rs.
private let SYSTEM_WILL_SLEEP: Int32 = 0
private let SYSTEM_DID_WAKE: Int32 = 1
private let SCREENS_DID_SLEEP: Int32 = 2
private let SCREENS_DID_WAKE: Int32 = 3

public typealias PowerEventCallback = @convention(c) (Int32) -> Void

private var observerTokens: [NSObjectProtocol] = []

/// Observe system + display sleep/wake and forward each event to Rust.
/// Tokens are kept alive for the lifetime of the process.
@_cdecl("start_power_observer")
public func startPowerObserver(_ callback: @escaping PowerEventCallback) {
    let center = NSWorkspace.shared.notificationCenter
    let events: [(Notification.Name, Int32)] = [
        (NSWorkspace.willSleepNotification, SYSTEM_WILL_SLEEP),
        (NSWorkspace.didWakeNotification, SYSTEM_DID_WAKE),
        (NSWorkspace.screensDidSleepNotification, SCREENS_DID_SLEEP),
        (NSWorkspace.screensDidWakeNotification, SCREENS_DID_WAKE),
    ]
    for (name, code) in events {
        let token = center.addObserver(forName: name, object: nil, queue: .main) { _ in
            callback(code)
        }
        observerTokens.append(token)
    }
}

/// Turn the overlay window into an unclosable full-coverage panel:
/// above the menu bar and Dock (.screenSaver level), present on every
/// Space including other apps' fullscreen Spaces, and stripped of the
/// closable style so Cmd+W has nothing to act on.
@_cdecl("style_overlay_window")
public func styleOverlayWindow(_ ptr: UnsafeMutableRawPointer) {
    let window = Unmanaged<NSWindow>.fromOpaque(ptr).takeUnretainedValue()
    window.level = .screenSaver
    window.collectionBehavior = [.canJoinAllSpaces, .fullScreenAuxiliary, .stationary, .ignoresCycle]
    window.styleMask.remove(.closable)
    window.isMovable = false
    window.hasShadow = false
    window.animationBehavior = .none
}

/// Resize the overlay to the full frame of the screen the user is on
/// (menu bar and Dock included) and bring it forward even if the app
/// isn't active.
@_cdecl("present_overlay_fullscreen")
public func presentOverlayFullscreen(_ ptr: UnsafeMutableRawPointer) {
    let window = Unmanaged<NSWindow>.fromOpaque(ptr).takeUnretainedValue()
    let screen = NSScreen.main ?? NSScreen.screens.first
    if let screen {
        window.setFrame(screen.frame, display: true)
    }
    window.orderFrontRegardless()
    window.makeKeyAndOrderFront(nil)
}
