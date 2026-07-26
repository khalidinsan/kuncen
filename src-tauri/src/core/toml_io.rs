use super::{err, Result};
use chrono::Local;
use std::fs;
use std::path::{Path, PathBuf};
use toml_edit::DocumentMut;

/// Read a TOML file as raw text. Missing file → empty string.
pub fn read_text(path: &Path) -> Result<String> {
    if !path.exists() {
        return Ok(String::new());
    }
    Ok(fs::read_to_string(path)?)
}

/// Parse TOML preserving formatting (for surgical edits).
pub fn parse_document(text: &str) -> Result<DocumentMut> {
    if text.trim().is_empty() {
        return Ok(DocumentMut::new());
    }
    text.parse::<DocumentMut>()
        .map_err(|e| err(format!("Invalid TOML: {e}")))
}

/// Write document atomically: temp file in same dir → rename.
/// Creates a timestamped `.bak` next to the target when it already exists.
pub fn write_document(path: &Path, doc: &DocumentMut) -> Result<()> {
    write_text(path, &doc.to_string())
}

pub fn write_text(path: &Path, content: &str) -> Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }

    if path.exists() {
        let bak = backup_path(path);
        fs::copy(path, &bak)?;
    }

    let tmp = path.with_extension(format!(
        "tmp.{}",
        Local::now().format("%Y%m%d%H%M%S%3f")
    ));
    fs::write(&tmp, content)?;
    fs::rename(&tmp, path)?;
    Ok(())
}

fn backup_path(path: &Path) -> PathBuf {
    let stamp = Local::now().format("%Y%m%d-%H%M%S");
    let file_name = path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("config.toml");
    path.with_file_name(format!("{file_name}.{stamp}.bak"))
}

/// Set a dotted key path on a table, creating intermediate tables as needed.
/// Example: `set_path(doc, &["ui", "theme"], value)`.
pub fn set_path(doc: &mut DocumentMut, keys: &[&str], value: toml_edit::Item) -> Result<()> {
    if keys.is_empty() {
        return Err(err("empty key path"));
    }
    let mut item = doc.as_item_mut();
    for key in &keys[..keys.len() - 1] {
        if item.get(key).is_none() {
            item[key] = toml_edit::table();
        }
        item = item
            .get_mut(key)
            .ok_or_else(|| err(format!("failed to create table {key}")))?;
        if !item.is_table() && !item.is_inline_table() {
            *item = toml_edit::table();
        }
    }
    let last = keys[keys.len() - 1];
    item[last] = value;
    Ok(())
}

pub fn remove_table(doc: &mut DocumentMut, table_key: &str) {
    doc.as_table_mut().remove(table_key);
}
