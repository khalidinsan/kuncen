mod schema;
mod providers;
mod models;

pub use providers::*;
pub use models::*;
pub use schema::{db_path, init_db, open_db};

use crate::core::{err, Result};
use rusqlite::Connection;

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

pub fn require_nonempty(label: &str, value: &str) -> Result<String> {
    let v = value.trim().to_string();
    if v.is_empty() {
        return Err(err(format!("{label} is required")));
    }
    Ok(v)
}
