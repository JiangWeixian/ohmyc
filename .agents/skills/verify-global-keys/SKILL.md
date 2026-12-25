---
name: verify-global-keys
description: Verify Global key display consent when changing assistant settings patches, defaults, environment overrides or display modes.
---

# Verify Global key display consent

Turning the panel or keyboard display off must clear Global until a fresh opt-in. Stale consent can make keys visible on a shared screen after reopening the panel.

From the repository root, check the pinned Rust version with `rustup show active-toolchain` and run `bash .agents/skills/verify-global-keys/check.sh`. All four tests must run. The same tests run with cargo test in Rust CI. They use no personal settings or system permissions.

## Coverage

The integration was verified on the changes based on d9bb81f941a6280d1970a612a1513c31e0990623. Compare the paths below with the revision introducing this skill when updating the check.

- crates/ohmyc-core/src/settings/verify_global_keys.rs exercises merge and resolve_with from crates/ohmyc-core/src/settings.rs. Both stored and resolved consent are checked.
- current_ui_actions follows the enabled controls in packages/ui/src/components/settings/assistant-panel-switch.tsx. It covers 17 states and 59 transitions.
- all_assistant_patches explores 45 partial patches per reachable state, including combinations the current UI cannot produce. With 22 states and 990 transitions, none violated the rule.
- Both searches start from defaults with no environment override. Separate tests exercise old preferences and explicit opt-in with the panel forced on or off.

The search treats each merge as one step after permission checks. It excludes IPC scheduling, file races, OS permission changes and actual key delivery. Check settings_set in packages/desktop/src-tauri/src/api/settings.rs and wants_global_keys in packages/desktop/src-tauri/src/assistant/panel/macos.rs before drawing conclusions about monitoring.

In a scratch copy of merge, restore the old post-merge condition that tests only pa.enabled == Some(false) or display Off. The unrestricted search must fail on a Keycaps and Global patch with no enabled field. Restore the guard and confirm zero mismatches. Review the shortest trace, action domain and state identity when semantics change. Use /maintain-formal-verification-skill for later resynchronization.
