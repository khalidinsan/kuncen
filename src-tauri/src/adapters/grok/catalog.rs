//! Provider catalog: SQLite is source of truth; config.toml only mirrors enabled models.

use crate::adapters::grok::models::{
    fetch_remote_models, test_connection, ConnectionTestResult, RemoteModelsResult,
};
use crate::core::{err, paths, toml_io, Result};
use crate::db::{
    self, export_enabled_for_sync, FetchedModelIn, ModelInput, ModelRow, ProviderInput, ProviderRow,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use toml_edit::{value, Item, Table};

const META_SYNC_ACK: &str = "config_sync_ack_v1";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CatalogState {
    pub providers: Vec<ProviderRow>,
    pub models: Vec<ModelRow>,
    pub db_path: String,
    pub config_path: String,
    pub default_model: Option<String>,
    pub default_reasoning_effort: Option<String>,
    pub sync: SyncStatus,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyncStatus {
    /// synced | drift | pending_first_sync | error
    pub state: String,
    pub in_sync: bool,
    /// True until user confirms first rewrite of config.toml [model.*]
    pub needs_first_confirm: bool,
    pub sync_acknowledged: bool,
    pub db_enabled_count: usize,
    pub config_model_count: usize,
    /// Slugs enabled in DB but missing/wrong in config
    pub only_in_db: Vec<String>,
    /// Slugs present in config but not enabled in DB
    pub only_in_config: Vec<String>,
    /// Human lines like "slug: context_window 128k → 200k"
    pub field_mismatches: Vec<String>,
    pub summary: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToggleResult {
    pub model: ModelRow,
    pub config_synced: bool,
    pub needs_first_confirm: bool,
    pub message: String,
    pub catalog: CatalogState,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BulkToggleResult {
    pub changed: usize,
    pub enabled: bool,
    pub config_synced: bool,
    pub needs_first_confirm: bool,
    pub message: String,
    pub catalog: CatalogState,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyncWriteResult {
    pub wrote: bool,
    pub needs_first_confirm: bool,
    pub message: String,
    pub catalog: CatalogState,
}

fn tool() -> &'static str {
    "grok"
}

pub fn load_catalog() -> Result<CatalogState> {
    db::init_db()?;
    // One-time import from existing config.toml if DB empty
    maybe_import_from_config()?;

    db::with_db(|conn| {
        let providers = db::list_providers(conn, tool())?;
        let models = db::list_models_for_tool(conn, tool())?;
        let (default_model, default_reasoning_effort) = read_config_defaults()?;
        let sync = compute_sync_status(conn)?;
        Ok(CatalogState {
            providers,
            models,
            db_path: db::db_path()?.display().to_string(),
            config_path: paths::grok_config_toml()?.display().to_string(),
            default_model,
            default_reasoning_effort,
            sync,
        })
    })
}

fn read_config_defaults() -> Result<(Option<String>, Option<String>)> {
    let path = paths::grok_config_toml()?;
    let text = toml_io::read_text(&path)?;
    let doc = toml_io::parse_document(&text)?;
    let mut default = None;
    let mut effort = None;
    if let Some(m) = doc.get("models").and_then(|i| i.as_table()) {
        default = m.get("default").and_then(|i| i.as_str()).map(|s| s.to_string());
        effort = m
            .get("default_reasoning_effort")
            .and_then(|i| i.as_str())
            .map(|s| s.to_string());
    }
    Ok((default, effort))
}

/// If DB has no providers, import [model.*] groups from config.toml once.
fn maybe_import_from_config() -> Result<()> {
    db::with_db(|conn| {
        let existing = db::list_providers(conn, tool())?;
        if !existing.is_empty() {
            return Ok(());
        }
        // Check meta flag
        let imported: Option<String> = conn
            .query_row(
                "SELECT value FROM meta WHERE key = 'imported_config_v1'",
                [],
                |r| r.get(0),
            )
            .ok();
        if imported.is_some() {
            return Ok(());
        }

        let path = paths::grok_config_toml()?;
        let text = toml_io::read_text(&path)?;
        if text.trim().is_empty() {
            conn.execute(
                "INSERT OR REPLACE INTO meta(key,value) VALUES('imported_config_v1','1')",
                [],
            )
            .ok();
            return Ok(());
        }
        let doc = toml_io::parse_document(&text)?;
        let Some(root) = doc.get("model").and_then(|i| i.as_table()) else {
            conn.execute(
                "INSERT OR REPLACE INTO meta(key,value) VALUES('imported_config_v1','1')",
                [],
            )
            .ok();
            return Ok(());
        };

        // Group by base_url|backend|key fingerprint
        use std::collections::BTreeMap;
        #[derive(Default)]
        struct Group {
            base_url: String,
            api_backend: String,
            api_key: Option<String>,
            env_key: Option<String>,
            models: Vec<(String, String, Option<String>, Option<String>, Option<i64>)>,
            // slug, model, name, desc, ctx
        }

        let mut groups: BTreeMap<String, Group> = BTreeMap::new();
        for (slug, item) in root.iter() {
            let Some(t) = item.as_table() else { continue };
            let base_url = t
                .get("base_url")
                .and_then(|i| i.as_str())
                .unwrap_or("")
                .trim_end_matches('/')
                .to_string();
            let api_backend = t
                .get("api_backend")
                .and_then(|i| i.as_str())
                .unwrap_or("chat_completions")
                .to_string();
            let api_key = t
                .get("api_key")
                .and_then(|i| i.as_str())
                .map(|s| s.to_string());
            let env_key = t
                .get("env_key")
                .and_then(|i| i.as_str())
                .map(|s| s.to_string());
            let key_fp = api_key
                .as_ref()
                .map(|k| format!("k:{}", k.chars().rev().take(6).collect::<String>()))
                .or_else(|| env_key.as_ref().map(|e| format!("env:{e}")))
                .unwrap_or_else(|| "k:none".into());
            let gid = format!("{base_url}|{api_backend}|{key_fp}");
            let entry = groups.entry(gid).or_insert_with(|| Group {
                base_url: base_url.clone(),
                api_backend: api_backend.clone(),
                api_key: api_key.clone(),
                env_key: env_key.clone(),
                models: Vec::new(),
            });
            let model = t
                .get("model")
                .and_then(|i| i.as_str())
                .unwrap_or(slug)
                .to_string();
            let name = t
                .get("name")
                .and_then(|i| i.as_str())
                .map(|s| s.to_string());
            let desc = t
                .get("description")
                .and_then(|i| i.as_str())
                .map(|s| s.to_string());
            let ctx = t.get("context_window").and_then(|i| i.as_integer());
            entry
                .models
                .push((slug.to_string(), model, name, desc, ctx));
        }

        for (_gid, g) in groups {
            if g.base_url.is_empty() && g.models.is_empty() {
                continue;
            }
            let label = if g.base_url.contains("localhost:20127")
                || g.base_url.contains("127.0.0.1:20127")
            {
                "Local proxy :20127".to_string()
            } else if g.base_url.is_empty() {
                "Imported".to_string()
            } else {
                g.base_url
                    .trim_start_matches("https://")
                    .trim_start_matches("http://")
                    .split('/')
                    .next()
                    .unwrap_or("provider")
                    .to_string()
            };

            let is_local = g.base_url.contains("localhost") || g.base_url.contains("127.0.0.1");
            let prov = db::upsert_provider(
                conn,
                ProviderInput {
                    id: None,
                    tool: Some(tool().into()),
                    name: label,
                    slug: None,
                    group_name: Some(if is_local {
                        "Local".into()
                    } else {
                        "Imported".into()
                    }),
                    kind: Some(if is_local {
                        "proxy".into()
                    } else {
                        "openai_compatible".into()
                    }),
                    color: Some(if is_local {
                        "amber".into()
                    } else {
                        "blue".into()
                    }),
                    icon: Some(if is_local {
                        "local".into()
                    } else {
                        "server".into()
                    }),
                    sort_order: Some(0),
                    is_favorite: Some(false),
                    base_url: if g.base_url.is_empty() {
                        "http://localhost".into()
                    } else {
                        g.base_url
                    },
                    api_backend: Some(g.api_backend),
                    api_key: g.api_key,
                    env_key: g.env_key,
                    notes: Some("Imported from config.toml".into()),
                    default_context_window: None,
                    default_temperature: None,
                    website: None,
                    extra_headers_json: None,
                },
            )?;

            for (slug, model, name, desc, ctx) in g.models {
                let row = db::upsert_model(
                    conn,
                    ModelInput {
                        id: None,
                        provider_id: prov.id.clone(),
                        tool: Some(tool().into()),
                        slug: slug.clone(),
                        model_id: model,
                        display_name: name,
                        description: desc,
                        context_window: ctx,
                        temperature: None,
                        max_tokens: None,
                        reasoning: None,
                        input_modes: None,
                        thinking: None,
                        is_custom: Some(false),
                        source: Some("import".into()),
                    },
                )?;
                // Already in config → mark enabled
                db::set_model_enabled(conn, &row.id, true)?;
            }
        }

        conn.execute(
            "INSERT OR REPLACE INTO meta(key,value) VALUES('imported_config_v1','1')",
            [],
        )
        .ok();
        Ok(())
    })
}

// ── Provider CRUD ────────────────────────────────────────────────────

pub fn catalog_add_provider(input: ProviderInput) -> Result<CatalogState> {
    db::with_db(|conn| {
        let mut input = input;
        input.tool = Some(tool().into());
        input.id = None;
        db::upsert_provider(conn, input)?;
        Ok(())
    })?;
    load_catalog()
}

pub fn catalog_update_provider(input: ProviderInput) -> Result<CatalogState> {
    if input.id.is_none() {
        return Err(err("provider id required for update"));
    }
    db::with_db(|conn| {
        db::upsert_provider(conn, input)?;
        Ok(())
    })?;
    // Re-sync enabled models (credentials may have changed)
    let _ = try_sync_enabled_to_config(false)?;
    load_catalog()
}

pub fn catalog_delete_provider(id: String) -> Result<CatalogState> {
    db::with_db(|conn| {
        // Cascade deletes models
        db::delete_provider(conn, &id)?;
        Ok(())
    })?;
    let _ = try_sync_enabled_to_config(false)?;
    load_catalog()
}

// ── Models ───────────────────────────────────────────────────────────

pub fn catalog_add_custom_model(input: ModelInput) -> Result<CatalogState> {
    db::with_db(|conn| {
        let mut input = input;
        input.tool = Some(tool().into());
        input.is_custom = Some(true);
        input.source = Some("custom".into());
        input.id = None;
        // Inherit provider defaults when model overrides unset
        if input.context_window.is_none() || input.temperature.is_none() {
            if let Ok(p) = db::get_provider(conn, &input.provider_id, false) {
                if input.context_window.is_none() {
                    input.context_window = p.default_context_window;
                }
                if input.temperature.is_none() {
                    input.temperature = p.default_temperature;
                }
            }
        }
        db::upsert_model(conn, input)?;
        Ok(())
    })?;
    load_catalog()
}

pub fn catalog_update_model(input: ModelInput) -> Result<CatalogState> {
    if input.id.is_none() {
        return Err(err("model id required"));
    }
    db::with_db(|conn| {
        db::upsert_model(conn, input)?;
        Ok(())
    })?;
    let _ = try_sync_enabled_to_config(false)?;
    load_catalog()
}

pub fn catalog_delete_model(id: String) -> Result<CatalogState> {
    db::with_db(|conn| {
        db::delete_model_row(conn, &id)?;
        Ok(())
    })?;
    let _ = try_sync_enabled_to_config(false)?;
    load_catalog()
}

pub fn toggle_model(id: String, enabled: bool) -> Result<ToggleResult> {
    let model = db::with_db(|conn| db::set_model_enabled(conn, &id, enabled))?;
    let write = try_sync_enabled_to_config(false)?;
    let catalog = load_catalog()?;
    Ok(ToggleResult {
        message: if write.needs_first_confirm {
            format!(
                "{} in catalog · confirm first config sync to write config.toml",
                if enabled { "Enabled" } else { "Disabled" }
            )
        } else if enabled {
            format!("Enabled · wrote [model.{}] to config.toml", model.slug)
        } else {
            format!(
                "Disabled · removed [model.{}] from config.toml",
                model.slug
            )
        },
        model,
        config_synced: write.wrote,
        needs_first_confirm: write.needs_first_confirm,
        catalog,
    })
}

pub fn bulk_toggle_models(ids: Vec<String>, enabled: bool) -> Result<BulkToggleResult> {
    if ids.is_empty() {
        return Err(err("No models selected"));
    }
    let changed = db::with_db(|conn| db::set_models_enabled_bulk(conn, &ids, enabled))?;
    let write = try_sync_enabled_to_config(false)?;
    let catalog = load_catalog()?;
    Ok(BulkToggleResult {
        changed,
        enabled,
        config_synced: write.wrote,
        needs_first_confirm: write.needs_first_confirm,
        message: if write.needs_first_confirm {
            format!(
                "Updated {changed} model(s) in catalog · confirm first config sync to write config.toml"
            )
        } else if enabled {
            format!("Enabled {changed} model(s) · config.toml updated")
        } else {
            format!("Disabled {changed} model(s) · config.toml updated")
        },
        catalog,
    })
}

// ── Fetch / Test ─────────────────────────────────────────────────────

pub fn fetch_provider_catalog(provider_id: String) -> Result<RemoteModelsResult> {
    let (base_url, api_key) = db::with_db(|conn| {
        let p = db::get_provider(conn, &provider_id, true)?;
        Ok((p.base_url, p.api_key))
    })?;

    let result = fetch_remote_models(base_url, api_key)?;
    if result.error.is_none() && !result.models.is_empty() {
        let fetched: Vec<FetchedModelIn> = result
            .models
            .iter()
            .map(|m| FetchedModelIn {
                model_id: m.id.clone(),
                display_name: Some(m.id.clone()),
                owned_by: m.owned_by.clone(),
            })
            .collect();
        db::with_db(|conn| {
            db::merge_fetched_models(conn, &provider_id, tool(), &fetched)?;
            Ok(())
        })?;
    }
    Ok(result)
}

pub fn test_provider(provider_id: String) -> Result<ConnectionTestResult> {
    let (base_url, api_key) = db::with_db(|conn| {
        let p = db::get_provider(conn, &provider_id, true)?;
        Ok((p.base_url, p.api_key))
    })?;
    let result = test_connection(base_url, api_key)?;
    db::with_db(|conn| {
        db::set_provider_test_result(conn, &provider_id, result.ok, &result.message)?;
        Ok(())
    })?;
    Ok(result)
}

/// Dismiss sticky test status on a provider card (clears last_test_msg in DB).
pub fn clear_provider_test_status(provider_id: String) -> Result<CatalogState> {
    db::with_db(|conn| {
        db::clear_provider_test_result(conn, &provider_id)?;
        Ok(())
    })?;
    load_catalog()
}

// ── Config sync ──────────────────────────────────────────────────────

struct SyncWrite {
    wrote: bool,
    needs_first_confirm: bool,
}

fn is_sync_acknowledged(conn: &rusqlite::Connection) -> bool {
    matches!(
        db::meta_get(conn, META_SYNC_ACK).ok().flatten().as_deref(),
        Some("1") | Some("true")
    )
}

/// Compare enabled DB models vs live config.toml [model.*].
fn compute_sync_status(conn: &rusqlite::Connection) -> Result<SyncStatus> {
    let acknowledged = is_sync_acknowledged(conn);
    let enabled = export_enabled_for_sync(conn, tool())?;
    let db_slugs: BTreeSet<String> = enabled.iter().map(|m| m.slug.clone()).collect();
    let db_by_slug: BTreeMap<String, _> = enabled
        .iter()
        .map(|m| (m.slug.clone(), m.clone()))
        .collect();

    let path = paths::grok_config_toml()?;
    let text = toml_io::read_text(&path).unwrap_or_default();
    let doc = toml_io::parse_document(&text).unwrap_or_else(|_| toml_edit::DocumentMut::new());

    let mut config_slugs = BTreeSet::new();
    let mut field_mismatches = Vec::new();

    if let Some(root) = doc.get("model").and_then(|i| i.as_table()) {
        for (slug, item) in root.iter() {
            let Some(t) = item.as_table() else { continue };
            config_slugs.insert(slug.to_string());
            if let Some(dbm) = db_by_slug.get(slug) {
                let cfg_model = t.get("model").and_then(|i| i.as_str()).unwrap_or("");
                if cfg_model != dbm.model_id {
                    field_mismatches.push(format!(
                        "{slug}: model_id `{cfg_model}` ≠ `{}`",
                        dbm.model_id
                    ));
                }
                let cfg_url = t
                    .get("base_url")
                    .and_then(|i| i.as_str())
                    .unwrap_or("")
                    .trim_end_matches('/');
                let db_url = dbm.base_url.trim_end_matches('/');
                if cfg_url != db_url {
                    field_mismatches.push(format!("{slug}: base_url differs"));
                }
                let cfg_ctx = t.get("context_window").and_then(|i| i.as_integer());
                if cfg_ctx != dbm.context_window {
                    field_mismatches.push(format!(
                        "{slug}: context_window {:?} ≠ {:?}",
                        cfg_ctx, dbm.context_window
                    ));
                }
                let cfg_temp = t
                    .get("temperature")
                    .and_then(|i| i.as_float())
                    .or_else(|| t.get("temperature").and_then(|i| i.as_integer()).map(|n| n as f64));
                // float compare with small epsilon
                let temp_diff = match (cfg_temp, dbm.temperature) {
                    (Some(a), Some(b)) => (a - b).abs() > 0.0001,
                    (None, None) => false,
                    _ => true,
                };
                if temp_diff {
                    field_mismatches.push(format!(
                        "{slug}: temperature {:?} ≠ {:?}",
                        cfg_temp, dbm.temperature
                    ));
                }
            }
        }
    }

    let only_in_db: Vec<String> = db_slugs.difference(&config_slugs).cloned().collect();
    let only_in_config: Vec<String> = config_slugs.difference(&db_slugs).cloned().collect();
    let needs_first_confirm = !acknowledged
        && (!only_in_db.is_empty() || !only_in_config.is_empty() || !field_mismatches.is_empty()
            || !enabled.is_empty() && config_slugs.is_empty()
            || enabled.is_empty() && !config_slugs.is_empty());

    // After ack, still report drift if content differs
    let has_drift =
        !only_in_db.is_empty() || !only_in_config.is_empty() || !field_mismatches.is_empty();

    let (state, in_sync, summary) = if !acknowledged && (has_drift || !enabled.is_empty() || !config_slugs.is_empty()) {
        // First launch after import: catalog may already match config (imported as enabled)
        if !has_drift && !enabled.is_empty() {
            (
                "pending_first_sync".into(),
                true,
                "Catalog matches config · confirm to let Kuncen own future [model.*] rewrites".into(),
            )
        } else if has_drift {
            (
                "pending_first_sync".into(),
                false,
                format!(
                    "First sync needs confirmation · {} only in DB, {} only in config, {} field diffs",
                    only_in_db.len(),
                    only_in_config.len(),
                    field_mismatches.len()
                ),
            )
        } else {
            (
                "synced".into(),
                true,
                "In sync".into(),
            )
        }
    } else if has_drift {
        (
            "drift".into(),
            false,
            format!(
                "Drift · +{} DB / +{} config / {} field diffs",
                only_in_db.len(),
                only_in_config.len(),
                field_mismatches.len()
            ),
        )
    } else {
        ("synced".into(), true, "In sync with config.toml".into())
    };

    // Special-case: never confirmed but already identical → still pending_first_sync
    let (state, summary) = if !acknowledged && in_sync && state == "synced" {
        (
            "pending_first_sync".into(),
            "Confirm first sync so Kuncen can rewrite [model.*] safely".into(),
        )
    } else {
        (state, summary)
    };

    Ok(SyncStatus {
        state,
        in_sync,
        needs_first_confirm: !acknowledged,
        sync_acknowledged: acknowledged,
        db_enabled_count: enabled.len(),
        config_model_count: config_slugs.len(),
        only_in_db,
        only_in_config,
        field_mismatches,
        summary,
    })
}

/// Rewrite [model.*] from enabled DB rows.
/// If `force` is false and user has not acknowledged first rewrite, skip write.
fn try_sync_enabled_to_config(force: bool) -> Result<SyncWrite> {
    let ack = db::with_db(|conn| Ok(is_sync_acknowledged(conn)))?;
    if !force && !ack {
        return Ok(SyncWrite {
            wrote: false,
            needs_first_confirm: true,
        });
    }

    let enabled = db::with_db(|conn| export_enabled_for_sync(conn, tool()))?;
    let path = paths::grok_config_toml()?;
    let text = toml_io::read_text(&path)?;
    let mut doc = toml_io::parse_document(&text)?;

    // Remove entire [model] table and rebuild from enabled set.
    doc.as_table_mut().remove("model");

    if !enabled.is_empty() {
        doc["model"] = Item::Table(Table::new());
        let model_root = doc["model"]
            .as_table_mut()
            .ok_or_else(|| err("[model] not a table"))?;

        for m in &enabled {
            let mut t = Table::new();
            t["model"] = value(m.model_id.as_str());
            t["base_url"] = value(m.base_url.as_str());
            t["api_backend"] = value(m.api_backend.as_str());
            if let Some(ref n) = m.display_name {
                if !n.is_empty() {
                    t["name"] = value(n.as_str());
                }
            }
            if let Some(ref d) = m.description {
                if !d.is_empty() {
                    t["description"] = value(d.as_str());
                }
            }
            if let Some(ref k) = m.api_key {
                if !k.is_empty() {
                    t["api_key"] = value(k.as_str());
                }
            }
            if let Some(ref e) = m.env_key {
                if !e.is_empty() {
                    t["env_key"] = value(e.as_str());
                }
            }
            if let Some(cw) = m.context_window {
                t["context_window"] = value(cw);
            }
            if let Some(temp) = m.temperature {
                t["temperature"] = value(temp);
            }
            model_root.insert(m.slug.as_str(), Item::Table(t));
        }
    }

    if let Some(models) = doc.get_mut("models").and_then(|i| i.as_table_mut()) {
        if let Some(def) = models.get("default").and_then(|i| i.as_str()) {
            if !enabled.iter().any(|m| m.slug == def) {
                models.remove("default");
            }
        }
    }

    toml_io::write_document(&path, &doc)?;
    if force || !ack {
        db::with_db(|conn| db::meta_set(conn, META_SYNC_ACK, "1"))?;
    }
    Ok(SyncWrite {
        wrote: true,
        needs_first_confirm: false,
    })
}

/// User confirms Kuncen may rewrite [model.*] going forward, then write now.
pub fn confirm_first_sync() -> Result<SyncWriteResult> {
    let write = try_sync_enabled_to_config(true)?;
    let catalog = load_catalog()?;
    Ok(SyncWriteResult {
        wrote: write.wrote,
        needs_first_confirm: false,
        message: if write.wrote {
            format!(
                "First sync confirmed · wrote {} model(s) to config.toml",
                catalog.sync.db_enabled_count
            )
        } else {
            "Sync acknowledged".into()
        },
        catalog,
    })
}

/// Force rewrite config from DB (after first confirm already done, or repair drift).
pub fn force_sync_to_config() -> Result<SyncWriteResult> {
    // Ensure ack so future toggles write too
    db::with_db(|conn| db::meta_set(conn, META_SYNC_ACK, "1"))?;
    let write = try_sync_enabled_to_config(true)?;
    let catalog = load_catalog()?;
    Ok(SyncWriteResult {
        wrote: write.wrote,
        needs_first_confirm: false,
        message: if catalog.sync.in_sync {
            "Config.toml re-synced from catalog".into()
        } else {
            catalog.sync.summary.clone()
        },
        catalog,
    })
}

pub fn toggle_provider_favorite(id: String, favorite: bool) -> Result<CatalogState> {
    db::with_db(|conn| {
        db::set_provider_favorite(conn, &id, favorite)?;
        Ok(())
    })?;
    load_catalog()
}

pub fn set_defaults(default: Option<String>, effort: Option<String>) -> Result<CatalogState> {
    let path = paths::grok_config_toml()?;
    let text = toml_io::read_text(&path)?;
    let mut doc = toml_io::parse_document(&text)?;
    if doc.get("models").is_none() {
        doc["models"] = Item::Table(Table::new());
    }
    let models = doc
        .get_mut("models")
        .and_then(|i| i.as_table_mut())
        .ok_or_else(|| err("[models] not a table"))?;

    match default {
        Some(s) if !s.is_empty() => models["default"] = value(s),
        Some(_) => {
            models.remove("default");
        }
        None => {}
    }
    match effort {
        Some(s) if !s.is_empty() => models["default_reasoning_effort"] = value(s),
        Some(_) => {
            models.remove("default_reasoning_effort");
        }
        None => {}
    }
    toml_io::write_document(&path, &doc)?;
    load_catalog()
}
