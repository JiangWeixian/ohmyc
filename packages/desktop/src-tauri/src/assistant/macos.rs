//! AppKit glue: turns the Tauri window into a non-activating floating panel
//! and talks to other apps for jumps.

use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;

use objc2::runtime::{AnyClass, AnyObject, Bool, ClassBuilder, Sel};
use objc2::{sel, ClassType, MainThreadMarker};
use objc2_app_kit::{
    NSApplicationActivationOptions, NSFloatingWindowLevel, NSPanel, NSRunningApplication, NSScreen,
    NSWindowCollectionBehavior, NSWindowStyleMask, NSWorkspace,
};
use objc2_foundation::{NSPoint, NSRect, NSSize};

/// Controls `canBecomeKeyWindow` on the floating panel: `true` only while
/// expanded so the collapsed rail cannot accidentally take keyboard focus.
static ACCEPTS_KEY: AtomicBool = AtomicBool::new(false);

extern "C" fn can_become_key_window(_this: &AnyObject, _sel: Sel) -> Bool {
    Bool::new(ACCEPTS_KEY.load(Ordering::SeqCst))
}

extern "C" fn can_become_main_window(_this: &AnyObject, _sel: Sel) -> Bool {
    Bool::NO
}

/// Register a custom `NSPanel` subclass that preserves `TaoWindow`'s
/// `"focusable"` ivar so `tao::window::set_focusable` never panics on
/// missing-ivar lookup.
fn assistant_panel_class() -> &'static AnyClass {
    static CLASS: OnceLock<&'static AnyClass> = OnceLock::new();
    CLASS.get_or_init(|| {
        let mut builder = ClassBuilder::new(c"OhMyCAssistantPanel", NSPanel::class())
            .expect("OhMyCAssistantPanel class must not already be registered");
        // Matches TaoWindow's ivar name and type at the same offset (NSPanel
        // and NSWindow have identical instance_size on macOS).
        builder.add_ivar::<Bool>(c"focusable");
        unsafe {
            builder.add_method(
                sel!(canBecomeKeyWindow),
                can_become_key_window as extern "C" fn(&'static AnyObject, Sel) -> Bool,
            );
            builder.add_method(
                sel!(canBecomeMainWindow),
                can_become_main_window as extern "C" fn(&'static AnyObject, Sel) -> Bool,
            );
        }
        builder.register()
    })
}

/// Convert a Tauri-built `NSWindow` into the assistant panel: floating,
/// on every Space and over fullscreen apps, and never activating OhMyC.
///
/// Tauri only builds `NSWindow`s, and the non-activating style is honored
/// only by `NSPanel`, so the instance's class is swapped in place.
///
/// # Safety
/// `ns_window` must be a live `NSWindow` and this must run on the main thread.
pub unsafe fn convert_to_panel(ns_window: *mut c_void) {
    ACCEPTS_KEY.store(false, Ordering::SeqCst);
    let class: *const AnyClass = assistant_panel_class();
    objc2::ffi::object_setClass(ns_window.cast::<AnyObject>(), class);
    let panel = &*ns_window.cast::<NSPanel>();
    panel.setStyleMask(panel.styleMask() | NSWindowStyleMask::NonactivatingPanel);
    panel.setFloatingPanel(true);
    panel.setHidesOnDeactivate(false);
    panel.setLevel(NSFloatingWindowLevel);
    panel.setCollectionBehavior(
        NSWindowCollectionBehavior::CanJoinAllSpaces
            | NSWindowCollectionBehavior::FullScreenAuxiliary
            | NSWindowCollectionBehavior::Stationary
            | NSWindowCollectionBehavior::IgnoresCycle,
    );
    panel.orderFrontRegardless();
}

/// Atomically update the panel's screen frame (avoiding two-step mirrored
/// resize jumps) and take or release keyboard focus.
///
/// `x`, `y`, `width`, `height` are logical pixels with a top-left origin
/// (matching Tauri's `LogicalPosition` / `LogicalSize`).
///
/// # Safety
/// `ns_window` must be the converted panel and this must run on the main thread.
pub unsafe fn set_frame_and_key(ns_window: *mut c_void, x: f64, y: f64, width: f64, height: f64, key: bool) {
    let panel = &*ns_window.cast::<NSPanel>();
    if let Some(mtm) = MainThreadMarker::new() {
        // AppKit's global screen coordinate origin is bottom-left of the
        // primary screen (`NSScreen.screens[0]`).
        let primary_height = NSScreen::screens(mtm)
            .firstObject()
            .map(|screen| screen.frame().size.height)
            .unwrap_or(900.0);
        let rect = NSRect::new(NSPoint::new(x, primary_height - y - height), NSSize::new(width, height));
        panel.setFrame_display(rect, true);
    }
    set_key(ns_window, key);
}

/// Take or give back keyboard focus. Expanded, the panel is key so arrow
/// keys reach the queue. Collapsed, it stops accepting key status and returns
/// focus to the active app without hiding the rail when possible.
///
/// # Safety
/// `ns_window` must be the converted panel and this must run on the main thread.
pub unsafe fn set_key(ns_window: *mut c_void, key: bool) {
    ACCEPTS_KEY.store(key, Ordering::SeqCst);
    let panel = &*ns_window.cast::<NSPanel>();
    if key {
        panel.makeKeyWindow();
    } else if panel.isKeyWindow() {
        let self_pid = std::process::id() as i32;
        if let Some(front) = NSWorkspace::sharedWorkspace().frontmostApplication() {
            if front.processIdentifier() != self_pid {
                let _ = front.activateWithOptions(NSApplicationActivationOptions::empty());
            }
        }
        // Fallback when no other window took key (e.g., empty desktop).
        if panel.isKeyWindow() {
            panel.orderOut(None);
            panel.orderFrontRegardless();
        }
    }
}

pub fn activate_app(pid: i32) -> bool {
    NSRunningApplication::runningApplicationWithProcessIdentifier(pid)
        .is_some_and(|app| app.activateWithOptions(NSApplicationActivationOptions::ActivateAllWindows))
}

pub fn frontmost_bundle_id() -> Option<String> {
    NSWorkspace::sharedWorkspace()
        .frontmostApplication()
        .and_then(|app| app.bundleIdentifier())
        .map(|id| id.to_string())
}

pub fn frontmost_pid() -> Option<i32> {
    NSWorkspace::sharedWorkspace()
        .frontmostApplication()
        .map(|app| app.processIdentifier())
}

#[repr(C)]
struct AppleEventAddress {
    descriptor_type: u32,
    data_handle: *mut c_void,
}

#[link(name = "ApplicationServices", kind = "framework")]
unsafe extern "C" {
    fn AECreateDesc(kind: u32, data: *const c_void, size: isize, address: *mut AppleEventAddress) -> i16;
    fn AEDisposeDesc(address: *mut AppleEventAddress) -> i16;
    fn AEDeterminePermissionToAutomateTarget(
        address: *const AppleEventAddress,
        event_class: u32,
        event_id: u32,
        ask: u8,
    ) -> i32;
}

fn can_automate(pid: i32) -> bool {
    let mut address = AppleEventAddress {
        descriptor_type: 0,
        data_handle: std::ptr::null_mut(),
    };
    // SAFETY: kpid takes a native pid_t. An initialized descriptor is disposed exactly once.
    unsafe {
        if AECreateDesc(
            u32::from_be_bytes(*b"kpid"),
            (&pid as *const i32).cast(),
            4,
            &mut address,
        ) != 0
        {
            return false;
        }
        let wildcard = u32::from_be_bytes(*b"****");
        let permitted = AEDeterminePermissionToAutomateTarget(&address, wildcard, wildcard, 0) == 0;
        AEDisposeDesc(&mut address);
        permitted
    }
}

pub fn ghostty_with_terminal_tty() -> Option<i32> {
    let apps = NSRunningApplication::runningApplicationsWithBundleIdentifier(&objc2_foundation::NSString::from_str(
        "com.mitchellh.ghostty",
    ))
    .to_vec();
    let [app] = apps.as_slice() else { return None };
    let pid = app.processIdentifier();
    let bundle = std::path::PathBuf::from(app.bundleURL()?.path()?.to_string());
    let dictionary = std::fs::read_to_string(bundle.join("Contents/Resources/Ghostty.sdef")).ok()?;
    (pid > 0 && dictionary.contains("code=\"Gtty\"") && dictionary.contains("code=\"Gpid\"") && can_automate(pid))
        .then_some(pid)
}

pub fn ghostty_terminals() -> Option<String> {
    let script = r#"with timeout of 2 seconds
    tell application id "com.mitchellh.ghostty"
        set results to {linefeed}
        try
            set selectedTerminal to focused terminal of selected tab of front window
            set results to {(id of front window) & tab & (id of selectedTerminal) & linefeed}
        end try
        repeat with w in windows
            set windowID to id of w
            repeat with t in tabs of w
                repeat with term in terminals of t
                    set end of results to windowID & tab & (id of term) & tab & («class Gtty» of term) & tab & («class Gpid» of term as text) & linefeed
                end repeat
            end repeat
        end repeat
        return results as text
    end tell
end timeout"#;
    let output = std::process::Command::new("/usr/bin/osascript")
        .args(["-e", script])
        .output()
        .ok()?;
    output
        .status
        .success()
        .then_some(String::from_utf8(output.stdout).ok()?)
}

fn applescript_quote(raw: &str) -> String {
    let escaped = raw.replace('\\', "\\\\").replace('"', "\\\"");
    format!("\"{escaped}\"")
}

/// Focus a specific Ghostty window and terminal split via AppleScript,
/// returning true only when Ghostty reports both in its front window.
pub fn focus_ghostty_terminal(window_id: &str, terminal_id: &str) -> bool {
    let script = format!(
        r#"tell application id "com.mitchellh.ghostty"
    set targetWindow to first window whose id is {win}
    set found to missing value
    repeat with t in tabs of targetWindow
        repeat with term in terminals of t
            if id of term is {term} then
                set found to term
                exit repeat
            end if
        end repeat
        if found is not missing value then exit repeat
    end repeat
    if found is missing value then error "terminal not found"
    focus found
    return (id of front window) & tab & (id of focused terminal of selected tab of front window)
end tell"#,
        win = applescript_quote(window_id),
        term = applescript_quote(terminal_id),
    );
    let Ok(output) = std::process::Command::new("/usr/bin/osascript")
        .args(["-e", &script])
        .output()
    else {
        return false;
    };
    if !output.status.success() {
        return false;
    }
    let stdout = String::from_utf8_lossy(&output.stdout);
    let mut parts = stdout.trim().split('\t');
    parts.next() == Some(window_id) && parts.next() == Some(terminal_id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn assistant_panel_class_preserves_tao_focusable_ivar() {
        let cls = assistant_panel_class();
        assert_eq!(cls.superclass(), Some(NSPanel::class()));
        assert!(
            cls.instance_variable(c"focusable").is_some(),
            "OhMyCAssistantPanel must keep TaoWindow's `focusable` ivar"
        );
    }

    #[test]
    fn applescript_quote_escapes_backslashes_and_quotes() {
        assert_eq!(applescript_quote(r#"a"b\c"#), r#""a\"b\\c""#);
    }
}
