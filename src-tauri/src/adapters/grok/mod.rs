mod models;
mod mcp;
mod ui;
mod instructions;
mod overview;
mod catalog;

pub use models::*;
pub use mcp::*;
pub use ui::*;
pub use instructions::*;
pub use overview::*;
pub use catalog::*;

use crate::core::{paths, ToolInfo, Result};

pub fn tool_info() -> Result<ToolInfo> {
    let home = paths::grok_home()?;
    let config = paths::grok_config_toml()?;
    Ok(ToolInfo {
        id: "grok".into(),
        name: "Grok Build".into(),
        description: "SpaceXAI coding agent CLI — models, MCP, instructions, UI".into(),
        home_dir: home.display().to_string(),
        config_path: config.display().to_string(),
        available: paths::path_exists(&home) || paths::path_exists(&config),
    })
}
