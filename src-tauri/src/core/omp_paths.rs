//! OMP path resolution: profile-aware agent directory + well-known file locations.
//!
//! Mirrors OMP's own resolution rules (see `omp config path`):
//! - `PI_CODING_AGENT_DIR` relocates the whole agent base (highest precedence).
//! - `OMP_PROFILE` / `PI_PROFILE` select a named profile.
//! - Default profile -> `~/.omp/agent`; named profile -> `~/.omp/profiles/<name>/agent`.

use super::{err, Result};
use std::path::{Path, PathBuf};

pub fn omp_base_dir() -> Result<PathBuf> {
    let home = dirs::home_dir().ok_or_else(|| err("Could not resolve home directory"))?;
    Ok(home.join(".omp"))
}

/// Active profile name from env, falling back to "default".
pub fn active_profile() -> String {
    std::env::var("OMP_PROFILE")
        .or_else(|_| std::env::var("PI_PROFILE"))
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "default".into())
}

/// Resolve the agent directory for a profile. `None` -> active profile from env.
pub fn omp_agent_dir(profile: Option<&str>) -> Result<PathBuf> {
    if let Ok(v) = std::env::var("PI_CODING_AGENT_DIR") {
        let p = PathBuf::from(v);
        if !p.as_os_str().is_empty() {
            return Ok(p);
        }
    }
    let profile = match profile {
        Some(p) if !p.trim().is_empty() => p.trim().to_string(),
        _ => active_profile(),
    };
    if profile == "default" {
        Ok(omp_base_dir()?.join("agent"))
    } else {
        Ok(omp_base_dir()?.join("profiles").join(&profile).join("agent"))
    }
}

pub fn omp_config_yml(profile: Option<&str>) -> Result<PathBuf> {
    Ok(omp_agent_dir(profile)?.join("config.yml"))
}

pub fn omp_models_yml(profile: Option<&str>) -> Result<PathBuf> {
    Ok(omp_agent_dir(profile)?.join("models.yml"))
}

pub fn omp_mcp_json(profile: Option<&str>) -> Result<PathBuf> {
    Ok(omp_agent_dir(profile)?.join("mcp.json"))
}

pub fn omp_keybindings_yml(profile: Option<&str>) -> Result<PathBuf> {
    Ok(omp_agent_dir(profile)?.join("keybindings.yml"))
}

pub fn omp_themes_dir(profile: Option<&str>) -> Result<PathBuf> {
    Ok(omp_agent_dir(profile)?.join("themes"))
}

/// Sticky rules (re-attached near the current turn, not plain context).
pub fn omp_rules_md(profile: Option<&str>) -> Result<PathBuf> {
    Ok(omp_agent_dir(profile)?.join("RULES.md"))
}

pub fn omp_agents_md(profile: Option<&str>) -> Result<PathBuf> {
    Ok(omp_agent_dir(profile)?.join("AGENTS.md"))
}

/// Replaces the default system prompt block (block 0).
pub fn omp_system_md(profile: Option<&str>) -> Result<PathBuf> {
    Ok(omp_agent_dir(profile)?.join("SYSTEM.md"))
}

/// Appends a block to the default system prompt.
pub fn omp_append_system_md(profile: Option<&str>) -> Result<PathBuf> {
    Ok(omp_agent_dir(profile)?.join("APPEND_SYSTEM.md"))
}

pub fn omp_title_system_md(profile: Option<&str>) -> Result<PathBuf> {
    Ok(omp_agent_dir(profile)?.join("TITLE_SYSTEM.md"))
}

pub fn omp_agents_dir(profile: Option<&str>) -> Result<PathBuf> {
    Ok(omp_agent_dir(profile)?.join("agents"))
}

pub fn omp_skills_dir(profile: Option<&str>) -> Result<PathBuf> {
    Ok(omp_agent_dir(profile)?.join("skills"))
}

pub fn omp_secrets_yml(profile: Option<&str>) -> Result<PathBuf> {
    Ok(omp_agent_dir(profile)?.join("secrets.yml"))
}

/// List known profiles: "default" first, then every `~/.omp/profiles/<name>` with an agent dir.
pub fn omp_profiles() -> Result<Vec<String>> {
    let mut out = vec!["default".to_string()];
    let base = omp_base_dir()?.join("profiles");
    if base.is_dir() {
        let mut names: Vec<String> = std::fs::read_dir(&base)?
            .filter_map(|e| e.ok())
            .map(|e| e.path())
            .filter(|p| p.is_dir() && p.join("agent").is_dir())
            .filter_map(|p| p.file_name().and_then(|s| s.to_str()).map(|s| s.to_string()))
            .collect();
        names.sort();
        out.extend(names);
    }
    Ok(out)
}

/// Project `.omp` directory — only when it exists and is non-empty (OMP's admission rule).
pub fn project_omp_dir(cwd: &Path) -> Option<PathBuf> {
    let d = cwd.join(".omp");
    if !d.is_dir() {
        return None;
    }
    let non_empty = std::fs::read_dir(&d)
        .map(|mut it| it.next().is_some())
        .unwrap_or(false);
    non_empty.then_some(d)
}

pub fn path_exists(p: &Path) -> bool {
    p.exists()
}