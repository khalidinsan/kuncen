use crate::adapters::{grok, omp};
use crate::core::{err, paths, Result};
use crate::db;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{Map as JsonMap, Value as JsonValue};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

const CONFIGURED: &str = "__configured__";
const GROK: &str = "grok";
const OMP: &str = "omp";
const CENTRAL: &str = "central";
const CENTRAL_SETTING: &str = "mcp.central_dir";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GlobalMcpState {
    pub servers: Vec<McpServerView>,
    pub grok_config_path: Option<String>,
    pub omp_user_path: Option<String>,
    /// Effective central MCP directory (`KUNCEN_MCP_HOME` > setting > default).
    pub central_dir: Option<String>,
    pub import_errors: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McpServerView {
    pub id: String,
    pub slug: String,
    pub name: String,
    pub transport: String,
    pub command: Option<String>,
    pub args: Vec<String>,
    pub url: Option<String>,
    pub env: BTreeMap<String, String>,
    pub headers: BTreeMap<String, String>,
    pub cwd: Option<String>,
    pub timeout_ms: Option<u64>,
    pub auth_configured: bool,
    pub extra_json: Option<String>,
    pub source: String,
    pub conflict: Option<String>,
    pub bindings: Vec<McpBindingView>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McpBindingView {
    pub tool: String,
    pub external_name: Option<String>,
    pub enabled: bool,
    pub scope: String,
    pub sync_status: String,
    pub last_synced_at: Option<String>,
    pub last_sync_error: Option<String>,
    pub config_json: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McpInput {
    pub id: Option<String>,
    pub slug: Option<String>,
    pub name: String,
    pub transport: String,
    pub command: Option<String>,
    #[serde(default)]
    pub args: Vec<String>,
    pub url: Option<String>,
    #[serde(default)]
    pub env: BTreeMap<String, String>,
    #[serde(default)]
    pub headers: BTreeMap<String, String>,
    pub cwd: Option<String>,
    pub timeout_ms: Option<u64>,
    pub auth_json: Option<String>,
    pub extra_json: Option<String>,
    pub source: Option<String>,
}

#[derive(Debug, Clone)]
struct ServerRow {
    id: String,
    slug: String,
    name: String,
    transport: String,
    command: Option<String>,
    args: Vec<String>,
    url: Option<String>,
    env: BTreeMap<String, String>,
    headers: BTreeMap<String, String>,
    cwd: Option<String>,
    timeout_ms: Option<u64>,
    auth_json: Option<String>,
    extra_json: Option<String>,
    source: String,
    conflict: Option<String>,
}

#[derive(Debug, Clone)]
struct ImportedServer {
    name: String,
    transport: String,
    command: Option<String>,
    args: Vec<String>,
    url: Option<String>,
    env: BTreeMap<String, String>,
    headers: BTreeMap<String, String>,
    timeout_ms: Option<u64>,
    enabled: bool,
    scope: String,
    source: String,
    config_json: Option<String>,
}

fn sql_err(e: impl std::fmt::Display) -> crate::core::KuncenError {
    err(format!("canonical MCP database: {e}"))
}

fn parse_array(raw: Option<String>) -> Vec<String> {
    raw.and_then(|v| serde_json::from_str(&v).ok())
        .unwrap_or_default()
}

fn parse_map(raw: Option<String>) -> BTreeMap<String, String> {
    raw.and_then(|v| serde_json::from_str(&v).ok())
        .unwrap_or_default()
}

fn json_string<T: Serialize>(value: &T) -> Result<String> {
    serde_json::to_string(value).map_err(|e| err(format!("invalid MCP JSON: {e}")))
}

fn normalize_optional(value: Option<String>) -> Option<String> {
    value.and_then(|v| {
        let trimmed = v.trim();
        if trimmed.is_empty() {
            None
        } else {
            Some(trimmed.to_string())
        }
    })
}

fn normalize_transport(value: &str) -> Result<String> {
    match value.trim().to_ascii_lowercase().as_str() {
        "stdio" => Ok("stdio".into()),
        "http" => Ok("http".into()),
        "sse" => Ok("sse".into()),
        _ => Err(err("transport must be stdio, http, or sse")),
    }
}

fn validate_name(name: &str) -> Result<String> {
    let name = name.trim();
    if name.is_empty() || name.len() > 100 {
        return Err(err("MCP server name must contain 1-100 characters"));
    }
    if !name
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-'))
    {
        return Err(err("MCP server name must match [a-zA-Z0-9_.-]"));
    }
    Ok(name.to_string())
}

fn slugify(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut dash = false;
    for c in raw.trim().to_ascii_lowercase().chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c);
            dash = false;
        } else if !dash && !out.is_empty() {
            out.push('-');
            dash = true;
        }
    }
    while out.ends_with('-') {
        out.pop();
    }
    if out.is_empty() {
        "mcp-server".into()
    } else {
        out
    }
}

fn unique_slug(conn: &Connection, preferred: &str, exclude: Option<&str>) -> Result<String> {
    let base = slugify(preferred);
    let mut candidate = base.clone();
    let mut suffix = 2u32;
    loop {
        let found: Option<String> = conn
            .query_row(
                "SELECT id FROM mcp_catalog WHERE slug=?1",
                params![candidate],
                |row| row.get(0),
            )
            .optional()
            .map_err(sql_err)?;
        if found.as_deref().is_none() || found.as_deref() == exclude {
            return Ok(candidate);
        }
        candidate = format!("{base}-{suffix}");
        suffix += 1;
    }
}

fn is_sensitive_name(name: &str) -> bool {
    let normalized = name.to_ascii_lowercase().replace(['-', '_', ' '], "");
    normalized == "authorization"
        || normalized.contains("apikey")
        || normalized.contains("accesstoken")
        || normalized.ends_with("token")
        || normalized.contains("secret")
        || normalized.contains("password")
        || normalized.contains("credential")
}

fn mask_map(values: &BTreeMap<String, String>) -> BTreeMap<String, String> {
    values
        .iter()
        .map(|(key, value)| {
            (
                key.clone(),
                if is_sensitive_name(key) && !value.is_empty() {
                    CONFIGURED.to_string()
                } else {
                    value.clone()
                },
            )
        })
        .collect()
}

fn restore_configured(
    incoming: BTreeMap<String, String>,
    existing: &BTreeMap<String, String>,
) -> BTreeMap<String, String> {
    incoming
        .into_iter()
        .map(|(key, value)| {
            if value == CONFIGURED {
                (key.clone(), existing.get(&key).cloned().unwrap_or_default())
            } else {
                (key, value)
            }
        })
        .collect()
}

fn scrub_json_value(value: &mut JsonValue) {
    match value {
        JsonValue::Object(object) => {
            for (key, child) in object {
                if is_sensitive_name(key) && !child.is_null() {
                    *child = JsonValue::String(CONFIGURED.into());
                } else {
                    scrub_json_value(child);
                }
            }
        }
        JsonValue::Array(values) => values.iter_mut().for_each(scrub_json_value),
        _ => {}
    }
}

fn scrub_json(raw: Option<&str>) -> Option<String> {
    let raw = raw?;
    let mut value: JsonValue = serde_json::from_str(raw).ok()?;
    scrub_json_value(&mut value);
    serde_json::to_string(&value).ok()
}
fn restore_configured_json(incoming: Option<String>, existing: Option<String>) -> Option<String> {
    let incoming = incoming?;
    let mut value: JsonValue = serde_json::from_str(&incoming).ok()?;
    let old: JsonValue = existing
        .as_deref()
        .and_then(|raw| serde_json::from_str(raw).ok())
        .unwrap_or(JsonValue::Null);

    fn restore(value: &mut JsonValue, old: &JsonValue) {
        match value {
            JsonValue::String(marker) if marker == CONFIGURED => {
                if !old.is_null() {
                    *value = old.clone();
                }
            }
            JsonValue::Object(object) => {
                for (key, child) in object {
                    restore(child, old.get(key).unwrap_or(&JsonValue::Null));
                }
            }
            JsonValue::Array(values) => {
                for (index, child) in values.iter_mut().enumerate() {
                    restore(child, old.get(index).unwrap_or(&JsonValue::Null));
                }
            }
            _ => {}
        }
    }

    restore(&mut value, &old);
    serde_json::to_string(&value).ok()
}

fn map_server_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<ServerRow> {
    Ok(ServerRow {
        id: row.get(0)?,
        name: row.get(1)?,
        slug: row.get(2)?,
        transport: row.get(3)?,
        command: row.get(4)?,
        args: parse_array(row.get(5)?),
        url: row.get(6)?,
        env: parse_map(row.get(7)?),
        headers: parse_map(row.get(8)?),
        cwd: row.get(9)?,
        timeout_ms: row
            .get::<_, Option<i64>>(10)?
            .and_then(|v| u64::try_from(v).ok()),
        auth_json: row.get(11)?,
        extra_json: row.get(12)?,
        source: row.get(13)?,
        conflict: row.get(14)?,
    })
}

const SERVER_SELECT: &str = "SELECT id,name,slug,transport,command,args_json,url,env_json,headers_json,cwd,timeout_ms,auth_json,extra_json,source,conflict FROM mcp_catalog";

fn get_server(conn: &Connection, id: &str) -> Result<ServerRow> {
    conn.query_row(
        &format!("{SERVER_SELECT} WHERE id=?1"),
        params![id],
        map_server_row,
    )
    .optional()
    .map_err(sql_err)?
    .ok_or_else(|| err(format!("MCP server '{id}' not found")))
}

fn all_servers(conn: &Connection) -> Result<Vec<ServerRow>> {
    let mut stmt = conn
        .prepare(&format!(
            "{SERVER_SELECT} ORDER BY name COLLATE NOCASE, slug"
        ))
        .map_err(sql_err)?;
    let rows = stmt.query_map([], map_server_row).map_err(sql_err)?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row.map_err(sql_err)?);
    }
    Ok(out)
}

fn definitions_match(existing: &ServerRow, imported: &ImportedServer) -> bool {
    let transports_match = existing.transport == imported.transport
        || (matches!(existing.transport.as_str(), "http" | "sse")
            && matches!(imported.transport.as_str(), "http" | "sse"));
    let timeouts_match = if imported.source == GROK {
        existing.timeout_ms.map(|ms| ms / 1000 * 1000) == imported.timeout_ms
    } else if imported.source == CENTRAL {
        // mcp-paths.json has no timeout concept; a matching process must not
        // conflict over per-tool runtime tuning.
        true
    } else {
        existing.timeout_ms == imported.timeout_ms
    };
    let is_stdio = imported.transport == "stdio";
    let command_matches =
        !is_stdio || (existing.command == imported.command && existing.args == imported.args);
    let url_matches = is_stdio || existing.url == imported.url;
    let env_matches = imported.source == GROK && !is_stdio || existing.env == imported.env;
    let headers_match = imported.source == GROK && is_stdio || existing.headers == imported.headers;
    existing.name.eq_ignore_ascii_case(&imported.name)
        && transports_match
        && command_matches
        && url_matches
        && env_matches
        && headers_match
        && timeouts_match
}

fn binding_config(source: &str, source_path: Option<&str>, extra: JsonValue) -> Option<String> {
    let mut object = JsonMap::new();
    object.insert("source".into(), JsonValue::String(source.into()));
    if let Some(path) = source_path {
        object.insert("source_path".into(), JsonValue::String(path.into()));
    }
    if let JsonValue::Object(extra) = extra {
        object.extend(extra);
    }
    serde_json::to_string(&JsonValue::Object(object)).ok()
}

fn import_one(conn: &Connection, imported: ImportedServer) -> Result<()> {
    let existing = all_servers(conn)?;
    let matching = existing
        .iter()
        .find(|row| definitions_match(row, &imported));
    let same_name: Vec<&ServerRow> = existing
        .iter()
        .filter(|row| row.name.eq_ignore_ascii_case(&imported.name))
        .collect();
    let now = db::now_iso();
    // Once a source has been associated with a canonical server, that binding
    // is its stable identity. Null sync time or an error marks deliberate drift;
    // do not let an automatic source import erase it before explicit sync.
    let bound: Option<(String, String, Option<String>, Option<String>)> = conn
        .query_row(
            "SELECT id,mcp_id,last_synced_at,last_sync_error FROM tool_mcp_bindings WHERE tool=?1 AND scope=?2 AND external_name=?3 ORDER BY created_at LIMIT 1",
            params![imported.source, imported.scope, imported.name],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
        )
        .optional()
        .map_err(sql_err)?;
    let bound_binding_id =
        if let Some((binding_id, server_id, synced_at, sync_error)) = &bound {
            if synced_at.is_none() || sync_error.is_some() {
                return Ok(());
            }
            let bound_server = get_server(conn, server_id)?;
            if definitions_match(&bound_server, &imported) {
                conn.execute(
                "UPDATE tool_mcp_bindings SET enabled=?2,config_json=?3,updated_at=?4 WHERE id=?1",
                params![binding_id, imported.enabled as i64, imported.config_json, now],
            )
            .map_err(sql_err)?;
                return Ok(());
            }
            Some(binding_id.clone())
        } else {
            None
        };

    let server_id = if let Some(row) = matching {
        row.id.clone()
    } else {
        let id = db::new_id();
        let slug = unique_slug(conn, &imported.name, None)?;
        let conflict = if same_name.is_empty() {
            None
        } else {
            Some(format!(
                "Name collision: '{}' has a different definition from {} source",
                imported.name, imported.source
            ))
        };
        if conflict.is_some() {
            for row in &same_name {
                if row.conflict.is_none() {
                    conn.execute(
                        "UPDATE mcp_catalog SET conflict=?2,updated_at=?3 WHERE id=?1",
                        params![
                            row.id,
                            format!(
                                "Name collision: '{}' has multiple definitions",
                                imported.name
                            ),
                            now
                        ],
                    )
                    .map_err(sql_err)?;
                }
            }
        }
        conn.execute(
            "INSERT INTO mcp_catalog (id,name,slug,transport,command,args_json,url,env_json,headers_json,cwd,timeout_ms,auth_json,extra_json,source,conflict,created_at,updated_at) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,NULL,?10,NULL,NULL,?11,?12,?13,?13)",
            params![
                id,
                imported.name,
                slug,
                imported.transport,
                imported.command,
                json_string(&imported.args)?,
                imported.url,
                json_string(&imported.env)?,
                json_string(&imported.headers)?,
                imported.timeout_ms.and_then(|v| i64::try_from(v).ok()),
                imported.source,
                conflict,
                now,
            ],
        )
        .map_err(sql_err)?;
        id
    };

    if let Some(binding_id) = bound_binding_id {
        conn.execute(
            "UPDATE tool_mcp_bindings SET mcp_id=?2,enabled=?3,config_json=?4,last_synced_at=?5,last_sync_error=NULL,updated_at=?5 WHERE id=?1",
            params![binding_id, server_id, imported.enabled as i64, imported.config_json, now],
        )
        .map_err(sql_err)?;
    } else {
        let binding_id: Option<String> = conn
            .query_row(
                "SELECT id FROM tool_mcp_bindings WHERE mcp_id=?1 AND tool=?2 AND scope=?3",
                params![server_id, imported.source, imported.scope],
                |row| row.get(0),
            )
            .optional()
            .map_err(sql_err)?;
        if let Some(id) = binding_id {
            conn.execute(
                "UPDATE tool_mcp_bindings SET external_name=?2,enabled=?3,config_json=?4,last_synced_at=?5,last_sync_error=NULL,updated_at=?5 WHERE id=?1",
                params![id, imported.name, imported.enabled as i64, imported.config_json, now],
            )
            .map_err(sql_err)?;
        } else {
            conn.execute(
                "INSERT INTO tool_mcp_bindings (id,mcp_id,tool,external_name,enabled,scope,config_json,last_synced_at,last_sync_error,created_at,updated_at) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,NULL,?8,?8)",
                params![db::new_id(), server_id, imported.source, imported.name, imported.enabled as i64, imported.scope, imported.config_json, now],
            )
            .map_err(sql_err)?;
        }
    }

    Ok(())
}

/// Resolve the central MCP directory: `KUNCEN_MCP_HOME` > app setting > default.
fn central_dir_from(conn: &Connection) -> Result<PathBuf> {
    if let Ok(v) = std::env::var("KUNCEN_MCP_HOME") {
        if !v.is_empty() {
            return Ok(PathBuf::from(v));
        }
    }
    if let Some(v) = db::get_setting(conn, CENTRAL_SETTING)? {
        if !v.is_empty() {
            return Ok(PathBuf::from(v));
        }
    }
    paths::default_mcp_central_dir()
}

/// Import every server in `<central-dir>/mcp-paths.json` into the canonical
/// catalog. The registry is a definition-only source: `{ "name": { "type",
/// "command", "args" } }` entries become stdio servers. Matching definitions
/// dedupe onto existing rows; divergent ones surface as conflicts like any
/// other source.
fn import_central(conn: &Connection) -> Result<()> {
    let dir = central_dir_from(conn)?;
    let paths_file = dir.join("mcp-paths.json");
    if !paths_file.is_file() {
        return Ok(());
    }
    let raw = std::fs::read_to_string(&paths_file)
        .map_err(|e| err(format!("central MCP registry: {e}")))?;
    let registry: JsonValue = serde_json::from_str(&raw)
        .map_err(|e| err(format!("central MCP registry parse: {e}")))?;
    let JsonValue::Object(entries) = registry else {
        return Err(err("central MCP registry must be a JSON object"));
    };
    let source_path = paths_file.to_string_lossy().to_string();
    let existing = all_servers(conn)?;
    for (name, entry) in entries {
        let Some(command) = entry.get("command").and_then(JsonValue::as_str) else {
            continue;
        };
        let args = entry
            .get("args")
            .and_then(JsonValue::as_array)
            .map(|a| a.iter().filter_map(JsonValue::as_str).map(String::from).collect())
            .unwrap_or_default();
        let mut extra = JsonMap::new();
        if let Some(kind) = entry.get("type").and_then(JsonValue::as_str) {
            extra.insert("type".into(), JsonValue::String(kind.into()));
        }
        let imported = ImportedServer {
            name,
            transport: "stdio".into(),
            command: Some(command.to_string()),
            args,
            url: None,
            env: BTreeMap::new(),
            headers: BTreeMap::new(),
            timeout_ms: None,
            enabled: false,
            scope: "user".into(),
            source: CENTRAL.into(),
            config_json: binding_config(CENTRAL, Some(&source_path), JsonValue::Object(extra)),
        };
        // The central registry only adds servers: a name already owned by an
        // adapter-specific definition (e.g. grok `npx …`) is left untouched
        // instead of surfacing as a perpetual conflict.
        let name_owned = existing
            .iter()
            .any(|row| row.name.eq_ignore_ascii_case(&imported.name));
        if name_owned && !existing.iter().any(|row| definitions_match(row, &imported)) {
            continue;
        }
        import_one(conn, imported)?;
    }
    Ok(())
}

fn import_grok(conn: &Connection, state: &grok::McpState) -> Result<()> {
    for server in &state.servers {
        let timeout_ms = server
            .startup_timeout_sec
            .and_then(|v| u64::try_from(v).ok())
            .and_then(|v| v.checked_mul(1000));
        let config_json = binding_config(
            &server.source,
            server.source_path.as_deref(),
            serde_json::json!({
                "tool_timeout_sec": server.tool_timeout_sec,
                "config_enabled": server.config_enabled,
                "editable": server.editable
            }),
        );
        import_one(
            conn,
            ImportedServer {
                name: server.name.clone(),
                transport: normalize_transport(&server.transport)?,
                command: server.command.clone(),
                args: server.args.clone(),
                url: server.url.clone(),
                env: server.env.clone(),
                headers: server.headers.clone(),
                timeout_ms,
                enabled: server.enabled,
                scope: "user".into(),
                source: GROK.into(),
                config_json,
            },
        )?;
    }
    Ok(())
}

fn import_omp(conn: &Connection, state: &omp::mcp::McpState) -> Result<()> {
    let disabled: BTreeSet<&str> = state.disabled.iter().map(String::as_str).collect();
    for server in &state.servers {
        let config_json = binding_config(
            "omp",
            Some(if server.scope == "project" {
                state.project_path.as_deref().unwrap_or(&state.user_path)
            } else {
                &state.user_path
            }),
            serde_json::json!({ "transport": server.transport }),
        );
        import_one(
            conn,
            ImportedServer {
                name: server.name.clone(),
                transport: normalize_transport(&server.transport)?,
                command: server.command.clone(),
                args: server.args.clone(),
                url: server.url.clone(),
                env: server.env.clone(),
                headers: server.headers.clone(),
                timeout_ms: server.timeout_ms,
                enabled: server.enabled && !disabled.contains(server.name.as_str()),
                scope: server.scope.clone(),
                source: OMP.into(),
                config_json,
            },
        )?;
    }
    Ok(())
}

fn binding_views(conn: &Connection, mcp_id: &str) -> Result<Vec<McpBindingView>> {
    let mut stmt = conn
        .prepare("SELECT tool,external_name,enabled,scope,config_json,last_synced_at,last_sync_error FROM tool_mcp_bindings WHERE mcp_id=?1 ORDER BY tool,scope")
        .map_err(sql_err)?;
    let rows = stmt
        .query_map(params![mcp_id], |row| {
            let last_synced_at: Option<String> = row.get(5)?;
            let last_sync_error: Option<String> = row.get(6)?;
            let sync_status = if last_sync_error.is_some() {
                "error"
            } else if last_synced_at.is_some() {
                "synced"
            } else {
                "drift"
            };
            let raw_config: Option<String> = row.get(4)?;
            Ok(McpBindingView {
                tool: row.get(0)?,
                external_name: row.get(1)?,
                enabled: row.get::<_, i64>(2)? != 0,
                scope: row.get(3)?,
                sync_status: sync_status.into(),
                last_synced_at,
                last_sync_error,
                config_json: scrub_json(raw_config.as_deref()),
            })
        })
        .map_err(sql_err)?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row.map_err(sql_err)?);
    }
    Ok(out)
}

fn load_views(conn: &Connection) -> Result<Vec<McpServerView>> {
    all_servers(conn)?
        .into_iter()
        .map(|server| {
            Ok(McpServerView {
                bindings: binding_views(conn, &server.id)?,
                id: server.id,
                slug: server.slug,
                name: server.name,
                transport: server.transport,
                command: server.command,
                args: server.args,
                url: server.url,
                env: mask_map(&server.env),
                headers: mask_map(&server.headers),
                cwd: server.cwd,
                timeout_ms: server.timeout_ms,
                auth_configured: server
                    .auth_json
                    .as_deref()
                    .map(str::trim)
                    .is_some_and(|v| !v.is_empty() && v != "null" && v != "{}"),
                extra_json: scrub_json(server.extra_json.as_deref()),
                source: server.source,
                conflict: server.conflict,
            })
        })
        .collect()
}

pub fn global_mcp_load(profile: Option<String>) -> Result<GlobalMcpState> {
    let mut import_errors = Vec::new();
    let grok_state = match grok::load_mcp() {
        Ok(state) => Some(state),
        Err(error) => {
            import_errors.push(format!("Grok MCP import: {error}"));
            None
        }
    };
    let omp_state = match omp::mcp::omp_mcp_state(profile, None) {
        Ok(state) => Some(state),
        Err(error) => {
            import_errors.push(format!("OMP MCP import: {error}"));
            None
        }
    };
    let grok_config_path = grok_state.as_ref().map(|state| state.config_path.clone());
    let omp_user_path = omp_state.as_ref().map(|state| state.user_path.clone());
    let servers = db::with_db(|conn| {
        if let Some(state) = &grok_state {
            if let Err(error) = import_grok(conn, state) {
                import_errors.push(format!("Grok MCP catalog import: {error}"));
            }
        }
        if let Some(state) = &omp_state {
            if let Err(error) = import_omp(conn, state) {
                import_errors.push(format!("OMP MCP catalog import: {error}"));
            }
        }
        if let Err(error) = import_central(conn) {
            import_errors.push(format!("Central MCP import: {error}"));
        }
        load_views(conn)
    })?;
    let central_dir = db::with_db(|conn| {
        central_dir_from(conn).map(|dir| dir.to_string_lossy().to_string())
    })?;
    Ok(GlobalMcpState {
        servers,
        grok_config_path,
        omp_user_path,
        central_dir: Some(central_dir),
        import_errors,
    })
}

/// Change (or reset) the central MCP directory, then re-import from it.
pub fn mcp_set_central_dir(
    profile: Option<String>,
    dir: Option<String>,
) -> Result<GlobalMcpState> {
    match dir {
        Some(raw) => {
            let path = raw.trim();
            if path.is_empty() {
                return Err(err("central MCP directory cannot be empty"));
            }
            let resolved = PathBuf::from(path);
            if !resolved.is_dir() {
                return Err(err(format!("not a directory: {path}")));
            }
            db::with_db(|conn| db::set_setting(conn, CENTRAL_SETTING, path))?;
        }
        None => {
            db::with_db(|conn| {
                conn.execute(
                    "DELETE FROM app_settings WHERE key=?1",
                    params![CENTRAL_SETTING],
                )
                .map_err(|e| err(e.to_string()))?;
                Ok(())
            })?;
        }
    }
    global_mcp_load(profile)
}

pub fn global_mcp_save(profile: Option<String>, mut input: McpInput) -> Result<GlobalMcpState> {
    let name = validate_name(&input.name)?;
    let transport = normalize_transport(&input.transport)?;
    let command = normalize_optional(input.command.take());
    let url = normalize_optional(input.url.take());
    if transport == "stdio" && command.is_none() {
        return Err(err("command is required for stdio MCP servers"));
    }
    if transport != "stdio" && url.is_none() {
        return Err(err("url is required for HTTP/SSE MCP servers"));
    }
    db::with_db(|conn| {
        let now = db::now_iso();
        if let Some(id) = input.id.as_deref() {
            let existing = get_server(conn, id)?;
            let env = restore_configured(input.env, &existing.env);
            let headers = restore_configured(input.headers, &existing.headers);
            let slug = unique_slug(
                conn,
                input.slug.as_deref().unwrap_or(&existing.slug),
                Some(id),
            )?;
            let auth_json = match input.auth_json.as_deref() {
                Some(CONFIGURED) | None => existing.auth_json.clone(),
                Some(_) => restore_configured_json(input.auth_json, existing.auth_json.clone()),
            };
            let extra_json = restore_configured_json(input.extra_json, existing.extra_json);

            conn.execute(
                "UPDATE mcp_catalog SET name=?2,slug=?3,transport=?4,command=?5,args_json=?6,url=?7,env_json=?8,headers_json=?9,cwd=?10,timeout_ms=?11,auth_json=?12,extra_json=?13,source=?14,updated_at=?15 WHERE id=?1",
                params![
                    id,
                    name,
                    slug,
                    transport,
                    command,
                    json_string(&input.args)?,
                    url,
                    json_string(&env)?,
                    json_string(&headers)?,
                    normalize_optional(input.cwd),
                    input.timeout_ms.and_then(|v| i64::try_from(v).ok()),
                    auth_json,
                    extra_json,
                    input.source.unwrap_or(existing.source),
                    now,
                ],
            )
            .map_err(sql_err)?;
            conn.execute(
                "UPDATE tool_mcp_bindings SET last_synced_at=NULL,last_sync_error=NULL,updated_at=?2 WHERE mcp_id=?1",
                params![id, now],
            )
            .map_err(sql_err)?;
        } else {
            let id = db::new_id();
            let slug = unique_slug(conn, input.slug.as_deref().unwrap_or(&name), None)?;
            conn.execute(
                "INSERT INTO mcp_catalog (id,name,slug,transport,command,args_json,url,env_json,headers_json,cwd,timeout_ms,auth_json,extra_json,source,conflict,created_at,updated_at) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,NULL,?15,?15)",
                params![
                    id,
                    name,
                    slug,
                    transport,
                    command,
                    json_string(&input.args)?,
                    url,
                    json_string(&input.env)?,
                    json_string(&input.headers)?,
                    normalize_optional(input.cwd),
                    input.timeout_ms.and_then(|v| i64::try_from(v).ok()),
                    input.auth_json,
                    input.extra_json,
                    input.source.unwrap_or_else(|| "custom".into()),
                    now,
                ],
            )
            .map_err(sql_err)?;
        }
        Ok(())
    })?;
    global_mcp_load(profile)
}

pub fn global_mcp_delete(profile: Option<String>, id: String) -> Result<GlobalMcpState> {
    db::with_db(|conn| {
        let changed = conn
            .execute("DELETE FROM mcp_catalog WHERE id=?1", params![id])
            .map_err(sql_err)?;
        if changed == 0 {
            return Err(err(format!("MCP server '{id}' not found")));
        }
        Ok(())
    })?;
    global_mcp_load(profile)
}

pub fn global_mcp_set_tool_enabled(
    profile: Option<String>,
    id: String,
    tool: String,
    enabled: bool,
) -> Result<GlobalMcpState> {
    let tool = tool.trim().to_ascii_lowercase();
    if !matches!(tool.as_str(), GROK | OMP) {
        return Err(err("tool must be grok or omp"));
    }
    db::with_db(|conn| {
        let server = get_server(conn, &id)?;
        let now = db::now_iso();
        let changed = conn
            .execute(
                "UPDATE tool_mcp_bindings SET enabled=?3,last_synced_at=NULL,last_sync_error=NULL,updated_at=?4 WHERE mcp_id=?1 AND tool=?2 AND scope='user'",
                params![id, tool, enabled as i64, now],
            )
            .map_err(sql_err)?;
        if changed == 0 {
            conn.execute(
                "INSERT INTO tool_mcp_bindings (id,mcp_id,tool,external_name,enabled,scope,config_json,last_synced_at,last_sync_error,created_at,updated_at) VALUES (?1,?2,?3,?4,?5,'user',NULL,NULL,NULL,?6,?6)",
                params![db::new_id(), id, tool, server.name, enabled as i64, now],
            )
            .map_err(sql_err)?;
        }
        Ok(())
    })?;
    global_mcp_load(profile)
}

#[derive(Debug)]
struct SyncItem {
    binding_id: String,
    server: ServerRow,
    external_name: String,
    enabled: bool,
    scope: String,
    config_json: Option<String>,
}

fn sync_items(conn: &Connection, tool: &str) -> Result<Vec<SyncItem>> {
    let mut stmt = conn
        .prepare("SELECT b.id,b.external_name,b.enabled,b.scope,b.config_json,c.id,c.name,c.slug,c.transport,c.command,c.args_json,c.url,c.env_json,c.headers_json,c.cwd,c.timeout_ms,c.auth_json,c.extra_json,c.source,c.conflict FROM tool_mcp_bindings b JOIN mcp_catalog c ON c.id=b.mcp_id WHERE b.tool=?1 ORDER BY b.scope,c.name COLLATE NOCASE,c.id")
        .map_err(sql_err)?;
    let rows = stmt
        .query_map(params![tool], |row| {
            let server = ServerRow {
                id: row.get(5)?,
                name: row.get(6)?,
                slug: row.get(7)?,
                transport: row.get(8)?,
                command: row.get(9)?,
                args: parse_array(row.get(10)?),
                url: row.get(11)?,
                env: parse_map(row.get(12)?),
                headers: parse_map(row.get(13)?),
                cwd: row.get(14)?,
                timeout_ms: row
                    .get::<_, Option<i64>>(15)?
                    .and_then(|v| u64::try_from(v).ok()),
                auth_json: row.get(16)?,
                extra_json: row.get(17)?,
                source: row.get(18)?,
                conflict: row.get(19)?,
            };
            let external_name: Option<String> = row.get(1)?;
            Ok(SyncItem {
                binding_id: row.get(0)?,
                external_name: external_name.unwrap_or_else(|| server.name.clone()),
                enabled: row.get::<_, i64>(2)? != 0,
                scope: row.get(3)?,
                config_json: row.get(4)?,
                server,
            })
        })
        .map_err(sql_err)?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row.map_err(sql_err)?);
    }
    Ok(out)
}

fn config_i64(raw: Option<&str>, key: &str) -> Option<i64> {
    raw.and_then(|v| serde_json::from_str::<JsonValue>(v).ok())
        .and_then(|v| v.get(key).and_then(JsonValue::as_i64))
}

fn sync_grok(item: &SyncItem) -> Result<()> {
    let timeout_sec = item
        .server
        .timeout_ms
        .and_then(|ms| i64::try_from(ms / 1000).ok());
    grok::upsert_mcp(grok::McpUpsert {
        name: item.external_name.clone(),
        transport: item.server.transport.clone(),
        command: item.server.command.clone(),
        args: Some(item.server.args.clone()),
        url: item.server.url.clone(),
        enabled: Some(item.enabled),
        startup_timeout_sec: timeout_sec,
        tool_timeout_sec: config_i64(item.config_json.as_deref(), "tool_timeout_sec"),
        env: Some(item.server.env.clone()),
        headers: Some(item.server.headers.clone()),
    })?;
    grok::set_mcp_enabled(&item.external_name, item.enabled)?;
    Ok(())
}

fn sync_omp(profile: Option<String>, item: &SyncItem) -> Result<()> {
    if item.scope != "user" {
        return Err(err(
            "global sync cannot write an OMP project binding without a project cwd",
        ));
    }
    omp::mcp::omp_mcp_upsert(
        profile.clone(),
        None,
        item.scope.clone(),
        item.external_name.clone(),
        item.server.command.clone(),
        item.server.args.clone(),
        item.server.url.clone(),
        item.server.env.clone(),
        item.server.headers.clone(),
        item.server.timeout_ms,
    )?;
    omp::mcp::omp_mcp_toggle(
        profile,
        None,
        item.scope.clone(),
        item.external_name.clone(),
        item.enabled,
    )?;
    Ok(())
}

pub fn global_mcp_sync_tool(profile: Option<String>, tool: String) -> Result<GlobalMcpState> {
    let tool = tool.trim().to_ascii_lowercase();
    if !matches!(tool.as_str(), GROK | OMP) {
        return Err(err("tool must be grok or omp"));
    }
    let items = db::with_db(|conn| sync_items(conn, &tool))?;
    let mut duplicate_names = BTreeSet::new();
    let mut seen = BTreeSet::new();
    for item in &items {
        let key = format!(
            "{}\0{}",
            item.scope,
            item.external_name.to_ascii_lowercase()
        );
        if !seen.insert(key.clone()) {
            duplicate_names.insert(key);
        }
    }
    for item in items {
        let key = format!(
            "{}\0{}",
            item.scope,
            item.external_name.to_ascii_lowercase()
        );
        let outcome = if duplicate_names.contains(&key) {
            Err(err(format!(
                "conflicting canonical servers target the same {} name '{}'",
                tool, item.external_name
            )))
        } else if tool == GROK {
            sync_grok(&item)
        } else {
            sync_omp(profile.clone(), &item)
        };
        let now = db::now_iso();
        db::with_db(|conn| {
            match outcome {
                Ok(()) => conn
                    .execute(
                        "UPDATE tool_mcp_bindings SET last_synced_at=?2,last_sync_error=NULL,updated_at=?2 WHERE id=?1",
                        params![item.binding_id, now],
                    )
                    .map_err(sql_err)?,
                Err(error) => conn
                    .execute(
                        "UPDATE tool_mcp_bindings SET last_sync_error=?2,updated_at=?3 WHERE id=?1",
                        params![item.binding_id, error.to_string(), now],
                    )
                    .map_err(sql_err)?,
            };
            Ok(())
        })?;
    }
    global_mcp_load(profile)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn connection() -> Connection {
        let conn = Connection::open_in_memory().expect("open in-memory database");
        conn.execute_batch(
            "PRAGMA foreign_keys=ON;
             CREATE TABLE mcp_catalog (
               id TEXT PRIMARY KEY,name TEXT NOT NULL,slug TEXT NOT NULL UNIQUE,
               transport TEXT NOT NULL,command TEXT,args_json TEXT,url TEXT,
               env_json TEXT,headers_json TEXT,cwd TEXT,timeout_ms INTEGER,
               auth_json TEXT,extra_json TEXT,source TEXT,conflict TEXT,
               created_at TEXT NOT NULL,updated_at TEXT NOT NULL
             );
             CREATE TABLE tool_mcp_bindings (
               id TEXT PRIMARY KEY,mcp_id TEXT NOT NULL REFERENCES mcp_catalog(id) ON DELETE CASCADE,
               tool TEXT NOT NULL,external_name TEXT,enabled INTEGER NOT NULL DEFAULT 0,
               scope TEXT NOT NULL DEFAULT 'user',config_json TEXT,last_synced_at TEXT,
               last_sync_error TEXT,created_at TEXT NOT NULL,updated_at TEXT NOT NULL,
               UNIQUE(mcp_id,tool,scope)
             );",
        )
        .expect("create canonical MCP schema");
        conn
    }

    fn imported(source: &str, command: &str) -> ImportedServer {
        ImportedServer {
            name: "shared-server".into(),
            transport: "stdio".into(),
            command: Some(command.into()),
            args: vec!["--serve".into()],
            url: None,
            env: BTreeMap::new(),
            headers: BTreeMap::new(),
            timeout_ms: Some(30_000),
            enabled: true,
            scope: "user".into(),
            source: source.into(),
            config_json: None,
        }
    }

    #[test]
    fn import_is_idempotent_and_deduplicates_identical_cross_tool_definitions() {
        let conn = connection();
        import_one(&conn, imported(GROK, "server-bin")).unwrap();
        import_one(&conn, imported(GROK, "server-bin")).unwrap();
        import_one(&conn, imported(OMP, "server-bin")).unwrap();

        let servers: i64 = conn
            .query_row("SELECT count(*) FROM mcp_catalog", [], |row| row.get(0))
            .unwrap();
        let bindings: i64 = conn
            .query_row("SELECT count(*) FROM tool_mcp_bindings", [], |row| {
                row.get(0)
            })
            .unwrap();
        assert_eq!(servers, 1);
        assert_eq!(bindings, 2);
    }

    #[test]
    fn same_name_different_definition_is_preserved_as_conflict() {
        let conn = connection();
        import_one(&conn, imported(GROK, "first-bin")).unwrap();
        import_one(&conn, imported(OMP, "second-bin")).unwrap();

        let servers: i64 = conn
            .query_row("SELECT count(*) FROM mcp_catalog", [], |row| row.get(0))
            .unwrap();
        let conflicted: i64 = conn
            .query_row(
                "SELECT count(*) FROM mcp_catalog WHERE conflict IS NOT NULL",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(servers, 2);
        assert_eq!(conflicted, 2);
    }

    #[test]
    fn automatic_import_does_not_erase_unsynced_canonical_edits() {
        let conn = connection();
        import_one(&conn, imported(GROK, "source-bin")).unwrap();
        conn.execute("UPDATE mcp_catalog SET command='edited-bin'", [])
            .unwrap();
        conn.execute(
            "UPDATE tool_mcp_bindings SET last_synced_at=NULL WHERE tool='grok'",
            [],
        )
        .unwrap();

        import_one(&conn, imported(GROK, "source-bin")).unwrap();
        let command: String = conn
            .query_row("SELECT command FROM mcp_catalog", [], |row| row.get(0))
            .unwrap();
        let servers: i64 = conn
            .query_row("SELECT count(*) FROM mcp_catalog", [], |row| row.get(0))
            .unwrap();
        assert_eq!(command, "edited-bin");
        assert_eq!(servers, 1);
    }

    #[test]
    fn credential_markers_round_trip_without_exposure() {
        let values = BTreeMap::from([
            ("Authorization".into(), "Bearer private".into()),
            ("X-Mode".into(), "fast".into()),
        ]);
        let masked = mask_map(&values);
        assert_eq!(masked["Authorization"], CONFIGURED);
        assert_eq!(masked["X-Mode"], "fast");
        assert_eq!(restore_configured(masked, &values), values);

        let raw = r#"{"oauth":{"access_token":"private"},"mode":"fast"}"#;
        let masked_json = scrub_json(Some(raw)).unwrap();
        assert!(!masked_json.contains("private"));
        let restored = restore_configured_json(Some(masked_json), Some(raw.into())).unwrap();
        assert_eq!(
            serde_json::from_str::<JsonValue>(&restored).unwrap(),
            serde_json::from_str::<JsonValue>(raw).unwrap()
        );
    }
    #[test]
    fn guarded_global_mcp_migration_is_idempotent() {
        if std::env::var("KUNCEN_MCP_MIGRATION_TEST").as_deref() != Ok("1") {
            return;
        }

        fn canonical_counts() -> (i64, i64) {
            db::with_db(|conn| {
                let servers = conn
                    .query_row("SELECT count(*) FROM mcp_catalog", [], |row| row.get(0))
                    .map_err(sql_err)?;
                let bindings = conn
                    .query_row("SELECT count(*) FROM tool_mcp_bindings", [], |row| {
                        row.get(0)
                    })
                    .map_err(sql_err)?;
                Ok((servers, bindings))
            })
            .expect("read canonical MCP counts")
        }

        let source_servers = grok::load_mcp()
            .map(|state| state.servers.len())
            .unwrap_or_default()
            + omp::mcp::omp_mcp_state(None, None)
                .map(|state| state.servers.len())
                .unwrap_or_default();
        let before = canonical_counts();

        global_mcp_load(None).expect("first canonical MCP migration load");
        let after_first = canonical_counts();
        global_mcp_load(None).expect("second canonical MCP migration load");
        let after_second = canonical_counts();

        assert_eq!(
            after_first, after_second,
            "repeated MCP migration loads must be idempotent"
        );
        assert!(
            after_first.0 >= before.0 && after_first.1 >= before.1,
            "MCP migration must never remove canonical servers or bindings"
        );
        if source_servers > 0 {
            assert!(
                after_first.0 > 0 && after_first.1 > 0,
                "configured MCP sources must materialize into the canonical catalog"
            );
        }
    }
}
