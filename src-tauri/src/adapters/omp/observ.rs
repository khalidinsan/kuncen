//! OMP observability: `omp stats --json`, `omp plugin doctor --json`,
//! and `omp usage --json --redact`.
//!
//! All calls are best-effort: a failing subcommand degrades the returned
//! `ObservState` instead of failing the whole request (except `usage`, which
//! surfaces its error since there is nothing else to show).

use crate::core::{err, Result};
use serde::{Deserialize, Serialize};

use super::command::run_omp_json;

/// Rolled-up counters from the `overall` block of `omp stats --json`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Overall {
    #[serde(default, rename = "totalRequests")]
    pub total_requests: u64,
    #[serde(default, rename = "successfulRequests")]
    pub successful: u64,
    #[serde(default, rename = "failedRequests")]
    pub failed: u64,
    #[serde(default, rename = "errorRate")]
    pub error_rate: f64,
    #[serde(default, rename = "totalInputTokens")]
    pub tokens_in: u64,
    #[serde(default, rename = "totalOutputTokens")]
    pub tokens_out: u64,
    #[serde(default, rename = "totalCacheReadTokens")]
    pub cache_read: u64,
    #[serde(default, rename = "totalCost")]
    pub cost: f64,
    #[serde(default, rename = "cacheRate")]
    pub cache_rate: f64,
}

/// The `overall` section of the stats payload, wrapped so `ObservState.stats`
/// stays optional.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Stats {
    pub overall: Overall,
}

/// Per-model row from the `byModel` section of `omp stats --json`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ModelStat {
    #[serde(default)]
    pub model: String,
    #[serde(default)]
    pub provider: String,
    #[serde(default, rename = "totalRequests")]
    pub requests: u64,
    #[serde(default, rename = "failedRequests")]
    pub errors: u64,
    #[serde(default, rename = "errorRate")]
    pub error_rate: f64,
    #[serde(default, rename = "totalInputTokens")]
    pub tokens_in: u64,
    #[serde(default, rename = "totalOutputTokens")]
    pub tokens_out: u64,
    #[serde(default, rename = "totalCost")]
    pub cost: f64,
    #[serde(default, rename = "avgTokensPerSecond")]
    pub avg_tokens_per_sec: Option<f64>,
}

/// One entry of `omp plugin doctor --json` (array of `{name, status, message}`).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PluginHealth {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub message: String,
}

/// Payload returned to the frontend for both stats and usage views.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ObservState {
    pub stats: Option<Stats>,
    pub models: Vec<ModelStat>,
    pub plugins: Vec<PluginHealth>,
    pub usage_summary: Option<serde_json::Value>,
    pub error: Option<String>,
}

/// Max number of per-model rows surfaced to the UI.
const MAX_MODELS: usize = 20;

fn parse_stats(v: &serde_json::Value) -> (Option<Stats>, Vec<ModelStat>) {
    let stats = v
        .get("overall")
        .and_then(|o| serde_json::from_value::<Overall>(o.clone()).ok())
        .map(|overall| Stats { overall });
    let models = v
        .get("byModel")
        .and_then(|m| serde_json::from_value::<Vec<ModelStat>>(m.clone()).ok())
        .unwrap_or_default();
    let models = models.into_iter().take(MAX_MODELS).collect();
    (stats, models)
}

/// Load stats + plugin health. Individual subcommand failures degrade the
/// result instead of failing: `error` carries the message(s), and the failing
/// section is left empty (`stats: None` / `models: []` / `plugins: []`).
pub fn load_state(profile: Option<String>) -> Result<ObservState> {
    let p = profile.as_deref();
    let mut error = None;

    let (stats, models) = match run_omp_json::<serde_json::Value>(p, &["stats", "--json"]) {
        Ok(v) => parse_stats(&v),
        Err(e) => {
            error = Some(format!("stats: {}", e.to_string()));
            (None, Vec::new())
        }
    };

    let plugins = match run_omp_json::<Vec<PluginHealth>>(p, &["plugin", "doctor", "--json"]) {
        Ok(v) => v,
        Err(e) => {
            let msg = format!("plugin doctor: {}", e.to_string());
            error = Some(match error {
                Some(prev) => format!("{prev}; {msg}"),
                None => msg,
            });
            Vec::new()
        }
    };

    Ok(ObservState {
        stats,
        models,
        plugins,
        usage_summary: None,
        error,
    })
}

/// Run `omp usage --json --redact` and surface the whole redacted document in
/// `usage_summary` (stats/plugins left empty). The `--redact` flag already
/// strips account identifiers, so no plaintext tokens reach the frontend.
pub fn usage(profile: Option<String>) -> Result<ObservState> {
    let value = run_omp_json::<serde_json::Value>(
        profile.as_deref(),
        &["usage", "--json", "--redact"],
    )
    .map_err(|e| err(format!("omp usage failed: {e}")))?;
    Ok(ObservState {
        stats: None,
        models: Vec::new(),
        plugins: Vec::new(),
        usage_summary: Some(value),
        error: None,
    })
}

/// Tauri command: overall observability state (stats + plugin health).
pub fn omp_observ(profile: Option<String>) -> Result<ObservState> {
    load_state(profile)
}

/// Tauri command: usage limits report (redacted JSON).
pub fn omp_observ_usage(profile: Option<String>) -> Result<ObservState> {
    usage(profile)
}
