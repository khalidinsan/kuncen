use super::{new_id, now_iso, require_nonempty};
use crate::core::{err, Result};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelRow {
    pub id: String,
    pub provider_id: String,
    pub tool: String,
    pub slug: String,
    pub model_id: String,
    pub display_name: Option<String>,
    pub description: Option<String>,
    pub context_window: Option<i64>,
    pub temperature: Option<f64>,
    pub max_tokens: Option<i64>,
    pub reasoning: Option<bool>,
    /// JSON array of input modalities, e.g. `["text","image"]`
    pub input_modes: Option<String>,
    /// JSON array of supported thinking levels
    pub thinking: Option<String>,
    pub is_custom: bool,
    pub enabled: bool,
    pub source: String,
    pub created_at: String,
    pub updated_at: String,
    // joined
    pub provider_name: Option<String>,
    pub provider_base_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelInput {
    pub id: Option<String>,
    pub provider_id: String,
    pub tool: Option<String>,
    pub slug: String,
    pub model_id: String,
    pub display_name: Option<String>,
    pub description: Option<String>,
    pub context_window: Option<i64>,
    pub temperature: Option<f64>,
    pub max_tokens: Option<i64>,
    pub reasoning: Option<bool>,
    pub input_modes: Option<String>,
    pub thinking: Option<String>,
    pub is_custom: Option<bool>,
    pub source: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FetchedModelIn {
    pub model_id: String,
    pub display_name: Option<String>,
    pub owned_by: Option<String>,
}

fn map_model(row: &rusqlite::Row<'_>) -> rusqlite::Result<ModelRow> {
    Ok(ModelRow {
        id: row.get(0)?,
        provider_id: row.get(1)?,
        tool: row.get(2)?,
        slug: row.get(3)?,
        model_id: row.get(4)?,
        display_name: row.get(5)?,
        description: row.get(6)?,
        context_window: row.get(7)?,
        temperature: row.get(8)?,
        max_tokens: row.get(9)?,
        reasoning: row.get::<_, Option<i64>>(10)?.map(|v| v != 0),
        input_modes: row.get(11)?,
        thinking: row.get(12)?,
        is_custom: row.get::<_, i64>(13)? != 0,
        enabled: row.get::<_, i64>(14)? != 0,
        source: row.get(15)?,
        created_at: row.get(16)?,
        updated_at: row.get(17)?,
        provider_name: row.get(18)?,
        provider_base_url: row.get(19)?,
    })
}

const SELECT_SQL: &str = r#"
SELECT
  m.id, m.provider_id, m.tool, m.slug, m.model_id, m.display_name, m.description,
  m.context_window, m.temperature, m.max_tokens, m.reasoning, m.input_modes, m.thinking,
  m.is_custom, m.enabled, m.source,
  m.created_at, m.updated_at,
  p.name, p.base_url
FROM models m
LEFT JOIN providers p ON p.id = m.provider_id
"#;

pub fn list_models_for_provider(conn: &Connection, provider_id: &str) -> Result<Vec<ModelRow>> {
    let mut stmt = conn
        .prepare(&format!(
            "{SELECT_SQL} WHERE m.provider_id = ?1 ORDER BY m.enabled DESC, m.model_id COLLATE NOCASE"
        ))
        .map_err(|e| err(e.to_string()))?;
    let rows = stmt
        .query_map(params![provider_id], map_model)
        .map_err(|e| err(e.to_string()))?;
    let mut out = Vec::new();
    for r in rows {
        out.push(r.map_err(|e| err(e.to_string()))?);
    }
    Ok(out)
}

pub fn list_models_for_tool(conn: &Connection, tool: &str) -> Result<Vec<ModelRow>> {
    let mut stmt = conn
        .prepare(&format!(
            "{SELECT_SQL} WHERE m.tool = ?1 ORDER BY p.name COLLATE NOCASE, m.model_id COLLATE NOCASE"
        ))
        .map_err(|e| err(e.to_string()))?;
    let rows = stmt
        .query_map(params![tool], map_model)
        .map_err(|e| err(e.to_string()))?;
    let mut out = Vec::new();
    for r in rows {
        out.push(r.map_err(|e| err(e.to_string()))?);
    }
    Ok(out)
}

pub fn list_enabled_models(conn: &Connection, tool: &str) -> Result<Vec<ModelRow>> {
    let mut stmt = conn
        .prepare(&format!(
            "{SELECT_SQL} WHERE m.tool = ?1 AND m.enabled = 1 ORDER BY m.slug"
        ))
        .map_err(|e| err(e.to_string()))?;
    let rows = stmt
        .query_map(params![tool], map_model)
        .map_err(|e| err(e.to_string()))?;
    let mut out = Vec::new();
    for r in rows {
        out.push(r.map_err(|e| err(e.to_string()))?);
    }
    Ok(out)
}

pub fn get_model_row(conn: &Connection, id: &str) -> Result<ModelRow> {
    conn.query_row(
        &format!("{SELECT_SQL} WHERE m.id = ?1"),
        params![id],
        map_model,
    )
    .map_err(|_| err(format!("Model '{id}' not found")))
}

pub fn get_model_by_slug(conn: &Connection, tool: &str, slug: &str) -> Result<Option<ModelRow>> {
    conn.query_row(
        &format!("{SELECT_SQL} WHERE m.tool = ?1 AND m.slug = ?2"),
        params![tool, slug],
        map_model,
    )
    .optional()
    .map_err(|e| err(e.to_string()))
}

fn slugify(raw: &str) -> String {
    let s: String = raw
        .trim()
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    let s = s.trim_matches('-').to_string();
    if s.is_empty() {
        "model".into()
    } else {
        s
    }
}

pub fn unique_slug(conn: &Connection, tool: &str, preferred: &str, exclude_id: Option<&str>) -> Result<String> {
    let base = slugify(preferred);
    let mut candidate = base.clone();
    let mut i = 2u32;
    loop {
        let existing: Option<String> = conn
            .query_row(
                "SELECT id FROM models WHERE tool = ?1 AND slug = ?2",
                params![tool, candidate],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| err(e.to_string()))?;
        match existing {
            None => return Ok(candidate),
            Some(id) if exclude_id == Some(id.as_str()) => return Ok(candidate),
            _ => {
                candidate = format!("{base}-{i}");
                i += 1;
            }
        }
    }
}

pub fn upsert_model(conn: &Connection, input: ModelInput) -> Result<ModelRow> {
    let provider_id = require_nonempty("provider_id", &input.provider_id)?;
    let model_id = require_nonempty("model_id", &input.model_id)?;
    let tool = input
        .tool
        .as_deref()
        .unwrap_or("grok")
        .to_string();
    let now = now_iso();
    let is_custom = input.is_custom.unwrap_or(true);
    let source = input
        .source
        .unwrap_or_else(|| if is_custom { "custom".into() } else { "fetch".into() });

    if let Some(ref id) = input.id {
        let slug = if input.slug.trim().is_empty() {
            get_model_row(conn, id)?.slug
        } else {
            unique_slug(conn, &tool, &input.slug, Some(id))?
        };
        conn.execute(
            r#"UPDATE models SET
                slug=?2, model_id=?3, display_name=?4, description=?5,
                context_window=?6, temperature=?7, max_tokens=?8, reasoning=?9,
                input_modes=?10, thinking=?11, is_custom=?12, source=?13, updated_at=?14
              WHERE id=?1"#,
            params![
                id,
                slug,
                model_id,
                input.display_name,
                input.description,
                input.context_window,
                input.temperature,
                input.max_tokens,
                input.reasoning.map(|v| if v { 1 } else { 0 }),
                input.input_modes,
                input.thinking,
                if is_custom { 1 } else { 0 },
                source,
                now
            ],
        )
        .map_err(|e| err(e.to_string()))?;
        return get_model_row(conn, id);
    }

    let preferred = if input.slug.trim().is_empty() {
        &model_id
    } else {
        input.slug.trim()
    };
    let slug = unique_slug(conn, &tool, preferred, None)?;
    let id = new_id();
    conn.execute(
        r#"INSERT INTO models
            (id, provider_id, tool, slug, model_id, display_name, description,
             context_window, temperature, max_tokens, reasoning, input_modes, thinking,
             is_custom, enabled, source, created_at, updated_at)
           VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,0,?15,?16,?16)"#,
        params![
            id,
            provider_id,
            tool,
            slug,
            model_id,
            input.display_name,
            input.description,
            input.context_window,
            input.temperature,
            input.max_tokens,
            input.reasoning.map(|v| if v { 1 } else { 0 }),
            input.input_modes,
            input.thinking,
            if is_custom { 1 } else { 0 },
            source,
            now
        ],
    )
    .map_err(|e| err(e.to_string()))?;
    get_model_row(conn, &id)
}

pub fn set_model_enabled(conn: &Connection, id: &str, enabled: bool) -> Result<ModelRow> {
    conn.execute(
        "UPDATE models SET enabled = ?2, updated_at = ?3 WHERE id = ?1",
        params![id, if enabled { 1 } else { 0 }, now_iso()],
    )
    .map_err(|e| err(e.to_string()))?;
    get_model_row(conn, id)
}

/// Bulk enable/disable. Returns how many rows changed.
pub fn set_models_enabled_bulk(
    conn: &Connection,
    ids: &[String],
    enabled: bool,
) -> Result<usize> {
    if ids.is_empty() {
        return Ok(0);
    }
    let now = now_iso();
    let flag = if enabled { 1 } else { 0 };
    let mut n = 0usize;
    for id in ids {
        let changed = conn
            .execute(
                "UPDATE models SET enabled = ?2, updated_at = ?3 WHERE id = ?1",
                params![id, flag, now],
            )
            .map_err(|e| err(e.to_string()))?;
        n += changed as usize;
    }
    Ok(n)
}

pub fn delete_model_row(conn: &Connection, id: &str) -> Result<()> {
    let n = conn
        .execute("DELETE FROM models WHERE id = ?1", params![id])
        .map_err(|e| err(e.to_string()))?;
    if n == 0 {
        return Err(err(format!("Model '{id}' not found")));
    }
    Ok(())
}

/// Upsert fetched catalog models. Does not change `enabled` on existing rows.
/// Removes non-custom, non-enabled fetched models that disappeared? — keep them for now.
pub fn merge_fetched_models(
    conn: &Connection,
    provider_id: &str,
    tool: &str,
    fetched: &[FetchedModelIn],
) -> Result<usize> {
    let now = now_iso();
    let mut added = 0usize;
    for item in fetched {
        let model_id = item.model_id.trim();
        if model_id.is_empty() {
            continue;
        }
        let existing: Option<String> = conn
            .query_row(
                "SELECT id FROM models WHERE provider_id = ?1 AND model_id = ?2",
                params![provider_id, model_id],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| err(e.to_string()))?;

        if let Some(id) = existing {
            conn.execute(
                r#"UPDATE models SET
                    display_name = COALESCE(display_name, ?2),
                    description = COALESCE(description, ?3),
                    updated_at = ?4
                  WHERE id = ?1"#,
                params![
                    id,
                    item.display_name,
                    item.owned_by,
                    now
                ],
            )
            .map_err(|e| err(e.to_string()))?;
        } else {
            let slug = unique_slug(conn, tool, model_id, None)?;
            let id = new_id();
            let display = item
                .display_name
                .clone()
                .unwrap_or_else(|| model_id.to_string());
            conn.execute(
                r#"INSERT INTO models
                    (id, provider_id, tool, slug, model_id, display_name, description,
                     is_custom, enabled, source, created_at, updated_at)
                   VALUES (?1,?2,?3,?4,?5,?6,?7,0,0,'fetch',?8,?8)"#,
                params![
                    id,
                    provider_id,
                    tool,
                    slug,
                    model_id,
                    display,
                    item.owned_by,
                    now
                ],
            )
            .map_err(|e| err(e.to_string()))?;
            added += 1;
        }
    }
    super::providers::set_provider_fetched(conn, provider_id)?;
    Ok(added)
}

/// Models enabled in DB with full provider credentials for config sync.
#[derive(Debug, Clone, Serialize)]
pub struct EnabledModelExport {
    pub slug: String,
    pub model_id: String,
    pub display_name: Option<String>,
    pub description: Option<String>,
    pub context_window: Option<i64>,
    pub temperature: Option<f64>,
    pub base_url: String,
    pub api_backend: String,
    pub api_key: Option<String>,
    pub env_key: Option<String>,
}

pub fn export_enabled_for_sync(conn: &Connection, tool: &str) -> Result<Vec<EnabledModelExport>> {
    let mut stmt = conn
        .prepare(
            r#"
            SELECT m.slug, m.model_id, m.display_name, m.description,
                   COALESCE(m.context_window, p.default_context_window),
                   COALESCE(m.temperature, p.default_temperature),
                   p.base_url, p.api_backend, p.api_key, p.env_key
            FROM models m
            JOIN providers p ON p.id = m.provider_id
            WHERE m.tool = ?1 AND m.enabled = 1
            ORDER BY m.slug
            "#,
        )
        .map_err(|e| err(e.to_string()))?;
    let rows = stmt
        .query_map(params![tool], |r| {
            Ok(EnabledModelExport {
                slug: r.get(0)?,
                model_id: r.get(1)?,
                display_name: r.get(2)?,
                description: r.get(3)?,
                context_window: r.get(4)?,
                temperature: r.get(5)?,
                base_url: r.get(6)?,
                api_backend: r.get(7)?,
                api_key: r.get(8)?,
                env_key: r.get(9)?,
            })
        })
        .map_err(|e| err(e.to_string()))?;
    let mut out = Vec::new();
    for r in rows {
        out.push(r.map_err(|e| err(e.to_string()))?);
    }
    Ok(out)
}

pub fn meta_get(conn: &Connection, key: &str) -> Result<Option<String>> {
    conn.query_row(
        "SELECT value FROM meta WHERE key = ?1",
        params![key],
        |r| r.get(0),
    )
    .optional()
    .map_err(|e| err(e.to_string()))
}

pub fn meta_set(conn: &Connection, key: &str, value: &str) -> Result<()> {
    conn.execute(
        "INSERT OR REPLACE INTO meta(key, value) VALUES(?1, ?2)",
        params![key, value],
    )
    .map_err(|e| err(e.to_string()))?;
    Ok(())
}
