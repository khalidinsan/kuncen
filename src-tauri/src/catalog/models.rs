use crate::adapters::{grok, omp};
use crate::core::{err, Result};
use crate::db;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet, HashMap};

const GROK: &str = "grok";
const OMP: &str = "omp";
const RUNTIME_ENDPOINT: &str = "omp://runtime";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GlobalProviderBinding {
    pub tool: String,
    pub legacy_provider_id: Option<String>,
    pub external_id: Option<String>,
    pub enabled: bool,
    pub config_json: Option<String>,
    pub status: String,
    pub last_sync_error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GlobalModelBinding {
    pub tool: String,
    pub legacy_model_id: Option<String>,
    pub external_selector: Option<String>,
    pub enabled: bool,
    pub is_default: bool,
    pub config_json: Option<String>,
    pub status: String,
    pub last_sync_error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GlobalProvider {
    pub id: String,
    pub name: String,
    pub slug: String,
    pub group_name: Option<String>,
    pub kind: String,
    pub color: Option<String>,
    pub icon: String,
    pub sort_order: i64,
    pub is_favorite: bool,
    pub base_url: Option<String>,
    pub api_backend: Option<String>,
    pub has_api_key: bool,
    pub env_key: Option<String>,
    pub auth_mode: Option<String>,
    pub notes: Option<String>,
    pub default_context_window: Option<i64>,
    pub default_temperature: Option<f64>,
    pub website: Option<String>,
    pub extra_headers_json: Option<String>,
    pub extra_json: Option<String>,
    pub bindings: Vec<GlobalProviderBinding>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GlobalModel {
    pub id: String,
    pub provider_id: String,
    pub model_id: String,
    pub display_name: Option<String>,
    pub description: Option<String>,
    pub context_window: Option<i64>,
    pub max_tokens: Option<i64>,
    pub temperature: Option<f64>,
    pub reasoning: Option<bool>,
    pub input_modes: Option<String>,
    pub thinking: Option<String>,
    pub is_custom: bool,
    pub source: String,
    pub extra_json: Option<String>,
    pub provider_name: String,
    pub provider_slug: String,
    pub bindings: Vec<GlobalModelBinding>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GlobalModelsState {
    pub providers: Vec<GlobalProvider>,
    pub models: Vec<GlobalModel>,
    pub defaults: BTreeMap<String, Option<String>>,
    pub db_path: String,
    pub errors: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GlobalProviderInput {
    pub id: Option<String>,
    pub name: String,
    pub slug: Option<String>,
    pub group_name: Option<String>,
    pub kind: Option<String>,
    pub color: Option<String>,
    pub icon: Option<String>,
    pub sort_order: Option<i64>,
    pub is_favorite: Option<bool>,
    pub base_url: Option<String>,
    pub api_backend: Option<String>,
    /// None keeps the current secret on update; an empty string clears it.
    pub api_key: Option<String>,
    pub env_key: Option<String>,
    pub auth_mode: Option<String>,
    pub notes: Option<String>,
    pub default_context_window: Option<i64>,
    pub default_temperature: Option<f64>,
    pub website: Option<String>,
    pub extra_headers_json: Option<String>,
    pub extra_json: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GlobalModelInput {
    pub id: Option<String>,
    pub provider_id: String,
    pub model_id: String,
    pub display_name: Option<String>,
    pub description: Option<String>,
    pub context_window: Option<i64>,
    pub max_tokens: Option<i64>,
    pub temperature: Option<f64>,
    pub reasoning: Option<bool>,
    pub input_modes: Option<String>,
    pub thinking: Option<String>,
    pub is_custom: Option<bool>,
    pub source: Option<String>,
    pub extra_json: Option<String>,
}

#[derive(Debug, Clone)]
struct RuntimeModel {
    provider: String,
    id: String,
    selector: String,
    name: String,
    context_window: Option<i64>,
    max_tokens: Option<i64>,
    reasoning: Option<bool>,
    thinking: Vec<String>,
    input_modes: Vec<String>,
}

fn sql_err(e: impl std::fmt::Display) -> crate::core::KuncenError {
    err(e.to_string())
}

fn now() -> String {
    db::now_iso()
}

fn nonempty(value: &str, label: &str) -> Result<String> {
    let value = value.trim();
    if value.is_empty() {
        Err(err(format!("{label} is required")))
    } else {
        Ok(value.to_string())
    }
}

fn slugify(value: &str) -> String {
    let slug = value
        .trim()
        .to_ascii_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect::<String>()
        .split('-')
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("-");
    if slug.is_empty() {
        "provider".into()
    } else {
        slug
    }
}

fn normalize_endpoint(value: Option<&str>) -> Option<String> {
    value
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.trim_end_matches('/').to_ascii_lowercase())
}

fn is_real_endpoint(value: Option<&str>) -> bool {
    normalize_endpoint(value).is_some_and(|s| s != RUNTIME_ENDPOINT)
}

fn valid_tool(tool: &str) -> Result<&str> {
    match tool.trim().to_ascii_lowercase().as_str() {
        GROK => Ok(GROK),
        OMP => Ok(OMP),
        _ => Err(err(format!("Unsupported model tool '{tool}'"))),
    }
}

fn unique_provider_slug(
    conn: &Connection,
    preferred: &str,
    exclude: Option<&str>,
) -> Result<String> {
    let base = slugify(preferred);
    let mut candidate = base.clone();
    let mut suffix = 2;
    loop {
        let found: Option<String> = conn
            .query_row(
                "SELECT id FROM catalog_providers WHERE slug=?1",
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

fn provider_binding_taken(
    conn: &Connection,
    provider_id: &str,
    tool: &str,
    legacy_id: &str,
) -> Result<bool> {
    let other: Option<String> = conn
        .query_row(
            "SELECT legacy_provider_id FROM tool_provider_bindings WHERE provider_id=?1 AND tool=?2",
            params![provider_id, tool],
            |row| row.get(0),
        )
        .optional()
        .map_err(sql_err)?;
    Ok(other.as_deref().is_some_and(|id| id != legacy_id))
}

fn find_provider_for_import(
    conn: &Connection,
    name: &str,
    slug: Option<&str>,
    endpoint: Option<&str>,
    backend: Option<&str>,
    api_key: Option<&str>,
    env_key: Option<&str>,
    tool: &str,
    legacy_id: &str,
) -> Result<Option<String>> {
    let normalized = normalize_endpoint(endpoint);
    let backend = backend
        .unwrap_or("chat_completions")
        .trim()
        .to_ascii_lowercase();
    let mut ids = Vec::new();
    if normalized
        .as_deref()
        .is_some_and(|url| url != RUNTIME_ENDPOINT)
    {
        let mut stmt = conn
            .prepare("SELECT id, base_url, api_backend, api_key, env_key FROM catalog_providers")
            .map_err(sql_err)?;
        let rows = stmt
            .query_map([], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, Option<String>>(1)?,
                    row.get::<_, Option<String>>(2)?,
                    row.get::<_, Option<String>>(3)?,
                    row.get::<_, Option<String>>(4)?,
                ))
            })
            .map_err(sql_err)?;
        for row in rows {
            let (id, url, candidate_backend, candidate_key, candidate_env) =
                row.map_err(sql_err)?;
            let credentials_conflict = candidate_key.as_deref().is_some_and(|value| {
                api_key.is_some_and(|incoming| incoming != value)
                    || env_key.is_some_and(|incoming| !incoming.is_empty())
            }) || candidate_env.as_deref().is_some_and(|value| {
                env_key.is_some_and(|incoming| incoming != value)
                    || api_key.is_some_and(|incoming| !incoming.is_empty())
            });
            if normalize_endpoint(url.as_deref()) == normalized
                && candidate_backend
                    .unwrap_or_else(|| "chat_completions".into())
                    .to_ascii_lowercase()
                    == backend
                && !credentials_conflict
            {
                ids.push(id);
            }
        }
    } else {
        let wanted = slug.map(slugify).unwrap_or_else(|| slugify(name));
        let mut stmt = conn
            .prepare("SELECT id FROM catalog_providers WHERE slug=?1 OR lower(name)=lower(?2)")
            .map_err(sql_err)?;
        let rows = stmt
            .query_map(params![wanted, name], |row| row.get(0))
            .map_err(sql_err)?;
        for row in rows {
            ids.push(row.map_err(sql_err)?);
        }
    }
    for id in ids {
        if legacy_id.starts_with("runtime:") || !provider_binding_taken(conn, &id, tool, legacy_id)?
        {
            return Ok(Some(id));
        }
    }
    Ok(None)
}

fn insert_import_provider(conn: &Connection, row: &db::ProviderRow) -> Result<String> {
    let id = db::new_id();
    let slug = unique_provider_slug(conn, row.slug.as_deref().unwrap_or(&row.name), None)?;
    let timestamp = now();
    conn.execute(
        r#"INSERT INTO catalog_providers
        (id,name,slug,group_name,kind,color,icon,sort_order,is_favorite,base_url,api_backend,
         api_key,env_key,notes,default_context_window,default_temperature,website,
         extra_headers_json,extra_json,created_at,updated_at)
        VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17,?18,?19,?20,?20)"#,
        params![
            id,
            row.name,
            slug,
            row.group_name,
            row.kind,
            row.color,
            row.icon,
            row.sort_order,
            row.is_favorite,
            row.base_url,
            row.api_backend,
            row.api_key,
            row.env_key,
            row.notes,
            row.default_context_window,
            row.default_temperature,
            row.website,
            row.extra_headers_json,
            json!({"imported_from":row.tool,"legacy_provider_id":row.id}).to_string(),
            timestamp
        ],
    )
    .map_err(sql_err)?;
    Ok(id)
}

fn merge_import_provider(conn: &Connection, id: &str, row: &db::ProviderRow) -> Result<()> {
    conn.execute(
        r#"UPDATE catalog_providers SET
        group_name=COALESCE(group_name,?2), color=COALESCE(color,?3), base_url=COALESCE(base_url,?4),
        api_backend=COALESCE(api_backend,?5), api_key=COALESCE(api_key,?6), env_key=COALESCE(env_key,?7),
        notes=COALESCE(notes,?8), default_context_window=COALESCE(default_context_window,?9),
        default_temperature=COALESCE(default_temperature,?10), website=COALESCE(website,?11),
        extra_headers_json=COALESCE(extra_headers_json,?12), updated_at=?13 WHERE id=?1"#,
        params![id,row.group_name,row.color,row.base_url,row.api_backend,row.api_key,row.env_key,row.notes,
            row.default_context_window,row.default_temperature,row.website,row.extra_headers_json,now()],
    ).map_err(sql_err)?;
    Ok(())
}

fn import_provider_binding(
    conn: &Connection,
    provider_id: &str,
    row: &db::ProviderRow,
) -> Result<()> {
    let timestamp = now();
    let config = json!({
        "slug": row.slug, "group_name": row.group_name, "kind": row.kind, "color": row.color,
        "icon": row.icon, "sort_order": row.sort_order, "is_favorite": row.is_favorite,
        "notes": row.notes, "website": row.website, "extra_headers_json": row.extra_headers_json
    })
    .to_string();
    conn.execute(
        r#"INSERT INTO tool_provider_bindings
        (id,provider_id,tool,legacy_provider_id,external_id,enabled,config_json,created_at,updated_at)
        VALUES (?1,?2,?3,?4,?5,1,?6,?7,?7)
        ON CONFLICT(provider_id,tool) DO UPDATE SET
          legacy_provider_id=COALESCE(tool_provider_bindings.legacy_provider_id,excluded.legacy_provider_id),
          external_id=COALESCE(tool_provider_bindings.external_id,excluded.external_id),
          config_json=COALESCE(tool_provider_bindings.config_json,excluded.config_json),updated_at=excluded.updated_at"#,
        params![db::new_id(),provider_id,row.tool,row.id,row.slug,config,timestamp],
    ).map_err(sql_err)?;
    Ok(())
}

fn import_legacy_model(conn: &Connection, provider_id: &str, row: &db::ModelRow) -> Result<()> {
    let existing: Option<String> = conn
        .query_row(
            "SELECT id FROM catalog_models WHERE provider_id=?1 AND model_id=?2",
            params![provider_id, row.model_id],
            |r| r.get(0),
        )
        .optional()
        .map_err(sql_err)?;
    let model_id = if let Some(id) = existing {
        conn.execute(
            r#"UPDATE catalog_models SET display_name=COALESCE(display_name,?2),description=COALESCE(description,?3),
            context_window=COALESCE(context_window,?4),max_tokens=COALESCE(max_tokens,?5),
            temperature=COALESCE(temperature,?6),reasoning=COALESCE(reasoning,?7),
            input_modes=COALESCE(input_modes,?8),thinking=COALESCE(thinking,?9),updated_at=?10 WHERE id=?1"#,
            params![id,row.display_name,row.description,row.context_window,row.max_tokens,row.temperature,
                row.reasoning.map(i64::from),row.input_modes,row.thinking,now()],
        ).map_err(sql_err)?;
        id
    } else {
        let id = db::new_id();
        let timestamp = now();
        conn.execute(
            r#"INSERT INTO catalog_models
            (id,provider_id,model_id,display_name,description,context_window,max_tokens,temperature,
             reasoning,input_modes,thinking,is_custom,source,extra_json,created_at,updated_at)
            VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?15)"#,
            params![
                id,
                provider_id,
                row.model_id,
                row.display_name,
                row.description,
                row.context_window,
                row.max_tokens,
                row.temperature,
                row.reasoning.map(i64::from),
                row.input_modes,
                row.thinking,
                row.is_custom,
                row.source,
                json!({"imported_from":row.tool,"legacy_model_id":row.id}).to_string(),
                timestamp
            ],
        )
        .map_err(sql_err)?;
        id
    };
    let selector = if row.tool == OMP {
        let provider_slug: String = conn
            .query_row(
                "SELECT slug FROM catalog_providers WHERE id=?1",
                params![provider_id],
                |r| r.get(0),
            )
            .map_err(sql_err)?;
        Some(format!("{provider_slug}/{}", row.model_id))
    } else {
        Some(row.slug.clone())
    };
    let config = json!({"slug":row.slug,"source":row.source,"is_custom":row.is_custom}).to_string();
    let timestamp = now();
    conn.execute(
        r#"INSERT INTO tool_model_bindings
        (id,model_id,tool,legacy_model_id,external_selector,enabled,is_default,config_json,created_at,updated_at)
        VALUES (?1,?2,?3,?4,?5,?6,0,?7,?8,?8)
        ON CONFLICT(model_id,tool) DO UPDATE SET
          legacy_model_id=COALESCE(tool_model_bindings.legacy_model_id,excluded.legacy_model_id),
          external_selector=COALESCE(tool_model_bindings.external_selector,excluded.external_selector),
          config_json=COALESCE(tool_model_bindings.config_json,excluded.config_json),updated_at=excluded.updated_at"#,
        params![db::new_id(),model_id,row.tool,row.id,selector,row.enabled,config,timestamp],
    ).map_err(sql_err)?;
    Ok(())
}

fn import_legacy(conn: &Connection) -> Result<()> {
    for tool in [GROK, OMP] {
        let providers = db::list_providers(conn, tool)?;
        for public_provider in providers {
            let provider = db::get_provider(conn, &public_provider.id, true)?;
            let found = find_provider_for_import(
                conn,
                &provider.name,
                provider.slug.as_deref(),
                Some(&provider.base_url),
                Some(&provider.api_backend),
                provider.api_key.as_deref(),
                provider.env_key.as_deref(),
                tool,
                &provider.id,
            )?;
            let canonical_id = match found {
                Some(id) => {
                    merge_import_provider(conn, &id, &provider)?;
                    id
                }
                None => insert_import_provider(conn, &provider)?,
            };
            import_provider_binding(conn, &canonical_id, &provider)?;
            for model in db::list_models_for_provider(conn, &provider.id)? {
                import_legacy_model(conn, &canonical_id, &model)?;
            }
        }
    }
    Ok(())
}

fn opt_i64(v: Option<&Value>) -> Option<i64> {
    v.and_then(|x| x.as_i64().or_else(|| x.as_u64().map(|n| n as i64)))
}

fn import_grok_config(conn: &Connection) -> Result<()> {
    let state = grok::load_models()?;
    let default = state.default.as_deref();
    for public_model in state.models {
        let model = grok::get_model(&public_model.slug)?;
        let existing_provider: Option<String> = conn
            .query_row(
                r#"SELECT m.provider_id FROM tool_model_bindings b
                JOIN catalog_models m ON m.id=b.model_id
                WHERE b.tool='grok' AND b.external_selector=?1 LIMIT 1"#,
                params![model.slug],
                |row| row.get(0),
            )
            .optional()
            .map_err(sql_err)?;
        let provider_id = if let Some(id) = existing_provider {
            id
        } else {
            let legacy_marker = format!("config:{}", model.provider_id);
            if let Some(id) = find_provider_for_import(
                conn,
                &model.provider_label,
                Some(&model.provider_label),
                model.base_url.as_deref(),
                model.api_backend.as_deref(),
                model.api_key.as_deref(),
                model.env_key.as_deref(),
                GROK,
                &legacy_marker,
            )? {
                id
            } else {
                let id = db::new_id();
                let slug = unique_provider_slug(conn, &model.provider_label, None)?;
                let timestamp = now();
                conn.execute(
                    r#"INSERT INTO catalog_providers
                    (id,name,slug,kind,icon,sort_order,is_favorite,base_url,api_backend,api_key,env_key,extra_json,created_at,updated_at)
                    VALUES(?1,?2,?3,'openai_compatible','server',0,0,?4,?5,?6,?7,?8,?9,?9)"#,
                    params![id,model.provider_label,slug,model.base_url,model.api_backend,model.api_key,
                        model.env_key,json!({"source":"grok-config"}).to_string(),timestamp],
                ).map_err(sql_err)?;
                id
            }
        };
        let timestamp = now();
        conn.execute(
            r#"INSERT INTO tool_provider_bindings
            (id,provider_id,tool,external_id,enabled,config_json,created_at,updated_at)
            VALUES(?1,?2,'grok',?3,1,?4,?5,?5)
            ON CONFLICT(provider_id,tool) DO UPDATE SET
              external_id=COALESCE(tool_provider_bindings.external_id,excluded.external_id),updated_at=excluded.updated_at"#,
            params![db::new_id(),provider_id,model.provider_id,json!({"source":"config.toml"}).to_string(),timestamp],
        ).map_err(sql_err)?;
        let canonical_model: Option<String> = conn
            .query_row(
                "SELECT id FROM catalog_models WHERE provider_id=?1 AND model_id=?2",
                params![provider_id, model.model.as_deref().unwrap_or(&model.slug)],
                |row| row.get(0),
            )
            .optional()
            .map_err(sql_err)?;
        let canonical_model = if let Some(id) = canonical_model {
            conn.execute(
                r#"UPDATE catalog_models SET display_name=COALESCE(display_name,?2),
                description=COALESCE(description,?3),context_window=COALESCE(context_window,?4),
                temperature=COALESCE(temperature,?5),updated_at=?6 WHERE id=?1"#,
                params![
                    id,
                    model.name,
                    model.description,
                    model.context_window,
                    model.temperature,
                    timestamp
                ],
            )
            .map_err(sql_err)?;
            id
        } else {
            let id = db::new_id();
            conn.execute(
                r#"INSERT INTO catalog_models
                (id,provider_id,model_id,display_name,description,context_window,temperature,is_custom,source,extra_json,created_at,updated_at)
                VALUES(?1,?2,?3,?4,?5,?6,?7,0,'config',?8,?9,?9)"#,
                params![id,provider_id,model.model.as_deref().unwrap_or(&model.slug),model.name,
                    model.description,model.context_window,model.temperature,json!({"source":"grok-config"}).to_string(),timestamp],
            ).map_err(sql_err)?;
            id
        };
        conn.execute(
            r#"INSERT INTO tool_model_bindings
            (id,model_id,tool,external_selector,enabled,is_default,config_json,created_at,updated_at)
            VALUES(?1,?2,'grok',?3,1,?4,?5,?6,?6)
            ON CONFLICT(model_id,tool) DO UPDATE SET external_selector=excluded.external_selector,
              enabled=1,is_default=excluded.is_default,config_json=COALESCE(tool_model_bindings.config_json,excluded.config_json),updated_at=excluded.updated_at"#,
            params![db::new_id(),canonical_model,model.slug,default==Some(model.slug.as_str()),
                json!({"slug":model.slug,"base_url":model.base_url,"api_backend":model.api_backend}).to_string(),timestamp],
        ).map_err(sql_err)?;
    }
    Ok(())
}

fn string_list(v: Option<&Value>) -> Vec<String> {
    v.and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(Value::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default()
}

fn read_omp_runtime(profile: Option<&str>) -> Result<Vec<RuntimeModel>> {
    let value: Value = omp::command::run_omp_json(profile, &["models", "--json"])?;
    Ok(value
        .get("models")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|item| {
            let id = item.get("id")?.as_str()?.to_string();
            let provider = item
                .get("provider")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            if provider.trim().is_empty() {
                return None;
            }
            Some(RuntimeModel {
                selector: item
                    .get("selector")
                    .and_then(Value::as_str)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string)
                    .unwrap_or_else(|| format!("{}/{}", slugify(&provider), id)),
                name: item
                    .get("name")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string(),
                context_window: opt_i64(item.get("contextWindow")),
                max_tokens: opt_i64(item.get("maxTokens")),
                reasoning: item.get("reasoning").and_then(Value::as_bool),
                thinking: string_list(item.get("thinking")),
                input_modes: string_list(item.get("input")),
                provider,
                id,
            })
        })
        .collect())
}

fn omp_config_value(profile: Option<&str>, key: &str) -> Result<Value> {
    let value: Value = omp::command::run_omp_json(profile, &["config", "get", key, "--json"])?;
    Ok(value.get("value").cloned().unwrap_or(Value::Null))
}

fn import_omp_runtime(
    conn: &Connection,
    runtime: &[RuntimeModel],
    enabled: &[String],
    default: Option<&str>,
) -> Result<()> {
    for model in runtime {
        let provider_slug = slugify(&model.provider);
        let legacy_id = format!("runtime:{provider_slug}");
        let provider_id = if let Some(id) = find_provider_for_import(
            conn,
            &model.provider,
            Some(&provider_slug),
            Some(RUNTIME_ENDPOINT),
            Some("chat_completions"),
            None,
            None,
            OMP,
            &legacy_id,
        )? {
            id
        } else {
            let id = db::new_id();
            let timestamp = now();
            let slug = unique_provider_slug(conn, &provider_slug, None)?;
            conn.execute(r#"INSERT INTO catalog_providers
                (id,name,slug,kind,icon,sort_order,is_favorite,base_url,api_backend,extra_json,created_at,updated_at)
                VALUES(?1,?2,?3,'openai_compatible','server',0,0,?4,'chat_completions',?5,?6,?6)"#,
                params![id,model.provider,slug,RUNTIME_ENDPOINT,json!({"source":"omp-runtime"}).to_string(),timestamp]).map_err(sql_err)?;
            id
        };
        let timestamp = now();
        conn.execute(r#"INSERT INTO tool_provider_bindings
            (id,provider_id,tool,external_id,enabled,config_json,created_at,updated_at)
            VALUES(?1,?2,'omp',?3,1,?4,?5,?5)
            ON CONFLICT(provider_id,tool) DO UPDATE SET external_id=COALESCE(tool_provider_bindings.external_id,excluded.external_id),updated_at=excluded.updated_at"#,
            params![db::new_id(),provider_id,provider_slug,json!({"source":"runtime"}).to_string(),timestamp]).map_err(sql_err)?;
        let existing: Option<String> = conn
            .query_row(
                "SELECT id FROM catalog_models WHERE provider_id=?1 AND model_id=?2",
                params![provider_id, model.id],
                |r| r.get(0),
            )
            .optional()
            .map_err(sql_err)?;
        let canonical_model_id = if let Some(id) = existing {
            conn.execute(r#"UPDATE catalog_models SET display_name=COALESCE(display_name,NULLIF(?2,'')),
                context_window=COALESCE(context_window,?3),max_tokens=COALESCE(max_tokens,?4),reasoning=COALESCE(reasoning,?5),
                input_modes=COALESCE(input_modes,?6),thinking=COALESCE(thinking,?7),updated_at=?8 WHERE id=?1"#,
                params![id,model.name,model.context_window,model.max_tokens,model.reasoning.map(i64::from),
                    serde_json::to_string(&model.input_modes).ok(),serde_json::to_string(&model.thinking).ok(),timestamp]).map_err(sql_err)?;
            id
        } else {
            let id = db::new_id();
            conn.execute(r#"INSERT INTO catalog_models
                (id,provider_id,model_id,display_name,context_window,max_tokens,reasoning,input_modes,thinking,is_custom,source,extra_json,created_at,updated_at)
                VALUES(?1,?2,?3,NULLIF(?4,''),?5,?6,?7,?8,?9,0,'runtime',?10,?11,?11)"#,
                params![id,provider_id,model.id,model.name,model.context_window,model.max_tokens,model.reasoning.map(i64::from),
                    serde_json::to_string(&model.input_modes).ok(),serde_json::to_string(&model.thinking).ok(),
                    json!({"runtime_selector":model.selector}).to_string(),timestamp]).map_err(sql_err)?;
            id
        };
        let explicit_enabled = !enabled.is_empty();
        let desired = enabled.iter().any(|selector| selector == &model.selector);
        let existing_binding: Option<(String, bool)> = conn
            .query_row(
                "SELECT id,enabled FROM tool_model_bindings WHERE model_id=?1 AND tool='omp'",
                params![canonical_model_id],
                |r| Ok((r.get(0)?, r.get::<_, i64>(1)? != 0)),
            )
            .optional()
            .map_err(sql_err)?;
        match existing_binding {
            Some((id, current)) => {
                conn.execute("UPDATE tool_model_bindings SET external_selector=?2,enabled=?3,is_default=?4,updated_at=?5 WHERE id=?1",
                    params![id,model.selector,if explicit_enabled {desired}else{current},default==Some(model.selector.as_str()),timestamp]).map_err(sql_err)?;
            }
            None => {
                conn.execute(r#"INSERT INTO tool_model_bindings
                    (id,model_id,tool,external_selector,enabled,is_default,config_json,created_at,updated_at)
                    VALUES(?1,?2,'omp',?3,?4,?5,?6,?7,?7)"#,
                    params![db::new_id(),canonical_model_id,model.selector,explicit_enabled&&desired,default==Some(model.selector.as_str()),json!({"source":"runtime"}).to_string(),timestamp]).map_err(sql_err)?;
            }
        }
    }
    Ok(())
}

fn grok_live() -> Result<(
    BTreeSet<String>,
    Option<String>,
    HashMap<String, grok::ModelConfig>,
)> {
    let state = grok::load_models()?;
    let map = state
        .models
        .into_iter()
        .map(|model| (model.slug.clone(), model))
        .collect::<HashMap<_, _>>();
    Ok((map.keys().cloned().collect(), state.default, map))
}

fn omp_live(profile: Option<&str>) -> Result<(BTreeSet<String>, Option<String>, BTreeSet<String>)> {
    let runtime: BTreeSet<String> = read_omp_runtime(profile)?
        .into_iter()
        .map(|m| m.selector)
        .collect();
    let configured: BTreeSet<String> =
        string_list(Some(&omp_config_value(profile, "enabledModels")?))
            .into_iter()
            .collect();
    // OMP treats an empty enabledModels list as "all runtime models available".
    // This is only the effective set used for drift; import never turns every
    // canonical binding on implicitly.
    let enabled = if configured.is_empty() {
        runtime.clone()
    } else {
        configured
    };
    let roles = omp_config_value(profile, "modelRoles")?;
    let default = roles
        .get("default")
        .and_then(Value::as_str)
        .map(str::to_string);
    Ok((enabled, default, runtime))
}

fn provider_bindings(conn: &Connection, provider_id: &str) -> Result<Vec<GlobalProviderBinding>> {
    let mut stmt=conn.prepare("SELECT tool,legacy_provider_id,external_id,enabled,config_json,last_sync_error FROM tool_provider_bindings WHERE provider_id=?1 ORDER BY tool").map_err(sql_err)?;
    let rows = stmt
        .query_map(params![provider_id], |r| {
            Ok(GlobalProviderBinding {
                tool: r.get(0)?,
                legacy_provider_id: r.get(1)?,
                external_id: r.get(2)?,
                enabled: r.get::<_, i64>(3)? != 0,
                config_json: r.get(4)?,
                status: "synced".into(),
                last_sync_error: r.get(5)?,
            })
        })
        .map_err(sql_err)?;
    rows.map(|r| r.map_err(sql_err)).collect()
}

fn model_bindings(conn: &Connection, model_id: &str) -> Result<Vec<GlobalModelBinding>> {
    let mut stmt=conn.prepare("SELECT tool,legacy_model_id,external_selector,enabled,is_default,config_json,last_sync_error FROM tool_model_bindings WHERE model_id=?1 ORDER BY tool").map_err(sql_err)?;
    let rows = stmt
        .query_map(params![model_id], |r| {
            Ok(GlobalModelBinding {
                tool: r.get(0)?,
                legacy_model_id: r.get(1)?,
                external_selector: r.get(2)?,
                enabled: r.get::<_, i64>(3)? != 0,
                is_default: r.get::<_, i64>(4)? != 0,
                config_json: r.get(5)?,
                status: "synced".into(),
                last_sync_error: r.get(6)?,
            })
        })
        .map_err(sql_err)?;
    rows.map(|r| r.map_err(sql_err)).collect()
}

fn assemble_state(profile: Option<&str>, mut errors: Vec<String>) -> Result<GlobalModelsState> {
    let grok_state = grok_live();
    if let Err(e) = &grok_state {
        errors.push(format!("Grok status: {e}"));
    }
    let omp_state = omp_live(profile);
    if let Err(e) = &omp_state {
        errors.push(format!("OMP status: {e}"));
    }
    let mut defaults = BTreeMap::new();
    defaults.insert(
        GROK.into(),
        grok_state.as_ref().ok().and_then(|(_, d, _)| d.clone()),
    );
    defaults.insert(
        OMP.into(),
        omp_state.as_ref().ok().and_then(|(_, d, _)| d.clone()),
    );
    let (mut providers, mut models) = db::with_db(|conn| {
        let mut providers = Vec::new();
        let mut stmt=conn.prepare(r#"SELECT id,name,slug,group_name,kind,color,icon,sort_order,is_favorite,base_url,api_backend,
            api_key,env_key,auth_mode,notes,default_context_window,default_temperature,website,extra_headers_json,extra_json
            FROM catalog_providers ORDER BY is_favorite DESC,sort_order,name COLLATE NOCASE"#).map_err(sql_err)?;
        let rows = stmt
            .query_map([], |r| {
                Ok(GlobalProvider {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    slug: r.get(2)?,
                    group_name: r.get(3)?,
                    kind: r.get(4)?,
                    color: r.get(5)?,
                    icon: r.get(6)?,
                    sort_order: r.get(7)?,
                    is_favorite: r.get::<_, i64>(8)? != 0,
                    base_url: r.get(9)?,
                    api_backend: r.get(10)?,
                    has_api_key: r
                        .get::<_, Option<String>>(11)?
                        .is_some_and(|v| !v.is_empty()),
                    env_key: r.get(12)?,
                    auth_mode: r.get(13)?,
                    notes: r.get(14)?,
                    default_context_window: r.get(15)?,
                    default_temperature: r.get(16)?,
                    website: r.get(17)?,
                    extra_headers_json: r.get(18)?,
                    extra_json: r.get(19)?,
                    bindings: Vec::new(),
                })
            })
            .map_err(sql_err)?;
        for row in rows {
            let mut p = row.map_err(sql_err)?;
            p.bindings = provider_bindings(conn, &p.id)?;
            providers.push(p);
        }
        let mut models = Vec::new();
        let mut stmt=conn.prepare(r#"SELECT m.id,m.provider_id,m.model_id,m.display_name,m.description,m.context_window,m.max_tokens,m.temperature,
            m.reasoning,m.input_modes,m.thinking,m.is_custom,m.source,m.extra_json,p.name,p.slug
            FROM catalog_models m JOIN catalog_providers p ON p.id=m.provider_id ORDER BY p.name COLLATE NOCASE,m.model_id COLLATE NOCASE"#).map_err(sql_err)?;
        let rows = stmt
            .query_map([], |r| {
                Ok(GlobalModel {
                    id: r.get(0)?,
                    provider_id: r.get(1)?,
                    model_id: r.get(2)?,
                    display_name: r.get(3)?,
                    description: r.get(4)?,
                    context_window: r.get(5)?,
                    max_tokens: r.get(6)?,
                    temperature: r.get(7)?,
                    reasoning: r.get::<_, Option<i64>>(8)?.map(|v| v != 0),
                    input_modes: r.get(9)?,
                    thinking: r.get(10)?,
                    is_custom: r.get::<_, i64>(11)? != 0,
                    source: r.get(12)?,
                    extra_json: r.get(13)?,
                    provider_name: r.get(14)?,
                    provider_slug: r.get(15)?,
                    bindings: Vec::new(),
                })
            })
            .map_err(sql_err)?;
        for row in rows {
            let mut m = row.map_err(sql_err)?;
            m.bindings = model_bindings(conn, &m.id)?;
            models.push(m);
        }
        Ok((providers, models))
    })?;
    for provider in &mut providers {
        for binding in &mut provider.bindings {
            binding.status = if binding.last_sync_error.is_some() {
                "drift"
            } else {
                "synced"
            }
            .into();
        }
    }
    for model in &mut models {
        for binding in &mut model.bindings {
            let selector = binding
                .external_selector
                .as_deref()
                .unwrap_or(&model.model_id);
            binding.status = match binding.tool.as_str() {
                GROK => match &grok_state {
                    Ok((enabled, default, live)) => {
                        if binding.enabled != enabled.contains(selector)
                            || binding.is_default != (default.as_deref() == Some(selector))
                            || binding.enabled && !live.contains_key(selector)
                        {
                            "drift"
                        } else {
                            "synced"
                        }
                    }
                    Err(_) => "unavailable",
                },
                OMP => match &omp_state {
                    Ok((enabled, default, runtime)) => {
                        if binding.enabled != enabled.contains(selector)
                            || binding.is_default != (default.as_deref() == Some(selector))
                        {
                            "drift"
                        } else if model.source == "runtime" && !runtime.contains(selector) {
                            "unavailable"
                        } else {
                            "synced"
                        }
                    }
                    Err(_) => "unavailable",
                },
                _ => "unavailable",
            }
            .into();
        }
    }
    Ok(GlobalModelsState {
        providers,
        models,
        defaults,
        db_path: db::db_path()?.display().to_string(),
        errors,
    })
}

pub fn global_models_load(profile: Option<String>) -> Result<GlobalModelsState> {
    db::init_db()?;
    db::with_db(import_legacy)?;
    db::with_db(import_grok_config)?;
    let mut errors = Vec::new();
    match read_omp_runtime(profile.as_deref()) {
        Ok(runtime) => {
            let enabled = omp_config_value(profile.as_deref(), "enabledModels")
                .map(|v| string_list(Some(&v)))
                .unwrap_or_default();
            let default = omp_config_value(profile.as_deref(), "modelRoles")
                .ok()
                .and_then(|v| v.get("default").and_then(Value::as_str).map(str::to_string));
            db::with_db(|conn| import_omp_runtime(conn, &runtime, &enabled, default.as_deref()))?;
        }
        Err(e) => errors.push(format!("OMP discovery: {e}")),
    }
    assemble_state(profile.as_deref(), errors)
}

pub fn global_models_save_provider(
    input: GlobalProviderInput,
    profile: Option<String>,
) -> Result<GlobalModelsState> {
    db::with_db(|conn| {
        let name = nonempty(&input.name, "Provider name")?;
        let existing_secret = if let Some(id) = input.id.as_deref() {
            conn.query_row(
                "SELECT api_key FROM catalog_providers WHERE id=?1",
                params![id],
                |r| r.get::<_, Option<String>>(0),
            )
            .optional()
            .map_err(sql_err)?
            .flatten()
        } else {
            None
        };
        let secret = match input.api_key {
            None => existing_secret,
            Some(value) if value.is_empty() => None,
            Some(value) => Some(value),
        };
        let id = input.id.unwrap_or_else(db::new_id);
        let slug = unique_provider_slug(conn, input.slug.as_deref().unwrap_or(&name), Some(&id))?;
        let timestamp = now();
        let changed=conn.execute(r#"UPDATE catalog_providers SET name=?2,slug=?3,group_name=?4,kind=?5,color=?6,icon=?7,sort_order=?8,is_favorite=?9,
            base_url=?10,api_backend=?11,api_key=?12,env_key=?13,auth_mode=?14,notes=?15,default_context_window=?16,default_temperature=?17,
            website=?18,extra_headers_json=?19,extra_json=?20,updated_at=?21 WHERE id=?1"#,
            params![id,name,slug,input.group_name,input.kind.as_deref().unwrap_or("openai_compatible"),input.color,input.icon.as_deref().unwrap_or("server"),input.sort_order.unwrap_or(0),input.is_favorite.unwrap_or(false),normalize_endpoint(input.base_url.as_deref()),input.api_backend,secret,input.env_key,input.auth_mode,input.notes,input.default_context_window,input.default_temperature,input.website,input.extra_headers_json,input.extra_json,timestamp]).map_err(sql_err)?;
        if changed == 0 {
            conn.execute(r#"INSERT INTO catalog_providers(id,name,slug,group_name,kind,color,icon,sort_order,is_favorite,base_url,api_backend,api_key,env_key,auth_mode,notes,default_context_window,default_temperature,website,extra_headers_json,extra_json,created_at,updated_at)
            VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17,?18,?19,?20,?21,?21)"#,params![id,name,slug,input.group_name,input.kind.as_deref().unwrap_or("openai_compatible"),input.color,input.icon.as_deref().unwrap_or("server"),input.sort_order.unwrap_or(0),input.is_favorite.unwrap_or(false),normalize_endpoint(input.base_url.as_deref()),input.api_backend,secret,input.env_key,input.auth_mode,input.notes,input.default_context_window,input.default_temperature,input.website,input.extra_headers_json,input.extra_json,timestamp]).map_err(sql_err)?;
        }
        Ok(())
    })?;
    assemble_state(profile.as_deref(), Vec::new())
}

pub fn global_models_save_model(
    input: GlobalModelInput,
    profile: Option<String>,
) -> Result<GlobalModelsState> {
    db::with_db(|conn| {
        nonempty(&input.provider_id, "Provider")?;
        nonempty(&input.model_id, "Model id")?;
        let exists: bool = conn
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM catalog_providers WHERE id=?1)",
                params![input.provider_id],
                |r| r.get(0),
            )
            .map_err(sql_err)?;
        if !exists {
            return Err(err("Canonical provider not found"));
        }
        let id = input.id.unwrap_or_else(db::new_id);
        let timestamp = now();
        let changed=conn.execute(r#"UPDATE catalog_models SET provider_id=?2,model_id=?3,display_name=?4,description=?5,context_window=?6,max_tokens=?7,temperature=?8,reasoning=?9,input_modes=?10,thinking=?11,is_custom=?12,source=?13,extra_json=?14,updated_at=?15 WHERE id=?1"#,
            params![id,input.provider_id,input.model_id,input.display_name,input.description,input.context_window,input.max_tokens,input.temperature,input.reasoning.map(i64::from),input.input_modes,input.thinking,input.is_custom.unwrap_or(true),input.source.as_deref().unwrap_or("catalog"),input.extra_json,timestamp]).map_err(sql_err)?;
        if changed == 0 {
            conn.execute(r#"INSERT INTO catalog_models(id,provider_id,model_id,display_name,description,context_window,max_tokens,temperature,reasoning,input_modes,thinking,is_custom,source,extra_json,created_at,updated_at)
            VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?15)"#,params![id,input.provider_id,input.model_id,input.display_name,input.description,input.context_window,input.max_tokens,input.temperature,input.reasoning.map(i64::from),input.input_modes,input.thinking,input.is_custom.unwrap_or(true),input.source.as_deref().unwrap_or("catalog"),input.extra_json,timestamp]).map_err(sql_err)?;
        }
        Ok(())
    })?;
    assemble_state(profile.as_deref(), Vec::new())
}

pub fn global_models_delete_provider(
    id: String,
    profile: Option<String>,
) -> Result<GlobalModelsState> {
    db::with_db(|conn| {
        let active_bindings: i64 = conn
            .query_row(
                r#"SELECT COUNT(*) FROM tool_model_bindings b
                JOIN catalog_models m ON m.id=b.model_id
                WHERE m.provider_id=?1 AND (b.enabled=1 OR b.is_default=1)"#,
                params![id],
                |r| r.get(0),
            )
            .map_err(sql_err)?;
        if active_bindings > 0 {
            return Err(err(
                "Disable this provider's models and clear their defaults before deleting it",
            ));
        }
        let models: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM catalog_models WHERE provider_id=?1",
                params![id],
                |r| r.get(0),
            )
            .map_err(sql_err)?;
        if models > 0 {
            return Err(err("Delete this provider's canonical models first"));
        }
        if conn
            .execute("DELETE FROM catalog_providers WHERE id=?1", params![id])
            .map_err(sql_err)?
            == 0
        {
            return Err(err("Canonical provider not found"));
        }
        Ok(())
    })?;
    assemble_state(profile.as_deref(), Vec::new())
}

pub fn global_models_delete_model(
    id: String,
    profile: Option<String>,
) -> Result<GlobalModelsState> {
    db::with_db(|conn| {
        let active_bindings: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM tool_model_bindings WHERE model_id=?1 AND (enabled=1 OR is_default=1)",
                params![id],
                |r| r.get(0),
            )
            .map_err(sql_err)?;
        if active_bindings > 0 {
            return Err(err(
                "Disable this model and clear it as default for every tool before deleting it",
            ));
        }
        if conn
            .execute("DELETE FROM catalog_models WHERE id=?1", params![id])
            .map_err(sql_err)?
            == 0
        {
            return Err(err("Canonical model not found"));
        }
        Ok(())
    })?;
    assemble_state(profile.as_deref(), Vec::new())
}

fn model_identity(conn: &Connection, model_id: &str) -> Result<(String, String, String)> {
    conn.query_row(
        "SELECT m.provider_id,m.model_id,p.slug FROM catalog_models m JOIN catalog_providers p ON p.id=m.provider_id WHERE m.id=?1",
        params![model_id],
        |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
    )
    .map_err(|_| err("Canonical model not found"))
}

fn ensure_provider_binding(conn: &Connection, provider_id: &str, tool: &str) -> Result<()> {
    let external_id: String = conn
        .query_row(
            "SELECT slug FROM catalog_providers WHERE id=?1",
            params![provider_id],
            |row| row.get(0),
        )
        .map_err(sql_err)?;
    let timestamp = now();
    conn.execute(
        r#"INSERT INTO tool_provider_bindings(id,provider_id,tool,external_id,enabled,created_at,updated_at)
        VALUES(?1,?2,?3,?4,1,?5,?5)
        ON CONFLICT(provider_id,tool) DO UPDATE SET enabled=1,
        external_id=COALESCE(tool_provider_bindings.external_id,excluded.external_id),updated_at=excluded.updated_at"#,
        params![db::new_id(), provider_id, tool, external_id, timestamp],
    )
    .map_err(sql_err)?;
    Ok(())
}

fn default_selector(conn: &Connection, model_id: &str, tool: &str) -> Result<String> {
    let (_, model, slug) = model_identity(conn, model_id)?;
    Ok(if tool == OMP {
        format!("{slug}/{model}")
    } else {
        slugify(&model)
    })
}

pub fn global_models_set_tool_enabled(
    model_id: String,
    tool: String,
    enabled: bool,
    profile: Option<String>,
) -> Result<GlobalModelsState> {
    let tool = valid_tool(&tool)?;
    db::with_db(|conn| {
        let (provider_id, _, _) = model_identity(conn, &model_id)?;
        ensure_provider_binding(conn, &provider_id, tool)?;
        let selector = default_selector(conn, &model_id, tool)?;
        let timestamp = now();
        conn.execute(r#"INSERT INTO tool_model_bindings(id,model_id,tool,external_selector,enabled,is_default,created_at,updated_at)
        VALUES(?1,?2,?3,?4,?5,0,?6,?6) ON CONFLICT(model_id,tool) DO UPDATE SET enabled=excluded.enabled,external_selector=COALESCE(tool_model_bindings.external_selector,excluded.external_selector),updated_at=excluded.updated_at"#,params![db::new_id(),model_id,tool,selector,enabled,timestamp]).map_err(sql_err)?;
        Ok(())
    })?;
    assemble_state(profile.as_deref(), Vec::new())
}

pub fn global_models_set_default(
    model_id: Option<String>,
    tool: String,
    profile: Option<String>,
) -> Result<GlobalModelsState> {
    let tool = valid_tool(&tool)?;
    db::with_db(|conn| {
        conn.execute(
            "UPDATE tool_model_bindings SET is_default=0,updated_at=?2 WHERE tool=?1",
            params![tool, now()],
        )
        .map_err(sql_err)?;
        if let Some(model_id) = model_id {
            let (provider_id, _, _) = model_identity(conn, &model_id)?;
            ensure_provider_binding(conn, &provider_id, tool)?;
            let selector = default_selector(conn, &model_id, tool)?;
            let timestamp = now();
            conn.execute(r#"INSERT INTO tool_model_bindings(id,model_id,tool,external_selector,enabled,is_default,created_at,updated_at)
        VALUES(?1,?2,?3,?4,1,1,?5,?5) ON CONFLICT(model_id,tool) DO UPDATE SET enabled=1,is_default=1,external_selector=COALESCE(tool_model_bindings.external_selector,excluded.external_selector),updated_at=excluded.updated_at"#,params![db::new_id(),model_id,tool,selector,timestamp]).map_err(sql_err)?;
        }
        Ok(())
    })?;
    assemble_state(profile.as_deref(), Vec::new())
}

fn json_string(config: &Option<String>, key: &str) -> Option<String> {
    config
        .as_deref()
        .and_then(|raw| serde_json::from_str::<Value>(raw).ok())
        .and_then(|v| v.get(key).and_then(Value::as_str).map(str::to_string))
}

fn materialize_tool(conn: &Connection, tool: &str) -> Result<()> {
    let mut provider_ids = HashMap::new();
    let mut stmt=conn.prepare(r#"SELECT b.id,b.provider_id,b.legacy_provider_id,b.external_id,b.config_json,p.name,p.slug,p.group_name,p.kind,p.color,p.icon,p.sort_order,p.is_favorite,p.base_url,p.api_backend,p.api_key,p.env_key,p.notes,p.default_context_window,p.default_temperature,p.website,p.extra_headers_json
        FROM tool_provider_bindings b JOIN catalog_providers p ON p.id=b.provider_id WHERE b.tool=?1"#).map_err(sql_err)?;
    let rows = stmt
        .query_map(params![tool], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, Option<String>>(2)?,
                r.get::<_, Option<String>>(3)?,
                r.get::<_, Option<String>>(4)?,
                r.get::<_, String>(5)?,
                r.get::<_, String>(6)?,
                r.get::<_, Option<String>>(7)?,
                r.get::<_, String>(8)?,
                r.get::<_, Option<String>>(9)?,
                r.get::<_, String>(10)?,
                r.get::<_, i64>(11)?,
                r.get::<_, i64>(12)? != 0,
                r.get::<_, Option<String>>(13)?,
                r.get::<_, Option<String>>(14)?,
                r.get::<_, Option<String>>(15)?,
                r.get::<_, Option<String>>(16)?,
                r.get::<_, Option<String>>(17)?,
                r.get::<_, Option<i64>>(18)?,
                r.get::<_, Option<f64>>(19)?,
                r.get::<_, Option<String>>(20)?,
                r.get::<_, Option<String>>(21)?,
            ))
        })
        .map_err(sql_err)?;
    for row in rows {
        let (
            binding_id,
            canonical_id,
            legacy_id,
            external,
            config,
            name,
            slug,
            group,
            kind,
            color,
            icon,
            sort,
            favorite,
            base,
            backend,
            key,
            env,
            notes,
            ctx,
            temp,
            website,
            headers,
        ) = row.map_err(sql_err)?;
        let base = base.unwrap_or_else(|| RUNTIME_ENDPOINT.into());
        let input = db::ProviderInput {
            id: legacy_id.clone(),
            tool: Some(tool.into()),
            name,
            slug: external.or(Some(slug)),
            group_name: group,
            kind: Some(kind),
            color,
            icon: Some(icon),
            sort_order: Some(sort),
            is_favorite: Some(favorite),
            base_url: base,
            api_backend: backend,
            api_key: key.or(None),
            env_key: env,
            notes,
            default_context_window: ctx,
            default_temperature: temp,
            website,
            extra_headers_json: headers,
        };
        let legacy = db::upsert_provider(conn, input)?;
        provider_ids.insert(canonical_id, legacy.id.clone());
        conn.execute("UPDATE tool_provider_bindings SET legacy_provider_id=?2,last_sync_error=NULL,last_synced_at=?3,updated_at=?3 WHERE id=?1",params![binding_id,legacy.id,now()]).map_err(sql_err)?;
        let _ = config;
    }
    let mut stmt=conn.prepare(r#"SELECT b.id,b.model_id,b.legacy_model_id,b.external_selector,b.enabled,b.config_json,m.provider_id,m.model_id,m.display_name,m.description,m.context_window,m.max_tokens,m.temperature,m.reasoning,m.input_modes,m.thinking,m.is_custom,m.source
        FROM tool_model_bindings b JOIN catalog_models m ON m.id=b.model_id WHERE b.tool=?1"#).map_err(sql_err)?;
    let rows = stmt
        .query_map(params![tool], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, Option<String>>(2)?,
                r.get::<_, Option<String>>(3)?,
                r.get::<_, i64>(4)? != 0,
                r.get::<_, Option<String>>(5)?,
                r.get::<_, String>(6)?,
                r.get::<_, String>(7)?,
                r.get::<_, Option<String>>(8)?,
                r.get::<_, Option<String>>(9)?,
                r.get::<_, Option<i64>>(10)?,
                r.get::<_, Option<i64>>(11)?,
                r.get::<_, Option<f64>>(12)?,
                r.get::<_, Option<i64>>(13)?.map(|v| v != 0),
                r.get::<_, Option<String>>(14)?,
                r.get::<_, Option<String>>(15)?,
                r.get::<_, i64>(16)? != 0,
                r.get::<_, String>(17)?,
            ))
        })
        .map_err(sql_err)?;
    for row in rows {
        let (
            binding_id,
            _canonical_model,
            legacy_id,
            selector,
            enabled,
            config,
            provider_id,
            model_id,
            name,
            description,
            ctx,
            max_tokens,
            temp,
            reasoning,
            input_modes,
            thinking,
            is_custom,
            source,
        ) = row.map_err(sql_err)?;
        let Some(legacy_provider) = provider_ids.get(&provider_id) else {
            return Err(err("Tool model binding has no provider binding"));
        };
        let slug = selector
            .as_deref()
            .map(|s| {
                if tool == OMP {
                    s.rsplit('/').next().unwrap_or(s)
                } else {
                    s
                }
            })
            .unwrap_or(&model_id)
            .to_string();
        let input = db::ModelInput {
            id: legacy_id,
            provider_id: legacy_provider.clone(),
            tool: Some(tool.into()),
            slug: json_string(&config, "slug").unwrap_or(slug),
            model_id,
            display_name: name,
            description,
            context_window: ctx,
            temperature: temp,
            max_tokens,
            reasoning,
            input_modes,
            thinking,
            is_custom: Some(is_custom),
            source: Some(source),
        };
        let legacy = db::upsert_model(conn, input)?;
        db::set_model_enabled(conn, &legacy.id, enabled)?;
        conn.execute("UPDATE tool_model_bindings SET legacy_model_id=?2,last_sync_error=NULL,last_synced_at=?3,updated_at=?3 WHERE id=?1",params![binding_id,legacy.id,now()]).map_err(sql_err)?;
    }
    Ok(())
}

fn selected_default(conn: &Connection, tool: &str) -> Result<Option<String>> {
    conn.query_row(
        "SELECT external_selector FROM tool_model_bindings WHERE tool=?1 AND is_default=1 LIMIT 1",
        params![tool],
        |r| r.get(0),
    )
    .optional()
    .map_err(sql_err)
    .map(|v| v.flatten())
}

pub fn global_models_sync_tool(tool: String, profile: Option<String>) -> Result<GlobalModelsState> {
    let tool = valid_tool(&tool)?;
    db::with_db(|conn| materialize_tool(conn, tool))?;
    let result: Result<()> = if tool == GROK {
        grok::force_sync_to_config()?;
        if let Some(default) = db::with_db(|conn| selected_default(conn, GROK))? {
            grok::set_defaults(Some(default), None)?;
        }
        Ok(())
    } else {
        omp::models::omp_models_sync_enabled(profile.clone())?;
        if let Some(default) = db::with_db(|conn| selected_default(conn, OMP))? {
            omp::models::omp_models_set_default(profile.clone(), default)?;
        }
        let has_custom_endpoint = db::with_db(|conn| {
            conn.query_row(r#"SELECT EXISTS(SELECT 1 FROM tool_model_bindings b JOIN catalog_models m ON m.id=b.model_id JOIN catalog_providers p ON p.id=m.provider_id WHERE b.tool='omp' AND m.is_custom=1 AND p.base_url IS NOT NULL AND p.base_url<>'' AND p.base_url<>?1)"#,params![RUNTIME_ENDPOINT],|r|r.get::<_,bool>(0)).map_err(sql_err)
        })?;
        if has_custom_endpoint {
            let yaml = omp::models::omp_models_render_yml(profile.clone())?;
            omp::models::omp_models_write_yml(profile.clone(), yaml)?;
        }
        Ok(())
    };
    if let Err(e) = result {
        db::with_db(|conn| {
            conn.execute(
                "UPDATE tool_model_bindings SET last_sync_error=?2,updated_at=?3 WHERE tool=?1",
                params![tool, e.to_string(), now()],
            )
            .map_err(sql_err)?;
            Ok(())
        })?;
        return Err(e);
    }
    assemble_state(profile.as_deref(), Vec::new())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn counts(conn: &Connection) -> Result<(i64, i64, i64, i64)> {
        let legacy_providers = conn
            .query_row("SELECT COUNT(*) FROM providers", [], |row| row.get(0))
            .map_err(sql_err)?;
        let legacy_models = conn
            .query_row("SELECT COUNT(*) FROM models", [], |row| row.get(0))
            .map_err(sql_err)?;
        let canonical_providers = conn
            .query_row("SELECT COUNT(*) FROM catalog_providers", [], |row| {
                row.get(0)
            })
            .map_err(sql_err)?;
        let canonical_models = conn
            .query_row("SELECT COUNT(*) FROM catalog_models", [], |row| row.get(0))
            .map_err(sql_err)?;
        Ok((
            legacy_providers,
            legacy_models,
            canonical_providers,
            canonical_models,
        ))
    }

    #[test]
    fn guarded_global_model_migration_is_idempotent_and_non_destructive() {
        if std::env::var("KUNCEN_MIGRATION_TEST").as_deref() != Ok("1") {
            return;
        }
        db::init_db().expect("initialize migration test database");
        let before = db::with_db(counts).expect("read pre-migration counts");
        let first = global_models_load(None).expect("first global model migration");
        let after_first = db::with_db(counts).expect("read first migration counts");
        let second = global_models_load(None).expect("second global model migration");
        let after_second = db::with_db(counts).expect("read second migration counts");

        assert_eq!((after_first.0, after_first.1), (before.0, before.1));
        assert_eq!((after_second.0, after_second.1), (before.0, before.1));
        assert!(after_first.2 > 0 && after_first.3 > 0);
        assert_eq!(
            (after_second.2, after_second.3),
            (after_first.2, after_first.3)
        );
        assert!(!first.providers.is_empty() && !first.models.is_empty());
        assert_eq!(second.providers.len(), first.providers.len());
        assert_eq!(second.models.len(), first.models.len());
        eprintln!(
            "legacy providers/models: {}/{}; canonical providers/models: {}/{}",
            before.0, before.1, after_second.2, after_second.3
        );
    }
}

