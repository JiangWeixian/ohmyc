//! Tauri command wrappers for OhMyC app settings (`settings.get` / `settings.set`).
//! A successful write applies side effects immediately: tray visibility,
//! poller wake, and a `settings:changed` broadcast carrying the fresh
//! resolved view so every window stays in sync.

use ohmyc_core::error::ApiError;
use ohmyc_core::settings::{self, ResolvedSettings, SettingsPatch};
use tauri::{AppHandle, Emitter, Manager};

use crate::quota_poller::PollerWake;

pub const SETTINGS_CHANGED_EVENT: &str = "settings:changed";

#[cfg(target_os = "macos")]
fn input_monitoring_url() -> objc2::rc::Retained<objc2_foundation::NSURL> {
    use objc2_foundation::{ns_string, NSURL};

    let link = if objc2::available!(macos = 13.0) {
        ns_string!("x-apple.systempreferences:com.apple.settings.PrivacySecurity.extension?Privacy_ListenEvent")
    } else {
        ns_string!("x-apple.systempreferences:com.apple.preference.security?Privacy_ListenEvent")
    };
    NSURL::URLWithString(link).expect("valid Input Monitoring settings URL")
}

/// Only open the permission pane. Enabling Global still requires another opt-in.
#[tauri::command]
pub fn settings_open_input_monitoring() -> Result<(), ApiError> {
    #[cfg(target_os = "macos")]
    if objc2_app_kit::NSWorkspace::sharedWorkspace().openURL(&input_monitoring_url()) {
        return Ok(());
    }
    Err(ApiError::Internal("Could not open Input Monitoring settings".into()))
}

#[tauri::command]
pub fn settings_get() -> Result<ResolvedSettings, ApiError> {
    let settings = settings::resolve();
    #[cfg(target_os = "macos")]
    if settings.assistant_global_keys && !objc2_core_graphics::CGPreflightListenEventAccess() {
        // Access may have been revoked while the app was closed. Only a
        // fresh user action may request permission again.
        return Ok(ResolvedSettings {
            assistant_global_keys: false,
            ..settings
        });
    }
    Ok(settings)
}

#[tauri::command]
pub fn settings_set(app: AppHandle, patch: SettingsPatch) -> Result<ResolvedSettings, ApiError> {
    validate_patch(&patch)?;
    #[cfg(target_os = "macos")]
    if patch.assistant.as_ref().and_then(|a| a.global_keys) == Some(true)
        && !objc2_core_graphics::CGPreflightListenEventAccess()
        && !objc2_core_graphics::CGRequestListenEventAccess()
    {
        return Err(ApiError::Validation("Input Monitoring permission required".into()));
    }
    settings::write_patch(&patch)?;
    // Side effects only after the write lands: a failed write must leave
    // native state (and other windows) untouched.
    if let Some(visible) = patch.menubar.as_ref().and_then(|m| m.icon_visible) {
        apply_menubar_visibility(&app, visible);
    }
    let resolved = settings_get()?;
    if patch.assistant.as_ref().is_some_and(|a| a.enabled.is_some()) {
        // The resolved value, not the patch: an env override wins over the file.
        crate::assistant::apply_enabled(&app, resolved.assistant_enabled.value);
    }
    if patch.quota.is_some() || patch.assistant.is_some() {
        crate::assistant::refresh_settings(&app, &resolved);
    }
    if should_wake_poller(&patch) {
        app.state::<PollerWake>().0.send(()).ok();
    }
    let _ = app.emit(SETTINGS_CHANGED_EVENT, &resolved);
    Ok(resolved)
}

/// Show or hide the tray icon. No-op when the tray has not been built yet
/// (e.g. very early startup) — setup applies the resolved value once built.
pub fn apply_menubar_visibility(app: &AppHandle, visible: bool) {
    if let Some(tray) = app.tray_by_id("main") {
        let _ = tray.set_visible(visible);
    }
}

fn validate_patch(patch: &SettingsPatch) -> Result<(), ApiError> {
    if let Some(secs) = patch.quota.as_ref().and_then(|q| q.poll_secs) {
        if secs == 0 {
            return Err(ApiError::Validation("quota.pollSecs must be > 0".to_string()));
        }
    }
    if let Some(view) = patch.menubar.as_ref().and_then(|m| m.view.as_deref()) {
        if !settings::is_valid_menubar_view(view) {
            return Err(ApiError::Validation(
                "menubar.view must be area, heatmap, or quota".to_string(),
            ));
        }
    }
    if let Some(intensity) = patch.theme.as_ref().and_then(|t| t.intensity.as_deref()) {
        if !matches!(intensity, "calm" | "expressive") {
            return Err(ApiError::Validation(
                "theme.intensity must be calm or expressive".to_string(),
            ));
        }
    }
    Ok(())
}

fn should_wake_poller(patch: &SettingsPatch) -> bool {
    patch.quota.is_some()
}

#[cfg(test)]
mod tests {
    use super::*;
    use ohmyc_core::settings::{MenubarSettings, QuotaSettings, ThemeSettings};

    #[cfg(target_os = "macos")]
    #[test]
    fn input_monitoring_link_has_a_system_handler() {
        let url = input_monitoring_url();
        assert!(url
            .absoluteString()
            .unwrap()
            .to_string()
            .ends_with("?Privacy_ListenEvent"));
        // Resolve the link without opening System Settings or requesting access.
        assert!(objc2_app_kit::NSWorkspace::sharedWorkspace()
            .URLForApplicationToOpenURL(&url)
            .is_some());
    }

    #[test]
    fn patch_rejects_zero_poll_secs() {
        let patch = SettingsPatch {
            quota: Some(QuotaSettings {
                poll_secs: Some(0),
                ..QuotaSettings::default()
            }),
            ..SettingsPatch::default()
        };
        assert!(matches!(validate_patch(&patch), Err(ApiError::Validation(_))));
    }

    #[test]
    fn patch_rejects_unknown_theme_intensity() {
        let patch = SettingsPatch {
            theme: Some(ThemeSettings {
                id: None,
                intensity: Some("loud".to_string()),
            }),
            ..SettingsPatch::default()
        };
        assert!(matches!(validate_patch(&patch), Err(ApiError::Validation(_))));
    }

    #[test]
    fn patch_accepts_valid_values() {
        let patch = SettingsPatch {
            quota: Some(QuotaSettings {
                poll_secs: Some(60),
                ..QuotaSettings::default()
            }),
            theme: Some(ThemeSettings {
                id: Some("amber".to_string()),
                intensity: Some("calm".to_string()),
            }),
            ..SettingsPatch::default()
        };
        assert!(validate_patch(&patch).is_ok());
    }

    #[test]
    fn patch_accepts_menubar_view() {
        let patch = SettingsPatch {
            menubar: Some(MenubarSettings {
                icon_visible: None,
                view: Some("heatmap".to_string()),
            }),
            ..SettingsPatch::default()
        };
        assert!(validate_patch(&patch).is_ok());
    }

    #[test]
    fn patch_rejects_unknown_menubar_view() {
        let patch = SettingsPatch {
            menubar: Some(MenubarSettings {
                icon_visible: None,
                view: Some("invalid".to_string()),
            }),
            ..SettingsPatch::default()
        };
        assert!(matches!(validate_patch(&patch), Err(ApiError::Validation(_))));
    }

    #[test]
    fn view_only_patch_does_not_wake_the_quota_poller() {
        let patch = SettingsPatch {
            menubar: Some(MenubarSettings {
                icon_visible: None,
                view: Some("heatmap".to_string()),
            }),
            ..SettingsPatch::default()
        };
        assert!(!should_wake_poller(&patch));
    }

    #[test]
    fn quota_patch_wakes_the_poller() {
        let patch = SettingsPatch {
            quota: Some(QuotaSettings {
                enabled: Some(true),
                ..QuotaSettings::default()
            }),
            ..SettingsPatch::default()
        };
        assert!(should_wake_poller(&patch));
    }
}
