use crate::core::{err, paths, Result};
use rusqlite::Connection;
use std::path::PathBuf;

/// `~/.kuncen/kuncen.db` (or `$KUNCEN_HOME/kuncen.db`)
pub fn db_path() -> Result<PathBuf> {
    if let Ok(v) = std::env::var("KUNCEN_HOME") {
        let p = PathBuf::from(v);
        if !p.as_os_str().is_empty() {
            return Ok(p.join("kuncen.db"));
        }
    }
    let home = dirs::home_dir().ok_or_else(|| err("Could not resolve home directory"))?;
    Ok(home.join(".kuncen").join("kuncen.db"))
}

pub fn open_db() -> Result<Connection> {
    let path = db_path()?;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let conn = Connection::open(&path).map_err(|e| err(format!("sqlite open: {e}")))?;
    conn.execute_batch(
        "PRAGMA foreign_keys = ON;
         PRAGMA journal_mode = WAL;",
    )
    .map_err(|e| err(format!("sqlite pragma: {e}")))?;
    init_schema(&conn)?;
    migrate(&conn)?;
    Ok(conn)
}

pub fn init_db() -> Result<PathBuf> {
    let path = db_path()?;
    let _ = open_db()?;
    Ok(path)
}

fn init_schema(conn: &Connection) -> Result<()> {
    conn.execute_batch(
        r#"
        CREATE TABLE IF NOT EXISTS providers (
            id              TEXT PRIMARY KEY,
            tool            TEXT NOT NULL DEFAULT 'grok',
            name            TEXT NOT NULL,
            base_url        TEXT NOT NULL,
            api_backend     TEXT NOT NULL DEFAULT 'chat_completions',
            api_key         TEXT,
            env_key         TEXT,
            notes           TEXT,
            last_tested_at  TEXT,
            last_test_ok    INTEGER,
            last_test_msg   TEXT,
            last_fetched_at TEXT,
            created_at      TEXT NOT NULL,
            updated_at      TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS models (
            id               TEXT PRIMARY KEY,
            provider_id      TEXT NOT NULL REFERENCES providers(id) ON DELETE CASCADE,
            tool             TEXT NOT NULL DEFAULT 'grok',
            slug             TEXT NOT NULL,
            model_id         TEXT NOT NULL,
            display_name     TEXT,
            description      TEXT,
            context_window   INTEGER,
            temperature      REAL,
            is_custom        INTEGER NOT NULL DEFAULT 0,
            enabled          INTEGER NOT NULL DEFAULT 0,
            source           TEXT NOT NULL DEFAULT 'fetch',
            created_at       TEXT NOT NULL,
            updated_at       TEXT NOT NULL,
            UNIQUE(tool, slug)
        );

        CREATE INDEX IF NOT EXISTS idx_models_provider ON models(provider_id);
        CREATE INDEX IF NOT EXISTS idx_models_enabled ON models(tool, enabled);

        CREATE TABLE IF NOT EXISTS meta (
            key   TEXT PRIMARY KEY,
            value TEXT NOT NULL
        );

        -- Canonical provider/model catalog shared by every CLI adapter.
        CREATE TABLE IF NOT EXISTS catalog_providers (
            id TEXT PRIMARY KEY, name TEXT NOT NULL, slug TEXT NOT NULL UNIQUE,
            group_name TEXT, kind TEXT NOT NULL DEFAULT 'openai_compatible',
            color TEXT, icon TEXT NOT NULL DEFAULT 'server',
            sort_order INTEGER NOT NULL DEFAULT 0, is_favorite INTEGER NOT NULL DEFAULT 0,
            base_url TEXT, api_backend TEXT, api_key TEXT, env_key TEXT, auth_mode TEXT,
            notes TEXT, default_context_window INTEGER, default_temperature REAL,
            website TEXT, extra_headers_json TEXT, extra_json TEXT,
            created_at TEXT NOT NULL, updated_at TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS catalog_models (
            id TEXT PRIMARY KEY,
            provider_id TEXT NOT NULL REFERENCES catalog_providers(id) ON DELETE CASCADE,
            model_id TEXT NOT NULL, display_name TEXT, description TEXT,
            context_window INTEGER, max_tokens INTEGER, temperature REAL, reasoning INTEGER,
            input_modes TEXT, thinking TEXT, is_custom INTEGER NOT NULL DEFAULT 0,
            source TEXT NOT NULL DEFAULT 'catalog', extra_json TEXT,
            created_at TEXT NOT NULL, updated_at TEXT NOT NULL,
            UNIQUE(provider_id, model_id)
        );

        CREATE TABLE IF NOT EXISTS tool_provider_bindings (
            id TEXT PRIMARY KEY,
            provider_id TEXT NOT NULL REFERENCES catalog_providers(id) ON DELETE CASCADE,
            tool TEXT NOT NULL, legacy_provider_id TEXT, external_id TEXT,
            enabled INTEGER NOT NULL DEFAULT 1, config_json TEXT,
            last_synced_at TEXT, last_sync_error TEXT,
            created_at TEXT NOT NULL, updated_at TEXT NOT NULL,
            UNIQUE(provider_id, tool)
        );

        CREATE TABLE IF NOT EXISTS tool_model_bindings (
            id TEXT PRIMARY KEY,
            model_id TEXT NOT NULL REFERENCES catalog_models(id) ON DELETE CASCADE,
            tool TEXT NOT NULL, legacy_model_id TEXT, external_selector TEXT,
            enabled INTEGER NOT NULL DEFAULT 0, is_default INTEGER NOT NULL DEFAULT 0,
            config_json TEXT, last_synced_at TEXT, last_sync_error TEXT,
            created_at TEXT NOT NULL, updated_at TEXT NOT NULL,
            UNIQUE(model_id, tool)
        );

        -- Canonical MCP catalog shared by every CLI adapter.
        CREATE TABLE IF NOT EXISTS mcp_catalog (
            id TEXT PRIMARY KEY, name TEXT NOT NULL, slug TEXT NOT NULL UNIQUE,
            transport TEXT NOT NULL, command TEXT, args_json TEXT, url TEXT,
            env_json TEXT, headers_json TEXT, cwd TEXT, timeout_ms INTEGER,
            auth_json TEXT, extra_json TEXT, source TEXT, conflict TEXT,
            created_at TEXT NOT NULL, updated_at TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS tool_mcp_bindings (
            id TEXT PRIMARY KEY,
            mcp_id TEXT NOT NULL REFERENCES mcp_catalog(id) ON DELETE CASCADE,
            tool TEXT NOT NULL, external_name TEXT, enabled INTEGER NOT NULL DEFAULT 0,
            scope TEXT NOT NULL DEFAULT 'user', config_json TEXT,
            last_synced_at TEXT, last_sync_error TEXT,
            created_at TEXT NOT NULL, updated_at TEXT NOT NULL,
            UNIQUE(mcp_id, tool, scope)
        );

        CREATE INDEX IF NOT EXISTS idx_catalog_models_provider ON catalog_models(provider_id);
        CREATE INDEX IF NOT EXISTS idx_tool_model_bindings_tool ON tool_model_bindings(tool, enabled);
        CREATE INDEX IF NOT EXISTS idx_tool_mcp_bindings_tool ON tool_mcp_bindings(tool, enabled);

        -- App-level settings (e.g. configurable central MCP directory).
        CREATE TABLE IF NOT EXISTS app_settings (
            key        TEXT PRIMARY KEY,
            value      TEXT NOT NULL,
            updated_at TEXT NOT NULL
        );
        "#,
    )
    .map_err(|e| err(format!("sqlite schema: {e}")))?;

    let _ = paths::grok_home();
    Ok(())
}

/// Additive migrations for existing installs.
fn migrate(conn: &Connection) -> Result<()> {
    // Provider metadata for UI grouping / identity
    let provider_cols: &[(&str, &str)] = &[
        ("slug", "TEXT"),
        ("group_name", "TEXT"),
        ("kind", "TEXT NOT NULL DEFAULT 'openai_compatible'"),
        ("color", "TEXT"),
        ("icon", "TEXT NOT NULL DEFAULT 'server'"),
        ("sort_order", "INTEGER NOT NULL DEFAULT 0"),
        ("is_favorite", "INTEGER NOT NULL DEFAULT 0"),
        ("default_context_window", "INTEGER"),
        ("default_temperature", "REAL"),
        ("website", "TEXT"),
        ("extra_headers_json", "TEXT"),
    ];
    for (col, ty) in provider_cols {
        let sql = format!("ALTER TABLE providers ADD COLUMN {col} {ty}");
        // Ignore "duplicate column" errors
        let _ = conn.execute_batch(&sql);
    }

    // Backfill slug from name where null
    let _ = conn.execute_batch(
        r#"
        UPDATE providers
        SET slug = lower(replace(replace(replace(name, ' ', '-'), ':', ''), '/', '-'))
        WHERE slug IS NULL OR slug = '';

        UPDATE providers SET group_name = 'Default' WHERE group_name IS NULL OR group_name = '';
        UPDATE providers SET kind = 'openai_compatible' WHERE kind IS NULL OR kind = '';
        UPDATE providers SET icon = 'server' WHERE icon IS NULL OR icon = '';
        "#,
    );

    // Shared model metadata columns used by any CLI adapter (Grok, OMP, …).
    let model_cols: &[(&str, &str)] = &[
        ("max_tokens", "INTEGER"),
        ("reasoning", "INTEGER"),
        ("input_modes", "TEXT"), // JSON array of input modalities, e.g. ["text","image"]
        ("thinking", "TEXT"),    // JSON array of supported thinking levels
    ];
    for (col, ty) in model_cols {
        let sql = format!("ALTER TABLE models ADD COLUMN {col} {ty}");
        let _ = conn.execute_batch(&sql);
    }

    Ok(())
}
