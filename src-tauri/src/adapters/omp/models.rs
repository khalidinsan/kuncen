//! OMP models catalog: shared SQLite (`tool='omp'`) + runtime discovery + models.yml sync.
//!
//! The catalog reuses the shared provider/model tables (`crate::db`) with
//! `tool = "omp"`, so providers and models can never leak between adapters.
//! Runtime discovery reads `omp models --json` and `config get enabledModels
//! --json`; writes (`config set …`) always go through the `omp` binary.
//!
//! `models.yml` is never written by the backend commands directly: the
//! frontend fetches it (`omp_models_read_yml`), may generate a draft from the
//! catalog (`omp_models_render_yml`), and sends reviewed content back via
//! `omp_models_write_yml` (validated + atomic write with `.bak` backup).

use crate::core::{err, omp_paths, toml_io, Result};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};

use super::command::{run_omp_json, run_omp_ok};
use crate::db::{list_enabled_models, list_models_for_provider, list_models_for_tool, list_providers};
use crate::db::{ModelInput, ModelRow, ProviderInput, ProviderRow};

/// Placeholder stored as `base_url` for runtime-imported providers that have no
/// resolvable endpoint in `omp models --json`. The shared catalog requires a
/// non-empty `base_url`, so we store this inert sentinel and treat it as "no
/// endpoint" everywhere downstream (`render_yml`, UI display, `has_endpoint`).
const RUNTIME_BASE_URL: &str = "omp://runtime";

/// Full catalog state returned to the frontend for every read/refresh.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OmpModelsState {
    pub providers: Vec<ProviderRow>,
    pub models: Vec<ModelRow>,
    pub db_path: String,
    pub models_yml_path: String,
    pub runtime_models: Vec<RuntimeModel>,
    pub effective_enabled: Vec<String>,
    pub error: Option<String>,
}

/// One model as reported by `omp models --json` (fields may be null).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RuntimeModel {
    pub provider: String,
    pub id: String,
    pub selector: String,
    pub name: String,
    pub context_window: Option<i64>,
    pub max_tokens: Option<i64>,
    pub reasoning: Option<bool>,
    pub thinking: Vec<String>,
    pub input: Vec<String>,
}

// ── runtime discovery ──────────────────────────────────────────────────────

fn opt_i64(v: &serde_json::Value) -> Option<i64> {
    v.as_i64().or_else(|| v.as_u64().map(|n| n as i64))
}

fn str_array(v: &serde_json::Value) -> Vec<String> {
    v.as_array()
        .map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect())
        .unwrap_or_default()
}

fn runtime_from_value(v: &serde_json::Value) -> Option<RuntimeModel> {
    let id = v.get("id")?.as_str()?.to_string();
    Some(RuntimeModel {
        provider: v.get("provider").and_then(|x| x.as_str()).unwrap_or("").to_string(),
        id,
        selector: v.get("selector").and_then(|x| x.as_str()).unwrap_or("").to_string(),
        name: v
            .get("name")
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .to_string(),
        context_window: v.get("contextWindow").and_then(opt_i64),
        max_tokens: v.get("maxTokens").and_then(opt_i64),
        reasoning: v.get("reasoning").and_then(|x| x.as_bool()),
        thinking: v.get("thinking").map(str_array).unwrap_or_default(),
        input: v.get("input").map(str_array).unwrap_or_default(),
    })
}

/// `(runtime_models, error)` — never panics; omp missing/JSON failure lands in the error slot.
fn runtime_models(profile: Option<&str>) -> (Vec<RuntimeModel>, Option<String>) {
    match run_omp_json::<serde_json::Value>(profile, &["models", "--json"]) {
        Ok(v) => {
            let models = v
                .get("models")
                .and_then(|m| m.as_array())
                .map(|a| a.iter().filter_map(runtime_from_value).collect())
                .unwrap_or_default();
            (models, None)
        }
        Err(e) => (Vec::new(), Some(e.to_string())),
    }
}

/// `config get enabledModels --json` → `value` array (or `[]` on failure).
fn effective_enabled(profile: Option<&str>) -> Vec<String> {
    match run_omp_json::<serde_json::Value>(profile, &["config", "get", "enabledModels", "--json"]) {
        Ok(v) => v
            .get("value")
            .and_then(|x| x.as_array())
            .map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect())
            .unwrap_or_default(),
        Err(_) => Vec::new(),
    }
}

// ── state assembly ─────────────────────────────────────────────────────────

/// Gather the full catalog state. DB, runtime, and file-path lookups are all
/// best-effort; failures surface in `state.error` instead of aborting the read.
fn load_state(profile: Option<&str>, extra_error: Option<String>) -> OmpModelsState {
    let (providers, models, db_error) = match crate::db::with_db(|conn| {
        let providers = list_providers(conn, "omp")?;
        let models = list_models_for_tool(conn, "omp")?;
        Ok((providers, models))
    }) {
        Ok((p, m)) => (p, m, None),
        Err(e) => (Vec::new(), Vec::new(), Some(e.to_string())),
    };
    let (runtime_models, runtime_error) = runtime_models(profile);
    let effective_enabled = effective_enabled(profile);
    let error = [extra_error, db_error, runtime_error]
        .into_iter()
        .flatten()
        .reduce(|a, b| format!("{a}\n{b}"));
    let db_path = crate::db::db_path()
        .map(|p| p.display().to_string())
        .unwrap_or_default();
    let models_yml_path = omp_paths::omp_models_yml(profile)
        .map(|p| p.display().to_string())
        .unwrap_or_default();
    OmpModelsState {
        providers,
        models,
        db_path,
        models_yml_path,
        runtime_models,
        effective_enabled,
        error,
    }
}

// ── commands ───────────────────────────────────────────────────────────────

/// `omp_models` — full catalog state (never fails; errors ride in `state.error`).
pub fn omp_models(profile: Option<String>) -> OmpModelsState {
    load_state(profile.as_deref(), None)
}

/// `omp_models_import` — mirror the runtime catalog into the shared SQLite catalog.
///
/// Idempotent: existing providers are matched by name/slug and existing models
/// by (provider, model_id), so re-import updates rows instead of duplicating
/// them. Imported models are created disabled (`is_custom=false`,
/// `source="runtime"`); enabling stays a user decision.
pub fn omp_models_import(profile: Option<String>) -> Result<OmpModelsState> {
    let p = profile.as_deref();
    let (runtime, error) = runtime_models(p);
    if let Some(e) = error {
        return Err(err(format!("Failed to read runtime models: {e}")));
    }
    let mut by_provider: BTreeMap<String, Vec<&RuntimeModel>> = BTreeMap::new();
    for m in &runtime {
        if m.provider.trim().is_empty() {
            continue;
        }
        by_provider.entry(m.provider.clone()).or_default().push(m);
    }
    crate::db::with_db(|conn| {
        for (name, models) in by_provider {
            let provider_id = find_or_create_provider(conn, &name)?;
            for m in models {
                upsert_runtime_model(conn, &provider_id, m)?;
            }
        }
        Ok(())
    })?;
    Ok(load_state(p, None))
}

/// `omp_models_save_provider` — create or update an OMP catalog provider.
pub fn omp_models_save_provider(
    profile: Option<String>,
    mut input: ProviderInput,
) -> Result<OmpModelsState> {
    input.tool = Some("omp".into());
    crate::db::with_db(|conn| crate::db::upsert_provider(conn, input))?;
    Ok(load_state(profile.as_deref(), None))
}

/// `omp_models_delete_provider` — delete a provider (and its models) from the OMP catalog.
pub fn omp_models_delete_provider(profile: Option<String>, id: String) -> Result<OmpModelsState> {
    crate::db::with_db(|conn| {
        let provider = crate::db::get_provider(conn, &id, false)?;
        if provider.tool != "omp" {
            return Err(err(format!("Provider '{id}' does not belong to the OMP catalog")));
        }
        crate::db::delete_provider(conn, &id)
    })?;
    Ok(load_state(profile.as_deref(), None))
}

/// `omp_models_save_model` — create or update a model under an OMP provider.
pub fn omp_models_save_model(profile: Option<String>, mut input: ModelInput) -> Result<ModelRow> {
    let _ = profile;
    input.tool = Some("omp".into());
    crate::db::with_db(|conn| {
        let provider = crate::db::get_provider(conn, &input.provider_id, false)?;
        if provider.tool != "omp" {
            return Err(err(format!(
                "Provider '{}' does not belong to the OMP catalog",
                input.provider_id
            )));
        }
        crate::db::upsert_model(conn, input)
    })
}

/// `omp_models_delete_model` — remove a model row from the OMP catalog.
pub fn omp_models_delete_model(profile: Option<String>, id: String) -> Result<OmpModelsState> {
    crate::db::with_db(|conn| {
        let row = crate::db::get_model_row(conn, &id)?;
        if row.tool != "omp" {
            return Err(err(format!("Model '{id}' does not belong to the OMP catalog")));
        }
        crate::db::delete_model_row(conn, &id)
    })?;
    Ok(load_state(profile.as_deref(), None))
}

/// `omp_models_toggle` — enable/disable a model in the OMP catalog.
pub fn omp_models_toggle(
    profile: Option<String>,
    id: String,
    enabled: bool,
) -> Result<OmpModelsState> {
    crate::db::with_db(|conn| {
        let row = crate::db::get_model_row(conn, &id)?;
        if row.tool != "omp" {
            return Err(err(format!("Model '{id}' does not belong to the OMP catalog")));
        }
        crate::db::set_model_enabled(conn, &id, enabled)
    })?;
    Ok(load_state(profile.as_deref(), None))
}

/// `omp_models_set_default` — set `modelRoles.default` to a selector via the omp CLI.
pub fn omp_models_set_default(profile: Option<String>, selector: String) -> Result<String> {
    let p = profile.as_deref();
    let current: serde_json::Value =
        run_omp_json(p, &["config", "get", "modelRoles", "--json"])?;
    let mut roles = current
        .get("value")
        .cloned()
        .unwrap_or_else(|| serde_json::json!({}));
    if !roles.is_object() {
        roles = serde_json::json!({});
    }
    if let Some(obj) = roles.as_object_mut() {
        obj.insert("default".into(), serde_json::Value::String(selector.clone()));
    }
    let encoded = roles.to_string();
    run_omp_ok(p, &["config", "set", "modelRoles", &encoded])?;
    Ok(selector)
}

/// `omp_models_sync_enabled` — write DB-enabled selectors to `config set enabledModels`.
pub fn omp_models_sync_enabled(profile: Option<String>) -> Result<OmpModelsState> {
    let p = profile.as_deref();
    let selectors = crate::db::with_db(|conn| {
        let models = list_enabled_models(conn, "omp")?;
        let providers = list_providers(conn, "omp")?;
        let slugs: HashMap<String, String> = providers
            .into_iter()
            .map(|pr| {
                let slug = pr
                    .slug
                    .as_deref()
                    .filter(|s| !s.is_empty())
                    .map(String::from)
                    .unwrap_or_else(|| slugify(&pr.name));
                (pr.id, slug)
            })
            .collect();
        // Prefer the exact runtime selector captured on the canonical binding
        // (e.g. `nineRouter/ag/gpt-5.6`). Deriving `{provider_slug}/{model_id}`
        // lowercases the provider segment, so the entry would not match the
        // model selector OMP actually resolves — drift stays and the model may
        // drop out of the enabled set.
        let mut external: HashMap<String, String> = HashMap::new();
        let mut stmt = conn
            .prepare(
                "SELECT legacy_model_id, external_selector FROM tool_model_bindings WHERE tool='omp' AND external_selector IS NOT NULL",
            )
            .map_err(|e| err(e.to_string()))?;
        let rows = stmt
            .query_map([], |r| {
                Ok((r.get::<_, Option<String>>(0)?, r.get::<_, String>(1)?))
            })
            .map_err(|e| err(e.to_string()))?;
        for row in rows {
            let (legacy_id, selector) = row.map_err(|e| err(e.to_string()))?;
            if let Some(legacy_id) = legacy_id {
                external.insert(legacy_id, selector);
            }
        }
        Ok(models
            .iter()
            .map(|m| {
                if let Some(selector) = external.get(&m.id) {
                    return selector.clone();
                }
                let ps = slugs
                    .get(&m.provider_id)
                    .cloned()
                    .unwrap_or_else(|| "provider".into());
                format!("{ps}/{}", m.model_id)
            })
            .collect::<Vec<String>>())
    })?;
    let encoded = serde_json::to_string(&selectors)?;
    run_omp_ok(p, &["config", "set", "enabledModels", &encoded])?;
    Ok(load_state(p, None))
}

/// `omp_models_read_yml` — read `~/.omp/agent/models.yml` (missing file → `""`).
pub fn omp_models_read_yml(profile: Option<String>) -> Result<String> {
    let path = omp_paths::omp_models_yml(profile.as_deref())?;
    toml_io::read_text(&path)
}

/// `omp_models_write_yml` — validate and atomically write models.yml content.
///
/// Minimal validation: non-empty and contains a `providers:` section. The path
/// is always derived from `omp_paths` (inside the agent dir), never from user
/// input; the agent-dir check is a belt-and-braces guard.
pub fn omp_models_write_yml(profile: Option<String>, content: String) -> Result<()> {
    let trimmed = content.trim();
    if trimmed.is_empty() {
        return Err(err("models.yml content is empty"));
    }
    if !trimmed.contains("providers:") {
        return Err(err("models.yml must contain a 'providers:' section"));
    }
    let p = profile.as_deref();
    let path = omp_paths::omp_models_yml(p)?;
    let agent = omp_paths::omp_agent_dir(p)?;
    if !path.starts_with(&agent) {
        return Err(err("refusing to write outside the OMP agent directory"));
    }
    toml_io::write_text(&path, &content)
}

/// `omp_models_render_yml` — generate a models.yml draft from the DB catalog.
///
/// Includes providers that have a real endpoint (`base_url` non-empty and not
/// the runtime sentinel) or at least one custom model. Returns YAML text only —
/// the frontend reviews it and sends it back via `omp_models_write_yml`.
pub fn omp_models_render_yml(profile: Option<String>) -> Result<String> {
    let _ = profile;
    let (providers, models) = crate::db::with_db(|conn| {
        let providers = list_providers(conn, "omp")?;
        let models = list_models_for_tool(conn, "omp")?;
        Ok((providers, models))
    })?;
    let custom_providers: HashSet<String> = models
        .iter()
        .filter(|m| m.is_custom)
        .map(|m| m.provider_id.clone())
        .collect();

    let mut out = String::from("# Generated by kuncén — OMP models.yml from the Kuncén catalog\n");
    out.push_str("providers:\n");
    let mut any = false;
    for p in &providers {
        let has_endpoint = !p.base_url.is_empty() && p.base_url != RUNTIME_BASE_URL;
        if !has_endpoint && !custom_providers.contains(&p.id) {
            continue;
        }
        any = true;
        out.push_str(&format!("  {}:\n", yaml_scalar(&p.name)));
        if has_endpoint {
            out.push_str(&format!("    baseUrl: {}\n", yaml_scalar(&p.base_url)));
        }
        if let Some(env) = p.env_key.as_deref().filter(|s| !s.is_empty()) {
            out.push_str(&format!("    apiKey: {}\n", yaml_scalar(env)));
        } else {
            out.push_str("    auth: none\n");
        }
        out.push_str("    models:\n");
        for m in models.iter().filter(|m| m.provider_id == p.id && m.is_custom) {
            out.push_str(&format!("      - id: {}\n", yaml_scalar(&m.model_id)));
            if let Some(name) = m.display_name.as_deref().filter(|s| !s.is_empty()) {
                out.push_str(&format!("        name: {}\n", yaml_scalar(name)));
            }
            if let Some(ctx) = m.context_window {
                out.push_str(&format!("        contextWindow: {ctx}\n"));
            }
            if let Some(mt) = m.max_tokens {
                out.push_str(&format!("        maxTokens: {mt}\n"));
            }
            if let Some(r) = m.reasoning {
                out.push_str(&format!(
                    "        reasoning: {}\n",
                    if r { "true" } else { "false" }
                ));
            }
            if let Some(list) = yaml_list(&m.thinking) {
                out.push_str(&format!("        thinking: {list}\n"));
            }
            if let Some(list) = yaml_list(&m.input_modes) {
                out.push_str(&format!("        input: {list}\n"));
            }
        }
    }
    if !any {
        out.push_str("  # (no custom providers yet — save an empty catalog or edit by hand)\n");
    }
    Ok(out)
}

// ── import helpers ─────────────────────────────────────────────────────────

/// Mirrors `db::providers::slugify` so re-imports can match existing rows.
fn slugify(raw: &str) -> String {
    let s: String = raw
        .trim()
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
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

/// Existing OMP provider for `name` (by name or slug), else create one.
fn find_or_create_provider(conn: &rusqlite::Connection, name: &str) -> Result<String> {
    let existing = list_providers(conn, "omp")?
        .into_iter()
        .find(|p| p.name == name || p.slug.as_deref() == Some(slugify(name).as_str()));
    if let Some(p) = existing {
        return Ok(p.id);
    }
    let input = ProviderInput {
        id: None,
        tool: Some("omp".into()),
        name: name.to_string(),
        slug: Some(slugify(name)),
        group_name: None,
        kind: Some("openai_compatible".into()),
        color: None,
        icon: Some("server".into()),
        sort_order: Some(0),
        is_favorite: Some(false),
        base_url: RUNTIME_BASE_URL.into(),
        api_backend: Some("chat_completions".into()),
        api_key: None,
        env_key: None,
        notes: None,
        default_context_window: None,
        default_temperature: None,
        website: None,
        extra_headers_json: None,
    };
    Ok(crate::db::upsert_provider(conn, input)?.id)
}

/// Upsert one runtime model under `provider_id`; matches existing rows by
/// (provider, model_id) so re-imports update rather than duplicate.
fn upsert_runtime_model(conn: &rusqlite::Connection, provider_id: &str, m: &RuntimeModel) -> Result<()> {
    let existing = list_models_for_provider(conn, provider_id)?
        .into_iter()
        .find(|row| row.model_id == m.id);
    let input = ModelInput {
        id: existing.as_ref().map(|row| row.id.clone()),
        provider_id: provider_id.to_string(),
        tool: Some("omp".into()),
        slug: existing
            .as_ref()
            .map(|row| row.slug.clone())
            .unwrap_or_else(|| m.id.clone()),
        model_id: m.id.clone(),
        display_name: Some(m.name.clone()),
        description: None,
        context_window: m.context_window,
        temperature: None,
        max_tokens: m.max_tokens,
        reasoning: m.reasoning,
        input_modes: Some(json_array(&m.input)),
        thinking: Some(json_array(&m.thinking)),
        is_custom: Some(false),
        source: Some("runtime".into()),
    };
    crate::db::upsert_model(conn, input)?;
    Ok(())
}

fn json_array(items: &[String]) -> String {
    serde_json::to_string(items).unwrap_or_else(|_| "[]".into())
}

// ── yaml rendering helpers ─────────────────────────────────────────────────

/// Quote a scalar when it could be misread by YAML (reserved chars, spaces, …).
fn yaml_scalar(s: &str) -> String {
    let safe = !s.is_empty()
        && !s.starts_with('-')
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '/' | '-'));
    if safe {
        s.to_string()
    } else {
        format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
    }
}

/// Render a stored JSON-array column (`input_modes` / `thinking`) as `[a, b]`.
fn yaml_list(json: &Option<String>) -> Option<String> {
    let raw = json.as_deref()?;
    let items: Vec<String> = serde_json::from_str(raw).unwrap_or_default();
    if items.is_empty() {
        return None;
    }
    Some(format!(
        "[{}]",
        items.iter().map(|s| yaml_scalar(s)).collect::<Vec<_>>().join(", ")
    ))
}
