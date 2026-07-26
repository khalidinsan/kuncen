use crate::core::{err, paths, toml_io, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use toml_edit::{value, Item, Table};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelsState {
    pub default: Option<String>,
    pub default_reasoning_effort: Option<String>,
    pub web_search: Option<String>,
    pub models: Vec<ModelConfig>,
    /// UI-only grouping (TOML stays flat `[model.*]`).
    pub providers: Vec<ProviderGroup>,
    pub config_path: String,
    pub raw_exists: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProviderGroup {
    /// Stable id derived from base_url + api_backend (+ key fingerprint).
    pub id: String,
    pub label: String,
    pub base_url: Option<String>,
    pub api_backend: Option<String>,
    pub has_api_key: bool,
    pub has_env_key: bool,
    /// Representative env_key if any model in the group uses one.
    pub env_key: Option<String>,
    pub model_count: usize,
    pub model_slugs: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelConfig {
    /// Section key: `[model.<slug>]`
    pub slug: String,
    pub model: Option<String>,
    pub base_url: Option<String>,
    pub name: Option<String>,
    pub description: Option<String>,
    /// Masked in list responses when present; full value only on explicit get.
    pub has_api_key: bool,
    pub api_key: Option<String>,
    pub env_key: Option<String>,
    pub api_backend: Option<String>,
    pub context_window: Option<i64>,
    pub temperature: Option<f64>,
    pub provider_id: String,
    pub provider_label: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelUpsert {
    pub slug: String,
    pub model: Option<String>,
    pub base_url: Option<String>,
    pub name: Option<String>,
    pub description: Option<String>,
    /// If None and model already has key, keep existing. Empty string clears.
    pub api_key: Option<String>,
    pub env_key: Option<String>,
    pub api_backend: Option<String>,
    pub context_window: Option<i64>,
    pub temperature: Option<f64>,
    /// When set, inherit base_url / api_backend / api_key / env_key from this provider group.
    pub provider_id: Option<String>,
    /// Or inherit credentials from an existing model slug.
    pub inherit_from_slug: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelsDefaults {
    pub default: Option<String>,
    pub default_reasoning_effort: Option<String>,
    pub web_search: Option<String>,
}

/// Update shared provider fields on every model in the group.
/// TOML remains one `[model.*]` table per model — values are just copied.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProviderUpdate {
    pub provider_id: String,
    pub base_url: Option<String>,
    pub api_backend: Option<String>,
    /// None = keep; Some("") = clear; Some("sk-…") = set on all models in group.
    pub api_key: Option<String>,
    pub env_key: Option<String>,
    pub label: Option<String>,
}

fn table_str(t: &Table, key: &str) -> Option<String> {
    t.get(key)
        .and_then(|i| i.as_str())
        .map(|s| s.to_string())
}

fn table_i64(t: &Table, key: &str) -> Option<i64> {
    t.get(key).and_then(|i| i.as_integer())
}

fn table_f64(t: &Table, key: &str) -> Option<f64> {
    t.get(key)
        .and_then(|i| i.as_float())
        .or_else(|| t.get(key).and_then(|i| i.as_integer()).map(|n| n as f64))
}

fn normalize_url(u: &str) -> String {
    u.trim().trim_end_matches('/').to_string()
}

fn host_label(base_url: &str) -> String {
    let u = base_url.trim();
    // crude host extract
    let without_scheme = u
        .strip_prefix("https://")
        .or_else(|| u.strip_prefix("http://"))
        .unwrap_or(u);
    let host = without_scheme.split('/').next().unwrap_or(without_scheme);
    if host.is_empty() {
        "provider".into()
    } else {
        host.to_string()
    }
}

fn key_fingerprint(api_key: &Option<String>) -> String {
    match api_key {
        Some(k) if !k.is_empty() => {
            // don't store full key in id — short hash-ish suffix
            let suffix: String = k.chars().rev().take(6).collect();
            format!("k:{suffix}")
        }
        _ => "k:none".into(),
    }
}

pub fn provider_id_for(
    base_url: &Option<String>,
    api_backend: &Option<String>,
    api_key: &Option<String>,
    env_key: &Option<String>,
) -> String {
    let url = base_url
        .as_ref()
        .map(|s| normalize_url(s))
        .unwrap_or_else(|| "(no-url)".into());
    let backend = api_backend
        .as_ref()
        .map(|s| s.as_str())
        .unwrap_or("chat_completions");
    let cred = if let Some(e) = env_key {
        if !e.is_empty() {
            format!("env:{e}")
        } else {
            key_fingerprint(api_key)
        }
    } else {
        key_fingerprint(api_key)
    };
    format!("{url}|{backend}|{cred}")
}

fn provider_label_for(base_url: &Option<String>, slugs: &[String]) -> String {
    if let Some(u) = base_url {
        if !u.is_empty() {
            return host_label(u);
        }
    }
    // Infer from common slug prefixes
    if let Some(s) = slugs.first() {
        if let Some((prefix, _)) = s.split_once('-') {
            if prefix.len() >= 2 {
                return prefix.to_string();
            }
        }
        return s.clone();
    }
    "custom".into()
}

fn build_providers(models: &[ModelConfig]) -> Vec<ProviderGroup> {
    let mut groups: BTreeMap<String, ProviderGroup> = BTreeMap::new();

    for m in models {
        let entry = groups.entry(m.provider_id.clone()).or_insert_with(|| {
            ProviderGroup {
                id: m.provider_id.clone(),
                label: m.provider_label.clone(),
                base_url: m.base_url.clone(),
                api_backend: m.api_backend.clone(),
                has_api_key: false,
                has_env_key: false,
                env_key: None,
                model_count: 0,
                model_slugs: Vec::new(),
            }
        });
        entry.model_count += 1;
        entry.model_slugs.push(m.slug.clone());
        if m.has_api_key {
            entry.has_api_key = true;
        }
        if let Some(ref e) = m.env_key {
            if !e.is_empty() {
                entry.has_env_key = true;
                if entry.env_key.is_none() {
                    entry.env_key = Some(e.clone());
                }
            }
        }
        if entry.base_url.is_none() {
            entry.base_url = m.base_url.clone();
        }
        if entry.api_backend.is_none() {
            entry.api_backend = m.api_backend.clone();
        }
    }

    let mut out: Vec<ProviderGroup> = groups.into_values().collect();
    // Prefer friendlier labels when multiple models share a host
    for g in &mut out {
        g.label = provider_label_for(&g.base_url, &g.model_slugs);
        // Common local proxy naming for this user
        if g.label.contains("localhost:20127") || g.label.contains("127.0.0.1:20127") {
            g.label = "Local proxy :20127".into();
        }
        g.model_slugs.sort();
    }
    out.sort_by(|a, b| a.label.cmp(&b.label).then_with(|| a.id.cmp(&b.id)));
    out
}

fn model_from_table(slug: &str, t: &Table, with_secret: bool) -> ModelConfig {
    let api_key = table_str(t, "api_key");
    let env_key = table_str(t, "env_key");
    let base_url = table_str(t, "base_url");
    let api_backend = table_str(t, "api_backend");
    let pid = provider_id_for(&base_url, &api_backend, &api_key, &env_key);
    let plabel = provider_label_for(&base_url, &[slug.to_string()]);
    ModelConfig {
        slug: slug.to_string(),
        model: table_str(t, "model"),
        base_url,
        name: table_str(t, "name"),
        description: table_str(t, "description"),
        has_api_key: api_key.as_ref().map(|s| !s.is_empty()).unwrap_or(false),
        api_key: if with_secret { api_key } else { None },
        env_key,
        api_backend,
        context_window: table_i64(t, "context_window"),
        temperature: table_f64(t, "temperature"),
        provider_id: pid,
        provider_label: plabel,
    }
}

pub fn load_models() -> Result<ModelsState> {
    let path = paths::grok_config_toml()?;
    let text = toml_io::read_text(&path)?;
    let doc = toml_io::parse_document(&text)?;

    let mut default = None;
    let mut default_reasoning_effort = None;
    let mut web_search = None;

    if let Some(models) = doc.get("models").and_then(|i| i.as_table()) {
        default = table_str(models, "default");
        default_reasoning_effort = table_str(models, "default_reasoning_effort");
        web_search = table_str(models, "web_search");
    }

    let mut models = Vec::new();
    if let Some(root) = doc.as_table().get("model").and_then(|i| i.as_table()) {
        for (slug, item) in root.iter() {
            let Some(t) = item.as_table() else { continue };
            models.push(model_from_table(slug, t, false));
        }
    }

    models.sort_by(|a, b| a.slug.cmp(&b.slug));
    // Fix labels after full set known
    let providers = build_providers(&models);
    let label_by_id: BTreeMap<_, _> = providers
        .iter()
        .map(|p| (p.id.clone(), p.label.clone()))
        .collect();
    for m in &mut models {
        if let Some(l) = label_by_id.get(&m.provider_id) {
            m.provider_label = l.clone();
        }
    }

    Ok(ModelsState {
        default,
        default_reasoning_effort,
        web_search,
        models,
        providers,
        config_path: path.display().to_string(),
        raw_exists: path.exists(),
    })
}

pub fn get_model(slug: &str) -> Result<ModelConfig> {
    let path = paths::grok_config_toml()?;
    let text = toml_io::read_text(&path)?;
    let doc = toml_io::parse_document(&text)?;

    let t = doc
        .get("model")
        .and_then(|i| i.as_table())
        .and_then(|m| m.get(slug))
        .and_then(|i| i.as_table())
        .ok_or_else(|| err(format!("Model '{slug}' not found")))?;

    Ok(model_from_table(slug, t, true))
}

fn ensure_model_table(doc: &mut toml_edit::DocumentMut) -> Result<()> {
    if doc.get("model").is_none() {
        doc["model"] = Item::Table(Table::new());
    }
    if !doc["model"].is_table() {
        return Err(err("[model] is not a table"));
    }
    Ok(())
}

fn set_opt_str(t: &mut Table, key: &str, val: &Option<String>) {
    match val {
        Some(s) if !s.is_empty() => {
            t[key] = value(s.as_str());
        }
        Some(_) => {
            t.remove(key);
        }
        None => {}
    }
}

/// Resolve inherit fields from provider_id or inherit_from_slug.
fn apply_inherit(input: &mut ModelUpsert) -> Result<()> {
    if let Some(ref slug) = input.inherit_from_slug.clone() {
        let src = get_model(slug)?;
        if input.base_url.is_none() {
            input.base_url = src.base_url;
        }
        if input.api_backend.is_none() {
            input.api_backend = src.api_backend;
        }
        if input.api_key.is_none() {
            input.api_key = src.api_key;
        }
        if input.env_key.is_none() {
            input.env_key = src.env_key;
        }
        return Ok(());
    }

    if let Some(ref pid) = input.provider_id.clone() {
        let state = load_models()?;
        let group = state
            .providers
            .iter()
            .find(|p| p.id == *pid)
            .ok_or_else(|| err(format!("Provider '{pid}' not found")))?;
        if input.base_url.is_none() {
            input.base_url = group.base_url.clone();
        }
        if input.api_backend.is_none() {
            input.api_backend = group.api_backend.clone();
        }
        if input.env_key.is_none() {
            input.env_key = group.env_key.clone();
        }
        // Copy api_key from first model in group that has one
        if input.api_key.is_none() {
            for slug in &group.model_slugs {
                let m = get_model(slug)?;
                if m.has_api_key {
                    input.api_key = m.api_key;
                    break;
                }
            }
        }
    }
    Ok(())
}

pub fn upsert_model(mut input: ModelUpsert) -> Result<ModelsState> {
    let slug = input.slug.trim().to_string();
    if slug.is_empty() {
        return Err(err("Model slug is required"));
    }
    if !slug
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        return Err(err(
            "Slug may only contain letters, numbers, hyphens, and underscores",
        ));
    }
    input.slug = slug.clone();
    apply_inherit(&mut input)?;

    let path = paths::grok_config_toml()?;
    let text = toml_io::read_text(&path)?;
    let mut doc = toml_io::parse_document(&text)?;
    ensure_model_table(&mut doc)?;

    let model_root = doc["model"]
        .as_table_mut()
        .ok_or_else(|| err("[model] is not a table"))?;

    if model_root.get(slug.as_str()).is_none() {
        model_root.insert(slug.as_str(), Item::Table(Table::new()));
    }

    let t = model_root
        .get_mut(slug.as_str())
        .and_then(|i| i.as_table_mut())
        .ok_or_else(|| err(format!("failed to open model.{slug}")))?;

    set_opt_str(t, "model", &input.model);
    set_opt_str(t, "base_url", &input.base_url);
    set_opt_str(t, "name", &input.name);
    set_opt_str(t, "description", &input.description);
    set_opt_str(t, "env_key", &input.env_key);
    set_opt_str(t, "api_backend", &input.api_backend);

    if let Some(ref key) = input.api_key {
        if key.is_empty() {
            t.remove("api_key");
        } else {
            t["api_key"] = value(key.as_str());
        }
    }

    if let Some(cw) = input.context_window {
        t["context_window"] = value(cw);
    }
    if let Some(temp) = input.temperature {
        t["temperature"] = value(temp);
    }

    toml_io::write_document(&path, &doc)?;
    load_models()
}

pub fn delete_model(slug: &str) -> Result<ModelsState> {
    let path = paths::grok_config_toml()?;
    let text = toml_io::read_text(&path)?;
    let mut doc = toml_io::parse_document(&text)?;

    if let Some(root) = doc.get_mut("model").and_then(|i| i.as_table_mut()) {
        if root.remove(slug).is_none() {
            return Err(err(format!("Model '{slug}' not found")));
        }
    } else {
        return Err(err(format!("Model '{slug}' not found")));
    }

    if let Some(models) = doc.get_mut("models").and_then(|i| i.as_table_mut()) {
        if models.get("default").and_then(|i| i.as_str()) == Some(slug) {
            models.remove("default");
        }
    }

    toml_io::write_document(&path, &doc)?;
    load_models()
}

pub fn set_models_defaults(defaults: ModelsDefaults) -> Result<ModelsState> {
    let path = paths::grok_config_toml()?;
    let text = toml_io::read_text(&path)?;
    let mut doc = toml_io::parse_document(&text)?;

    if doc.get("models").is_none() {
        doc["models"] = Item::Table(Table::new());
    }
    let models = doc
        .get_mut("models")
        .and_then(|i| i.as_table_mut())
        .ok_or_else(|| err("[models] is not a table"))?;

    match defaults.default {
        Some(s) if !s.is_empty() => models["default"] = value(s),
        Some(_) => {
            models.remove("default");
        }
        None => {}
    }
    match defaults.default_reasoning_effort {
        Some(s) if !s.is_empty() => models["default_reasoning_effort"] = value(s),
        Some(_) => {
            models.remove("default_reasoning_effort");
        }
        None => {}
    }
    match defaults.web_search {
        Some(s) if !s.is_empty() => models["web_search"] = value(s),
        Some(_) => {
            models.remove("web_search");
        }
        None => {}
    }

    toml_io::write_document(&path, &doc)?;
    load_models()
}

// ── Remote model catalog (OpenAI-compatible GET /models) ─────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RemoteModel {
    pub id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub owned_by: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub created: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RemoteModelsResult {
    pub models: Vec<RemoteModel>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    pub base_url: String,
    pub count: usize,
}

/// Build the OpenAI-compatible models endpoint URL from a base URL.
/// Trims trailing slashes and avoids duplicating `/models` if already present.
fn models_endpoint_url(base_url: &str) -> String {
    let base = base_url.trim().trim_end_matches('/');
    if base.ends_with("/models") {
        base.to_string()
    } else {
        format!("{base}/models")
    }
}

/// Parse OpenAI-style `{ "data": [ { "id": "..." } ] }` or a plain array of
/// strings / objects into a list of remote models.
fn parse_remote_models_json(value: serde_json::Value) -> std::result::Result<Vec<RemoteModel>, String> {
    let items = match value {
        serde_json::Value::Object(mut map) => {
            if let Some(data) = map.remove("data") {
                match data {
                    serde_json::Value::Array(arr) => arr,
                    other => {
                        return Err(format!(
                            "Expected 'data' to be an array, got {}",
                            json_type_name(&other)
                        ));
                    }
                }
            } else if map.contains_key("id") {
                // Single model object
                vec![serde_json::Value::Object(map)]
            } else {
                return Err("JSON object has neither 'data' array nor 'id' field".into());
            }
        }
        serde_json::Value::Array(arr) => arr,
        other => {
            return Err(format!(
                "Expected object or array, got {}",
                json_type_name(&other)
            ));
        }
    };

    let mut models = Vec::with_capacity(items.len());
    for item in items {
        match item {
            serde_json::Value::String(id) => {
                if !id.is_empty() {
                    models.push(RemoteModel {
                        id,
                        owned_by: None,
                        created: None,
                    });
                }
            }
            serde_json::Value::Object(obj) => {
                let id = obj
                    .get("id")
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string())
                    .or_else(|| {
                        // Some proxies use "name" or "model"
                        obj.get("name")
                            .or_else(|| obj.get("model"))
                            .and_then(|v| v.as_str())
                            .map(|s| s.to_string())
                    });
                let Some(id) = id.filter(|s| !s.is_empty()) else {
                    continue;
                };
                let owned_by = obj
                    .get("owned_by")
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string());
                let created = obj.get("created").and_then(|v| {
                    v.as_i64()
                        .or_else(|| v.as_u64().map(|n| n as i64))
                        .or_else(|| v.as_f64().map(|n| n as i64))
                });
                models.push(RemoteModel {
                    id,
                    owned_by,
                    created,
                });
            }
            _ => continue,
        }
    }

    models.sort_by(|a, b| a.id.cmp(&b.id));
    models.dedup_by(|a, b| a.id == b.id);
    Ok(models)
}

fn json_type_name(v: &serde_json::Value) -> &'static str {
    match v {
        serde_json::Value::Null => "null",
        serde_json::Value::Bool(_) => "bool",
        serde_json::Value::Number(_) => "number",
        serde_json::Value::String(_) => "string",
        serde_json::Value::Array(_) => "array",
        serde_json::Value::Object(_) => "object",
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConnectionTestResult {
    pub ok: bool,
    pub latency_ms: u64,
    pub status_code: Option<u16>,
    pub model_count: Option<usize>,
    pub message: String,
    pub base_url: String,
}

/// Probe provider connectivity via GET `{base_url}/models`.
/// Reports latency and model count. Does not log API keys.
pub fn test_connection(
    base_url: String,
    api_key: Option<String>,
) -> Result<ConnectionTestResult> {
    let normalized = base_url.trim().trim_end_matches('/').to_string();
    if normalized.is_empty() {
        return Err(err("base_url is required"));
    }

    let url = models_endpoint_url(&normalized);
    let started = std::time::Instant::now();

    let mut req = ureq::get(&url)
        .set("Accept", "application/json")
        .timeout(std::time::Duration::from_secs(15));

    if let Some(ref key) = api_key {
        let key = key.trim();
        if !key.is_empty() {
            req = req.set("Authorization", &format!("Bearer {key}"));
        }
    }

    match req.call() {
        Ok(resp) => {
            let latency_ms = started.elapsed().as_millis() as u64;
            let status = resp.status();
            let body = resp.into_string().unwrap_or_default();
            let count = serde_json::from_str::<serde_json::Value>(&body)
                .ok()
                .and_then(|v| parse_remote_models_json(v).ok())
                .map(|m| m.len());
            let message = match count {
                Some(n) => format!("OK · {n} model(s) · {latency_ms}ms"),
                None => format!("OK · HTTP {status} · {latency_ms}ms (could not parse model list)"),
            };
            Ok(ConnectionTestResult {
                ok: true,
                latency_ms,
                status_code: Some(status),
                model_count: count,
                message,
                base_url: normalized,
            })
        }
        Err(ureq::Error::Status(code, resp)) => {
            let latency_ms = started.elapsed().as_millis() as u64;
            let body = resp.into_string().unwrap_or_default();
            let snippet: String = body.chars().take(160).collect();
            let detail = if snippet.is_empty() {
                format!("HTTP {code}")
            } else {
                format!("HTTP {code}: {snippet}")
            };
            Ok(ConnectionTestResult {
                ok: false,
                latency_ms,
                status_code: Some(code),
                model_count: None,
                message: format!("Failed · {detail} · {latency_ms}ms"),
                base_url: normalized,
            })
        }
        Err(e) => {
            let latency_ms = started.elapsed().as_millis() as u64;
            Ok(ConnectionTestResult {
                ok: false,
                latency_ms,
                status_code: None,
                model_count: None,
                message: format!("Failed · {e} · {latency_ms}ms"),
                base_url: normalized,
            })
        }
    }
}

/// Resolve an API key for a provider group from the first model that has one.
pub fn resolve_provider_api_key(provider_id: &str) -> Result<Option<String>> {
    let state = load_models()?;
    let group = state
        .providers
        .iter()
        .find(|p| p.id == provider_id)
        .ok_or_else(|| err(format!("Provider '{provider_id}' not found")))?;

    for slug in &group.model_slugs {
        let m = get_model(slug)?;
        if let Some(k) = m.api_key {
            if !k.is_empty() {
                return Ok(Some(k));
            }
        }
    }
    Ok(None)
}

/// Fetch models for a known provider group (uses stored key when available).
pub fn fetch_provider_models(provider_id: String) -> Result<RemoteModelsResult> {
    let state = load_models()?;
    let group = state
        .providers
        .iter()
        .find(|p| p.id == provider_id)
        .ok_or_else(|| err(format!("Provider '{provider_id}' not found")))?
        .clone();

    let base = group
        .base_url
        .clone()
        .filter(|s| !s.is_empty())
        .ok_or_else(|| err("Provider has no base_url"))?;

    let key = resolve_provider_api_key(&provider_id)?;
    fetch_remote_models(base, key)
}

/// Test connection for a known provider group.
pub fn test_provider_connection(provider_id: String) -> Result<ConnectionTestResult> {
    let state = load_models()?;
    let group = state
        .providers
        .iter()
        .find(|p| p.id == provider_id)
        .ok_or_else(|| err(format!("Provider '{provider_id}' not found")))?
        .clone();

    let base = group
        .base_url
        .clone()
        .filter(|s| !s.is_empty())
        .ok_or_else(|| err("Provider has no base_url"))?;

    let key = resolve_provider_api_key(&provider_id)?;
    test_connection(base, key)
}

/// Fetch the remote model catalog from an OpenAI-compatible endpoint.
///
/// GET `{base_url}/models` with optional `Authorization: Bearer {api_key}`.
/// Does not log API keys. Timeout ~15s.
pub fn fetch_remote_models(
    base_url: String,
    api_key: Option<String>,
) -> Result<RemoteModelsResult> {
    let normalized = base_url.trim().trim_end_matches('/').to_string();
    if normalized.is_empty() {
        return Err(err("base_url is required"));
    }

    let url = models_endpoint_url(&normalized);

    let mut req = ureq::get(&url)
        .set("Accept", "application/json")
        .timeout(std::time::Duration::from_secs(15));

    if let Some(ref key) = api_key {
        let key = key.trim();
        if !key.is_empty() {
            req = req.set("Authorization", &format!("Bearer {key}"));
        }
    }

    let response = match req.call() {
        Ok(r) => r,
        Err(ureq::Error::Status(code, resp)) => {
            let body = resp.into_string().unwrap_or_default();
            let snippet: String = body.chars().take(200).collect();
            let msg = if snippet.is_empty() {
                format!("HTTP {code} from {url}")
            } else {
                format!("HTTP {code} from {url}: {snippet}")
            };
            return Ok(RemoteModelsResult {
                models: Vec::new(),
                error: Some(msg),
                base_url: normalized,
                count: 0,
            });
        }
        Err(e) => {
            // Transport / timeout — never include api_key in message
            return Ok(RemoteModelsResult {
                models: Vec::new(),
                error: Some(format!("Request failed for {url}: {e}")),
                base_url: normalized,
                count: 0,
            });
        }
    };

    let body = match response.into_string() {
        Ok(b) => b,
        Err(e) => {
            return Ok(RemoteModelsResult {
                models: Vec::new(),
                error: Some(format!("Failed to read response body: {e}")),
                base_url: normalized,
                count: 0,
            });
        }
    };

    let value: serde_json::Value = match serde_json::from_str(&body) {
        Ok(v) => v,
        Err(e) => {
            let snippet: String = body.chars().take(120).collect();
            return Ok(RemoteModelsResult {
                models: Vec::new(),
                error: Some(format!("Invalid JSON: {e} (body starts: {snippet:?})")),
                base_url: normalized,
                count: 0,
            });
        }
    };

    match parse_remote_models_json(value) {
        Ok(models) => {
            let count = models.len();
            Ok(RemoteModelsResult {
                models,
                error: None,
                base_url: normalized,
                count,
            })
        }
        Err(e) => Ok(RemoteModelsResult {
            models: Vec::new(),
            error: Some(e),
            base_url: normalized,
            count: 0,
        }),
    }
}

/// Apply shared endpoint/credentials to every `[model.*]` in a provider group.
pub fn update_provider(update: ProviderUpdate) -> Result<ModelsState> {
    let state = load_models()?;
    let group = state
        .providers
        .iter()
        .find(|p| p.id == update.provider_id)
        .ok_or_else(|| err(format!("Provider '{}' not found", update.provider_id)))?
        .clone();

    let path = paths::grok_config_toml()?;
    let text = toml_io::read_text(&path)?;
    let mut doc = toml_io::parse_document(&text)?;
    ensure_model_table(&mut doc)?;

    let model_root = doc["model"]
        .as_table_mut()
        .ok_or_else(|| err("[model] is not a table"))?;

    for slug in &group.model_slugs {
        let Some(t) = model_root.get_mut(slug.as_str()).and_then(|i| i.as_table_mut()) else {
            continue;
        };
        if let Some(ref url) = update.base_url {
            if url.is_empty() {
                t.remove("base_url");
            } else {
                t["base_url"] = value(url.as_str());
            }
        }
        if let Some(ref backend) = update.api_backend {
            if backend.is_empty() {
                t.remove("api_backend");
            } else {
                t["api_backend"] = value(backend.as_str());
            }
        }
        if let Some(ref key) = update.api_key {
            if key.is_empty() {
                t.remove("api_key");
            } else {
                t["api_key"] = value(key.as_str());
            }
        }
        if let Some(ref ek) = update.env_key {
            if ek.is_empty() {
                t.remove("env_key");
            } else {
                t["env_key"] = value(ek.as_str());
            }
        }
    }

    toml_io::write_document(&path, &doc)?;
    let _ = update.label; // label is UI-only for now (derived from URL)
    load_models()
}
