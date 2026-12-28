use super::*;
use std::collections::{HashSet, VecDeque};

fn explore(ui_only: bool) {
    let bools = [None, Some(false), Some(true)];
    let modes = [
        None,
        Some(KeyDisplay::Off),
        Some(KeyDisplay::Keycaps),
        Some(KeyDisplay::Caption),
        Some(KeyDisplay::Hhkb),
    ];
    let mut queue = VecDeque::from([(AppSettingsFile::default(), Vec::<AssistantSettings>::new())]);
    let mut seen = HashSet::new();
    let mut violations = 0;
    let mut edges = 0;
    while let Some((file, path)) = queue.pop_front() {
        if !seen.insert(serde_json::to_string(&file.assistant).unwrap()) {
            continue;
        }
        let before = resolve_with(&file, &|_| None);
        for enabled in bools {
            for key_display in modes {
                for global_keys in bools {
                    let patch = AssistantSettings {
                        enabled,
                        key_display,
                        key_appearance: None,
                        mouse_clicks: None,
                        global_keys,
                    };
                    if ui_only {
                        let panel = before.assistant_enabled.value;
                        let keys = panel && before.assistant_key_display != KeyDisplay::Off;
                        let allowed = match (enabled, key_display, global_keys) {
                            (Some(value), None, None) => value != panel,
                            (None, Some(mode), None) => panel && mode != before.assistant_key_display,
                            (None, None, Some(value)) => keys && value != before.assistant_global_keys,
                            _ => false,
                        };
                        if !allowed {
                            continue;
                        }
                    }
                    edges += 1;
                    let mut next = file.clone();
                    merge(
                        &mut next,
                        &SettingsPatch {
                            assistant: Some(patch.clone()),
                            ..Default::default()
                        },
                        None,
                    );
                    let after = resolve_with(&next, &|_| None);
                    let mut trace = path.clone();
                    trace.push(patch);
                    let expected = after.assistant_enabled.value
                        && after.assistant_key_display != KeyDisplay::Off
                        && global_keys.unwrap_or(before.assistant_global_keys);
                    let stored = next.assistant.as_ref().and_then(|a| a.global_keys).unwrap_or(false);
                    if stored != expected || after.assistant_global_keys != expected {
                        if violations == 0 {
                            eprintln!(
                                "Shortest failing assistant patch sequence {trace:?}, expected Global={expected}"
                            );
                        }
                        violations += 1;
                    }
                    queue.push_back((next, trace));
                }
            }
        }
    }
    eprintln!("{} states, {edges} transitions, {violations} mismatches", seen.len());
    assert_eq!(violations, 0);
}

#[test]
fn current_ui_actions() {
    explore(true);
}

#[test]
fn all_assistant_patches() {
    explore(false);
}

#[test]
fn old_disabled_preferences_never_reactivate_without_opt_in() {
    let mut file: AppSettingsFile =
        serde_json::from_str(r#"{"assistant":{"keyDisplay":"keycaps","globalKeys":true}}"#).unwrap();
    assert!(!resolve_with(&file, &|_| None).assistant_global_keys);
    let enable = serde_json::from_str(r#"{"assistant":{"enabled":true}}"#).unwrap();
    merge(&mut file, &enable, None);
    assert!(!resolve_with(&file, &|_| None).assistant_global_keys);
}

#[test]
fn explicit_opt_in_respects_environment_override() {
    let opt_in = serde_json::from_str(r#"{"assistant":{"keyDisplay":"keycaps","globalKeys":true}}"#).unwrap();
    for enabled in [false, true] {
        let mut file = AppSettingsFile::default();
        merge(&mut file, &opt_in, Some(enabled));
        let env = |name: &str| (name == "OHMYC_ASSISTANT_ENABLED").then(|| enabled.to_string());
        assert_eq!(resolve_with(&file, &env).assistant_global_keys, enabled);
        assert!(!resolve_with(&file, &|_| None).assistant_global_keys);
    }
}
