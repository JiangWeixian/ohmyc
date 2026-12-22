pub mod claude;
pub mod codex;
pub mod opencode;
pub mod paths;
pub mod shared_agents;

use crate::components::Origin;
use crate::components::{agents::Agent, commands::Command, skills::Skill};
use crate::error::ApiError;

pub struct ProviderRegistry {
    cwd: std::path::PathBuf,
    project_root: std::path::PathBuf,
}

impl ProviderRegistry {
    pub fn new(cwd: impl Into<std::path::PathBuf>) -> Self {
        let cwd = cwd.into();
        let project_root = paths::find_project_root(&cwd);
        Self { cwd, project_root }
    }

    pub fn current_dir() -> Result<Self, ApiError> {
        let cwd = std::env::current_dir().map_err(|e| ApiError::Io(format!("current_dir: {e}")))?;
        Ok(Self::new(cwd))
    }

    pub fn cwd(&self) -> &std::path::Path {
        &self.cwd
    }

    pub fn project_root(&self) -> &std::path::Path {
        &self.project_root
    }

    pub fn list_agents(&self, origins: Option<&[Origin]>) -> Result<Vec<Agent>, ApiError> {
        // Providers are intentionally stateless: each API reads only the
        // requested resource type. A shared inventory cache would need
        // watcher-driven invalidation across project roots, origin filters,
        // and plugin enablement, which is not needed for the first version.
        let mut out = Vec::new();
        out.extend(
            claude::ClaudeProvider::new()?
                .with_project_root(self.project_root.clone())
                .agents()?,
        );
        out.extend(
            codex::CodexProvider::new()?
                .with_project_root(self.project_root.clone())
                .agents()?,
        );
        out.extend(
            opencode::OpenCodeProvider::new()?
                .with_project_root(self.project_root.clone())
                .agents()?,
        );
        let mut out = dedupe_by_real_path(out, |agent| agent.source_path.as_deref(), |agent| &mut agent.origins);
        out.retain(|agent| matches_origin_filter(origins, &agent.origins));
        out.sort_by(|a, b| a.id.cmp(&b.id).then_with(|| a.locator_id.cmp(&b.locator_id)));
        Ok(out)
    }

    pub fn list_skills(&self, origins: Option<&[Origin]>) -> Result<Vec<Skill>, ApiError> {
        // Keep this skills-only. Do not call a plugin or provider helper that
        // parses agents/commands as a side effect; cross-resource caching is
        // a later optimization once watcher invalidation is mature.
        let mut out = Vec::new();
        let codex = codex::CodexProvider::new()?.with_project_root(self.project_root.clone());
        out.extend(
            claude::ClaudeProvider::new()?
                .with_project_root(self.project_root.clone())
                .skills()?,
        );
        out.extend(
            shared_agents::SharedAgentsProvider::new()?
                .with_project_root(self.project_root.clone())
                .skills()?,
        );
        out.extend(codex.skills()?);
        out.extend(codex.skills_from_plugins()?);
        out.extend(
            opencode::OpenCodeProvider::new()?
                .with_project_root(self.project_root.clone())
                .skills()?,
        );
        let mut out = dedupe_by_real_path(out, |skill| skill.source_path.as_deref(), |skill| &mut skill.origins);
        // Only the global lock: project skills read `Project`, so a project lock's sources are never shown.
        let locks: Vec<_> = paths::shared_agents_home()
            .map(|home| crate::components::skills::InstallLock {
                file: home.join(".skill-lock.json"),
                skills_dir: home.join("skills"),
            })
            .into_iter()
            .collect();
        crate::components::skills::apply_install_sources(&mut out, &locks);
        out.retain(|skill| matches_origin_filter(origins, &skill.origins));
        out.sort_by(|a, b| a.id.cmp(&b.id).then_with(|| a.locator_id.cmp(&b.locator_id)));
        Ok(out)
    }

    pub fn list_commands(&self, origins: Option<&[Origin]>) -> Result<Vec<Command>, ApiError> {
        // Commands are parsed independently for the same reason as agents and
        // skills: this keeps refresh behavior simple and avoids stale cache
        // state after config or plugin changes.
        let mut out = Vec::new();
        out.extend(
            claude::ClaudeProvider::new()?
                .with_project_root(self.project_root.clone())
                .commands()?,
        );
        out.extend(
            codex::CodexProvider::new()?
                .with_project_root(self.project_root.clone())
                .commands()?,
        );
        out.extend(
            opencode::OpenCodeProvider::new()?
                .with_project_root(self.project_root.clone())
                .commands()?,
        );
        let mut out = dedupe_by_real_path(
            out,
            |command| command.source_path.as_deref(),
            |command| &mut command.origins,
        );
        out.retain(|command| matches_origin_filter(origins, &command.origins));
        out.sort_by(|a, b| a.id.cmp(&b.id).then_with(|| a.locator_id.cmp(&b.locator_id)));
        Ok(out)
    }

    pub fn list_plugins(&self, origins: Option<&[Origin]>) -> Result<Vec<crate::plugins::InstalledPlugin>, ApiError> {
        let dir = crate::claude_home::plugins_dir()?;
        let settings = crate::claude_home::settings_path()?;
        let mut plugins = crate::plugins::list_plugins(&dir, &settings)?;
        let codex_dir = crate::plugins::codex_plugins_cache_dir()?;
        plugins.extend(crate::plugins::list_codex_plugins(&codex_dir)?);
        plugins.retain(|plugin| matches_origin_filter(origins, &plugin.origins));
        plugins.sort_by(|a, b| a.name.cmp(&b.name).then_with(|| a.locator_id.cmp(&b.locator_id)));
        Ok(plugins)
    }

    pub fn get_plugin(
        &self,
        id: &str,
        locator_id: Option<&str>,
    ) -> Result<Option<crate::plugins::InstalledPlugin>, ApiError> {
        let plugins = self.list_plugins(None)?;
        Ok(match locator_id {
            Some(locator_id) => plugins.into_iter().find(|plugin| plugin.locator_id == locator_id),
            None => plugins.into_iter().find(|plugin| plugin.id == id),
        })
    }
}

/// Keeps one entry per real file when symlinks expose the same resource from
/// several roots. The copy at its real location wins (else the first found),
/// and it inherits every origin so origin filters still match it.
fn dedupe_by_real_path<T>(
    items: Vec<T>,
    source_path: impl Fn(&T) -> Option<&str>,
    origins: impl Fn(&mut T) -> &mut Vec<Origin>,
) -> Vec<T> {
    let mut out: Vec<T> = Vec::with_capacity(items.len());
    let mut index_by_real = std::collections::HashMap::new();
    for mut item in items {
        let Some(real) = source_path(&item).and_then(|path| std::path::Path::new(path).canonicalize().ok()) else {
            out.push(item);
            continue;
        };
        let Some(&index) = index_by_real.get(&real) else {
            index_by_real.insert(real, out.len());
            out.push(item);
            continue;
        };
        let at_real = |entry: &T| source_path(entry).is_some_and(|path| std::path::Path::new(path) == real);
        if at_real(&item) && !at_real(&out[index]) {
            std::mem::swap(&mut out[index], &mut item);
        }
        let dropped = origins(&mut item).clone();
        let kept = origins(&mut out[index]);
        for origin in dropped {
            if !kept.contains(&origin) {
                kept.push(origin);
            }
        }
    }
    out
}

pub fn matches_origin_filter(filter: Option<&[Origin]>, resource_origins: &[Origin]) -> bool {
    let Some(filter) = filter else {
        return true;
    };
    filter
        .iter()
        .any(|selected| resource_origins.iter().any(|origin| origin == selected))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    static ENV_LOCK: Mutex<()> = Mutex::new(());

    struct Linked {
        path: Option<String>,
        origins: Vec<Origin>,
    }

    fn dedupe(items: Vec<Linked>) -> Vec<Linked> {
        dedupe_by_real_path(items, |item| item.path.as_deref(), |item| &mut item.origins)
    }

    #[cfg(unix)]
    #[test]
    fn dedupe_keeps_the_real_copy_and_merges_origins_from_links() {
        let root = tempfile::tempdir().unwrap();
        let root = root.path().canonicalize().unwrap();
        std::fs::create_dir_all(root.join("codex/review")).unwrap();
        std::fs::write(root.join("codex/review/SKILL.md"), "body").unwrap();
        std::fs::create_dir(root.join("agents")).unwrap();
        std::os::unix::fs::symlink(root.join("codex/review"), root.join("agents/review")).unwrap();
        let path = |p: &str| Some(root.join(p).to_string_lossy().to_string());

        let out = dedupe(vec![
            Linked {
                path: path("agents/review/SKILL.md"),
                origins: vec![Origin::Codex, Origin::Opencode],
            },
            Linked {
                path: None,
                origins: vec![Origin::Claude],
            },
            Linked {
                path: path("codex/review/SKILL.md"),
                origins: vec![Origin::Codex],
            },
        ]);

        assert_eq!(out.len(), 2);
        assert_eq!(out[0].path, path("codex/review/SKILL.md"));
        assert_eq!(out[0].origins, vec![Origin::Codex, Origin::Opencode]);
        assert_eq!(out[1].origins, vec![Origin::Claude]);
    }

    #[test]
    fn origin_filter_matches_resources_with_any_selected_origin() {
        assert!(matches_origin_filter(None, &[crate::components::Origin::Codex]));
        assert!(matches_origin_filter(
            Some(&[crate::components::Origin::Opencode]),
            &[crate::components::Origin::Codex, crate::components::Origin::Opencode,],
        ));
        assert!(!matches_origin_filter(
            Some(&[crate::components::Origin::Claude]),
            &[crate::components::Origin::Codex, crate::components::Origin::Opencode,],
        ));
    }

    #[test]
    fn registry_lists_shared_and_codex_skills_for_codex_origin() {
        let _lock = ENV_LOCK.lock().unwrap();
        let codex_home = tempfile::tempdir().unwrap();
        let shared_home = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(codex_home.path().join("skills/native")).unwrap();
        std::fs::create_dir_all(shared_home.path().join("skills/shared")).unwrap();
        std::fs::write(
            codex_home.path().join("skills/native/SKILL.md"),
            "---\nname: native\ndescription: Native\n---\nBody",
        )
        .unwrap();
        std::fs::write(
            shared_home.path().join("skills/shared/SKILL.md"),
            "---\nname: shared\ndescription: Shared\n---\nBody",
        )
        .unwrap();

        let prev_codex = std::env::var("OHMYC_CODEX_HOME").ok();
        let prev_agents = std::env::var("OHMYC_AGENTS_HOME").ok();
        std::env::set_var("OHMYC_CODEX_HOME", codex_home.path());
        std::env::set_var("OHMYC_AGENTS_HOME", shared_home.path());

        let cwd = tempfile::tempdir().unwrap();
        let registry = ProviderRegistry::new(cwd.path());
        let skills = registry.list_skills(Some(&[crate::components::Origin::Codex])).unwrap();

        match prev_codex {
            Some(v) => std::env::set_var("OHMYC_CODEX_HOME", v),
            None => std::env::remove_var("OHMYC_CODEX_HOME"),
        }
        match prev_agents {
            Some(v) => std::env::set_var("OHMYC_AGENTS_HOME", v),
            None => std::env::remove_var("OHMYC_AGENTS_HOME"),
        }

        let ids: Vec<_> = skills.iter().map(|skill| skill.id.as_str()).collect();
        assert!(ids.contains(&"native"));
        assert!(ids.contains(&"shared"));
    }
}
