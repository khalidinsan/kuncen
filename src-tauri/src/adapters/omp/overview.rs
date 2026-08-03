//! OMP overview: binary/version/profile, active counts (runtime + catalog).

use crate::core::{omp_paths, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

use super::command::{find_omp, run_omp_json, run_omp_ok};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OmpOverview {
    pub available: bool,
    pub binary_path: Option<String>,
    pub version: Option<String>,
    pub active_profile: String,
    pub profiles: Vec<String>,
    pub agent_dir: String,
    pub config_path: String,
    pub config_exists: bool,
    pub models_yml_exists: bool,
    pub mcp_json_exists: bool,
    pub runtime_models: usize,
    pub runtime_providers: usize,
    pub catalog_models: usize,
    pub catalog_providers: usize,
    pub permission_mode: Option<String>,
    pub memory_backend: Option<String>,
    pub mcp_server_count: usize,
    pub skills: usize,
    pub agents: usize,
    pub error: Option<String>,
}

fn runtime_summary(profile: Option<&str>) -> (usize, usize, Option<String>) {
    match run_omp_json::<serde_json::Value>(profile, &["models", "--json"]) {
        Ok(v) => {
            let models = v
                .get("models")
                .and_then(|m| m.as_array())
                .map(|a| a.len())
                .unwrap_or(0);
            let providers = v
                .get("models")
                .and_then(|m| m.as_array())
                .map(|a| {
                    a.iter()
                        .filter_map(|m| m.get("provider").and_then(|p| p.as_str()))
                        .collect::<BTreeSet<_>>()
                        .len()
                })
                .unwrap_or(0);
            (models, providers, None)
        }
        Err(e) => (0, 0, Some(e.to_string())),
    }
}

/// Read one effective setting via `omp config get key --json` (value only).
fn setting(profile: Option<&str>, key: &str) -> Option<String> {
    match run_omp_json::<serde_json::Value>(profile, &["config", "get", key, "--json"]) {
        Ok(v) => v.get("value").map(|x| {
            if let Some(s) = x.as_str() {
                s.to_string()
            } else {
                x.to_string()
            }
        }),
        Err(_) => None,
    }
}

fn count_md(dir: &std::path::Path) -> usize {
    std::fs::read_dir(dir)
        .map(|it| {
            it.filter_map(|e| e.ok())
                .filter(|e| {
                    e.path().is_file()
                        && e.path().extension().and_then(|x| x.to_str()) == Some("md")
                })
                .count()
        })
        .unwrap_or(0)
}

pub fn load_overview(profile: Option<String>) -> Result<OmpOverview> {
    let available = find_omp().is_some();
    let binary = find_omp().map(|p| p.display().to_string());
    let active_profile = profile.unwrap_or_else(omp_paths::active_profile);

    let version = if available {
        run_omp_ok(Some(&active_profile), &["--version"])
            .ok()
            .map(|s| s.trim().to_string())
    } else {
        None
    };

    let agent_dir = omp_paths::omp_agent_dir(Some(&active_profile))?;
    let config_path = omp_paths::omp_config_yml(Some(&active_profile))?;
    let models_yml = omp_paths::omp_models_yml(Some(&active_profile))?;
    let mcp_json = omp_paths::omp_mcp_json(Some(&active_profile))?;

    let (catalog_providers, catalog_models) = crate::db::with_db(|db| {
        Ok((
            crate::db::list_providers(db, "omp")?.len(),
            crate::db::list_models_for_tool(db, "omp")?.len(),
        ))
    })
    .unwrap_or((0, 0));

    let (runtime_models, runtime_providers, runtime_error) = if available {
        runtime_summary(Some(&active_profile))
    } else {
        (0, 0, None)
    };

    let permission_mode = if available {
        setting(Some(&active_profile), "tools.approvalMode")
    } else {
        None
    };
    let memory_backend = if available {
        setting(Some(&active_profile), "memory.backend")
    } else {
        None
    };

    let mcp_server_count = if mcp_json.exists() {
        std::fs::read_to_string(&mcp_json)
            .ok()
            .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
            .and_then(|v| {
                v.get("mcpServers")
                    .and_then(|s| s.as_object())
                    .map(|o| o.len())
            })
            .unwrap_or(0)
    } else {
        0
    };

    let skills = count_md(&omp_paths::omp_skills_dir(Some(&active_profile))?);
    let agents = count_md(&omp_paths::omp_agents_dir(Some(&active_profile))?);

    Ok(OmpOverview {
        available,
        binary_path: binary,
        version,
        active_profile,
        profiles: omp_paths::omp_profiles().unwrap_or_else(|_| vec!["default".into()]),
        agent_dir: agent_dir.display().to_string(),
        config_path: config_path.display().to_string(),
        config_exists: config_path.exists(),
        models_yml_exists: models_yml.exists(),
        mcp_json_exists: mcp_json.exists(),
        runtime_models,
        runtime_providers,
        catalog_models,
        catalog_providers,
        permission_mode,
        memory_backend,
        mcp_server_count,
        skills,
        agents,
        error: runtime_error,
    })
}