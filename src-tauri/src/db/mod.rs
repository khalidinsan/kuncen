mod schema;
mod providers;
mod models;

pub use providers::*;
pub use models::*;
pub use schema::{db_path, init_db, open_db};

use crate::core::{err, Result};
use rusqlite::{params, Connection, OptionalExtension};

pub fn with_db<T>(f: impl FnOnce(&Connection) -> Result<T>) -> Result<T> {
    let conn = open_db()?;
    f(&conn)
}

pub fn now_iso() -> String {
    chrono::Local::now().to_rfc3339()
}

pub fn new_id() -> String {
    uuid::Uuid::new_v4().to_string()
}

pub fn get_setting(conn: &Connection, key: &str) -> Result<Option<String>> {
    conn.query_row(
        "SELECT value FROM app_settings WHERE key=?1",
        params![key],
        |r| r.get(0),
    )
    .optional()
    .map_err(|e| err(e.to_string()))
}

pub fn set_setting(conn: &Connection, key: &str, value: &str) -> Result<()> {
    conn.execute(
        "INSERT INTO app_settings(key,value,updated_at) VALUES(?1,?2,?3)
         ON CONFLICT(key) DO UPDATE SET value=excluded.value,updated_at=excluded.updated_at",
        params![key, value, now_iso()],
    )
    .map_err(|e| err(e.to_string()))?;
    Ok(())
}

pub fn require_nonempty(label: &str, value: &str) -> Result<String> {
    let v = value.trim().to_string();
    if v.is_empty() {
        return Err(err(format!("{label} is required")));
    }
    Ok(v)
}
