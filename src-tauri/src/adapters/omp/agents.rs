//! OMP task agents: bundled agent registry plus custom agent markdown files
//! in `<agent_dir>/agents` (user scope) or `<proj>/.omp/agents` (project
//! scope, only when `.omp` passes admission — exists and is non-empty).
//!
//! Agent files carry a short `key: value` frontmatter block between `---`
//! fences (`name`, `description`, `model`) with a markdown body below it.
//!
//! Every read/write/delete is guarded: only `*.md` files directly inside one
//! of the two agents directories may be touched; anything else (nested paths,
//! `..`, absolute paths outside the area) is rejected as `forbidden`.
//!
//! Tauri-facing entry points (wired by the integration step in `lib.rs`):
//! - `omp_agents_state(profile: Option<String>, cwd: Option<String>) -> Result<AgentState>`
//! - `omp_agent_read(profile: Option<String>, path: String) -> Result<AgentFile>`
//! - `omp_agent_write(profile: Option<String>, path: String, content: String) -> Result<AgentFile>`
//! - `omp_agent_delete(profile: Option<String>, path: String) -> Result<()>`
//! - `omp_agent_create(profile: Option<String>, scope: String, name: String, description: String, model: String, cwd: Option<String>) -> Result<AgentFile>`

use crate::core::{err, omp_paths, toml_io, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Component, Path, PathBuf};

/// A bundled (built-in) OMP agent: name + short description.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NamedId {
    pub name: String,
    pub description: String,
}

/// A custom agent markdown file discovered in the user or project agents dir.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentFile {
    pub path: String,
    pub name: String,
    /// "user" | "project"
    pub scope: String,
    pub exists: bool,
    pub size_bytes: u64,
    /// Parsed `key: value` frontmatter block, when present.
    pub frontmatter: Option<BTreeMap<String, String>>,
    /// Markdown body below the frontmatter block.
    pub body: Option<String>,
}

/// Full agents state returned to the UI.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentState {
    pub bundled: Vec<NamedId>,
    pub user_files: Vec<AgentFile>,
    pub project_files: Vec<AgentFile>,
}

/// Built-in agent roles shipped with OMP (read-only in the UI).
pub const BUNDLED_AGENTS: &[(&str, &str)] = &[
    ("scout", "read-only explorer"),
    ("designer", "UI/UX"),
    ("reviewer", "code review"),
    ("librarian", "library research"),
    ("task", "general-purpose worker"),
    ("sonic", "mechanical updates"),
];

/// Project agents directory for a cwd — only when `.omp` passes admission.
fn project_agents_dir(cwd: Option<&str>) -> Option<PathBuf> {
    let cwd = cwd?;
    let cwd = cwd.trim();
    if cwd.is_empty() {
        return None;
    }
    omp_paths::project_omp_dir(Path::new(cwd)).map(|d| d.join("agents"))
}

/// Guard: `path` must be a markdown file directly inside the user agents dir
/// or inside a valid `<proj>/.omp/agents`. Returns the target + scope.
fn guard_path(profile: Option<&str>, path: &Path) -> Result<(PathBuf, String)> {
    if !path.is_absolute() {
        return Err(err("agent path must be absolute"));
    }
    if path
        .components()
        .any(|c| matches!(c, Component::ParentDir | Component::CurDir))
    {
        return Err(err("forbidden: agent path must not contain .. or ."));
    }

    // User scope: <agents_dir>/<file>.md
    let agents = omp_paths::omp_agents_dir(profile)?;
    if let Ok(rel) = path.strip_prefix(&agents) {
        if rel.components().count() == 1 {
            if let Some(name) = rel.as_os_str().to_str() {
                if name.ends_with(".md") {
                    return Ok((path.to_path_buf(), "user".to_string()));
                }
            }
        }
        return Err(err("forbidden: not an OMP agent file"));
    }

    // Project scope: <proj>/.omp/agents/<file>.md with a valid (non-empty) `.omp`.
    for anc in path.ancestors() {
        if anc.file_name().and_then(|s| s.to_str()) != Some("agents") {
            continue;
        }
        let omp_dir = match anc.parent() {
            Some(p) if p.file_name().and_then(|s| s.to_str()) == Some(".omp") => p,
            _ => continue,
        };
        let proj = match omp_dir.parent() {
            Some(p) => p,
            None => continue,
        };
        if omp_paths::project_omp_dir(proj).is_none() {
            continue;
        }
        if path.parent() != Some(anc) {
            continue;
        }
        if let Some(name) = path.file_name().and_then(|s| s.to_str()) {
            if name.ends_with(".md") {
                return Ok((path.to_path_buf(), "project".to_string()));
            }
        }
    }

    Err(err("forbidden: not an OMP agent file"))
}

/// Parse a leading `key: value` frontmatter block between `---` fences.
/// Returns `(frontmatter, body)`. An absent or unclosed fence → plain body.
fn parse_frontmatter(content: &str) -> (Option<BTreeMap<String, String>>, String) {
    let mut lines = content.lines();
    if lines.next() != Some("---") {
        return (None, content.to_string());
    }
    let mut fm: BTreeMap<String, String> = BTreeMap::new();
    let mut body: Vec<&str> = Vec::new();
    let mut in_fm = true;
    let mut body_started = false;
    for line in lines {
        if in_fm && line.trim() == "---" {
            in_fm = false;
            continue;
        }
        if in_fm {
            if let Some((k, v)) = line.split_once(':') {
                let key = k.trim();
                if !key.is_empty() {
                    fm.insert(key.to_string(), v.trim().to_string());
                }
            }
        } else {
            if !body_started && line.trim().is_empty() {
                continue;
            }
            body_started = true;
            body.push(line);
        }
    }
    if in_fm {
        return (None, content.to_string());
    }
    (Some(fm), body.join("\n"))
}

/// Build an `AgentFile` for an existing agent file.
fn file_entry(path: PathBuf, scope: &str) -> AgentFile {
    let content = std::fs::read_to_string(&path).unwrap_or_default();
    let (fm, body) = parse_frontmatter(&content);
    let name = fm
        .as_ref()
        .and_then(|m| m.get("name"))
        .filter(|s| !s.trim().is_empty())
        .cloned()
        .unwrap_or_else(|| {
            path.file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("agent")
                .to_string()
        });
    AgentFile {
        path: path.display().to_string(),
        name,
        scope: scope.to_string(),
        exists: path.exists(),
        size_bytes: std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0),
        frontmatter: fm,
        body: Some(body),
    }
}

/// List every `*.md` file directly in `dir`.
fn scan_dir(dir: &Path, scope: &str) -> Vec<AgentFile> {
    std::fs::read_dir(dir)
        .map(|it| {
            it.filter_map(|e| e.ok())
                .map(|e| e.path())
                .filter(|p| p.is_file() && p.extension().and_then(|x| x.to_str()) == Some("md"))
                .map(|p| file_entry(p, scope))
                .collect()
        })
        .unwrap_or_default()
}

/// `omp_agents_state` — bundled agents plus user/project custom agent files.
pub fn omp_agents_state(profile: Option<String>, cwd: Option<String>) -> Result<AgentState> {
    let bundled = BUNDLED_AGENTS
        .iter()
        .map(|(name, description)| NamedId {
            name: name.to_string(),
            description: description.to_string(),
        })
        .collect();

    let mut user_files = scan_dir(&omp_paths::omp_agents_dir(profile.as_deref())?, "user");
    let mut project_files = Vec::new();
    if let Some(proj) = project_agents_dir(cwd.as_deref()) {
        project_files = scan_dir(&proj, "project");
    }
    user_files.sort_by(|a, b| a.name.cmp(&b.name));
    project_files.sort_by(|a, b| a.name.cmp(&b.name));

    Ok(AgentState {
        bundled,
        user_files,
        project_files,
    })
}

/// `omp_agent_read` — full agent file (frontmatter + body).
pub fn omp_agent_read(profile: Option<String>, path: String) -> Result<AgentFile> {
    let (target, scope) = guard_path(profile.as_deref(), Path::new(&path))?;
    if !target.is_file() {
        return Err(err(format!("agent file not found: {}", target.display())));
    }
    Ok(file_entry(target, &scope))
}

/// `omp_agent_write` — replace the whole agent file (atomic + `.bak` backup).
pub fn omp_agent_write(
    profile: Option<String>,
    path: String,
    content: String,
) -> Result<AgentFile> {
    let (target, scope) = guard_path(profile.as_deref(), Path::new(&path))?;
    toml_io::write_text(&target, &content)?;
    Ok(file_entry(target, &scope))
}

/// `omp_agent_delete` — remove an agent file.
pub fn omp_agent_delete(profile: Option<String>, path: String) -> Result<()> {
    let (target, _scope) = guard_path(profile.as_deref(), Path::new(&path))?;
    if !target.is_file() {
        return Err(err(format!("agent file not found: {}", target.display())));
    }
    std::fs::remove_file(&target)?;
    Ok(())
}

/// `omp_agent_create` — create `agents/<name>.md` with a fresh frontmatter
/// block and empty body. `scope` is "user" (default) or "project" (needs a
/// valid project `cwd`).
pub fn omp_agent_create(
    profile: Option<String>,
    scope: String,
    name: String,
    description: String,
    model: String,
    cwd: Option<String>,
) -> Result<AgentFile> {
    let name = name.trim().to_string();
    validate_agent_name(&name)?;

    let dir = match scope.as_str() {
        "user" => omp_paths::omp_agents_dir(profile.as_deref())?,
        "project" => project_agents_dir(cwd.as_deref())
            .ok_or_else(|| err("no .omp project found in the given working directory"))?,
        _ => return Err(err("scope must be \"user\" or \"project\"")),
    };

    let target = dir.join(format!("{name}.md"));
    if target.exists() {
        return Err(err(format!("agent already exists: {name}")));
    }

    let description = description.trim().replace('\n', " ");
    let model = model.trim().replace('\n', " ");
    let content = format!(
        "---\nname: {name}\ndescription: {description}\nmodel: {model}\n---\n"
    );
    toml_io::write_text(&target, &content)?;
    Ok(file_entry(target, &scope))
}

/// Reject names that could escape the agents dir or break the file layout.
fn validate_agent_name(name: &str) -> Result<()> {
    if name.is_empty() {
        return Err(err("agent name must not be empty"));
    }
    if name.contains('/') || name.contains('\\') || name.contains("..") {
        return Err(err("agent name must not contain /, \\, or .."));
    }
    Ok(())
}