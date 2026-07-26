use super::{err, Result};
use std::path::PathBuf;

/// Resolve `$GROK_HOME` or `~/.grok`.
pub fn grok_home() -> Result<PathBuf> {
    if let Ok(v) = std::env::var("GROK_HOME") {
        let p = PathBuf::from(v);
        if !p.as_os_str().is_empty() {
            return Ok(p);
        }
    }
    let home = dirs::home_dir().ok_or_else(|| err("Could not resolve home directory"))?;
    Ok(home.join(".grok"))
}

pub fn grok_config_toml() -> Result<PathBuf> {
    Ok(grok_home()?.join("config.toml"))
}

pub fn grok_pager_toml() -> Result<PathBuf> {
    Ok(grok_home()?.join("pager.toml"))
}

pub fn grok_rules_dir() -> Result<PathBuf> {
    Ok(grok_home()?.join("rules"))
}

pub fn path_exists(p: &std::path::Path) -> bool {
    p.exists()
}
