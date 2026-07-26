mod adapters;
mod core;
mod db;

use adapters::grok;
use core::{ToolId, ToolInfo};
use db::{ModelInput, ProviderInput};

// ── Catalog ──────────────────────────────────────────────────────────

#[tauri::command]
fn list_tools() -> Result<Vec<ToolInfo>, String> {
    let mut tools = Vec::new();
    match grok::tool_info() {
        Ok(t) => tools.push(t),
        Err(e) => return Err(e.to_string()),
    }
    Ok(tools)
}

// ── Grok: overview ───────────────────────────────────────────────────

#[tauri::command]
fn grok_overview(run_inspect: bool) -> Result<grok::GrokOverview, String> {
    grok::load_overview(run_inspect).map_err(|e| e.to_string())
}

#[tauri::command]
fn grok_read_raw_config() -> Result<String, String> {
    grok::read_raw_config().map_err(|e| e.to_string())
}

#[tauri::command]
fn grok_write_raw_config(content: String) -> Result<(), String> {
    grok::write_raw_config(&content).map_err(|e| e.to_string())
}

// ── Grok: provider catalog (SQLite source of truth) ──────────────────

#[tauri::command]
fn grok_load_catalog() -> Result<grok::CatalogState, String> {
    grok::load_catalog().map_err(|e| e.to_string())
}

#[tauri::command]
fn grok_add_provider(input: ProviderInput) -> Result<grok::CatalogState, String> {
    grok::catalog_add_provider(input).map_err(|e| e.to_string())
}

#[tauri::command]
fn grok_update_provider_db(input: ProviderInput) -> Result<grok::CatalogState, String> {
    grok::catalog_update_provider(input).map_err(|e| e.to_string())
}

#[tauri::command]
fn grok_delete_provider(id: String) -> Result<grok::CatalogState, String> {
    grok::catalog_delete_provider(id).map_err(|e| e.to_string())
}

#[tauri::command]
fn grok_add_custom_model(input: ModelInput) -> Result<grok::CatalogState, String> {
    grok::catalog_add_custom_model(input).map_err(|e| e.to_string())
}

#[tauri::command]
fn grok_update_model_db(input: ModelInput) -> Result<grok::CatalogState, String> {
    grok::catalog_update_model(input).map_err(|e| e.to_string())
}

#[tauri::command]
fn grok_delete_model_db(id: String) -> Result<grok::CatalogState, String> {
    grok::catalog_delete_model(id).map_err(|e| e.to_string())
}

#[tauri::command]
fn grok_toggle_model(id: String, enabled: bool) -> Result<grok::ToggleResult, String> {
    grok::toggle_model(id, enabled).map_err(|e| e.to_string())
}

#[tauri::command]
fn grok_bulk_toggle_models(
    ids: Vec<String>,
    enabled: bool,
) -> Result<grok::BulkToggleResult, String> {
    grok::bulk_toggle_models(ids, enabled).map_err(|e| e.to_string())
}

#[tauri::command]
fn grok_confirm_first_sync() -> Result<grok::SyncWriteResult, String> {
    grok::confirm_first_sync().map_err(|e| e.to_string())
}

#[tauri::command]
fn grok_force_sync_to_config() -> Result<grok::SyncWriteResult, String> {
    grok::force_sync_to_config().map_err(|e| e.to_string())
}

/// Network I/O runs on a blocking pool so the UI thread stays responsive.
#[tauri::command]
async fn grok_fetch_provider_catalog(
    provider_id: String,
) -> Result<grok::RemoteModelsResult, String> {
    tauri::async_runtime::spawn_blocking(move || {
        grok::fetch_provider_catalog(provider_id).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn grok_test_provider(provider_id: String) -> Result<grok::ConnectionTestResult, String> {
    tauri::async_runtime::spawn_blocking(move || {
        grok::test_provider(provider_id).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
fn grok_clear_provider_test(provider_id: String) -> Result<grok::CatalogState, String> {
    grok::clear_provider_test_status(provider_id).map_err(|e| e.to_string())
}

#[tauri::command]
fn grok_set_catalog_defaults(
    default: Option<String>,
    effort: Option<String>,
) -> Result<grok::CatalogState, String> {
    grok::set_defaults(default, effort).map_err(|e| e.to_string())
}

#[tauri::command]
fn grok_toggle_provider_favorite(
    id: String,
    favorite: bool,
) -> Result<grok::CatalogState, String> {
    grok::toggle_provider_favorite(id, favorite).map_err(|e| e.to_string())
}

#[tauri::command]
async fn grok_test_connection(
    base_url: String,
    api_key: Option<String>,
) -> Result<grok::ConnectionTestResult, String> {
    tauri::async_runtime::spawn_blocking(move || {
        grok::test_connection(base_url, api_key).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn grok_fetch_remote_models(
    base_url: String,
    api_key: Option<String>,
) -> Result<grok::RemoteModelsResult, String> {
    tauri::async_runtime::spawn_blocking(move || {
        grok::fetch_remote_models(base_url, api_key).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

// ── Grok: MCP ────────────────────────────────────────────────────────

#[tauri::command]
fn grok_load_mcp() -> Result<grok::McpState, String> {
    grok::load_mcp().map_err(|e| e.to_string())
}

#[tauri::command]
fn grok_upsert_mcp(input: grok::McpUpsert) -> Result<grok::McpState, String> {
    grok::upsert_mcp(input).map_err(|e| e.to_string())
}

#[tauri::command]
fn grok_delete_mcp(name: String) -> Result<grok::McpState, String> {
    grok::delete_mcp(&name).map_err(|e| e.to_string())
}

#[tauri::command]
fn grok_import_mcp(name: String) -> Result<grok::McpState, String> {
    grok::import_mcp_to_config(&name).map_err(|e| e.to_string())
}

#[tauri::command]
fn grok_set_mcp_enabled(name: String, enabled: bool) -> Result<grok::McpState, String> {
    grok::set_mcp_enabled(&name, enabled).map_err(|e| e.to_string())
}

// ── Grok: UI ─────────────────────────────────────────────────────────

#[tauri::command]
fn grok_load_ui() -> Result<grok::UiPrefs, String> {
    grok::load_ui().map_err(|e| e.to_string())
}

#[tauri::command]
fn grok_save_ui(update: grok::UiPrefsUpdate) -> Result<grok::UiPrefs, String> {
    grok::save_ui(update).map_err(|e| e.to_string())
}

// ── Grok: instructions ───────────────────────────────────────────────

#[tauri::command]
fn grok_load_instructions(
    project_cwd: Option<String>,
    include_content: bool,
) -> Result<grok::InstructionsState, String> {
    grok::load_instructions(project_cwd, include_content).map_err(|e| e.to_string())
}

#[tauri::command]
fn grok_read_instruction(path: String) -> Result<grok::InstructionFile, String> {
    grok::read_instruction_file(&path).map_err(|e| e.to_string())
}

#[tauri::command]
fn grok_write_instruction(path: String, content: String) -> Result<grok::InstructionFile, String> {
    grok::write_instruction_file(&path, &content).map_err(|e| e.to_string())
}

#[tauri::command]
fn grok_create_global_rule(name: String, content: String) -> Result<grok::InstructionFile, String> {
    grok::create_global_rule(&name, &content).map_err(|e| e.to_string())
}

#[allow(dead_code)]
fn _tool_id_roundtrip(s: &str) -> Option<ToolId> {
    ToolId::from_str_loose(s)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // Ensure DB ready on launch
    let _ = db::init_db();

    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .invoke_handler(tauri::generate_handler![
            list_tools,
            grok_overview,
            grok_read_raw_config,
            grok_write_raw_config,
            grok_load_catalog,
            grok_add_provider,
            grok_update_provider_db,
            grok_delete_provider,
            grok_add_custom_model,
            grok_update_model_db,
            grok_delete_model_db,
            grok_toggle_model,
            grok_bulk_toggle_models,
            grok_confirm_first_sync,
            grok_force_sync_to_config,
            grok_fetch_provider_catalog,
            grok_test_provider,
            grok_clear_provider_test,
            grok_set_catalog_defaults,
            grok_toggle_provider_favorite,
            grok_test_connection,
            grok_fetch_remote_models,
            grok_load_mcp,
            grok_upsert_mcp,
            grok_delete_mcp,
            grok_set_mcp_enabled,
            grok_import_mcp,
            grok_load_ui,
            grok_save_ui,
            grok_load_instructions,
            grok_read_instruction,
            grok_write_instruction,
            grok_create_global_rule,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
