//! Transient physical key feedback from other apps. Observe the session before
//! the destination app's input method consumes keydowns. Never request text.
use std::ffi::c_void;
use std::ptr::NonNull;

use block2::RcBlock;
use objc2_app_kit::{NSEvent, NSEventMask, NSEventType, NSRunningApplication};
use objc2_core_foundation::{kCFRunLoopCommonModes, CFMachPort, CFRetained, CFRunLoop, CFRunLoopSource};
use objc2_core_graphics::{
    CGEvent, CGEventField, CGEventFlags as Flags, CGEventTapLocation, CGEventTapOptions, CGEventTapPlacement,
    CGEventTapProxy, CGEventType,
};
use tauri::{Emitter, WebviewWindow};

use super::{EventMonitor, ASSISTANT_WINDOW_LABEL, PANEL_INPUT};

#[link(name = "Carbon", kind = "framework")]
unsafe extern "C" {
    fn IsSecureEventInputEnabled() -> u8;
}

pub(super) struct KeyMonitor {
    target: WebviewWindow,
    listener: Listener,
    mouse: Option<EventMonitor>,
}

enum Listener {
    Session {
        port: CFRetained<CFMachPort>,
        source: CFRetained<CFRunLoopSource>,
    },
    AppKit {
        _monitor: EventMonitor,
    },
}

impl Drop for Listener {
    fn drop(&mut self) {
        if let Self::Session { port, source } = self {
            source.invalidate();
            port.invalidate();
        }
    }
}

impl KeyMonitor {
    pub(super) fn install(target: WebviewWindow) -> Option<Self> {
        let listener = session_listener().or_else(appkit_listener)?;
        Some(Self {
            target,
            listener,
            mouse: None,
        })
    }

    pub(super) fn set_mouse_clicks(&mut self, enabled: bool) {
        if !enabled {
            self.mouse = None;
        } else if self.mouse.is_none() {
            // AppKit global monitors exclude our own windows. Only forward a
            // button name, never the event, its location or the target app.
            let mask = NSEventMask::LeftMouseDown | NSEventMask::RightMouseDown | NSEventMask::OtherMouseDown;
            let handler = RcBlock::new(|event: NonNull<NSEvent>| {
                let Some(target) = display_target() else { return };
                // SAFETY: AppKit lends this mouse-down event for this callback.
                if let Some(button) = mouse_button(unsafe { event.as_ref() }.buttonNumber()) {
                    let _ = target.emit_to(ASSISTANT_WINDOW_LABEL, "assistant:global-click", button);
                }
            });
            self.mouse = NSEvent::addGlobalMonitorForEventsMatchingMask_handler(mask, &handler).map(EventMonitor);
        }
    }
}

fn mouse_button(number: isize) -> Option<&'static str> {
    match number {
        0 => Some("left"),
        1 => Some("right"),
        2 => Some("middle"),
        _ => None,
    }
}

fn session_listener() -> Option<Listener> {
    let run_loop = CFRunLoop::main()?;
    let mask = (1 << CGEventType::KeyDown.0) | (1 << CGEventType::FlagsChanged.0);
    // SAFETY: The passive callback uses no context pointer. Only the main run
    // loop owns the source, and dropping the listener invalidates it.
    let port = unsafe {
        CGEvent::tap_create(
            CGEventTapLocation::SessionEventTap,
            CGEventTapPlacement::HeadInsertEventTap,
            CGEventTapOptions::ListenOnly,
            mask,
            Some(on_event),
            std::ptr::null_mut(),
        )
    }?;
    let source = CFMachPort::new_run_loop_source(None, Some(&port), 0)?;
    // SAFETY: Core Foundation supplies this static run loop mode.
    run_loop.add_source(Some(&source), unsafe { kCFRunLoopCommonModes });
    Some(Listener::Session { port, source })
}

unsafe extern "C-unwind" fn on_event(
    _: CGEventTapProxy,
    kind: CGEventType,
    event: NonNull<CGEvent>,
    _: *mut c_void,
) -> *mut CGEvent {
    if kind == CGEventType::TapDisabledByTimeout {
        PANEL_INPUT.with(|state| {
            let Ok(state) = state.try_borrow() else { return };
            if let Some(KeyMonitor {
                listener: Listener::Session { port, .. },
                ..
            }) = state.as_ref().and_then(|panel| panel.keys.as_ref())
            {
                CGEvent::tap_enable(port, true);
            }
        });
    } else if matches!(kind, CGEventType::KeyDown | CGEventType::FlagsChanged) {
        // SAFETY: Core Graphics lends this event for the duration of the callback.
        let event = unsafe { event.as_ref() };
        display(|| session_position(event, kind));
    }
    event.as_ptr()
}

fn session_position(event: &CGEvent, kind: CGEventType) -> Option<Position> {
    let pid = CGEvent::integer_value_field(Some(event), CGEventField::EventTargetUnixProcessID);
    if pid == i64::from(std::process::id()) {
        return None;
    }
    let code = CGEvent::integer_value_field(Some(event), CGEventField::KeyboardEventKeycode);
    position(
        code.try_into().ok()?,
        CGEvent::flags(Some(event)),
        kind == CGEventType::FlagsChanged,
    )
}

// Keep the previous AppKit path on systems where no session tap is available.
// Never install both listeners, or every press could be displayed twice.
fn appkit_listener() -> Option<Listener> {
    let handler = RcBlock::new(|event: NonNull<NSEvent>| {
        display(|| {
            // SAFETY: AppKit owns this key event for the synchronous callback.
            let event = unsafe { event.as_ref() };
            let flags = Flags::from_bits_retain(event.modifierFlags().bits() as u64);
            position(event.keyCode(), flags, event.r#type() == NSEventType::FlagsChanged)
        });
    });
    let token = NSEvent::addGlobalMonitorForEventsMatchingMask_handler(
        NSEventMask::KeyDown | NSEventMask::FlagsChanged,
        &handler,
    )?;
    Some(Listener::AppKit {
        _monitor: EventMonitor(token),
    })
}

type Position = (u16, bool, bool, bool, bool);

fn display_target() -> Option<WebviewWindow> {
    // SAFETY: Carbon's secure input query takes no arguments. Session events
    // may not have a target PID yet, so also exclude the active app and the
    // non-activating panel. Only the webview knows which fields are private.
    if unsafe { IsSecureEventInputEnabled() } != 0 || NSRunningApplication::currentApplication().isActive() {
        return None;
    }
    PANEL_INPUT.with(|state| {
        let state = state.try_borrow().ok()?;
        let panel = state.as_ref()?;
        let monitor = panel.keys.as_ref()?;
        (panel.panel.isVisible() && !panel.panel.isKeyWindow()).then(|| monitor.target.clone())
    })
}

fn display(read: impl FnOnce() -> Option<Position>) {
    if let Some(target) = display_target() {
        if let Some(key) = read() {
            let _ = target.emit_to(ASSISTANT_WINDOW_LABEL, "assistant:global-key", key);
        }
    }
}

fn position(code: u16, flags: Flags, modifier_change: bool) -> Option<Position> {
    if modifier_change {
        let pressed = match code {
            54 | 55 => Flags::MaskCommand,
            56 | 60 => Flags::MaskShift,
            58 | 61 => Flags::MaskAlternate,
            59 | 62 => Flags::MaskControl,
            _ => return None,
        };
        if !flags.contains(pressed) {
            return None;
        }
    }
    Some((
        code,
        flags.contains(Flags::MaskControl),
        flags.contains(Flags::MaskAlternate),
        flags.contains(Flags::MaskShift),
        flags.contains(Flags::MaskCommand),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mouse_clicks_use_appkit_button_numbers_and_ignore_extra_buttons() {
        assert_eq!(mouse_button(0), Some("left"));
        assert_eq!(mouse_button(1), Some("right"));
        assert_eq!(mouse_button(2), Some("middle"));
        assert_eq!(mouse_button(3), None);
    }

    #[test]
    fn pinyin_and_candidate_keys_need_no_text_and_skip_local_windows() {
        // Synthetic events only. Nothing is posted to the system.
        let event = CGEvent::new(None).unwrap();
        CGEvent::set_type(Some(&event), CGEventType::KeyDown);
        CGEvent::set_flags(Some(&event), Flags::empty());
        CGEvent::set_integer_value_field(Some(&event), CGEventField::EventTargetUnixProcessID, 0);
        for code in [45, 34, 51, 34, 18, 49] {
            // N, I, Backspace, I, 1, Space
            CGEvent::set_integer_value_field(Some(&event), CGEventField::KeyboardEventKeycode, code);
            assert_eq!(
                session_position(&event, CGEventType::KeyDown),
                Some((code as u16, false, false, false, false))
            );
        }
        CGEvent::set_integer_value_field(
            Some(&event),
            CGEventField::EventTargetUnixProcessID,
            std::process::id().into(),
        );
        assert_eq!(session_position(&event, CGEventType::KeyDown), None);
    }

    #[test]
    fn modifier_releases_do_not_replace_the_displayed_key() {
        assert_eq!(
            position(56, Flags::MaskShift, true),
            Some((56, false, false, true, false))
        );
        assert_eq!(
            position(35, Flags::MaskCommand | Flags::MaskShift, false),
            Some((35, false, false, true, true))
        );
        assert_eq!(position(56, Flags::MaskCommand, true), None);
        assert_eq!(position(55, Flags::empty(), true), None);
    }

    #[test]
    #[ignore = "requires an already authorized macOS test host"]
    fn dropping_the_session_listener_invalidates_both_handles() {
        // No panel or target is installed. The test never runs the event loop.
        assert!(objc2_core_graphics::CGPreflightListenEventAccess());
        let listener = session_listener().expect("create a passive session listener");
        let Listener::Session { port, source } = &listener else {
            unreachable!()
        };
        let (port, source) = (port.clone(), source.clone());
        assert!(CGEvent::tap_is_enabled(&port));
        assert!(source.is_valid());
        drop(listener);
        assert!(!port.is_valid());
        assert!(!source.is_valid());
    }
}
