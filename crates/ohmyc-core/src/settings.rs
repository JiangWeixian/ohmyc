//! OhMyC app settings — `<ohmyc_home>/settings.json` storage and the
//! env > file > default resolution layer. Sparse on disk: only fields the
//! user explicitly set are written; missing fields resolve to defaults.
//! A missing or corrupt file resolves to all defaults, and the next
//! `write_patch` rewrites it as valid JSON.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::ApiError;
use crate::quota::types::QuotaProvider;

pub const DEFAULT_POLL_SECS: u64 = 300;

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum SettingSource {
    Env,
    Settings,
    Default,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum MenubarView {
    Area,
    Bars,
    Heatmap,
    Quota,
}

impl MenubarView {
    fn parse(value: &str) -> Option<Self> {
        match value {
            "area" => Some(Self::Area),
            "bars" => Some(Self::Bars),
            "heatmap" => Some(Self::Heatmap),
            "quota" => Some(Self::Quota),
            _ => None,
        }
    }
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResolvedSetting<T> {
    pub value: T,
    pub source: SettingSource,
    pub env_var: Option<&'static str>,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResolvedSettings {
    pub quota_enabled: ResolvedSetting<bool>,
    #[cfg_attr(feature = "ts", ts(type = "ResolvedSetting<number>"))]
    pub quota_poll_secs: ResolvedSetting<u64>,
    pub providers: BTreeMap<QuotaProvider, ResolvedSetting<bool>>,
    pub menubar_icon_visible: ResolvedSetting<bool>,
    #[cfg_attr(feature = "ts", ts(as = "ResolvedSetting<MenubarView>"))]
    pub menubar_view: ResolvedSetting<String>,
    pub theme_id: ResolvedSetting<String>,
    pub theme_intensity: ResolvedSetting<String>,
    /// Desktop assistant panel. Off also stops its socket and watchers.
    pub assistant_enabled: ResolvedSetting<bool>,
    pub assistant_key_display: KeyDisplay,
    pub assistant_key_appearance: KeyAppearance,
    pub assistant_mouse_clicks: bool,
    pub assistant_global_keys: bool,
}

impl ResolvedSettings {
    /// Per-provider switch only — the master switch (`quota_enabled`) is
    /// ANDed in by the poller, not here.
    pub fn provider_enabled(&self, p: QuotaProvider) -> bool {
        self.providers.get(&p).is_some_and(|r| r.value)
    }
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[cfg_attr(feature = "ts", ts(optional_fields))]
#[derive(Debug, Default, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSettingsFile {
    #[serde(default = "schema_version")]
    #[cfg_attr(feature = "ts", ts(type = "number", optional = nullable))]
    pub version: u32,
    pub quota: Option<QuotaSettings>,
    pub menubar: Option<MenubarSettings>,
    pub theme: Option<ThemeSettings>,
    pub assistant: Option<AssistantSettings>,
}

fn schema_version() -> u32 {
    1
}

/// A settings patch has the file's shape: every field is optional, and only
/// the present fields are merged into the existing file.
pub type SettingsPatch = AppSettingsFile;

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[cfg_attr(feature = "ts", ts(optional_fields))]
#[derive(Debug, Default, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QuotaSettings {
    pub enabled: Option<bool>,
    #[cfg_attr(feature = "ts", ts(type = "number", optional = nullable))]
    pub poll_secs: Option<u64>,
    pub providers: Option<BTreeMap<QuotaProvider, ProviderSettings>>,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[cfg_attr(feature = "ts", ts(optional_fields))]
#[derive(Debug, Default, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderSettings {
    pub enabled: Option<bool>,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[cfg_attr(feature = "ts", ts(optional_fields))]
#[derive(Debug, Default, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MenubarSettings {
    pub icon_visible: Option<bool>,
    #[cfg_attr(feature = "ts", ts(as = "MenubarView", optional = nullable))]
    pub view: Option<String>,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[cfg_attr(feature = "ts", ts(optional_fields))]
#[derive(Debug, Default, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ThemeSettings {
    pub id: Option<String>,
    pub intensity: Option<String>,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[cfg_attr(feature = "ts", ts(optional_fields))]
#[derive(Debug, Default, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AssistantSettings {
    pub enabled: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub key_display: Option<KeyDisplay>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub key_appearance: Option<KeyAppearance>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mouse_clicks: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub global_keys: Option<bool>,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum KeyDisplay {
    Keycaps,
    Caption,
    Hhkb,
    #[default]
    #[serde(other)]
    Off,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum KeyAppearance {
    Light,
    Dark,
    #[default]
    #[serde(other)]
    System,
}

pub fn settings_path() -> Result<PathBuf, ApiError> {
    Ok(crate::store::base_dir()?.join("settings.json"))
}

fn read_file_at(path: &Path) -> AppSettingsFile {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_default()
}

pub fn write_patch(patch: &SettingsPatch) -> Result<(), ApiError> {
    let path = settings_path()?;
    write_patch_at(&path, patch)
}

fn write_patch_at(path: &Path, patch: &SettingsPatch) -> Result<(), ApiError> {
    let mut file = read_file_at(path);
    let panel_override = std::env::var("OHMYC_ASSISTANT_ENABLED")
        .ok()
        .and_then(|v| parse_env_bool(&v));
    merge(&mut file, patch, panel_override);
    file.version = schema_version();
    let raw =
        serde_json::to_string_pretty(&file).map_err(|e| ApiError::Internal(format!("serialize settings.json: {e}")))?;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| ApiError::Io(format!("create {}: {e}", parent.display())))?;
    }
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, raw).map_err(|e| ApiError::Io(format!("write {}: {e}", tmp.display())))?;
    std::fs::rename(&tmp, path).map_err(|e| ApiError::Io(format!("rename to {}: {e}", path.display())))?;
    Ok(())
}

fn merge(file: &mut AppSettingsFile, patch: &SettingsPatch, panel_override: Option<bool>) {
    if let Some(pq) = &patch.quota {
        let quota = file.quota.get_or_insert_with(QuotaSettings::default);
        if pq.enabled.is_some() {
            quota.enabled = pq.enabled;
        }
        if pq.poll_secs.is_some() {
            quota.poll_secs = pq.poll_secs;
        }
        if let Some(providers) = &pq.providers {
            let target = quota.providers.get_or_insert_with(BTreeMap::new);
            for (provider, settings) in providers {
                if settings.enabled.is_some() {
                    target.insert(*provider, settings.clone());
                }
            }
        }
    }
    if let Some(pm) = &patch.menubar {
        let menubar = file.menubar.get_or_insert_with(MenubarSettings::default);
        if pm.icon_visible.is_some() {
            menubar.icon_visible = pm.icon_visible;
        }
        if pm.view.is_some() {
            menubar.view = pm.view.clone();
        }
    }
    if let Some(pt) = &patch.theme {
        let theme = file.theme.get_or_insert_with(ThemeSettings::default);
        if pt.id.is_some() {
            theme.id = pt.id.clone();
        }
        if pt.intensity.is_some() {
            theme.intensity = pt.intensity.clone();
        }
    }
    if let Some(pa) = &patch.assistant {
        let assistant = file.assistant.get_or_insert_with(AssistantSettings::default);
        // Do not revive consent stored by older versions while display was disabled.
        let can_display = |a: &AssistantSettings| {
            panel_override.or(a.enabled).unwrap_or(false) && a.key_display.unwrap_or_default() != KeyDisplay::Off
        };
        if !can_display(assistant) {
            assistant.global_keys = None;
        }
        if pa.enabled.is_some() {
            assistant.enabled = pa.enabled;
        }
        if pa.key_display.is_some() {
            assistant.key_display = pa.key_display;
        }
        if pa.key_appearance.is_some() {
            assistant.key_appearance = pa.key_appearance;
        }
        if pa.mouse_clicks.is_some() {
            assistant.mouse_clicks = pa.mouse_clicks;
        }
        if pa.enabled == Some(false) || !can_display(assistant) {
            assistant.global_keys = None;
        } else if let Some(global) = pa.global_keys {
            assistant.global_keys = Some(global);
        }
    }
}

pub fn resolve() -> ResolvedSettings {
    resolve_with(&read_file_at(&settings_path().unwrap_or_default()), &|name| {
        std::env::var(name).ok()
    })
}

fn pick_bool(
    env: &dyn Fn(&str) -> Option<String>,
    env_name: &'static str,
    file_value: Option<bool>,
    default: bool,
) -> ResolvedSetting<bool> {
    if let Some(value) = env(env_name).and_then(|v| parse_env_bool(&v)) {
        return ResolvedSetting {
            value,
            source: SettingSource::Env,
            env_var: Some(env_name),
        };
    }
    match file_value {
        Some(value) => ResolvedSetting {
            value,
            source: SettingSource::Settings,
            env_var: None,
        },
        None => ResolvedSetting {
            value: default,
            source: SettingSource::Default,
            env_var: None,
        },
    }
}

fn pick_string(
    env: &dyn Fn(&str) -> Option<String>,
    env_name: &'static str,
    file_value: Option<String>,
    default: &str,
) -> ResolvedSetting<String> {
    if let Some(value) = env(env_name).map(|v| v.trim().to_string()).filter(|v| !v.is_empty()) {
        return ResolvedSetting {
            value,
            source: SettingSource::Env,
            env_var: Some(env_name),
        };
    }
    match file_value {
        Some(value) => ResolvedSetting {
            value,
            source: SettingSource::Settings,
            env_var: None,
        },
        None => ResolvedSetting {
            value: default.to_string(),
            source: SettingSource::Default,
            env_var: None,
        },
    }
}

fn parse_env_bool(value: &str) -> Option<bool> {
    match value.trim() {
        "1" | "true" | "yes" | "on" => Some(true),
        "0" | "false" | "no" | "off" => Some(false),
        _ => None,
    }
}

fn provider_env(p: QuotaProvider) -> &'static str {
    match p {
        QuotaProvider::Claude => "OHMYC_QUOTA_CLAUDE_ENABLED",
        QuotaProvider::Codex => "OHMYC_QUOTA_CODEX_ENABLED",
        QuotaProvider::Cursor => "OHMYC_QUOTA_CURSOR_ENABLED",
        QuotaProvider::Grok => "OHMYC_QUOTA_GROK_ENABLED",
        QuotaProvider::Gemini => "OHMYC_QUOTA_GEMINI_ENABLED",
        QuotaProvider::Kimi => "OHMYC_QUOTA_KIMI_ENABLED",
        QuotaProvider::OpenCodeGo => "OHMYC_QUOTA_OPENCODE_ENABLED",
        QuotaProvider::Glm => "OHMYC_QUOTA_GLM_ENABLED",
        QuotaProvider::Antigravity => "OHMYC_QUOTA_ANTIGRAVITY_ENABLED",
    }
}

pub fn is_valid_menubar_view(value: &str) -> bool {
    MenubarView::parse(value).is_some()
}

fn resolve_menubar_view(env: &dyn Fn(&str) -> Option<String>, file_value: Option<String>) -> ResolvedSetting<String> {
    if let Some(value) = env("OHMYC_MENUBAR_VIEW")
        .map(|value| value.trim().to_string())
        .filter(|value| is_valid_menubar_view(value))
    {
        return ResolvedSetting {
            value,
            source: SettingSource::Env,
            env_var: Some("OHMYC_MENUBAR_VIEW"),
        };
    }
    match file_value.filter(|value| is_valid_menubar_view(value)) {
        Some(value) => ResolvedSetting {
            value,
            source: SettingSource::Settings,
            env_var: None,
        },
        None => ResolvedSetting {
            value: "area".to_string(),
            source: SettingSource::Default,
            env_var: None,
        },
    }
}

pub fn resolve_with(file: &AppSettingsFile, env: &dyn Fn(&str) -> Option<String>) -> ResolvedSettings {
    let quota = file.quota.clone().unwrap_or_default();
    let quota_enabled = pick_bool(env, "OHMYC_QUOTA_ENABLED", quota.enabled, true);
    let quota_poll_secs = match env("OHMYC_QUOTA_POLL_SECS")
        .and_then(|v| v.trim().parse::<u64>().ok())
        .filter(|secs| *secs > 0)
    {
        Some(value) => ResolvedSetting {
            value,
            source: SettingSource::Env,
            env_var: Some("OHMYC_QUOTA_POLL_SECS"),
        },
        None => match quota.poll_secs.filter(|secs| *secs > 0) {
            Some(value) => ResolvedSetting {
                value,
                source: SettingSource::Settings,
                env_var: None,
            },
            None => ResolvedSetting {
                value: DEFAULT_POLL_SECS,
                source: SettingSource::Default,
                env_var: None,
            },
        },
    };
    let provider_files = quota.providers.unwrap_or_default();
    let providers = QuotaProvider::ALL
        .into_iter()
        .map(|p| {
            let file_value = provider_files.get(&p).and_then(|s| s.enabled);
            let default = !matches!(p, QuotaProvider::Claude | QuotaProvider::Antigravity);
            (p, pick_bool(env, provider_env(p), file_value, default))
        })
        .collect();
    let menubar_icon_visible = pick_bool(
        env,
        "OHMYC_MENUBAR_ICON_ENABLED",
        file.menubar.as_ref().and_then(|m| m.icon_visible),
        true,
    );
    let menubar_view = resolve_menubar_view(env, file.menubar.as_ref().and_then(|m| m.view.clone()));
    let theme = file.theme.clone().unwrap_or_default();
    let theme_id = pick_string(env, "OHMYC_THEME", theme.id, "phosphor");
    let theme_intensity = pick_string(env, "OHMYC_THEME_INTENSITY", theme.intensity, "expressive");
    let assistant_enabled = pick_bool(
        env,
        "OHMYC_ASSISTANT_ENABLED",
        file.assistant.as_ref().and_then(|a| a.enabled),
        false,
    );
    let assistant_key_display = file.assistant.as_ref().and_then(|a| a.key_display).unwrap_or_default();
    let assistant_global_keys = assistant_enabled.value
        && assistant_key_display != KeyDisplay::Off
        && file.assistant.as_ref().and_then(|a| a.global_keys).unwrap_or(false);
    ResolvedSettings {
        quota_enabled,
        quota_poll_secs,
        providers,
        menubar_icon_visible,
        menubar_view,
        theme_id,
        theme_intensity,
        assistant_enabled,
        assistant_key_display,
        assistant_key_appearance: file
            .assistant
            .as_ref()
            .and_then(|a| a.key_appearance)
            .unwrap_or_default(),
        assistant_mouse_clicks: file.assistant.as_ref().and_then(|a| a.mouse_clicks).unwrap_or_default(),
        assistant_global_keys,
    }
}

#[cfg(test)]
mod verify_global_keys;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::quota::types::QuotaProvider;
    use std::collections::BTreeMap;

    fn no_env(_: &str) -> Option<String> {
        None
    }

    fn file_with_claude(enabled: bool) -> AppSettingsFile {
        let mut providers = BTreeMap::new();
        providers.insert(QuotaProvider::Claude, ProviderSettings { enabled: Some(enabled) });
        AppSettingsFile {
            quota: Some(QuotaSettings {
                enabled: None,
                poll_secs: None,
                providers: Some(providers),
            }),
            ..AppSettingsFile::default()
        }
    }

    #[test]
    fn defaults_when_nothing_set() {
        let r = resolve_with(&AppSettingsFile::default(), &no_env);
        assert!(r.quota_enabled.value);
        assert!(!r.providers[&QuotaProvider::Claude].value);
        assert!(!r.providers[&QuotaProvider::Antigravity].value);
        assert!(r.providers[&QuotaProvider::Codex].value);
        assert_eq!(r.quota_poll_secs.value, 300);
        assert!(r.menubar_icon_visible.value);
        assert_eq!(r.theme_id.value, "phosphor");
        assert_eq!(r.theme_intensity.value, "expressive");
        assert!(matches!(r.quota_enabled.source, SettingSource::Default));
        assert!(matches!(
            r.providers[&QuotaProvider::Claude].source,
            SettingSource::Default
        ));
        assert!(matches!(r.theme_id.source, SettingSource::Default));
    }

    #[test]
    fn global_keys_require_opt_in_and_reset_when_disabled() {
        let mut file = AppSettingsFile::default();
        let mut patch = |value| {
            merge(
                &mut file,
                &serde_json::from_value(serde_json::json!({"assistant": value})).unwrap(),
                None,
            );
            resolve_with(&file, &no_env).assistant_global_keys
        };
        assert!(!patch(serde_json::json!({"enabled":true, "keyDisplay":"hhkb"})));
        assert!(patch(serde_json::json!({"globalKeys":true})));
        assert!(patch(serde_json::json!({"keyDisplay":"caption"})));
        assert!(!patch(serde_json::json!({"keyDisplay":"off"})));
        assert!(!patch(serde_json::json!({"keyDisplay":"hhkb"})));
        assert!(patch(serde_json::json!({"globalKeys":true})));
        assert!(!patch(serde_json::json!({"enabled":false})));
        assert!(!patch(serde_json::json!({"enabled":true})));
    }

    #[test]
    fn key_appearance_persists_independently_of_display_and_global_consent() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        let patch = |json| write_patch_at(&path, &serde_json::from_str(json).unwrap()).unwrap();
        let resolved = || resolve_with(&read_file_at(&path), &no_env);
        patch(r#"{"assistant":{"enabled":true,"keyDisplay":"hhkb"}}"#);
        assert_eq!(resolved().assistant_key_appearance, KeyAppearance::System);
        assert!(!resolved().assistant_mouse_clicks);
        patch(r#"{"assistant":{"mouseClicks":true}}"#);
        patch(r#"{"assistant":{"keyAppearance":"dark"}}"#);
        assert!(resolved().assistant_mouse_clicks);
        assert_eq!(resolved().assistant_key_appearance, KeyAppearance::Dark);
        assert!(!resolved().assistant_global_keys);
        patch(r#"{"assistant":{"keyDisplay":"caption","globalKeys":true}}"#);
        assert_eq!(resolved().assistant_key_appearance, KeyAppearance::Dark);
        patch(r#"{"assistant":{"keyAppearance":"light"}}"#);
        assert_eq!(resolved().assistant_key_appearance, KeyAppearance::Light);
        assert_eq!(resolved().assistant_key_display, KeyDisplay::Caption);
        assert!(resolved().assistant_global_keys);
        patch(r#"{"assistant":{"keyDisplay":"off"}}"#);
        assert_eq!(resolved().assistant_key_appearance, KeyAppearance::Light);
        assert!(!resolved().assistant_global_keys);
        patch(r#"{"assistant":{"keyAppearance":"system"}}"#);
        assert_eq!(resolved().assistant_key_appearance, KeyAppearance::System);
    }

    #[test]
    fn assistant_keys_are_opt_in_and_only_persist_the_mode() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        let resolved = || resolve_with(&read_file_at(&path), &no_env);
        assert_eq!(resolved().assistant_key_display, KeyDisplay::Off);
        let patch = |json| write_patch_at(&path, &serde_json::from_str(json).unwrap()).unwrap();
        patch(r#"{"assistant":{"enabled":true}}"#);
        assert_eq!(resolved().assistant_key_display, KeyDisplay::Off);
        for (name, mode) in [
            ("keycaps", KeyDisplay::Keycaps),
            ("caption", KeyDisplay::Caption),
            ("hhkb", KeyDisplay::Hhkb),
            ("off", KeyDisplay::Off),
        ] {
            let p = serde_json::json!({"assistant":{"keyDisplay":name}});
            write_patch_at(&path, &serde_json::from_value(p).unwrap()).unwrap();
            assert!(resolved().assistant_enabled.value);
            assert_eq!(resolved().assistant_key_display, mode);
        }
        patch(r#"{"assistant":{"keyDisplay":"hhkb"}}"#);
        patch(r#"{"assistant":{"enabled":false}}"#);
        assert_eq!(resolved().assistant_key_display, KeyDisplay::Hhkb);
        patch(r#"{"assistant":{"keyDisplay":"unknown"}}"#);
        assert_eq!(resolved().assistant_key_display, KeyDisplay::Off);
    }

    #[test]
    fn assistant_is_off_by_default_and_follows_file_then_env() {
        assert!(
            !resolve_with(&AppSettingsFile::default(), &no_env)
                .assistant_enabled
                .value
        );
        let file = AppSettingsFile {
            assistant: Some(AssistantSettings {
                enabled: Some(true),
                ..Default::default()
            }),
            ..AppSettingsFile::default()
        };
        assert!(resolve_with(&file, &no_env).assistant_enabled.value);
        let env = |name: &str| (name == "OHMYC_ASSISTANT_ENABLED").then(|| "0".to_string());
        let r = resolve_with(&file, &env);
        assert!(!r.assistant_enabled.value);
        assert!(matches!(r.assistant_enabled.source, SettingSource::Env));
    }

    #[test]
    fn file_overrides_default() {
        let r = resolve_with(&file_with_claude(true), &no_env);
        assert!(r.providers[&QuotaProvider::Claude].value);
        assert!(matches!(
            r.providers[&QuotaProvider::Claude].source,
            SettingSource::Settings
        ));
    }

    #[test]
    fn env_overrides_file() {
        let env = |name: &str| (name == "OHMYC_QUOTA_CLAUDE_ENABLED").then(|| "0".to_string());
        let r = resolve_with(&file_with_claude(true), &env);
        assert!(!r.providers[&QuotaProvider::Claude].value);
        assert!(matches!(r.providers[&QuotaProvider::Claude].source, SettingSource::Env));
        assert_eq!(
            r.providers[&QuotaProvider::Claude].env_var,
            Some("OHMYC_QUOTA_CLAUDE_ENABLED")
        );
    }

    #[test]
    fn invalid_env_ignored() {
        let env = |name: &str| match name {
            "OHMYC_QUOTA_POLL_SECS" => Some("0".to_string()),
            "OHMYC_QUOTA_CODEX_ENABLED" => Some("maybe".to_string()),
            _ => None,
        };
        let r = resolve_with(&AppSettingsFile::default(), &env);
        assert_eq!(r.quota_poll_secs.value, 300);
        assert!(matches!(r.quota_poll_secs.source, SettingSource::Default));
        assert!(r.providers[&QuotaProvider::Codex].value);
        assert!(matches!(
            r.providers[&QuotaProvider::Codex].source,
            SettingSource::Default
        ));
        let env_abc = |name: &str| (name == "OHMYC_QUOTA_POLL_SECS").then(|| "abc".to_string());
        assert_eq!(
            resolve_with(&AppSettingsFile::default(), &env_abc)
                .quota_poll_secs
                .value,
            300
        );
    }

    #[test]
    fn explicit_env_disable_is_env_source() {
        let env = |name: &str| (name == "OHMYC_QUOTA_CLAUDE_ENABLED").then(|| "0".to_string());
        let r = resolve_with(&AppSettingsFile::default(), &env);
        assert!(!r.providers[&QuotaProvider::Claude].value);
        assert!(matches!(r.providers[&QuotaProvider::Claude].source, SettingSource::Env));
    }

    #[test]
    fn file_poll_secs_zero_falls_back_to_default() {
        let file = AppSettingsFile {
            quota: Some(QuotaSettings {
                poll_secs: Some(0),
                ..QuotaSettings::default()
            }),
            ..AppSettingsFile::default()
        };
        let r = resolve_with(&file, &no_env);
        assert_eq!(r.quota_poll_secs.value, 300);
        assert!(matches!(r.quota_poll_secs.source, SettingSource::Default));
    }

    fn file_with_view(view: &str) -> AppSettingsFile {
        AppSettingsFile {
            menubar: Some(MenubarSettings {
                icon_visible: Some(true),
                view: Some(view.to_string()),
            }),
            ..AppSettingsFile::default()
        }
    }

    fn env_with_view(value: &str) -> impl Fn(&str) -> Option<String> {
        let value = value.to_string();
        move |name| (name == "OHMYC_MENUBAR_VIEW").then(|| value.clone())
    }

    #[test]
    fn menubar_view_defaults_to_area() {
        let r = resolve_with(&AppSettingsFile::default(), &no_env);
        assert_eq!(r.menubar_view.value, "area");
        assert!(matches!(r.menubar_view.source, SettingSource::Default));
    }

    #[test]
    fn menubar_view_accepts_bars_from_file_and_env() {
        assert_eq!(
            resolve_with(&file_with_view("bars"), &no_env).menubar_view.value,
            "bars"
        );
        let r = resolve_with(&AppSettingsFile::default(), &env_with_view("bars"));
        assert_eq!(r.menubar_view.value, "bars");
        assert!(matches!(r.menubar_view.source, SettingSource::Env));
    }

    #[test]
    fn menubar_view_file_overrides_default() {
        let r = resolve_with(&file_with_view("heatmap"), &no_env);
        assert_eq!(r.menubar_view.value, "heatmap");
        assert!(matches!(r.menubar_view.source, SettingSource::Settings));
    }

    #[test]
    fn invalid_menubar_view_env_falls_through_to_file() {
        let r = resolve_with(&file_with_view("quota"), &env_with_view("invalid"));
        assert_eq!(r.menubar_view.value, "quota");
        assert!(matches!(r.menubar_view.source, SettingSource::Settings));
    }

    #[test]
    fn invalid_menubar_view_file_falls_back_to_area() {
        let r = resolve_with(&file_with_view("invalid"), &no_env);
        assert_eq!(r.menubar_view.value, "area");
        assert!(matches!(r.menubar_view.source, SettingSource::Default));
    }

    #[test]
    fn invalid_menubar_view_does_not_invalidate_other_fields_or_sparse_writes() {
        let dir = std::env::temp_dir().join(format!("ohmyc-settings-view-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("settings.json");
        std::fs::write(
            &path,
            r#"{
            "version": 1,
            "quota": { "enabled": false, "pollSecs": 60, "providers": { "codex": { "enabled": false } } },
            "menubar": { "iconVisible": false, "view": "unknown" },
            "theme": { "id": "amber", "intensity": "calm" }
        }"#,
        )
        .unwrap();

        let file = read_file_at(&path);
        let r = resolve_with(&file, &no_env);
        assert_eq!(r.menubar_view.value, "area");
        assert!(!r.quota_enabled.value);
        assert_eq!(r.quota_poll_secs.value, 60);
        assert!(!r.providers[&QuotaProvider::Codex].value);
        assert!(!r.menubar_icon_visible.value);
        assert_eq!(r.theme_id.value, "amber");
        assert_eq!(r.theme_intensity.value, "calm");

        let patch = SettingsPatch {
            quota: Some(QuotaSettings {
                enabled: Some(true),
                ..QuotaSettings::default()
            }),
            ..SettingsPatch::default()
        };
        write_patch_at(&path, &patch).unwrap();
        let r = resolve_with(&read_file_at(&path), &no_env);
        assert!(r.quota_enabled.value);
        assert_eq!(r.quota_poll_secs.value, 60);
        assert!(!r.providers[&QuotaProvider::Codex].value);
        assert!(!r.menubar_icon_visible.value);
        assert_eq!(r.theme_id.value, "amber");
        assert_eq!(r.theme_intensity.value, "calm");
        assert_eq!(r.menubar_view.value, "area");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn corrupt_file_falls_back_to_defaults() {
        let dir = std::env::temp_dir().join(format!("ohmyc-settings-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("settings.json");
        std::fs::write(&path, "{ not json").unwrap();
        let file = read_file_at(&path);
        let r = resolve_with(&file, &no_env);
        assert!(r.quota_enabled.value);
        write_patch_at(&path, &SettingsPatch::default()).unwrap();
        let raw = std::fs::read_to_string(&path).unwrap();
        assert!(serde_json::from_str::<serde_json::Value>(&raw).is_ok());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
