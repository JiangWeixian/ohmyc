//! Read installed Claude Code and Codex plugins and known marketplaces.
//! Claude Code enabled states come from the supplied settings file.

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
