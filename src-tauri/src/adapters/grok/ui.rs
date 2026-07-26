use crate::core::{err, paths, toml_io, Result};
use serde::{Deserialize, Serialize};
use toml_edit::{value, Item, Table};

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct UiPrefs {
    pub theme: Option<String>,
    pub yolo: Option<bool>,
    pub compact_mode: Option<bool>,
    pub permission_mode: Option<String>,
    pub simple_mode: Option<bool>,
    pub vim_mode: Option<bool>,
    pub screen_mode: Option<String>,
    pub max_thoughts_width: Option<i64>,
    pub show_thinking_blocks: Option<bool>,
    pub config_path: String,
}

fn table_str(t: &Table, key: &str) -> Option<String> {
    t.get(key)
        .and_then(|i| i.as_str())
        .map(|s| s.to_string())
}

fn table_bool(t: &Table, key: &str) -> Option<bool> {
    t.get(key).and_then(|i| i.as_bool())
}

fn table_i64(t: &Table, key: &str) -> Option<i64> {
    t.get(key).and_then(|i| i.as_integer())
}

pub fn load_ui() -> Result<UiPrefs> {
    let path = paths::grok_config_toml()?;
    let text = toml_io::read_text(&path)?;
    let doc = toml_io::parse_document(&text)?;

    let mut prefs = UiPrefs {
        config_path: path.display().to_string(),
        ..Default::default()
    };

    if let Some(ui) = doc.get("ui").and_then(|i| i.as_table()) {
        prefs.theme = table_str(ui, "theme");
        prefs.yolo = table_bool(ui, "yolo");
        prefs.compact_mode = table_bool(ui, "compact_mode");
        prefs.permission_mode = table_str(ui, "permission_mode");
        prefs.simple_mode = table_bool(ui, "simple_mode");
        prefs.vim_mode = table_bool(ui, "vim_mode");
        prefs.screen_mode = table_str(ui, "screen_mode");
        prefs.max_thoughts_width = table_i64(ui, "max_thoughts_width");
        prefs.show_thinking_blocks = table_bool(ui, "show_thinking_blocks");
    }

    Ok(prefs)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UiPrefsUpdate {
    pub theme: Option<String>,
    pub yolo: Option<bool>,
    pub compact_mode: Option<bool>,
    pub permission_mode: Option<String>,
    pub simple_mode: Option<bool>,
    pub vim_mode: Option<bool>,
    pub screen_mode: Option<String>,
    pub max_thoughts_width: Option<i64>,
    pub show_thinking_blocks: Option<bool>,
}

pub fn save_ui(update: UiPrefsUpdate) -> Result<UiPrefs> {
    let path = paths::grok_config_toml()?;
    let text = toml_io::read_text(&path)?;
    let mut doc = toml_io::parse_document(&text)?;

    if doc.get("ui").is_none() {
        doc["ui"] = Item::Table(Table::new());
    }
    let ui = doc
        .get_mut("ui")
        .and_then(|i| i.as_table_mut())
        .ok_or_else(|| err("[ui] is not a table"))?;

    if let Some(v) = update.theme {
        if v.is_empty() {
            ui.remove("theme");
        } else {
            ui["theme"] = value(v);
        }
    }
    if let Some(v) = update.yolo {
        ui["yolo"] = value(v);
    }
    if let Some(v) = update.compact_mode {
        ui["compact_mode"] = value(v);
    }
    if let Some(v) = update.permission_mode {
        if v.is_empty() {
            ui.remove("permission_mode");
        } else {
            ui["permission_mode"] = value(v);
        }
    }
    if let Some(v) = update.simple_mode {
        ui["simple_mode"] = value(v);
    }
    if let Some(v) = update.vim_mode {
        ui["vim_mode"] = value(v);
    }
    if let Some(v) = update.screen_mode {
        if v.is_empty() {
            ui.remove("screen_mode");
        } else {
            ui["screen_mode"] = value(v);
        }
    }
    if let Some(v) = update.max_thoughts_width {
        ui["max_thoughts_width"] = value(v);
    }
    if let Some(v) = update.show_thinking_blocks {
        ui["show_thinking_blocks"] = value(v);
    }

    toml_io::write_document(&path, &doc)?;
    load_ui()
}
