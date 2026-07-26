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

    Ok(())
}
