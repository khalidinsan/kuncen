mod adapters;
mod core;
mod db;
mod catalog;

use adapters::{grok, omp};
use core::{ToolId, ToolInfo};
use db::{ModelInput, ModelRow, ProviderInput};
use std::collections::BTreeMap;

// ── Catalog ──────────────────────────────────────────────────────────

#[tauri::command]
fn list_tools() -> Result<Vec<ToolInfo>, String> {
    let mut tools = Vec::new();
    // One adapter failing must not take the whole tool list down.
    for adapter in [grok::tool_info, omp::tool_info] {
        match adapter() {
            Ok(t) => tools.push(t),
            Err(e) => eprintln!("list_tools: adapter error: {e}"),
        }
    }
    Ok(tools)
}

// ── OMP: overview ────────────────────────────────────────────────────

#[tauri::command]
fn omp_overview(profile: Option<String>) -> Result<omp::OmpOverview, String> {
    omp::load_overview(profile).map_err(|e| e.to_string())
}

// ── OMP: settings (omp config bridge) ────────────────────────────────

#[tauri::command]
fn omp_settings_list(profile: Option<String>) -> Result<Vec<omp::SettingRow>, String> {
    omp::settings::list_settings(profile).map_err(|e| e.to_string())
}

#[tauri::command]
fn omp_settings_get(
    profile: Option<String>,
    key: String,
) -> Result<omp::SettingValue, String> {
    omp::settings::get_setting(profile, key).map_err(|e| e.to_string())
}

#[tauri::command]
fn omp_settings_set(
    profile: Option<String>,
    key: String,
    value: String,
) -> Result<omp::SettingValue, String> {
    omp::settings::set_setting(profile, key, value).map_err(|e| e.to_string())
}

#[tauri::command]
fn omp_settings_reset(
    profile: Option<String>,
    key: String,
) -> Result<omp::SettingValue, String> {
    omp::settings::reset_setting(profile, key).map_err(|e| e.to_string())
}

// ── OMP: models & catalog ────────────────────────────────────────────

#[tauri::command]
fn omp_models(profile: Option<String>) -> omp::OmpModelsState {
    omp::models::omp_models(profile)
}

#[tauri::command]
fn omp_models_import(profile: Option<String>) -> Result<omp::OmpModelsState, String> {
    omp::models::omp_models_import(profile).map_err(|e| e.to_string())
}

#[tauri::command]
fn omp_models_save_provider(
    profile: Option<String>,
    input: ProviderInput,
) -> Result<omp::OmpModelsState, String> {
    omp::models::omp_models_save_provider(profile, input).map_err(|e| e.to_string())
}

#[tauri::command]
fn omp_models_delete_provider(
    profile: Option<String>,
    id: String,
) -> Result<omp::OmpModelsState, String> {
    omp::models::omp_models_delete_provider(profile, id).map_err(|e| e.to_string())
}

#[tauri::command]
fn omp_models_save_model(
    profile: Option<String>,
    input: ModelInput,
) -> Result<ModelRow, String> {
    omp::models::omp_models_save_model(profile, input).map_err(|e| e.to_string())
}

#[tauri::command]
fn omp_models_delete_model(
    profile: Option<String>,
    id: String,
) -> Result<omp::OmpModelsState, String> {
    omp::models::omp_models_delete_model(profile, id).map_err(|e| e.to_string())
}

#[tauri::command]
fn omp_models_toggle(
    profile: Option<String>,
    id: String,
    enabled: bool,
) -> Result<omp::OmpModelsState, String> {
    omp::models::omp_models_toggle(profile, id, enabled).map_err(|e| e.to_string())
}

#[tauri::command]
fn omp_models_set_default(
    profile: Option<String>,
    selector: String,
) -> Result<String, String> {
    omp::models::omp_models_set_default(profile, selector).map_err(|e| e.to_string())
}

#[tauri::command]
fn omp_models_sync_enabled(profile: Option<String>) -> Result<omp::OmpModelsState, String> {
    omp::models::omp_models_sync_enabled(profile).map_err(|e| e.to_string())
}

#[tauri::command]
fn omp_models_read_yml(profile: Option<String>) -> Result<String, String> {
    omp::models::omp_models_read_yml(profile).map_err(|e| e.to_string())
}

#[tauri::command]
fn omp_models_write_yml(profile: Option<String>, content: String) -> Result<(), String> {
    omp::models::omp_models_write_yml(profile, content).map_err(|e| e.to_string())
}

#[tauri::command]
fn omp_models_render_yml(profile: Option<String>) -> Result<String, String> {
    omp::models::omp_models_render_yml(profile).map_err(|e| e.to_string())
}

// ── OMP: MCP ─────────────────────────────────────────────────────────

#[tauri::command]
fn omp_mcp_state(
    profile: Option<String>,
    cwd: Option<String>,
) -> Result<omp::McpState, String> {
    omp::mcp::omp_mcp_state(profile, cwd).map_err(|e| e.to_string())
}

#[tauri::command]
fn omp_mcp_upsert(
    profile: Option<String>,
    cwd: Option<String>,
    scope: String,
    name: String,
    cmd: Option<String>,
    args: Vec<String>,
    url: Option<String>,
    env: BTreeMap<String, String>,
    headers: BTreeMap<String, String>,
    timeout_ms: Option<u64>,
) -> Result<omp::McpState, String> {
    omp::mcp::omp_mcp_upsert(profile, cwd, scope, name, cmd, args, url, env, headers, timeout_ms)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn omp_mcp_toggle(
    profile: Option<String>,
    cwd: Option<String>,
    scope: String,
    name: String,
    enabled: bool,
) -> Result<omp::McpState, String> {
    omp::mcp::omp_mcp_toggle(profile, cwd, scope, name, enabled).map_err(|e| e.to_string())
}

#[tauri::command]
fn omp_mcp_delete(
    profile: Option<String>,
    cwd: Option<String>,
    scope: String,
    name: String,
) -> Result<omp::McpState, String> {
    omp::mcp::omp_mcp_delete(profile, cwd, scope, name).map_err(|e| e.to_string())
}

#[tauri::command]
fn omp_mcp_set_disabled(
    profile: Option<String>,
    names: Vec<String>,
) -> Result<omp::McpState, String> {
    omp::mcp::omp_mcp_set_disabled(profile, names).map_err(|e| e.to_string())
}

// ── OMP: context files ───────────────────────────────────────────────

#[tauri::command]
fn omp_context_state(
    profile: Option<String>,
    cwd: Option<String>,
) -> Result<Vec<omp::ContextFile>, String> {
    omp::context::omp_context_state(profile, cwd).map_err(|e| e.to_string())
}

#[tauri::command]
fn omp_context_read(profile: Option<String>, path: String) -> Result<String, String> {
    omp::context::omp_context_read(profile, path).map_err(|e| e.to_string())
}

#[tauri::command]
fn omp_context_write(
    profile: Option<String>,
    path: String,
    content: String,
) -> Result<omp::ContextFile, String> {
    omp::context::omp_context_write(profile, path, content).map_err(|e| e.to_string())
}

#[tauri::command]
fn omp_context_create(
    profile: Option<String>,
    cwd: Option<String>,
    scope: String,
    name: String,
    template: String,
) -> Result<omp::ContextFile, String> {
    omp::context::omp_context_create(profile, cwd, scope, name, template)
        .map_err(|e| e.to_string())
}

// ── OMP: agents ──────────────────────────────────────────────────────

#[tauri::command]
fn omp_agents_state(
    profile: Option<String>,
    cwd: Option<String>,
) -> Result<omp::AgentState, String> {
    omp::agents::omp_agents_state(profile, cwd).map_err(|e| e.to_string())
}

#[tauri::command]
fn omp_agent_read(profile: Option<String>, path: String) -> Result<omp::AgentFile, String> {
    omp::agents::omp_agent_read(profile, path).map_err(|e| e.to_string())
}

#[tauri::command]
fn omp_agent_write(
    profile: Option<String>,
    path: String,
    content: String,
) -> Result<omp::AgentFile, String> {
    omp::agents::omp_agent_write(profile, path, content).map_err(|e| e.to_string())
}

#[tauri::command]
fn omp_agent_delete(profile: Option<String>, path: String) -> Result<(), String> {
    omp::agents::omp_agent_delete(profile, path).map_err(|e| e.to_string())
}

#[tauri::command]
fn omp_agent_create(
    profile: Option<String>,
    scope: String,
    name: String,
    description: String,
    model: String,
    cwd: Option<String>,
) -> Result<omp::AgentFile, String> {
    omp::agents::omp_agent_create(profile, scope, name, description, model, cwd)
        .map_err(|e| e.to_string())
}

// ── OMP: skills ──────────────────────────────────────────────────────

#[tauri::command]
fn omp_skills_state(
    profile: Option<String>,
    cwd: Option<String>,
) -> Result<omp::SkillsState, String> {
    omp::skills::omp_skills_state(profile, cwd).map_err(|e| e.to_string())
}

#[tauri::command]
fn omp_skill_read(profile: Option<String>, path: String) -> Result<String, String> {
    omp::skills::omp_skill_read(profile, path).map_err(|e| e.to_string())
}

#[tauri::command]
fn omp_skill_write(
    profile: Option<String>,
    path: String,
    content: String,
) -> Result<(), String> {
    omp::skills::omp_skill_write(profile, path, content).map_err(|e| e.to_string())
}

#[tauri::command]
fn omp_skill_create(
    profile: Option<String>,
    scope: String,
    name: String,
    description: String,
    cwd: Option<String>,
) -> Result<omp::SkillInfo, String> {
    omp::skills::omp_skill_create(profile, scope, name, description, cwd)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn omp_skill_ignore(
    profile: Option<String>,
    name: String,
    ignored: bool,
) -> Result<Vec<String>, String> {
    omp::skills::omp_skill_ignore(profile, name, ignored).map_err(|e| e.to_string())
}

#[tauri::command]
fn omp_skill_delete(profile: Option<String>, path: String) -> Result<(), String> {
    omp::skills::omp_skill_delete(profile, path).map_err(|e| e.to_string())
}

// ── OMP: observability ───────────────────────────────────────────────

#[tauri::command]
fn omp_observ(profile: Option<String>) -> Result<omp::ObservState, String> {
    omp::observ::omp_observ(profile).map_err(|e| e.to_string())
}

#[tauri::command]
fn omp_observ_usage(profile: Option<String>) -> Result<omp::ObservState, String> {
    omp::observ::omp_observ_usage(profile).map_err(|e| e.to_string())
}

// ── Global model catalog ────────────────────────────────────────────

#[tauri::command]
fn global_models_load(profile: Option<String>) -> Result<catalog::GlobalModelsState, String> {
    catalog::global_models_load(profile).map_err(|e| e.to_string())
}

#[tauri::command]
fn global_models_save_provider(
    profile: Option<String>,
    input: catalog::GlobalProviderInput,
) -> Result<catalog::GlobalModelsState, String> {
    catalog::global_models_save_provider(input, profile).map_err(|e| e.to_string())
}

#[tauri::command]
fn global_models_save_model(
    profile: Option<String>,
    input: catalog::GlobalModelInput,
) -> Result<catalog::GlobalModelsState, String> {
    catalog::global_models_save_model(input, profile).map_err(|e| e.to_string())
}

#[tauri::command]
fn global_models_delete_provider(
    id: String,
    profile: Option<String>,
) -> Result<catalog::GlobalModelsState, String> {
    catalog::global_models_delete_provider(id, profile).map_err(|e| e.to_string())
}

#[tauri::command]
fn global_models_delete_model(
    id: String,
    profile: Option<String>,
) -> Result<catalog::GlobalModelsState, String> {
    catalog::global_models_delete_model(id, profile).map_err(|e| e.to_string())
}

#[tauri::command]
fn global_models_set_tool_enabled(
    model_id: String,
    tool: String,
    enabled: bool,
    profile: Option<String>,
) -> Result<catalog::GlobalModelsState, String> {
    catalog::global_models_set_tool_enabled(model_id, tool, enabled, profile)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn global_models_set_default(
    model_id: Option<String>,
    tool: String,
    profile: Option<String>,
) -> Result<catalog::GlobalModelsState, String> {
    catalog::global_models_set_default(model_id, tool, profile).map_err(|e| e.to_string())
}

#[tauri::command]
fn global_models_sync_tool(
    tool: String,
    profile: Option<String>,
) -> Result<catalog::GlobalModelsState, String> {
    catalog::global_models_sync_tool(tool, profile).map_err(|e| e.to_string())
}

// ── Global MCP catalog ──────────────────────────────────────────────

#[tauri::command]
fn global_mcp_load(profile: Option<String>) -> Result<catalog::GlobalMcpState, String> {
    catalog::global_mcp_load(profile).map_err(|e| e.to_string())
}

#[tauri::command]
fn global_mcp_save(
    profile: Option<String>,
    input: catalog::McpInput,
) -> Result<catalog::GlobalMcpState, String> {
    catalog::global_mcp_save(profile, input).map_err(|e| e.to_string())
}

#[tauri::command]
fn global_mcp_delete(
    profile: Option<String>,
    id: String,
) -> Result<catalog::GlobalMcpState, String> {
    catalog::global_mcp_delete(profile, id).map_err(|e| e.to_string())
}

#[tauri::command]
fn global_mcp_set_tool_enabled(
    profile: Option<String>,
    id: String,
    tool: String,
    enabled: bool,
) -> Result<catalog::GlobalMcpState, String> {
    catalog::global_mcp_set_tool_enabled(profile, id, tool, enabled)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn global_mcp_sync_tool(
    profile: Option<String>,
    tool: String,
) -> Result<catalog::GlobalMcpState, String> {
    catalog::global_mcp_sync_tool(profile, tool).map_err(|e| e.to_string())
}

#[tauri::command]
fn mcp_set_central_dir(
    profile: Option<String>,
    dir: Option<String>,
) -> Result<catalog::GlobalMcpState, String> {
    catalog::mcp_set_central_dir(profile, dir).map_err(|e| e.to_string())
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
            omp_overview,
            omp_settings_list,
            omp_settings_get,
            omp_settings_set,
            omp_settings_reset,
            omp_models,
            omp_models_import,
            omp_models_save_provider,
            omp_models_delete_provider,
            omp_models_save_model,
            omp_models_delete_model,
            omp_models_toggle,
            omp_models_set_default,
            omp_models_sync_enabled,
            omp_models_read_yml,
            omp_models_write_yml,
            omp_models_render_yml,
            omp_mcp_state,
            omp_mcp_upsert,
            omp_mcp_toggle,
            omp_mcp_delete,
            omp_mcp_set_disabled,
            omp_context_state,
            omp_context_read,
            omp_context_write,
            omp_context_create,
            omp_agents_state,
            omp_agent_read,
            omp_agent_write,
            omp_agent_delete,
            omp_agent_create,
            omp_skills_state,
            omp_skill_read,
            omp_skill_write,
            omp_skill_create,
            omp_skill_ignore,
            omp_skill_delete,
            omp_observ,
            omp_observ_usage,
            global_mcp_load,
            global_mcp_save,
            global_mcp_delete,
            global_mcp_set_tool_enabled,
            global_mcp_sync_tool,
            mcp_set_central_dir,
            global_models_load,
            global_models_save_provider,
            global_models_save_model,
            global_models_delete_provider,
            global_models_delete_model,
            global_models_set_tool_enabled,
            global_models_set_default,
            global_models_sync_tool,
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
