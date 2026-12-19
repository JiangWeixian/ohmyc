//! AppKit glue: turns the Tauri window into a non-activating floating panel
//! and talks to other apps for jumps.

use std::cell::RefCell;
use std::ffi::c_void;
use std::ptr::NonNull;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;

use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject, Bool, ClassBuilder, ProtocolObject, Sel};
use objc2::{msg_send, sel, ClassType, MainThreadMarker, Message};
use objc2_app_kit::{
    NSApplicationActivationOptions, NSAutoresizingMaskOptions, NSEvent, NSEventMask, NSFloatingWindowLevel, NSPanel,
    NSRunningApplication, NSScreen, NSView, NSWindowAnimationBehavior, NSWindowCollectionBehavior, NSWindowStyleMask,
    NSWindowWillCloseNotification, NSWorkspace,
};
use objc2_foundation::{
    NSEdgeInsetsZero, NSNotification, NSNotificationCenter, NSObjectProtocol, NSPoint, NSRect, NSSize,
};
use tauri::webview::PlatformWebview;

use super::geometry::{Frame, WEBVIEW_HEIGHT, WEBVIEW_WIDTH};

/// Mini, Stack and HoverRail do not take keyboard focus.
static ACCEPTS_KEY: AtomicBool = AtomicBool::new(false);

thread_local! {
    // AppKit delivers both monitors on the main thread.
    static PANEL_MOUSE: RefCell<Option<PanelMouse>> = const { RefCell::new(None) };
}

struct MouseMonitor(Retained<AnyObject>);

impl Drop for MouseMonitor {
    fn drop(&mut self) {
        // SAFETY: Each token returned by NSEvent is removed exactly once.
        unsafe { NSEvent::removeMonitor(&self.0) };
    }
}

struct PanelMouse {
    panel: Retained<NSPanel>,
    close_observer: Retained<ProtocolObject<dyn NSObjectProtocol>>,
    tracking: Option<(Frame, [MouseMonitor; 2])>,
}

impl PanelMouse {
    fn new(panel: &NSPanel) -> Self {
        let close = RcBlock::new(|_: NonNull<NSNotification>| {
            drop(PANEL_MOUSE.take());
        });
        // SAFETY: Observe only this panel's close, synchronously on the posting thread.
        let close_observer = unsafe {
            NSNotificationCenter::defaultCenter().addObserverForName_object_queue_usingBlock(
                Some(NSWindowWillCloseNotification),
                Some(panel),
                None,
                &close,
            )
        };
        Self {
            panel: panel.retain(),
            close_observer,
            tracking: None,
        }
    }

    fn monitors() -> Option<[MouseMonitor; 2]> {
        // Local while interactive, global while events pass to another app.
        // A drag keeps its original target until the button comes up.
        let mask =
            NSEventMask::MouseMoved | NSEventMask::LeftMouseUp | NSEventMask::RightMouseUp | NSEventMask::OtherMouseUp;
        let local = RcBlock::new(|event: NonNull<NSEvent>| {
            sync_mouse();
            event.as_ptr()
        });
        let global = RcBlock::new(|_: NonNull<NSEvent>| sync_mouse());
        // SAFETY: The local monitor always returns the original event.
        let local = MouseMonitor(unsafe { NSEvent::addLocalMonitorForEventsMatchingMask_handler(mask, &local) }?);
        let global = MouseMonitor(NSEvent::addGlobalMonitorForEventsMatchingMask_handler(mask, &global)?);
        Some([local, global])
    }

    fn prepare_resize(&mut self, frame: Frame) {
        if !frame.has_mini_gutters() {
            self.tracking = None;
            self.panel.setIgnoresMouseEvents(false);
        } else if let Some((current, _)) = &mut self.tracking {
            *current = frame;
        } else {
            self.tracking = Self::monitors().map(|monitors| (frame, monitors));
        }
    }
}

impl Drop for PanelMouse {
    fn drop(&mut self) {
        // SAFETY: This is the observer registered in new for this panel.
        unsafe { NSNotificationCenter::defaultCenter().removeObserver(self.close_observer.as_ref()) };
        self.panel.setIgnoresMouseEvents(false);
    }
}

fn sync_mouse() {
    PANEL_MOUSE.with_borrow(|state| {
        let Some(mouse) = state else { return };
        let Some((frame, _)) = &mouse.tracking else { return };
        if NSEvent::pressedMouseButtons() != 0 {
            return;
        }
        let panel = &mouse.panel;
        let point = panel.mouseLocationOutsideOfEventStream();
        let pass = frame.passes_mouse_through(point.x, panel.frame().size.height - point.y);
        if panel.ignoresMouseEvents() != pass {
            panel.setIgnoresMouseEvents(pass);
        }
    });
}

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
    PANEL_MOUSE.set(Some(PanelMouse::new(panel)));
    panel.setAcceptsMouseMovedEvents(true);
    panel.setStyleMask(panel.styleMask() | NSWindowStyleMask::NonactivatingPanel);
    panel.setAnimationBehavior(NSWindowAnimationBehavior::None);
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
/// # Safety
/// `webview` must belong to the converted panel on the main thread.
/// A fixed viewport requires macOS 26 or later.
pub unsafe fn set_frame_and_key(webview: &PlatformWebview, frame: Frame) {
    let ns_window = webview.ns_window();
    let panel = &*ns_window.cast::<NSPanel>();
    if let Some(mtm) = MainThreadMarker::new() {
        PANEL_MOUSE.with_borrow_mut(|state| {
            if let Some(mouse) = state.as_mut().filter(|mouse| std::ptr::eq(&*mouse.panel, panel)) {
                mouse.prepare_resize(frame);
            }
        });
        // AppKit's global screen coordinate origin is bottom-left of the
        // primary screen (`NSScreen.screens[0]`).
        let primary_height = NSScreen::screens(mtm)
            .firstObject()
            .map(|screen| screen.frame().size.height)
            .unwrap_or(900.0);
        let rect = NSRect::new(
            NSPoint::new(frame.x, primary_height - frame.y - frame.height),
            NSSize::new(frame.width, frame.height),
        );
        if let Some(viewport) = frame.layout.viewport {
            // Keep Mini's pixels still while WebKit paints the newly exposed area.
            // Wry's parent NSView has a bottom-left origin.
            let view = &*webview.inner().cast::<NSView>();
            view.setAutoresizingMask(NSAutoresizingMaskOptions::ViewNotSizable);
            view.setFrame(NSRect::new(
                NSPoint::new(-viewport.left, viewport.top + viewport.height - WEBVIEW_HEIGHT),
                NSSize::new(WEBVIEW_WIDTH, WEBVIEW_HEIGHT),
            ));
            let _: () = msg_send![view, setObscuredContentInsets: NSEdgeInsetsZero];
        }
        panel.setFrame_display(rect, true);
        sync_mouse();
    }
    if let Some(key) = layout_key_change(ACCEPTS_KEY.load(Ordering::SeqCst), frame) {
        set_key(ns_window, key);
    }
}

// The panel may have lost focus while expanded. A passive resize must not take it back.
fn layout_key_change(was_expanded: bool, frame: Frame) -> Option<bool> {
    (was_expanded != frame.layout.expanded).then_some(frame.layout.expanded)
}

/// Take or give back keyboard focus. Expanded, the panel is key so arrow
/// keys reach the queue. Collapsed, it stops accepting key status and returns
/// focus to the active app without hiding Mini when possible.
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

// AEDataModel.h packs AEDesc on two-byte boundaries.
#[repr(C, packed(2))]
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

pub fn check_ghostty_access(pid: i32, ask: bool) -> Result<(), &'static str> {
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
            return Err("Could not check Ghostty automation access");
        }
        let wildcard = u32::from_be_bytes(*b"****");
        let status = AEDeterminePermissionToAutomateTarget(&address, wildcard, wildcard, u8::from(ask));
        AEDisposeDesc(&mut address);
        match status {
            0 => Ok(()),
            -1743 | -1744 => Err("Allow OhMyC to control Ghostty in System Settings → Privacy & Security → Automation"),
            _ => Err("Could not check Ghostty automation access"),
        }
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
    (pid > 0 && dictionary.contains("code=\"Gtty\"") && dictionary.contains("code=\"Gpid\"")).then_some(pid)
}

// Ghostty defines a "tab" class. Use an explicit "\t" in both scripts.
const GHOSTTY_TERMINALS_SCRIPT: &str = r#"with timeout of 2 seconds
    tell application id "com.mitchellh.ghostty"
        set results to {linefeed}
        try
            set selectedTerminal to focused terminal of selected tab of front window
            set results to {(id of front window) & "\t" & (id of selectedTerminal) & linefeed}
        end try
        repeat with w in windows
            set windowID to id of w
            repeat with t in tabs of w
                repeat with term in terminals of t
                    set end of results to windowID & "\t" & (id of term) & "\t" & («class Gtty» of term) & "\t" & («class Gpid» of term as text) & linefeed
                end repeat
            end repeat
        end repeat
        return results as text
    end tell
end timeout"#;

pub fn ghostty_terminals() -> Option<String> {
    let output = std::process::Command::new("/usr/bin/osascript")
        .args(["-e", GHOSTTY_TERMINALS_SCRIPT])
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

fn ghostty_focus_script(window_id: &str, terminal_id: &str) -> String {
    format!(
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
    return (id of front window) & "\t" & (id of focused terminal of selected tab of front window)
end tell"#,
        win = applescript_quote(window_id),
        term = applescript_quote(terminal_id),
    )
}

/// Focus a specific Ghostty window and terminal split via AppleScript,
/// returning true only when Ghostty reports both in its front window.
pub fn focus_ghostty_terminal(window_id: &str, terminal_id: &str) -> bool {
    let script = ghostty_focus_script(window_id, terminal_id);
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
    fn resizing_an_expanded_list_does_not_reclaim_keyboard_focus() {
        use super::super::geometry::{default_anchor, frame_for, WorkArea};
        use super::super::AssistantSurface::{List, Mini};

        let work = WorkArea {
            x: 0.0,
            y: 0.0,
            width: 1440.0,
            height: 900.0,
        };
        let layout = |surface, rows| frame_for(default_anchor(work), surface, rows, work);
        assert_eq!(layout_key_change(false, layout(List, 6)), Some(true));
        assert_eq!(layout_key_change(true, layout(List, 7)), None);
        assert_eq!(layout_key_change(true, layout(Mini, 0)), Some(false));
        assert_eq!(layout_key_change(false, layout(Mini, 0)), None);
    }

    #[test]
    fn ghostty_reports_use_explicit_tabs_for_each_column_boundary() {
        let separators = |script: &str| script.matches(r#" & "\t" & "#).count();
        assert_eq!(separators(GHOSTTY_TERMINALS_SCRIPT), 4);
        assert_eq!(separators(&ghostty_focus_script("w", "right")), 1);
    }

    #[test]
    fn apple_event_address_matches_macos_sdk() {
        assert_eq!(std::mem::size_of::<AppleEventAddress>(), 12);
        assert_eq!(std::mem::align_of::<AppleEventAddress>(), 2);
        assert_eq!(std::mem::offset_of!(AppleEventAddress, data_handle), 4);
    }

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
