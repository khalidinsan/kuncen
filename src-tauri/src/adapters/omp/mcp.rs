//! OMP MCP server profiler: user `~/.omp/<agent>/mcp.json` + project `<cwd>/.omp/mcp.json`.
//!
//! File format mirrors OMP's `mcp.json`:
//! ```json
//! {
//!   "mcpServers": {
//!     "<name>": {
//!       "type": "stdio" | "http",
//!       "command": "…", "args": […], "url": "…",
//!       "env": {…}, "headers": {…},
//!       "timeout": 30,
//!       "enabled": true
//!     }
//!   },
//!   "disabledServers": ["<name>", …]
//! }
//! ```
//! All reads/writes are guarded to those two files only; nothing is ever
//! written outside the agent directory or a valid (non-empty) project `.omp`.

use crate::core::{err, omp_paths, toml_io, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McpServerView {
    pub name: String,
    /// "user" | "project"
    pub scope: String,
    /// "stdio" | "http" | "sse"
    pub transport: String,
    pub command: Option<String>,
    pub args: Vec<String>,
    pub url: Option<String>,
    pub env: BTreeMap<String, String>,
    pub headers: BTreeMap<String, String>,
    pub enabled: bool,
    pub timeout_ms: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McpState {
    pub user_path: String,
    pub project_path: Option<String>,
    pub servers: Vec<McpServerView>,
    pub disabled: Vec<String>,
}

fn default_doc() -> serde_json::Value {
    serde_json::json!({ "mcpServers": {}, "disabledServers": [] })
}

/// Read a mcp.json. Missing/empty file → empty document.
fn read_json(path: &Path) -> Result<serde_json::Value> {
    if !path.exists() {
        return Ok(default_doc());
    }
    let text = std::fs::read_to_string(path)?;
    if text.trim().is_empty() {
        return Ok(default_doc());
    }
    serde_json::from_str(&text)
        .map_err(|e| err(format!("invalid JSON in {}: {e}", path.display())))
}

/// Normalize the document shape (create `mcpServers`/`disabledServers` when
/// missing, reject wrong-typed sections). Run before every write.
fn sanitize_doc(v: &mut serde_json::Value) -> Result<()> {
    let servers_ok = v
        .get("mcpServers")
        .map(|s| s.is_object())
        .unwrap_or(true);
    let disabled_ok = v
        .get("disabledServers")
        .map(|s| s.is_array())
        .unwrap_or(true);
    if !servers_ok {
        return Err(err("mcpServers must be a JSON object"));
    }
    if !disabled_ok {
        return Err(err("disabledServers must be a JSON array"));
    }
    let obj = v
        .as_object_mut()
        .ok_or_else(|| err("mcp.json must contain a JSON object"))?;
    if !obj.contains_key("mcpServers") {
        obj.insert("mcpServers".into(), serde_json::json!({}));
    }
    if !obj.contains_key("disabledServers") {
        obj.insert("disabledServers".into(), serde_json::json!([]));
    }
    Ok(())
}

/// Validate + pretty-print + atomic write with `.bak` backup.
fn write_atomic(path: &Path, v: &serde_json::Value) -> Result<()> {
    let mut doc = v.clone();
    sanitize_doc(&mut doc)?;
    let text = serde_json::to_string_pretty(&doc)?;
    toml_io::write_text(path, &text)
}

fn str_map(v: Option<&serde_json::Value>) -> BTreeMap<String, String> {
    let mut m = BTreeMap::new();
    if let Some(o) = v.and_then(|v| v.as_object()) {
        for (k, val) in o {
            if let Some(s) = val.as_str() {
                m.insert(k.clone(), s.to_string());
            }
        }
    }
    m
}

fn server_view(name: &str, e: &serde_json::Value, scope: &str) -> McpServerView {
    let str_of = |k: &str| e.get(k).and_then(|v| v.as_str()).map(str::to_string);
    let transport = str_of("type").unwrap_or_else(|| "stdio".into());
    let transport = match transport.as_str() {
        "http" | "sse" | "stdio" => transport,
        _ => "stdio".into(),
    };
    McpServerView {
        name: name.to_string(),
        scope: scope.to_string(),
        transport,
        command: str_of("command"),
        args: e
            .get("args")
            .and_then(|v| v.as_array())
            .map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect())
            .unwrap_or_default(),
        url: str_of("url"),
        env: str_map(e.get("env")),
        headers: str_map(e.get("headers")),
        enabled: e.get("enabled").and_then(|v| v.as_bool()).unwrap_or(true),
        timeout_ms: e
            .get("timeout")
            .or_else(|| e.get("timeout_ms"))
            .and_then(|v| v.as_u64()),
    }
}

fn servers_from(doc: &serde_json::Value, scope: &str) -> Vec<McpServerView> {
    doc.get("mcpServers")
        .and_then(|s| s.as_object())
        .map(|o| o.iter().map(|(name, e)| server_view(name, e, scope)).collect())
        .unwrap_or_default()
}

fn disabled_list(doc: &serde_json::Value) -> Vec<String> {
    doc.get("disabledServers")
        .and_then(|d| d.as_array())
        .map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_string)).collect())
        .unwrap_or_default()
}

/// Resolve the write target for a scope, refusing anything outside the
/// user agent dir or a valid project `.omp` (OMP admission: dir exists + non-empty).
fn resolve_target(profile: Option<&str>, cwd: Option<&Path>, scope: &str) -> Result<PathBuf> {
    match scope {
        "user" => omp_paths::omp_mcp_json(profile),
        "project" => {
            let cwd = cwd.ok_or_else(|| err("project scope needs a working directory"))?;
            let dir = omp_paths::project_omp_dir(cwd)
                .ok_or_else(|| err("no .omp project found in the given working directory"))?;
            Ok(dir.join("mcp.json"))
        }
        _ => Err(err("scope must be \"user\" or \"project\"")),
    }
}

fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 100
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '.' || c == '-')
}

fn state(profile: Option<&str>, cwd: Option<&Path>) -> Result<McpState> {
    let user_path = omp_paths::omp_mcp_json(profile)?;
    let project_path = cwd.and_then(omp_paths::project_omp_dir).map(|d| d.join("mcp.json"));

    let user_doc = read_json(&user_path)?;
    let mut servers = servers_from(&user_doc, "user");
    if let Some(pp) = &project_path {
        let pdoc = read_json(pp)?;
        servers.extend(servers_from(&pdoc, "project"));
    }
    let disabled = disabled_list(&user_doc);

    Ok(McpState {
        user_path: user_path.display().to_string(),
        project_path: project_path.map(|p| p.display().to_string()),
        servers,
        disabled,
    })
}

/// `omp_mcp_state` — user + (optional) project servers, merged into one list.
pub fn omp_mcp_state(profile: Option<String>, cwd: Option<String>) -> Result<McpState> {
    state(profile.as_deref(), cwd.as_deref().map(Path::new))
}

/// `omp_mcp_upsert` — create or replace a server entry in the target scope.
/// Transport is derived: non-empty `url` → `http`, otherwise `stdio`.
pub fn omp_mcp_upsert(
    profile: Option<String>,
    cwd: Option<String>,
    scope: String,
    name: String,
    cmd: Option<String>,
    args: Vec<String>,
    url: Option<String>,
    env: BTreeMap<String, String>,
    headers: BTreeMap<String, String>,
    timeout_ms: Option<u64>,
) -> Result<McpState> {
    let target = resolve_target(profile.as_deref(), cwd.as_deref().map(Path::new), &scope)?;

    if !valid_name(&name) {
        return Err(err("server name must match [a-zA-Z0-9_.-] (1-100 chars)"));
    }

    let has_url = url.as_deref().map(|u| !u.trim().is_empty()).unwrap_or(false);
    let transport = if has_url { "http" } else { "stdio" };
    if transport == "stdio"
        && cmd.as_deref().map(|c| c.trim().is_empty()).unwrap_or(true)
    {
        return Err(err("command is required for stdio servers"));
    }

    let mut doc = read_json(&target)?;
    sanitize_doc(&mut doc)?;

    // Preserve the enabled flag across edits; new servers default to enabled.
    let prev_enabled = doc
        .get("mcpServers")
        .and_then(|s| s.get(name.as_str()))
        .and_then(|e| e.get("enabled"))
        .and_then(|e| e.as_bool())
        .unwrap_or(true);

    let mut entry = serde_json::Map::new();
    entry.insert("type".into(), serde_json::json!(transport));
    if transport == "http" {
        entry.insert("url".into(), serde_json::json!(url.clone().unwrap_or_default()));
    } else {
        entry.insert("command".into(), serde_json::json!(cmd.unwrap_or_default()));
        if !args.is_empty() {
            entry.insert("args".into(), serde_json::json!(args));
        }
    }
    if !env.is_empty() {
        entry.insert("env".into(), serde_json::json!(env));
    }
    if !headers.is_empty() {
        entry.insert("headers".into(), serde_json::json!(headers));
    }
    if let Some(ms) = timeout_ms {
        entry.insert("timeout".into(), serde_json::json!(ms));
    }
    if !prev_enabled {
        entry.insert("enabled".into(), serde_json::json!(false));
    }

    let servers = doc
        .get_mut("mcpServers")
        .and_then(|s| s.as_object_mut())
        .ok_or_else(|| err("mcpServers missing in mcp.json"))?;
    servers.insert(name, serde_json::Value::Object(entry));

    write_atomic(&target, &doc)?;
    state(profile.as_deref(), cwd.as_deref().map(Path::new))
}

/// `omp_mcp_toggle` — flip the `enabled` flag on one server entry.
pub fn omp_mcp_toggle(
    profile: Option<String>,
    cwd: Option<String>,
    scope: String,
    name: String,
    enabled: bool,
) -> Result<McpState> {
    let target = resolve_target(profile.as_deref(), cwd.as_deref().map(Path::new), &scope)?;
    let mut doc = read_json(&target)?;
    sanitize_doc(&mut doc)?;
    let entry = doc
        .get_mut("mcpServers")
        .and_then(|s| s.as_object_mut())
        .ok_or_else(|| err("mcpServers missing in mcp.json"))?
        .get_mut(&name)
        .ok_or_else(|| err(format!("no MCP server named \"{name}\" in {scope} scope")))?;
    entry["enabled"] = serde_json::json!(enabled);
    write_atomic(&target, &doc)?;
    state(profile.as_deref(), cwd.as_deref().map(Path::new))
}

/// `omp_mcp_delete` — remove a server entry from the target scope.
pub fn omp_mcp_delete(
    profile: Option<String>,
    cwd: Option<String>,
    scope: String,
    name: String,
) -> Result<McpState> {
    let target = resolve_target(profile.as_deref(), cwd.as_deref().map(Path::new), &scope)?;
    let mut doc = read_json(&target)?;
    sanitize_doc(&mut doc)?;
    let removed = doc
        .get_mut("mcpServers")
        .and_then(|s| s.as_object_mut())
        .ok_or_else(|| err("mcpServers missing in mcp.json"))?
        .remove(&name)
        .is_some();
    if !removed {
        return Err(err(format!("no MCP server named \"{name}\" in {scope} scope")));
    }
    write_atomic(&target, &doc)?;
    state(profile.as_deref(), cwd.as_deref().map(Path::new))
}

/// `omp_mcp_set_disabled` — replace the user file's `disabledServers` list.
pub fn omp_mcp_set_disabled(profile: Option<String>, names: Vec<String>) -> Result<McpState> {
    let target = omp_paths::omp_mcp_json(profile.as_deref())?;
    let mut doc = read_json(&target)?;
    sanitize_doc(&mut doc)?;
    let obj = doc
        .as_object_mut()
        .ok_or_else(|| err("mcp.json must contain a JSON object"))?;
    obj.insert("disabledServers".into(), serde_json::json!(names));
    write_atomic(&target, &doc)?;
    state(profile.as_deref(), None)
}
