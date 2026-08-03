//! OMP (Oh My Pi) adapter — kuncén settings hub for the omp coding CLI.
//!
//! Layout:
//! - `command` — binary discovery + subprocess runner (JSON-aware)
//! - `overview` — profile / version / counts
//! - `settings` — `omp config list|get|set|reset` bridge (curated + raw table)
//! - `models` — catalog (shared SQLite, tool='omp') + models.yml sync
//! - `mcp` — `~/.omp/agent/mcp.json` / project `.omp/mcp.json`
//! - `context` — AGENTS.md / RULES.md / SYSTEM.md / APPEND_SYSTEM.md / TITLE_SYSTEM.md
//! - `agents` — task agent markdown discovery + editor
//! - `skills` — skills discovery + editor + ignore toggles
//! - `observ` — stats / usage / plugin doctor
//!
//! Every Tauri command lives in `lib.rs` (registered by the integration step);
//! modules here expose plain `pub fn` handlers returning `Result<T, String>`.

pub mod command;
pub mod overview;
pub mod settings;
pub mod models;
pub mod mcp;
pub mod context;
pub mod agents;
pub mod skills;
pub mod observ;

pub use overview::{load_overview, OmpOverview};
pub use settings::{SettingRow, SettingValue};
pub use models::OmpModelsState;
pub use mcp::McpState;
pub use context::ContextFile;
pub use agents::{AgentFile, AgentState};
pub use skills::{SkillInfo, SkillsState};
pub use observ::ObservState;

use crate::core::{omp_paths, ToolInfo};

pub fn tool_info() -> crate::core::Result<ToolInfo> {
    let available = command::find_omp().is_some();
    let agent = omp_paths::omp_agent_dir(None)?;
    let config = omp_paths::omp_config_yml(None)?;
    Ok(ToolInfo {
        id: "omp".into(),
        name: "Oh My Pi".into(),
        description: "OMP coding agent — settings, models, MCP, context, agents, skills".into(),
        home_dir: agent.display().to_string(),
        config_path: config.display().to_string(),
        available,
    })
}
