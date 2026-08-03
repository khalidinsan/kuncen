pub mod paths;
pub mod toml_io;
pub mod omp_paths;

use serde::{Deserialize, Serialize};

/// Stable id for a CLI tool adapter (extensible later: claude, codex, …).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ToolId {
    Grok,
    Omp,
}

impl ToolId {
    pub fn as_str(&self) -> &'static str {
        match self {
            ToolId::Grok => "grok",
            ToolId::Omp => "omp",
        }
    }

    pub fn from_str_loose(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "grok" => Some(ToolId::Grok),
            "omp" | "oh-my-pi" | "ohmy pi" => Some(ToolId::Omp),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolInfo {
    pub id: String,
    pub name: String,
    pub description: String,
    pub home_dir: String,
    pub config_path: String,
    pub available: bool,
}

#[derive(Debug, thiserror::Error)]
pub enum KuncenError {
    #[error("{0}")]
    Message(String),
    #[error(transparent)]
    Io(#[from] std::io::Error),
    #[error(transparent)]
    TomlDe(#[from] toml::de::Error),
    #[error(transparent)]
    TomlEdit(#[from] toml_edit::TomlError),
    #[error(transparent)]
    Json(#[from] serde_json::Error),
}

impl Serialize for KuncenError {
    fn serialize<S>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        serializer.serialize_str(&self.to_string())
    }
}

pub type Result<T> = std::result::Result<T, KuncenError>;

pub fn err(msg: impl Into<String>) -> KuncenError {
    KuncenError::Message(msg.into())
}
