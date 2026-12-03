//! Read installed plugins and known marketplaces from
//! `<claude_home>/plugins/`. Read-only; mirrors the TS
//! `PluginService` in `packages/cli/src/server/services/plugin-service.ts`.
//!
//! Slice-6 scope cut: enabled-state merge uses a single settings path
//! (`<claude_home>/settings.json`). Multi-path merge (user + project +
//! project-local) can be added when project-scoped settings context lands.

mod claude;
mod codex;
mod marketplace;
mod resources;
mod scan;
mod types;

#[cfg(test)]
mod test_support;

pub use claude::{get_plugin, list_plugins, read_enabled_plugins_from};
pub use codex::{codex_plugins_cache_dir, list_codex_plugins};
pub use marketplace::{get_marketplace, list_marketplaces};
pub use resources::{
    parse_claude_plugin_agents, parse_claude_plugin_commands, parse_claude_plugin_resources,
    parse_claude_plugin_skills, parse_codex_plugin_resources, parse_codex_plugin_skills,
};
pub use scan::{load_manifest, scan_components};
pub use types::{
    InstalledPlugin, Marketplace, MarketplaceSource, PluginComponentSummary, PluginInstall, PluginManifest,
    PluginResources,
};
