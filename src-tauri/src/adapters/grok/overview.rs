use crate::core::{paths, toml_io, Result};
use serde::{Deserialize, Serialize};
use std::process::Command;

use super::{load_instructions, load_mcp, load_models, load_ui};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GrokOverview {
    pub home_dir: String,
    pub config_path: String,
    pub config_exists: bool,
    pub default_model: Option<String>,
    pub model_count: usize,
    pub mcp_count: usize,
    pub mcp_enabled_count: usize,
    pub ui_permission_mode: Option<String>,
    pub ui_yolo: Option<bool>,
    pub global_rules_count: usize,
    pub inspect_text: Option<String>,
    pub inspect_error: Option<String>,
    pub grok_version: Option<String>,
}

pub fn load_overview(run_inspect: bool) -> Result<GrokOverview> {
    let home = paths::grok_home()?;
    let config = paths::grok_config_toml()?;
    let models = load_models()?;
    let mcp = load_mcp()?;
    let ui = load_ui()?;
    let instructions = load_instructions(None, false)?;

    let mcp_enabled_count = mcp.servers.iter().filter(|s| s.enabled).count();

    let mut inspect_text = None;
    let mut inspect_error = None;
    let mut grok_version = None;

    if run_inspect {
        match Command::new("grok").arg("inspect").output() {
            Ok(out) => {
                if out.status.success() {
                    inspect_text = Some(String::from_utf8_lossy(&out.stdout).to_string());
                } else {
                    inspect_error = Some(format!(
                        "grok inspect failed: {}",
                        String::from_utf8_lossy(&out.stderr)
                    ));
                }
            }
            Err(e) => {
                inspect_error = Some(format!("Could not run `grok`: {e}"));
            }
        }
    }

    match Command::new("grok").arg("--version").output() {
        Ok(out) if out.status.success() => {
            grok_version = Some(String::from_utf8_lossy(&out.stdout).trim().to_string());
        }
        _ => {}
    }

    // light touch so unused import warning doesn't fire if we expand later
    let _ = toml_io::read_text(&config);

    Ok(GrokOverview {
        home_dir: home.display().to_string(),
        config_path: config.display().to_string(),
        config_exists: config.exists(),
        default_model: models.default,
        model_count: models.models.len(),
        mcp_count: mcp.servers.len(),
        mcp_enabled_count,
        ui_permission_mode: ui.permission_mode,
        ui_yolo: ui.yolo,
        global_rules_count: instructions.global.len(),
        inspect_text,
        inspect_error,
        grok_version,
    })
}

pub fn read_raw_config() -> Result<String> {
    let path = paths::grok_config_toml()?;
    toml_io::read_text(&path)
}

pub fn write_raw_config(content: &str) -> Result<()> {
    // Validate parse first
    toml_io::parse_document(content)?;
    let path = paths::grok_config_toml()?;
    toml_io::write_text(&path, content)
}
