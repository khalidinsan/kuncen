use super::{new_id, now_iso, require_nonempty};
use crate::core::{err, Result};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProviderRow {
    pub id: String,
    pub tool: String,
    pub name: String,
    /// Short code for display / search (e.g. local-proxy)
    pub slug: Option<String>,
    /// Folder-style group: Local, Work, Cloud, …
    pub group_name: Option<String>,
    /// openai_compatible | anthropic | local | proxy | custom
    pub kind: String,
    /// UI accent: blue | green | amber | rose | violet | zinc | or #hex
    pub color: Option<String>,
    /// server | openai | anthropic | grok | local | proxy | spark
    pub icon: String,
    pub sort_order: i64,
    pub is_favorite: bool,
    pub base_url: String,
    pub api_backend: String,
    pub has_api_key: bool,
    pub api_key: Option<String>,
    pub env_key: Option<String>,
    pub notes: Option<String>,
    pub default_context_window: Option<i64>,
    pub default_temperature: Option<f64>,
    pub website: Option<String>,
    /// JSON object of extra request headers
    pub extra_headers_json: Option<String>,
    pub last_tested_at: Option<String>,
    pub last_test_ok: Option<bool>,
    pub last_test_msg: Option<String>,
    pub last_fetched_at: Option<String>,
    pub model_count: i64,
    pub enabled_count: i64,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProviderInput {
    pub id: Option<String>,
    pub tool: Option<String>,
    pub name: String,
    pub slug: Option<String>,
    pub group_name: Option<String>,
    pub kind: Option<String>,
    pub color: Option<String>,
    pub icon: Option<String>,
    pub sort_order: Option<i64>,
    pub is_favorite: Option<bool>,
    pub base_url: String,
    pub api_backend: Option<String>,
    /// None = keep existing on update; Some("") = clear; Some(val) = set
    pub api_key: Option<String>,
    pub env_key: Option<String>,
    pub notes: Option<String>,
    pub default_context_window: Option<i64>,
    pub default_temperature: Option<f64>,
    pub website: Option<String>,
    pub extra_headers_json: Option<String>,
}

fn slugify(raw: &str) -> String {
    let s: String = raw
        .trim()
        .to_lowercase()
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c
            } else {
                '-'
            }
        })
        .collect();
    let s = s
        .split('-')
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join("-");
    if s.is_empty() {
        "provider".into()
    } else {
        s
    }
}

const SELECT_SQL: &str = r#"
SELECT
  p.id, p.tool, p.name,
  p.slug, p.group_name, p.kind, p.color, p.icon, p.sort_order, p.is_favorite,
  p.base_url, p.api_backend, p.api_key, p.env_key, p.notes,
  p.default_context_window, p.default_temperature, p.website, p.extra_headers_json,
  p.last_tested_at, p.last_test_ok, p.last_test_msg, p.last_fetched_at,
  (SELECT COUNT(*) FROM models m WHERE m.provider_id = p.id) AS model_count,
  (SELECT COUNT(*) FROM models m WHERE m.provider_id = p.id AND m.enabled = 1) AS enabled_count,
  p.created_at, p.updated_at
FROM providers p
"#;

fn map_provider(row: &rusqlite::Row<'_>, with_secret: bool) -> rusqlite::Result<ProviderRow> {
    let api_key: Option<String> = row.get(12)?;
    let has = api_key.as_ref().map(|s| !s.is_empty()).unwrap_or(false);
    Ok(ProviderRow {
        id: row.get(0)?,
        tool: row.get(1)?,
        name: row.get(2)?,
        slug: row.get(3)?,
        group_name: row.get(4)?,
        kind: row
            .get::<_, Option<String>>(5)?
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "openai_compatible".into()),
        color: row.get(6)?,
        icon: row
            .get::<_, Option<String>>(7)?
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "server".into()),
        sort_order: row.get::<_, Option<i64>>(8)?.unwrap_or(0),
        is_favorite: row.get::<_, Option<i64>>(9)?.unwrap_or(0) != 0,
        base_url: row.get(10)?,
        api_backend: row.get(11)?,
        has_api_key: has,
        api_key: if with_secret { api_key } else { None },
        env_key: row.get(13)?,
        notes: row.get(14)?,
        default_context_window: row.get(15)?,
        default_temperature: row.get(16)?,
        website: row.get(17)?,
        extra_headers_json: row.get(18)?,
        last_tested_at: row.get(19)?,
        last_test_ok: row.get::<_, Option<i64>>(20)?.map(|v| v != 0),
        last_test_msg: row.get(21)?,
        last_fetched_at: row.get(22)?,
        model_count: row.get(23)?,
        enabled_count: row.get(24)?,
        created_at: row.get(25)?,
        updated_at: row.get(26)?,
    })
}

pub fn list_providers(conn: &Connection, tool: &str) -> Result<Vec<ProviderRow>> {
    let mut stmt = conn
        .prepare(&format!(
            "{SELECT_SQL}
             WHERE p.tool = ?1
             ORDER BY p.is_favorite DESC, p.sort_order ASC, p.group_name COLLATE NOCASE, p.name COLLATE NOCASE"
        ))
        .map_err(|e| err(e.to_string()))?;
    let rows = stmt
        .query_map(params![tool], |r| map_provider(r, false))
        .map_err(|e| err(e.to_string()))?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row.map_err(|e| err(e.to_string()))?);
    }
    Ok(out)
}

pub fn get_provider(conn: &Connection, id: &str, with_secret: bool) -> Result<ProviderRow> {
    conn.query_row(
        &format!("{SELECT_SQL} WHERE p.id = ?1"),
        params![id],
        |r| map_provider(r, with_secret),
    )
    .map_err(|_| err(format!("Provider '{id}' not found")))
}

pub fn upsert_provider(conn: &Connection, input: ProviderInput) -> Result<ProviderRow> {
    let name = require_nonempty("name", &input.name)?;
    let base_url = require_nonempty("base_url", &input.base_url)?
        .trim_end_matches('/')
        .to_string();
    let tool = input
        .tool
        .as_deref()
        .unwrap_or("grok")
        .trim()
        .to_string();
    let api_backend = input
        .api_backend
        .as_deref()
        .unwrap_or("chat_completions")
        .to_string();
    let kind = input
        .kind
        .as_deref()
        .filter(|s| !s.is_empty())
        .unwrap_or("openai_compatible")
        .to_string();
    let icon = input
        .icon
        .as_deref()
        .filter(|s| !s.is_empty())
        .unwrap_or("server")
        .to_string();
    let group_name = input
        .group_name
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("Default")
        .to_string();
    let slug = input
        .slug
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(slugify)
        .unwrap_or_else(|| slugify(&name));
    let sort_order = input.sort_order.unwrap_or(0);
    let is_favorite = input.is_favorite.unwrap_or(false);
    let now = now_iso();

    if let Some(ref id) = input.id {
        let existing = get_provider(conn, id, true)?;
        let api_key = match &input.api_key {
            None => existing.api_key.clone(),
            Some(s) if s.is_empty() => None,
            Some(s) => Some(s.clone()),
        };
        let env_key = match &input.env_key {
            None => existing.env_key.clone(),
            Some(s) if s.is_empty() => None,
            Some(s) => Some(s.clone()),
        };
        conn.execute(
            r#"UPDATE providers SET
                name=?2, slug=?3, group_name=?4, kind=?5, color=?6, icon=?7,
                sort_order=?8, is_favorite=?9,
                base_url=?10, api_backend=?11, api_key=?12, env_key=?13, notes=?14,
                default_context_window=?15, default_temperature=?16, website=?17,
                extra_headers_json=?18, updated_at=?19
              WHERE id=?1"#,
            params![
                id,
                name,
                slug,
                group_name,
                kind,
                input.color,
                icon,
                sort_order,
                if is_favorite { 1 } else { 0 },
                base_url,
                api_backend,
                api_key,
                env_key,
                input.notes,
                input.default_context_window,
                input.default_temperature,
                input.website,
                input.extra_headers_json,
                now
            ],
        )
        .map_err(|e| err(e.to_string()))?;
        return get_provider(conn, id, false);
    }

    let id = new_id();
    let api_key = input.api_key.filter(|s| !s.is_empty());
    let env_key = input.env_key.filter(|s| !s.is_empty());
    conn.execute(
        r#"INSERT INTO providers
            (id, tool, name, slug, group_name, kind, color, icon, sort_order, is_favorite,
             base_url, api_backend, api_key, env_key, notes,
             default_context_window, default_temperature, website, extra_headers_json,
             created_at, updated_at)
           VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17,?18,?19,?20,?20)"#,
        params![
            id,
            tool,
            name,
            slug,
            group_name,
            kind,
            input.color,
            icon,
            sort_order,
            if is_favorite { 1 } else { 0 },
            base_url,
            api_backend,
            api_key,
            env_key,
            input.notes,
            input.default_context_window,
            input.default_temperature,
            input.website,
            input.extra_headers_json,
            now
        ],
    )
    .map_err(|e| err(e.to_string()))?;
    get_provider(conn, &id, false)
}

pub fn delete_provider(conn: &Connection, id: &str) -> Result<()> {
    let n = conn
        .execute("DELETE FROM providers WHERE id = ?1", params![id])
        .map_err(|e| err(e.to_string()))?;
    if n == 0 {
        return Err(err(format!("Provider '{id}' not found")));
    }
    Ok(())
}

pub fn set_provider_test_result(
    conn: &Connection,
    id: &str,
    ok: bool,
    message: &str,
) -> Result<()> {
    conn.execute(
        r#"UPDATE providers SET
            last_tested_at=?2, last_test_ok=?3, last_test_msg=?4, updated_at=?2
           WHERE id=?1"#,
        params![id, now_iso(), if ok { 1 } else { 0 }, message],
    )
    .map_err(|e| err(e.to_string()))?;
    Ok(())
}

/// Clear sticky test message (user dismissed the status chip).
pub fn clear_provider_test_result(conn: &Connection, id: &str) -> Result<()> {
    conn.execute(
        r#"UPDATE providers SET
            last_test_msg = NULL, last_test_ok = NULL, updated_at = ?2
           WHERE id = ?1"#,
        params![id, now_iso()],
    )
    .map_err(|e| err(e.to_string()))?;
    Ok(())
}

pub fn set_provider_fetched(conn: &Connection, id: &str) -> Result<()> {
    let now = now_iso();
    conn.execute(
        "UPDATE providers SET last_fetched_at=?2, updated_at=?2 WHERE id=?1",
        params![id, now],
    )
    .map_err(|e| err(e.to_string()))?;
    Ok(())
}

pub fn provider_exists(conn: &Connection, id: &str) -> Result<bool> {
    let v: Option<i64> = conn
        .query_row(
            "SELECT 1 FROM providers WHERE id = ?1",
            params![id],
            |r| r.get(0),
        )
        .optional()
        .map_err(|e| err(e.to_string()))?;
    Ok(v.is_some())
}

pub fn set_provider_favorite(conn: &Connection, id: &str, favorite: bool) -> Result<ProviderRow> {
    conn.execute(
        "UPDATE providers SET is_favorite = ?2, updated_at = ?3 WHERE id = ?1",
        params![id, if favorite { 1 } else { 0 }, now_iso()],
    )
    .map_err(|e| err(e.to_string()))?;
    get_provider(conn, id, false)
}
