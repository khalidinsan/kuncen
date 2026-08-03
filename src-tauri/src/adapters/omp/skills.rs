//! OMP skills: discovery + editor for `skills/<skill>/SKILL.md` files in
//! `<agent_dir>/skills` (user scope) or `<proj>/.omp/skills` (project scope,
//! only when `.omp` passes admission), plus `skills.ignoredSkills` toggles
//! bridged through `omp config get/set`.
//!
//! Every read/write/delete is guarded: only `SKILL.md` files directly inside
//! a skill directory (one level under the skills dir) may be touched; nested
//! paths, `..`, and absolute paths outside the area are rejected.
//!
//! Tauri-facing entry points (wired by the integration step in `lib.rs`):
//! - `omp_skills_state(profile: Option<String>, cwd: Option<String>) -> Result<SkillsState>`
//! - `omp_skill_read(profile: Option<String>, path: String) -> Result<String>`
//! - `omp_skill_write(profile: Option<String>, path: String, content: String) -> Result<()>`
//! - `omp_skill_create(profile: Option<String>, scope: String, name: String, description: String, cwd: Option<String>) -> Result<SkillInfo>`
//! - `omp_skill_ignore(profile: Option<String>, name: String, ignored: bool) -> Result<Vec<String>>`
//! - `omp_skill_delete(profile: Option<String>, path: String) -> Result<()>`

use crate::core::{err, omp_paths, toml_io, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Component, Path, PathBuf};

use super::command::{run_omp_json, run_omp_ok};

/// A discovered skill (the `SKILL.md` inside `skills/<name>/`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SkillInfo {
    pub name: String,
    pub description: String,
    /// Absolute path of the skill directory.
    pub dir: String,
    /// "user" | "project"
    pub scope: String,
    /// Absolute path of `SKILL.md`.
    pub path: String,
}

/// Skills state: discovered skills plus the effective `skills.ignoredSkills`
/// list (used by the UI header summary and per-skill ignore toggles).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SkillsState {
    pub skills: Vec<SkillInfo>,
    pub ignored: Vec<String>,
}

/// Project skills directory for a cwd — only when `.omp` passes admission.
fn project_skills_dir(cwd: Option<&str>) -> Option<PathBuf> {
    let cwd = cwd?;
    let cwd = cwd.trim();
    if cwd.is_empty() {
        return None;
    }
    omp_paths::project_omp_dir(Path::new(cwd)).map(|d| d.join("skills"))
}

/// Guard: `path` must be `SKILL.md` directly inside a skill directory under
/// the user skills dir or a valid `<proj>/.omp/skills`. Returns target + scope.
fn guard_path(profile: Option<&str>, path: &Path) -> Result<(PathBuf, String)> {
    if !path.is_absolute() {
        return Err(err("skill path must be absolute"));
    }
    if path
        .components()
        .any(|c| matches!(c, Component::ParentDir | Component::CurDir))
    {
        return Err(err("forbidden: skill path must not contain .. or ."));
    }
    if path.file_name().and_then(|s| s.to_str()) != Some("SKILL.md") {
        return Err(err("forbidden: skill file must be named SKILL.md"));
    }

    // User scope: <skills_dir>/<skill>/SKILL.md
    let skills = omp_paths::omp_skills_dir(profile)?;
    if let Ok(rel) = path.strip_prefix(&skills) {
        if rel.components().count() == 2 {
            return Ok((path.to_path_buf(), "user".to_string()));
        }
        return Err(err("forbidden: not an OMP skill file"));
    }

    // Project scope: <proj>/.omp/skills/<skill>/SKILL.md with valid `.omp`.
    let parent = match path.parent() {
        Some(p) => p,
        None => return Err(err("forbidden: not an OMP skill file")),
    };
    let skills_dir = match parent.parent() {
        Some(p) if p.file_name().and_then(|s| s.to_str()) == Some("skills") => p,
        _ => return Err(err("forbidden: not an OMP skill file")),
    };
    let omp_dir = match skills_dir.parent() {
        Some(p) if p.file_name().and_then(|s| s.to_str()) == Some(".omp") => p,
        _ => return Err(err("forbidden: not an OMP skill file")),
    };
    let proj = match omp_dir.parent() {
        Some(p) => p,
        None => return Err(err("forbidden: not an OMP skill file")),
    };
    if omp_paths::project_omp_dir(proj).is_none() {
        return Err(err("forbidden: not an OMP skill file"));
    }
    Ok((path.to_path_buf(), "project".to_string()))
}

/// Read the effective `skills.ignoredSkills` list via `omp config get`.
fn ignored_skills(profile: Option<&str>) -> Vec<String> {
    match run_omp_json::<serde_json::Value>(
        profile,
        &["config", "get", "skills.ignoredSkills", "--json"],
    ) {
        Ok(v) => v
            .get("value")
            .and_then(|x| x.as_array())
            .map(|a| {
                a.iter()
                    .filter_map(|i| i.as_str().map(String::from))
                    .collect()
            })
            .unwrap_or_default(),
        Err(_) => Vec::new(),
    }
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

/// Build a `SkillInfo` from a skill directory that contains `SKILL.md`.
fn skill_entry(skill_dir: PathBuf, scope: &str) -> Option<SkillInfo> {
    let skill_md = skill_dir.join("SKILL.md");
    if !skill_md.is_file() {
        return None;
    }
    let content = std::fs::read_to_string(&skill_md).unwrap_or_default();
    let (fm, _body) = parse_frontmatter(&content);
    let name = fm
        .as_ref()
        .and_then(|m| m.get("name"))
        .filter(|s| !s.trim().is_empty())
        .cloned()
        .unwrap_or_else(|| {
            skill_dir
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("skill")
                .to_string()
        });
    let description = fm
        .as_ref()
        .and_then(|m| m.get("description"))
        .cloned()
        .unwrap_or_default();
    Some(SkillInfo {
        name,
        description,
        dir: skill_dir.display().to_string(),
        scope: scope.to_string(),
        path: skill_md.display().to_string(),
    })
}

/// Scan `dir` for `*/SKILL.md` (non-recursive).
fn scan_dir(dir: &Path, scope: &str) -> Vec<SkillInfo> {
    std::fs::read_dir(dir)
        .map(|it| {
            it.filter_map(|e| e.ok())
                .filter(|e| e.path().is_dir())
                .filter_map(|e| skill_entry(e.path(), scope))
                .collect()
        })
        .unwrap_or_default()
}

/// `omp_skills_state` — discovered skills + ignored list for the UI.
pub fn omp_skills_state(profile: Option<String>, cwd: Option<String>) -> Result<SkillsState> {
    let mut skills = scan_dir(&omp_paths::omp_skills_dir(profile.as_deref())?, "user");
    if let Some(proj) = project_skills_dir(cwd.as_deref()) {
        skills.extend(scan_dir(&proj, "project"));
    }
    skills.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(SkillsState {
        skills,
        ignored: ignored_skills(profile.as_deref()),
    })
}

/// `omp_skill_read` — raw content of a skill file (`SKILL.md`).
pub fn omp_skill_read(profile: Option<String>, path: String) -> Result<String> {
    let (target, _scope) = guard_path(profile.as_deref(), Path::new(&path))?;
    if !target.is_file() {
        return Err(err(format!("skill file not found: {}", target.display())));
    }
    Ok(std::fs::read_to_string(&target)?)
}

/// `omp_skill_write` — replace `SKILL.md` (atomic + `.bak` backup).
pub fn omp_skill_write(profile: Option<String>, path: String, content: String) -> Result<()> {
    let (target, _scope) = guard_path(profile.as_deref(), Path::new(&path))?;
    toml_io::write_text(&target, &content)?;
    Ok(())
}

/// `omp_skill_create` — create `skills/<slug>/SKILL.md` with a fresh
/// frontmatter block and a body template. `scope` is "user" (default) or
/// "project" (needs a valid project `cwd`).
pub fn omp_skill_create(
    profile: Option<String>,
    scope: String,
    name: String,
    description: String,
    cwd: Option<String>,
) -> Result<SkillInfo> {
    let name = name.trim().to_string();
    let slug = slugify(&name);
    if name.is_empty() || slug.is_empty() {
        return Err(err("skill name must not be empty"));
    }
    if name.contains('/') || name.contains('\\') || name.contains("..") {
        return Err(err("skill name must not contain /, \\, or .."));
    }

    let dir = match scope.as_str() {
        "user" => omp_paths::omp_skills_dir(profile.as_deref())?,
        "project" => project_skills_dir(cwd.as_deref())
            .ok_or_else(|| err("no .omp project found in the given working directory"))?,
        _ => return Err(err("scope must be \"user\" or \"project\"")),
    };

    let skill_dir = dir.join(&slug);
    let target = skill_dir.join("SKILL.md");
    if target.exists() {
        return Err(err(format!("skill already exists: {slug}")));
    }

    let description = description.trim().replace('\n', " ");
    let content = format!(
        "---\nname: {name}\ndescription: {description}\n---\n\n# {name}\n\n## When to use\n\n\n## Instructions\n\n"
    );
    toml_io::write_text(&target, &content)?;
    Ok(SkillInfo {
        name,
        description,
        dir: skill_dir.display().to_string(),
        scope,
        path: target.display().to_string(),
    })
}

/// `omp_skill_ignore` — add/remove `name` from `skills.ignoredSkills` via
/// `omp config set`, returning the new ignored list.
pub fn omp_skill_ignore(
    profile: Option<String>,
    name: String,
    ignored: bool,
) -> Result<Vec<String>> {
    let profile = profile.as_deref();
    let mut list = ignored_skills(profile);
    if ignored {
        if !list.iter().any(|s| s == &name) {
            list.push(name);
        }
    } else {
        list.retain(|s| s != &name);
    }
    let json = serde_json::to_string(&list)?;
    run_omp_ok(
        profile,
        &["config", "set", "skills.ignoredSkills", json.as_str()],
    )?;
    Ok(list)
}

/// `omp_skill_delete` — remove `SKILL.md`; best-effort drop of the now-empty
/// skill directory.
pub fn omp_skill_delete(profile: Option<String>, path: String) -> Result<()> {
    let (target, _scope) = guard_path(profile.as_deref(), Path::new(&path))?;
    if !target.is_file() {
        return Err(err(format!("skill file not found: {}", target.display())));
    }
    std::fs::remove_file(&target)?;
    if let Some(dir) = target.parent() {
        let _ = std::fs::remove_dir(dir);
    }
    Ok(())
}

/// Turn a skill name into a filesystem-safe directory slug (kebab-case).
fn slugify(name: &str) -> String {
    let mut out = String::new();
    let mut prev_dash = false;
    for c in name.chars() {
        if c.is_alphanumeric() {
            out.push(c.to_ascii_lowercase());
            prev_dash = false;
        } else if !prev_dash && !out.is_empty() {
            out.push('-');
            prev_dash = true;
        }
    }
    out.trim_matches('-').to_string()
}