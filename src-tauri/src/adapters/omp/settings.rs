//! OMP config bridge: `omp config list|get|set|reset`.
//!
//! All reads/writes go through the `omp` binary (`command::run_omp_*`) — we
//! never parse `config.yml` directly. Values round-trip as JSON per OMP's own
//! schema, so a string setting is stored as raw text while arrays/records are
//! JSON-encoded (mirroring `omp config get...--json` output shape).

use crate::core::{err, Result};
use serde::{Deserialize, Serialize};

use super::command::{parse_json_suffix, run_omp, run_omp_json, run_omp_ok};

/// One entry from `omp config list --json` (`key -> { value, type, description }`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SettingRow {
    pub key: String,
    pub value: serde_json::Value,
    pub kind: String,
    pub description: String,
}

/// One entry from `omp config get <key> --json` (`{ key, value, type, description }`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SettingValue {
    pub key: String,
    pub value: serde_json::Value,
    pub kind: String,
    pub description: String,
}

/// `omp_settings_list` — resolved settings for a profile, sorted by key.
pub fn list_settings(profile: Option<String>) -> Result<Vec<SettingRow>> {
    let obj: serde_json::Value =
        run_omp_json(profile.as_deref(), &["config", "list", "--json"])?;
    let mut rows: Vec<SettingRow> = obj
        .as_object()
        .map(|map| {
            map.iter()
                .map(|(k, entry)| SettingRow {
                    key: k.clone(),
                    value: entry.get("value").cloned().unwrap_or(serde_json::Value::Null),
                    kind: entry
                        .get("type")
                        .and_then(|t| t.as_str())
                        .unwrap_or("")
                        .to_string(),
                    description: entry
                        .get("description")
                        .and_then(|t| t.as_str())
                        .unwrap_or("")
                        .to_string(),
                })
                .collect()
        })
        .unwrap_or_default();
    rows.sort_by(|a, b| a.key.cmp(&b.key));
    Ok(rows)
}

/// `omp_settings_get` — read one effective setting.
///
/// On a non-zero exit we surface the raw stderr (OMP often appends the allowed
/// enum values there) instead of a generic failure.
pub fn get_setting(profile: Option<String>, key: String) -> Result<SettingValue> {
    let out = run_omp(profile.as_deref(), &["config", "get", key.as_str(), "--json"])?;
    if out.status != 0 {
        let stderr = out.stderr.trim();
        let mut msg = format!("omp config get {} failed ({})", key, out.status);
        if !stderr.is_empty() {
            msg.push_str(&format!(": {stderr}"));
        }
        return Err(err(msg));
    }
    let v: serde_json::Value = parse_json_suffix(&out.stdout)?;
    Ok(SettingValue {
        key: v
            .get("key")
            .and_then(|k| k.as_str())
            .unwrap_or(&key)
            .to_string(),
        value: v.get("value").cloned().unwrap_or(serde_json::Value::Null),
        kind: v
            .get("type")
            .and_then(|t| t.as_str())
            .unwrap_or("")
            .to_string(),
        description: v
            .get("description")
            .and_then(|t| t.as_str())
            .unwrap_or("")
            .to_string(),
    })
}

/// `omp_settings_set` — write a raw value, then return the freshly-resolved setting.
pub fn set_setting(profile: Option<String>, key: String, value: String) -> Result<SettingValue> {
    let args = ["config", "set", key.as_str(), value.as_str()];
    run_omp_ok(profile.as_deref(), &args)?;
    get_setting(profile, key)
}

/// `omp_settings_reset` — restore the default, then return the resolved value.
pub fn reset_setting(profile: Option<String>, key: String) -> Result<SettingValue> {
    run_omp_ok(profile.as_deref(), &["config", "reset", key.as_str()])?;
    get_setting(profile, key)
}