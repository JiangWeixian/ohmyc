//! AppKit glue: turns the Tauri window into a non-activating floating panel.

use std::cell::RefCell;
use std::ffi::c_void;
use std::ptr::NonNull;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;

use crate::assistant::ASSISTANT_WINDOW_LABEL;
use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject, Bool, ClassBuilder, ProtocolObject, Sel};
use objc2::{msg_send, sel, ClassType, MainThreadMarker, Message};
use objc2_app_kit::{
    NSApplicationActivationOptions, NSAutoresizingMaskOptions, NSEvent, NSEventMask, NSFloatingWindowLevel, NSPanel,
    NSScreen, NSView, NSWindowAnimationBehavior, NSWindowCollectionBehavior, NSWindowStyleMask,
    NSWindowWillCloseNotification, NSWorkspace,
};
use objc2_foundation::{
    NSEdgeInsetsZero, NSNotification, NSNotificationCenter, NSObjectProtocol, NSPoint, NSRect, NSSize,
};
use ohmyc_core::assistant::persist::PanelAnchor;
use tauri::{webview::PlatformWebview, AppHandle, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

use super::geometry::{Frame, WorkArea, WEBVIEW_HEIGHT, WEBVIEW_WIDTH};

/// Mini, Stack and HoverRail do not take keyboard focus.
static ACCEPTS_KEY: AtomicBool = AtomicBool::new(false);

thread_local! {
    // AppKit delivers event monitors on the main thread.
    static PANEL_INPUT: RefCell<Option<PanelInput>> = const { RefCell::new(None) };
}

struct EventMonitor(Retained<AnyObject>);

impl Drop for EventMonitor {
    fn drop(&mut self) {
        // SAFETY: Each token returned by NSEvent is removed exactly once.
        unsafe { NSEvent::removeMonitor(&self.0) };
    }
}

struct PanelInput {
    panel: Retained<NSPanel>,
    close_observer: Retained<ProtocolObject<dyn NSObjectProtocol>>,
    tracking: Option<(Frame, [EventMonitor; 2])>,
    keys: Option<EventMonitor>,
}

impl PanelInput {
    fn new(panel: &NSPanel, original_class: &'static AnyClass) -> Self {
        let close = RcBlock::new(move |notification: NonNull<NSNotification>| {
            // SAFETY: Only this live window can post the observed notification.
            let window = unsafe { notification.as_ref().object() };
            drop(PANEL_INPUT.take());
            // WebKit installed KVO on the original window before conversion.
            // Restore its exact dynamic class before Wry removes the webview
            // and unregisters its contentLayoutRect observer.
            if let Some(window) = window {
                // SAFETY: All panel-specific state is gone and the notification
                // retains the same window whose class we changed on this thread.
                unsafe { objc2::ffi::object_setClass(Retained::as_ptr(&window).cast_mut(), original_class) };
            }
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
            keys: None,
        }
    }

    fn monitors() -> Option<[EventMonitor; 2]> {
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
        let local = EventMonitor(unsafe { NSEvent::addLocalMonitorForEventsMatchingMask_handler(mask, &local) }?);
        let global = EventMonitor(NSEvent::addGlobalMonitorForEventsMatchingMask_handler(mask, &global)?);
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

impl Drop for PanelInput {
    fn drop(&mut self) {
        // SAFETY: This is the observer registered in new for this panel.
        unsafe { NSNotificationCenter::defaultCenter().removeObserver(self.close_observer.as_ref()) };
        self.panel.setIgnoresMouseEvents(false);
    }
}

#[link(name = "Carbon", kind = "framework")]
unsafe extern "C" {
    fn IsSecureEventInputEnabled() -> u8;
}

fn wants_global_keys(settings: &ohmyc_core::settings::ResolvedSettings) -> bool {
    settings.assistant_enabled.value
        && settings.assistant_key_display != ohmyc_core::settings::KeyDisplay::Off
        && settings.assistant_global_keys
}

/// AppKit sends the global monitor only events delivered to other apps.
/// The token belongs to this panel and is dropped on disable or close.
pub(in crate::assistant) fn set_global_keys(window: &WebviewWindow, settings: &ohmyc_core::settings::ResolvedSettings) {
    use objc2_app_kit::NSEventModifierFlags as Flags;
    use tauri::Emitter;

    let enabled = wants_global_keys(settings) && objc2_core_graphics::CGPreflightListenEventAccess();
    let target = window.clone();
    with_ns_window(window, move |_| {
        PANEL_INPUT.with_borrow_mut(|state| {
            let Some(panel) = state else { return };
            if !enabled {
                panel.keys = None;
                return;
            }
            if panel.keys.is_some() {
                return;
            }
            let display = RcBlock::new(move |event: NonNull<NSEvent>| {
                // SAFETY: Carbon's secure input query has no arguments or preconditions.
                if unsafe { IsSecureEventInputEnabled() } != 0 || !target.is_visible().unwrap_or(false) {
                    return;
                }
                // SAFETY: AppKit owns the event during this synchronous callback.
                let event = unsafe { event.as_ref() };
                let flags = event.modifierFlags();
                if event.r#type() == objc2_app_kit::NSEventType::FlagsChanged {
                    // Ignore releases so they don't replace a shortcut with
                    // just the last modifier that was lifted.
                    let pressed = match event.keyCode() {
                        54 | 55 => Flags::Command,
                        56 | 60 => Flags::Shift,
                        58 | 61 => Flags::Option,
                        59 | 62 => Flags::Control,
                        _ => return,
                    };
                    if !flags.contains(pressed) {
                        return;
                    }
                }
                // Only physical positions for Mini. Never request characters,
                // input field contents, or the clipboard from another app.
                let position = (
                    event.keyCode(),
                    flags.contains(Flags::Control),
                    flags.contains(Flags::Option),
                    flags.contains(Flags::Shift),
                    flags.contains(Flags::Command),
                );
                let _ = target.emit_to(ASSISTANT_WINDOW_LABEL, "assistant:global-key", position);
            });
            panel.keys = NSEvent::addGlobalMonitorForEventsMatchingMask_handler(
                NSEventMask::KeyDown | NSEventMask::FlagsChanged,
                &display,
            )
            .map(EventMonitor);
        });
    });
}

fn sync_mouse() {
    PANEL_INPUT.with_borrow(|state| {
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
unsafe fn convert_to_panel(ns_window: *mut c_void) {
    ACCEPTS_KEY.store(false, Ordering::SeqCst);
    let class: *const AnyClass = assistant_panel_class();
    let original_class = (&*ns_window.cast::<AnyObject>()).class();
    objc2::ffi::object_setClass(ns_window.cast::<AnyObject>(), class);
    let panel = &*ns_window.cast::<NSPanel>();
    PANEL_INPUT.set(Some(PanelInput::new(panel, original_class)));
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
unsafe fn set_frame_and_key(webview: &PlatformWebview, frame: Frame) {
    let ns_window = webview.ns_window();
    let panel = &*ns_window.cast::<NSPanel>();
    if let Some(mtm) = MainThreadMarker::new() {
        PANEL_INPUT.with_borrow_mut(|state| {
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
unsafe fn set_key(ns_window: *mut c_void, key: bool) {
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

/// The work area of the monitor holding `near`, else the primary monitor's.
pub(in crate::assistant) fn work_area(app: &AppHandle, near: Option<PanelAnchor>) -> WorkArea {
    let logical = |monitor: &tauri::Monitor| {
        let scale = monitor.scale_factor();
        let area = monitor.work_area();
        WorkArea {
            x: f64::from(area.position.x) / scale,
            y: f64::from(area.position.y) / scale,
            width: f64::from(area.size.width) / scale,
            height: f64::from(area.size.height) / scale,
        }
    };
    let monitors = app.available_monitors().unwrap_or_default();
    let holding = near.and_then(|anchor| {
        monitors.iter().map(logical).find(|area| {
            anchor.x >= area.x
                && anchor.x < area.x + area.width
                && anchor.y >= area.y
                && anchor.y < area.y + area.height
        })
    });
    holding
        .or_else(|| app.primary_monitor().ok().flatten().as_ref().map(logical))
        .or_else(|| monitors.first().map(logical))
        .unwrap_or(WorkArea {
            x: 0.0,
            y: 0.0,
            width: 1440.0,
            height: 900.0,
        })
}

/// Run `f` with the panel's `NSWindow` on the main thread.
fn with_ns_window(window: &WebviewWindow, f: impl FnOnce(*mut c_void) + Send + 'static) {
    let target = window.clone();
    let _ = window.run_on_main_thread(move || {
        if let Ok(ns_window) = target.ns_window() {
            f(ns_window);
        }
    });
}

pub fn open_window(app: &AppHandle, frame: Frame) -> tauri::Result<WebviewWindow> {
    let window = WebviewWindowBuilder::new(app, ASSISTANT_WINDOW_LABEL, WebviewUrl::App("index.html".into()))
        .title("OhMyC Assistant")
        .inner_size(frame.width, frame.height)
        .position(frame.x, frame.y)
        .decorations(false)
        .transparent(true)
        .resizable(false)
        .shadow(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .accept_first_mouse(true)
        .focused(false)
        // Shown by `convert_to_panel`; a normal `show()` would take focus.
        .visible(false)
        .build()?;

    // SAFETY: `with_ns_window` passes this window's live NSWindow on the
    // main thread.
    with_ns_window(&window, |ns_window| unsafe { convert_to_panel(ns_window) });

    Ok(window)
}

pub(in crate::assistant) fn resize(
    window: &WebviewWindow,
    frame: Frame,
    current: impl FnOnce() -> Frame + Send + 'static,
) {
    let _ = window.with_webview(move |webview| {
        // Another request can replace the frame before the main thread runs.
        if current() == frame {
            // SAFETY: with_webview supplies this panel's live WKWebView on the main thread.
            unsafe { set_frame_and_key(&webview, frame) };
        }
    });
}

pub(in crate::assistant) fn restore_focus(window: &WebviewWindow, expanded: impl FnOnce() -> bool + Send + 'static) {
    with_ns_window(window, move |ns_window| {
        if expanded() {
            // SAFETY: open_window converted this window into the assistant panel.
            unsafe { set_key(ns_window, true) };
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn global_keys_need_both_the_panel_and_an_explicit_opt_in() {
        use ohmyc_core::settings::{resolve_with, AppSettingsFile, KeyDisplay};
        let mut s = resolve_with(&AppSettingsFile::default(), &|_| None);
        s.assistant_enabled.value = true;
        s.assistant_key_display = KeyDisplay::Hhkb;
        assert!(!wants_global_keys(&s));
        s.assistant_global_keys = true;
        assert!(wants_global_keys(&s));
        s.assistant_enabled.value = false;
        assert!(!wants_global_keys(&s));
        s.assistant_enabled.value = true;
        s.assistant_key_display = KeyDisplay::Off;
        assert!(!wants_global_keys(&s));
    }

    #[test]
    fn resizing_an_expanded_list_does_not_reclaim_keyboard_focus() {
        use super::super::geometry::{default_anchor, frame_for, WorkArea};
        use crate::assistant::AssistantSurface::{List, Mini};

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
    fn assistant_panel_class_preserves_tao_focusable_ivar() {
        let cls = assistant_panel_class();
        assert_eq!(cls.superclass(), Some(NSPanel::class()));
        assert!(
            cls.instance_variable(c"focusable").is_some(),
            "OhMyCAssistantPanel must keep TaoWindow's `focusable` ivar"
        );
    }
}
