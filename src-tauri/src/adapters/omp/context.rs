//! OMP context files: AGENTS.md / RULES.md / SYSTEM.md / APPEND_SYSTEM.md /
//! TITLE_SYSTEM.md in the user agent dir, plus the same files in a project
//! `.omp` directory (only when the project passes OMP admission — `.omp`
//! exists and is non-empty).
//!
//! Every read/write is guarded: only the five well-known context files inside
//! the agent directory or a valid project `.omp` may be touched; anything
//! else is rejected as `forbidden`.

use crate::core::{err, omp_paths, toml_io, Result};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// The five context files managed by this module (same names in both scopes).
pub const CONTEXT_KINDS: [&str; 5] = [
    "AGENTS.md",
    "RULES.md",
    "SYSTEM.md",
    "APPEND_SYSTEM.md",
    "TITLE_SYSTEM.md",
];

const DEFAULT_TEMPLATES: &[(&str, &str)] = &[
    ("AGENTS.md", "# Project context\n\n"),
    ("RULES.md", "# Rules\n\n"),
    ("SYSTEM.md", "# System prompt\n\n"),
    ("APPEND_SYSTEM.md", "# Append\n\n"),
    ("TITLE_SYSTEM.md", "# Title\n\n"),
];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContextFile {
    pub path: String,
    pub name: String,
    /// "user" | "project"
    pub scope: String,
    pub exists: bool,
    pub size_bytes: u64,
}

fn file_entry(path: PathBuf, name: &str, scope: &str) -> ContextFile {
    let exists = path.exists();
    let size_bytes = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
    ContextFile {
        path: path.display().to_string(),
        name: name.to_string(),
        scope: scope.to_string(),
        exists,
        size_bytes,
    }
}

/// Guard: `path` must be one of the five context files directly inside the
/// agent directory, or directly inside a valid project `.omp`. Returns the
/// canonicalized target plus its scope ("user" | "project").
fn guard_path(profile: Option<&str>, path: &Path) -> Result<(PathBuf, String)> {
    if !path.is_absolute() {
        return Err(err("context path must be absolute"));
    }

    // User scope: <agent_dir>/<kind>
    let agent = omp_paths::omp_agent_dir(profile)?;
    if let Ok(rel) = path.strip_prefix(&agent) {
        if rel.components().count() == 1 {
            if let Some(name) = rel.as_os_str().to_str() {
                if CONTEXT_KINDS.contains(&name) {
                    return Ok((path.to_path_buf(), "user".to_string()));
                }
            }
        }
        return Err(err("forbidden: not an OMP context file"));
    }

    // Project scope: <proj>/.omp/<kind> with a valid (non-empty) `.omp`.
    if let Some(parent) = path.parent() {
        if parent.file_name().and_then(|s| s.to_str()) == Some(".omp") {
            if let Some(proj) = parent.parent() {
                if omp_paths::project_omp_dir(proj).is_some() {
                    if let Some(name) = path.file_name().and_then(|s| s.to_str()) {
                        if CONTEXT_KINDS.contains(&name) {
                            return Ok((path.to_path_buf(), "project".to_string()));
                        }
                    }
                }
            }
        }
    }

    Err(err("forbidden: not an OMP context file"))
}

fn resolve_scope_dir(profile: Option<&str>, cwd: Option<&Path>, scope: &str) -> Result<PathBuf> {
    match scope {
        "user" => omp_paths::omp_agent_dir(profile),
        "project" => {
            let cwd = cwd.ok_or_else(|| err("project scope needs a working directory"))?;
            omp_paths::project_omp_dir(cwd)
                .ok_or_else(|| err("no .omp project found in the given working directory"))
        }
        _ => Err(err("scope must be \"user\" or \"project\"")),
    }
}

/// `omp_context_state` — the five context files per scope (user always,
/// project only when `cwd` resolves to a valid project `.omp`).
pub fn omp_context_state(profile: Option<String>, cwd: Option<String>) -> Result<Vec<ContextFile>> {
    let agent = omp_paths::omp_agent_dir(profile.as_deref())?;
    let mut out: Vec<ContextFile> = Vec::new();
    for kind in CONTEXT_KINDS {
        out.push(file_entry(agent.join(kind), kind, "user"));
    }
    if let Some(proj) = cwd.as_deref().map(Path::new).and_then(omp_paths::project_omp_dir) {
        for kind in CONTEXT_KINDS {
            out.push(file_entry(proj.join(kind), kind, "project"));
        }
    }
    Ok(out)
}

/// `omp_context_read` — raw text of a context file. Missing file → empty string.
pub fn omp_context_read(profile: Option<String>, path: String) -> Result<String> {
    let (target, _scope) = guard_path(profile.as_deref(), Path::new(&path))?;
    if !target.exists() {
        return Ok(String::new());
    }
    Ok(std::fs::read_to_string(&target)?)
}

/// `omp_context_write` — replace a context file (atomic + `.bak` backup).
pub fn omp_context_write(
    profile: Option<String>,
    path: String,
    content: String,
) -> Result<ContextFile> {
    let (target, scope) = guard_path(profile.as_deref(), Path::new(&path))?;
    toml_io::write_text(&target, &content)?;
    let name = target
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_string();
    Ok(file_entry(target, &name, &scope))
}

/// `omp_context_create` — create a context file from a template in the given
/// scope. Missing file content is defaulted when `template` is empty.
pub fn omp_context_create(
    profile: Option<String>,
    cwd: Option<String>,
    scope: String,
    name: String,
    template: String,
) -> Result<ContextFile> {
    let dir = resolve_scope_dir(profile.as_deref(), cwd.as_deref().map(Path::new), &scope)?;
    if !CONTEXT_KINDS.contains(&name.as_str()) {
        return Err(err(format!(
            "unknown context file \"{name}\" (expected one of: {})",
            CONTEXT_KINDS.join(", ")
        )));
    }
    let content = if template.is_empty() {
        DEFAULT_TEMPLATES
            .iter()
            .find(|(k, _)| *k == name.as_str())
            .map(|(_, t)| t.to_string())
            .unwrap_or_default()
    } else {
        template
    };
    let target = dir.join(&name);
    toml_io::write_text(&target, &content)?;
    Ok(file_entry(target, &name, &scope))
}
