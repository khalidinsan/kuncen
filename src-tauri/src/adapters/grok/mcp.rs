use crate::core::{err, paths, toml_io, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value as JsonValue;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use toml_edit::{value, Array, Item, Table};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McpState {
    pub servers: Vec<McpServer>,
    /// Names listed in `disabled_mcp_servers` (Grok-native disable list).
    pub disabled: Vec<String>,
    pub config_path: String,
    pub sources_note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McpServer {
    pub name: String,
    /// "stdio" | "http"
    pub transport: String,
    pub command: Option<String>,
    pub args: Vec<String>,
    pub url: Option<String>,
    /// Effective enabled (config `enabled` ∧ not in disabled list for grok source).
    pub enabled: bool,
    /// For config.toml servers: local `enabled` field (true if unset).
    pub config_enabled: Option<bool>,
    /// In top-level `disabled_mcp_servers`.
    pub in_disabled_list: bool,
    pub startup_timeout_sec: Option<i64>,
    pub tool_timeout_sec: Option<i64>,
    pub env: BTreeMap<String, String>,
    pub headers: BTreeMap<String, String>,
    /// config | claude | cursor | project | unknown
    pub source: String,
    pub source_path: Option<String>,
    /// Whether Kuncen can write enable/disable for this server.
    pub editable: bool,
    /// Human-readable status for the UI.
    pub status: String,
    pub status_detail: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McpUpsert {
    pub name: String,
    pub transport: String,
    pub command: Option<String>,
    pub args: Option<Vec<String>>,
    pub url: Option<String>,
    pub enabled: Option<bool>,
    pub startup_timeout_sec: Option<i64>,
    pub tool_timeout_sec: Option<i64>,
    pub env: Option<BTreeMap<String, String>>,
    pub headers: Option<BTreeMap<String, String>>,
}

fn table_str(t: &Table, key: &str) -> Option<String> {
    t.get(key)
        .and_then(|i| i.as_str())
        .map(|s| s.to_string())
}

fn table_bool(t: &Table, key: &str, default: bool) -> bool {
    t.get(key).and_then(|i| i.as_bool()).unwrap_or(default)
}

fn table_i64(t: &Table, key: &str) -> Option<i64> {
    t.get(key).and_then(|i| i.as_integer())
}

fn table_str_map(t: &Table, key: &str) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    if let Some(inner) = t.get(key).and_then(|i| i.as_table()) {
        for (k, v) in inner.iter() {
            if let Some(s) = v.as_str() {
                out.insert(k.to_string(), s.to_string());
            }
        }
    } else if let Some(inner) = t.get(key).and_then(|i| i.as_inline_table()) {
        for (k, v) in inner.iter() {
            if let Some(s) = v.as_str() {
                out.insert(k.to_string(), s.to_string());
            }
        }
    }
    out
}

fn table_str_array(t: &Table, key: &str) -> Vec<String> {
    t.get(key)
        .and_then(|i| i.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|v| v.as_str().map(|s| s.to_string()))
                .collect()
        })
        .unwrap_or_default()
}

fn parse_toml_server(name: &str, t: &Table, source: &str, source_path: &str) -> McpServer {
    let url = table_str(t, "url");
    let command = table_str(t, "command");
    let transport = if url.is_some() {
        "http".to_string()
    } else {
        "stdio".to_string()
    };
    let config_enabled = table_bool(t, "enabled", true);
    McpServer {
        name: name.to_string(),
        transport,
        command,
        args: table_str_array(t, "args"),
        url,
        enabled: config_enabled,
        config_enabled: Some(config_enabled),
        in_disabled_list: false,
        startup_timeout_sec: table_i64(t, "startup_timeout_sec"),
        tool_timeout_sec: table_i64(t, "tool_timeout_sec"),
        env: table_str_map(t, "env"),
        headers: table_str_map(t, "headers"),
        source: source.into(),
        source_path: Some(source_path.into()),
        editable: source == "config",
        status: if config_enabled {
            "enabled".into()
        } else {
            "disabled".into()
        },
        status_detail: None,
    }
}

fn json_str(v: &JsonValue, key: &str) -> Option<String> {
    v.get(key)
        .and_then(|x| x.as_str())
        .map(|s| s.to_string())
}

fn json_str_array(v: &JsonValue, key: &str) -> Vec<String> {
    v.get(key)
        .and_then(|x| x.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|x| x.as_str().map(|s| s.to_string()))
                .collect()
        })
        .unwrap_or_default()
}

fn json_str_map(v: &JsonValue, key: &str) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    if let Some(obj) = v.get(key).and_then(|x| x.as_object()) {
        for (k, val) in obj {
            if let Some(s) = val.as_str() {
                out.insert(k.clone(), s.to_string());
            }
        }
    }
    out
}

fn parse_json_server(name: &str, v: &JsonValue, source: &str, source_path: &str) -> McpServer {
    let url = json_str(v, "url");
    let command = json_str(v, "command");
    let typ = json_str(v, "type").unwrap_or_default();
    let transport = if url.is_some() || typ == "http" || typ == "sse" {
        "http".to_string()
    } else {
        "stdio".to_string()
    };
    // Claude/Cursor servers don't use Grok's enabled field; treat as enabled unless disabled list.
    McpServer {
        name: name.to_string(),
        transport,
        command,
        args: json_str_array(v, "args"),
        url,
        enabled: true,
        config_enabled: None,
        in_disabled_list: false,
        startup_timeout_sec: v
            .get("startup_timeout_sec")
            .and_then(|x| x.as_i64())
            .or_else(|| v.get("timeout").and_then(|x| x.as_i64())),
        tool_timeout_sec: None,
        env: json_str_map(v, "env"),
        headers: json_str_map(v, "headers"),
        source: source.into(),
        source_path: Some(source_path.into()),
        editable: false,
        status: "enabled".into(),
        status_detail: Some(format!("from {source}")),
    }
}

fn home_dir() -> Option<PathBuf> {
    dirs::home_dir()
}

fn read_json_file(path: &Path) -> Option<JsonValue> {
    let text = fs::read_to_string(path).ok()?;
    serde_json::from_str(&text).ok()
}

/// Claude stores MCP under top-level `mcpServers` and sometimes per-project.
fn collect_claude_mcp(out: &mut BTreeMap<String, McpServer>) {
    let Some(home) = home_dir() else { return };
    let path = home.join(".claude.json");
    let Some(root) = read_json_file(&path) else { return };
    let path_s = path.display().to_string();

    if let Some(obj) = root.get("mcpServers").and_then(|x| x.as_object()) {
        for (name, def) in obj {
            out.entry(name.clone()).or_insert_with(|| {
                parse_json_server(name, def, "claude", &path_s)
            });
        }
    }

    // Project-scoped (lower priority — only if name not already present)
    if let Some(projects) = root.get("projects").and_then(|x| x.as_object()) {
        for (_proj, pdata) in projects {
            if let Some(obj) = pdata.get("mcpServers").and_then(|x| x.as_object()) {
                for (name, def) in obj {
                    out.entry(name.clone()).or_insert_with(|| {
                        let mut s = parse_json_server(name, def, "claude", &path_s);
                        s.status_detail = Some("from ~/.claude.json project entry".into());
                        s
                    });
                }
            }
        }
    }
}

fn collect_cursor_mcp(out: &mut BTreeMap<String, McpServer>) {
    let Some(home) = home_dir() else { return };
    let candidates = [
        home.join(".cursor/mcp.json"),
        home.join(".cursor/mcp/mcp.json"),
    ];
    for path in candidates {
        if let Some(root) = read_json_file(&path) {
            let path_s = path.display().to_string();
            let servers = root
                .get("mcpServers")
                .cloned()
                .or_else(|| root.get("servers").cloned())
                .unwrap_or(JsonValue::Null);
            if let Some(obj) = servers.as_object() {
                for (name, def) in obj {
                    out.entry(name.clone()).or_insert_with(|| {
                        parse_json_server(name, def, "cursor", &path_s)
                    });
                }
            }
        }
    }
}

fn collect_project_mcp_json(out: &mut BTreeMap<String, McpServer>) {
    // Best-effort: cwd walk is not available here; skip unless we later pass cwd.
    // Project `.mcp.json` / `.grok/config.toml` can be added when UI provides project path.
    let _ = out;
}

fn apply_disabled_list(servers: &mut [McpServer], disabled: &[String]) {
    for s in servers.iter_mut() {
        let in_list = disabled.iter().any(|d| d == &s.name);
        s.in_disabled_list = in_list;
        if s.source == "config" {
            let local_on = s.config_enabled.unwrap_or(true);
            s.enabled = local_on && !in_list;
            s.status = if !local_on {
                "disabled".into()
            } else if in_list {
                "disabled".into()
            } else {
                "enabled".into()
            };
            s.status_detail = if in_list {
                Some("in disabled_mcp_servers".into())
            } else if !local_on {
                Some("enabled = false in config.toml".into())
            } else {
                None
            };
        } else {
            // Compat servers: Grok still loads them, but disabled_mcp_servers can suppress
            s.enabled = !in_list;
            if in_list {
                s.status = "disabled".into();
                s.status_detail = Some(format!(
                    "from {} · in disabled_mcp_servers",
                    s.source
                ));
            } else {
                s.status = "compat".into();
                s.status_detail = Some(format!(
                    "from {} · not in config.toml (edit there or import)",
                    s.source
                ));
            }
        }
    }
}

pub fn load_mcp() -> Result<McpState> {
    let path = paths::grok_config_toml()?;
    let text = toml_io::read_text(&path)?;
    let doc = toml_io::parse_document(&text)?;
    let path_s = path.display().to_string();

    // Priority: config.toml > claude > cursor (same as Grok docs)
    let mut map: BTreeMap<String, McpServer> = BTreeMap::new();

    // Lowest first so higher can overwrite
    collect_cursor_mcp(&mut map);
    collect_claude_mcp(&mut map);
    collect_project_mcp_json(&mut map);

    if let Some(root) = doc.get("mcp_servers").and_then(|i| i.as_table()) {
        for (name, item) in root.iter() {
            if let Some(t) = item.as_table() {
                map.insert(
                    name.to_string(),
                    parse_toml_server(name, t, "config", &path_s),
                );
            }
        }
    }

    let mut disabled = Vec::new();
    if let Some(arr) = doc.get("disabled_mcp_servers").and_then(|i| i.as_array()) {
        for v in arr.iter() {
            if let Some(s) = v.as_str() {
                disabled.push(s.to_string());
            }
        }
    }

    let mut servers: Vec<McpServer> = map.into_values().collect();
    apply_disabled_list(&mut servers, &disabled);
    servers.sort_by(|a, b| {
        // config first, then name
        let rank = |s: &str| match s {
            "config" => 0,
            "claude" => 1,
            "cursor" => 2,
            _ => 3,
        };
        rank(&a.source)
            .cmp(&rank(&b.source))
            .then_with(|| a.name.cmp(&b.name))
    });

    Ok(McpState {
        servers,
        disabled,
        config_path: path_s,
        sources_note: "Merged: config.toml (highest) → Claude (~/.claude.json) → Cursor. Toggle uses disabled_mcp_servers for all; edit only for config.toml servers.".into(),
    })
}

fn validate_name(name: &str) -> Result<()> {
    if name.is_empty() {
        return Err(err("Server name is required"));
    }
    if !name
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        return Err(err(
            "Server name may only contain letters, numbers, hyphens, and underscores",
        ));
    }
    Ok(())
}

fn str_map_to_table(map: &BTreeMap<String, String>) -> Table {
    let mut t = Table::new();
    for (k, v) in map {
        t[k.as_str()] = value(v.as_str());
    }
    t
}

fn set_disabled_list(doc: &mut toml_edit::DocumentMut, disabled: &[String]) {
    if disabled.is_empty() {
        doc.as_table_mut().remove("disabled_mcp_servers");
        return;
    }
    let mut arr = Array::new();
    for d in disabled {
        arr.push(d.as_str());
    }
    doc["disabled_mcp_servers"] = Item::Value(arr.into());
}

fn read_disabled_list(doc: &toml_edit::DocumentMut) -> Vec<String> {
    let mut disabled = Vec::new();
    if let Some(arr) = doc.get("disabled_mcp_servers").and_then(|i| i.as_array()) {
        for v in arr.iter() {
            if let Some(s) = v.as_str() {
                disabled.push(s.to_string());
            }
        }
    }
    disabled
}

pub fn upsert_mcp(input: McpUpsert) -> Result<McpState> {
    let name = input.name.trim();
    validate_name(name)?;

    let path = paths::grok_config_toml()?;
    let text = toml_io::read_text(&path)?;
    let mut doc = toml_io::parse_document(&text)?;

    if doc.get("mcp_servers").is_none() {
        doc["mcp_servers"] = Item::Table(Table::new());
    }

    {
        let root = doc
            .get_mut("mcp_servers")
            .and_then(|i| i.as_table_mut())
            .ok_or_else(|| err("[mcp_servers] is not a table"))?;

        if root.get(name).is_none() {
            root.insert(name, Item::Table(Table::new()));
        }
        let t = root
            .get_mut(name)
            .and_then(|i| i.as_table_mut())
            .ok_or_else(|| err(format!("failed to open mcp_servers.{name}")))?;

        let transport = input.transport.to_ascii_lowercase();
        if transport == "http" || transport == "sse" {
            t.remove("command");
            t.remove("args");
            if let Some(url) = &input.url {
                t["url"] = value(url.as_str());
            }
            if let Some(headers) = &input.headers {
                if headers.is_empty() {
                    t.remove("headers");
                } else {
                    t["headers"] = Item::Table(str_map_to_table(headers));
                }
            }
        } else {
            t.remove("url");
            t.remove("headers");
            if let Some(cmd) = &input.command {
                t["command"] = value(cmd.as_str());
            }
            if let Some(args) = &input.args {
                let mut arr = Array::new();
                for a in args {
                    arr.push(a.as_str());
                }
                t["args"] = Item::Value(arr.into());
            }
            if let Some(env) = &input.env {
                if env.is_empty() {
                    t.remove("env");
                } else {
                    t["env"] = Item::Table(str_map_to_table(env));
                }
            }
        }

        if let Some(en) = input.enabled {
            t["enabled"] = value(en);
        }
        if let Some(sec) = input.startup_timeout_sec {
            t["startup_timeout_sec"] = value(sec);
        }
        if let Some(sec) = input.tool_timeout_sec {
            t["tool_timeout_sec"] = value(sec);
        }
    }

    // After server table borrow ends, sync disabled list when enabling
    if let Some(true) = input.enabled {
        let mut disabled = read_disabled_list(&doc);
        disabled.retain(|d| d != name);
        set_disabled_list(&mut doc, &disabled);
    }

    toml_io::write_document(&path, &doc)?;
    load_mcp()
}

pub fn delete_mcp(name: &str) -> Result<McpState> {
    let path = paths::grok_config_toml()?;
    let text = toml_io::read_text(&path)?;
    let mut doc = toml_io::parse_document(&text)?;

    let root = doc
        .get_mut("mcp_servers")
        .and_then(|i| i.as_table_mut())
        .ok_or_else(|| {
            err(format!(
                "MCP server '{name}' is not in config.toml (compat-only servers can't be deleted here)"
            ))
        })?;

    if root.remove(name).is_none() {
        return Err(err(format!(
            "MCP server '{name}' is not in config.toml (source is Claude/Cursor — edit that file or import)"
        )));
    }

    // Also drop from disabled list
    let mut disabled = read_disabled_list(&doc);
    disabled.retain(|d| d != name);
    set_disabled_list(&mut doc, &disabled);

    toml_io::write_document(&path, &doc)?;
    load_mcp()
}

/// Toggle enable/disable.
/// - config.toml servers: set `enabled` field
/// - all sources: maintain `disabled_mcp_servers` so Grok respects it for compat MCPs too
pub fn set_mcp_enabled(name: &str, enabled: bool) -> Result<McpState> {
    let path = paths::grok_config_toml()?;
    let text = toml_io::read_text(&path)?;
    let mut doc = toml_io::parse_document(&text)?;

    // Update config table if present
    if let Some(t) = doc
        .get_mut("mcp_servers")
        .and_then(|i| i.as_table_mut())
        .and_then(|r| r.get_mut(name))
        .and_then(|i| i.as_table_mut())
    {
        t["enabled"] = value(enabled);
    }

    let mut disabled = read_disabled_list(&doc);
    if enabled {
        disabled.retain(|d| d != name);
    } else if !disabled.iter().any(|d| d == name) {
        disabled.push(name.to_string());
        disabled.sort();
    }
    set_disabled_list(&mut doc, &disabled);

    toml_io::write_document(&path, &doc)?;
    load_mcp()
}

/// Copy a Claude/Cursor MCP definition into config.toml so it becomes fully editable.
pub fn import_mcp_to_config(name: &str) -> Result<McpState> {
    let state = load_mcp()?;
    let server = state
        .servers
        .iter()
        .find(|s| s.name == name)
        .ok_or_else(|| err(format!("MCP server '{name}' not found")))?
        .clone();

    if server.source == "config" {
        return Err(err(format!("'{name}' is already in config.toml")));
    }

    upsert_mcp(McpUpsert {
        name: server.name,
        transport: server.transport,
        command: server.command,
        args: Some(server.args),
        url: server.url,
        enabled: Some(!server.in_disabled_list),
        startup_timeout_sec: server.startup_timeout_sec,
        tool_timeout_sec: server.tool_timeout_sec,
        env: Some(server.env),
        headers: Some(server.headers),
    })
}
