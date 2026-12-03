use std::path::Path;

use super::types::PluginResources;
use crate::components::{ComponentSource, Origin, Scope, SourceKind, SourceProvider};
use crate::error::ApiError;

pub fn parse_claude_plugin_resources(install_path: &Path, plugin_id: &str) -> Result<PluginResources, ApiError> {
    // Used by focused tests and future full-inventory callers. Production
    // list APIs should prefer resource-specific plugin parsers so a skills
    // request does not parse plugin agents and commands unnecessarily.
    Ok(PluginResources {
        agents: parse_claude_plugin_agents(install_path, plugin_id)?,
        skills: parse_claude_plugin_skills(install_path, plugin_id)?,
        commands: parse_claude_plugin_commands(install_path, plugin_id)?,
    })
}

pub fn parse_claude_plugin_agents(
    install_path: &Path,
    plugin_id: &str,
) -> Result<Vec<crate::components::agents::Agent>, ApiError> {
    crate::components::agents::list_with_meta(
        &install_path.join("agents"),
        Origin::Claude,
        SourceProvider::Claude,
        ComponentSource::Plugin,
        Scope::Global,
        SourceKind::Plugin,
        Some(plugin_id.to_string()),
    )
}

pub fn parse_claude_plugin_skills(
    install_path: &Path,
    plugin_id: &str,
) -> Result<Vec<crate::components::skills::Skill>, ApiError> {
    crate::components::skills::list_with_origins_and_meta(
        &install_path.join("skills"),
        vec![Origin::Claude, Origin::Opencode],
        SourceProvider::Claude,
        ComponentSource::Plugin,
        Scope::Global,
        SourceKind::Plugin,
        Some(plugin_id.to_string()),
    )
}

pub fn parse_claude_plugin_commands(
    install_path: &Path,
    plugin_id: &str,
) -> Result<Vec<crate::components::commands::Command>, ApiError> {
    crate::components::commands::list_with_meta(
        &install_path.join("commands"),
        Origin::Claude,
        SourceProvider::Claude,
        ComponentSource::Plugin,
        Scope::Global,
        SourceKind::Plugin,
        Some(plugin_id.to_string()),
    )
}

pub fn parse_codex_plugin_resources(install_path: &Path, plugin_id: &str) -> Result<PluginResources, ApiError> {
    // Codex plugins currently expose skills only. Keep this parser explicit
    // so future agent/command support does not silently change skills-list
    // performance or behavior.
    Ok(PluginResources {
        agents: Vec::new(),
        skills: parse_codex_plugin_skills(install_path, plugin_id)?,
        commands: Vec::new(),
    })
}

pub fn parse_codex_plugin_skills(
    install_path: &Path,
    plugin_id: &str,
) -> Result<Vec<crate::components::skills::Skill>, ApiError> {
    crate::components::skills::list_with_origins_and_meta(
        &install_path.join("skills"),
        vec![Origin::Codex],
        SourceProvider::Codex,
        ComponentSource::Plugin,
        Scope::Global,
        SourceKind::Plugin,
        Some(plugin_id.to_string()),
    )
}
