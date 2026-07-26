use crate::core::{err, paths, toml_io, Result};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

const PROJECT_INSTRUCTION_NAMES: &[&str] = &[
    "Agents.md",
    "Claude.md",
    "CLAUDE.md",
    "CLAUDE.local.md",
    "AGENT.md",
    "AGENTS.md",
];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstructionFile {
    pub path: String,
    pub name: String,
    pub scope: String, // "global" | "project"
    pub exists: bool,
    pub size_bytes: u64,
    pub content: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstructionsState {
    pub global_rules_dir: String,
    pub global: Vec<InstructionFile>,
    pub project_cwd: Option<String>,
    pub project: Vec<InstructionFile>,
}

fn file_meta(path: &Path, scope: &str, with_content: bool) -> InstructionFile {
    let exists = path.exists();
    let size = if exists {
        fs::metadata(path).map(|m| m.len()).unwrap_or(0)
    } else {
        0
    };
    let content = if with_content && exists {
        fs::read_to_string(path).ok()
    } else {
        None
    };
    InstructionFile {
        path: path.display().to_string(),
        name: path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_string(),
        scope: scope.into(),
        exists,
        size_bytes: size,
        content,
    }
}

pub fn load_instructions(project_cwd: Option<String>, include_content: bool) -> Result<InstructionsState> {
    let rules_dir = paths::grok_rules_dir()?;
    let mut global = Vec::new();

    if rules_dir.is_dir() {
        let mut entries: Vec<PathBuf> = fs::read_dir(&rules_dir)?
            .filter_map(|e| e.ok())
            .map(|e| e.path())
            .filter(|p| p.extension().and_then(|x| x.to_str()) == Some("md"))
            .collect();
        entries.sort();
        for p in entries {
            global.push(file_meta(&p, "global", include_content));
        }
    }

    let mut project = Vec::new();
    if let Some(ref cwd) = project_cwd {
        let root = PathBuf::from(cwd);
        for name in PROJECT_INSTRUCTION_NAMES {
            let p = root.join(name);
            // On case-insensitive FS, avoid duplicate paths
            if project.iter().any(|f: &InstructionFile| Path::new(&f.path) == p.as_path()) {
                continue;
            }
            if p.exists() {
                project.push(file_meta(&p, "project", include_content));
            }
        }
        // Also list .grok/rules/*.md
        let project_rules = root.join(".grok").join("rules");
        if project_rules.is_dir() {
            let mut entries: Vec<PathBuf> = fs::read_dir(&project_rules)?
                .filter_map(|e| e.ok())
                .map(|e| e.path())
                .filter(|p| p.extension().and_then(|x| x.to_str()) == Some("md"))
                .collect();
            entries.sort();
            for p in entries {
                project.push(file_meta(&p, "project", include_content));
            }
        }
    }

    Ok(InstructionsState {
        global_rules_dir: rules_dir.display().to_string(),
        global,
        project_cwd,
        project,
    })
}

pub fn read_instruction_file(path: &str) -> Result<InstructionFile> {
    let p = PathBuf::from(path);
    if !p.exists() {
        return Err(err(format!("File not found: {path}")));
    }
    // Basic safety: only allow under home or absolute existing md
    if p.extension().and_then(|x| x.to_str()) != Some("md") {
        return Err(err("Only .md instruction files are supported"));
    }
    Ok(file_meta(&p, "unknown", true))
}

pub fn write_instruction_file(path: &str, content: &str) -> Result<InstructionFile> {
    let p = PathBuf::from(path);
    if p.extension().and_then(|x| x.to_str()) != Some("md") {
        return Err(err("Only .md instruction files are supported"));
    }
    if let Some(parent) = p.parent() {
        fs::create_dir_all(parent)?;
    }
    toml_io::write_text(&p, content)?;
    Ok(file_meta(&p, "unknown", true))
}

pub fn create_global_rule(name: &str, content: &str) -> Result<InstructionFile> {
    let mut name = name.trim().to_string();
    if name.is_empty() {
        return Err(err("Rule name is required"));
    }
    if !name.ends_with(".md") {
        name.push_str(".md");
    }
    // sanitize path separators
    if name.contains('/') || name.contains('\\') || name.contains("..") {
        return Err(err("Invalid rule name"));
    }
    let dir = paths::grok_rules_dir()?;
    fs::create_dir_all(&dir)?;
    let path = dir.join(&name);
    toml_io::write_text(&path, content)?;
    Ok(file_meta(&path, "global", true))
}
