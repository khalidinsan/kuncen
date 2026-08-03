//! OMP binary discovery + subprocess runner with JSON envelope helpers.
//!
//! - Binary resolution: `KUNCEN_OMP_PATH` env -> `$PATH` -> well-known install dirs.
//! - Runs the binary directly (`Command::new`), never through a shell.
//! - `run_omp_json` tolerates non-JSON preamble lines (e.g. `omp stats` prints
//!   "Syncing session files..." before the JSON document).

use crate::core::{err, Result};
use serde::de::DeserializeOwned;
use std::path::PathBuf;
use std::process::Command;

/// Well-known install dirs checked after PATH (Homebrew, Linuxbrew, ~/.local).
pub const DEFAULT_CANDIDATES: &[&str] = &[
    "/opt/homebrew/bin/omp",
    "/usr/local/bin/omp",
    "/home/linuxbrew/.linuxbrew/bin/omp",
    "~/.local/bin/omp",
];

/// Locate the `omp` binary.
pub fn find_omp() -> Option<PathBuf> {
    if let Ok(p) = std::env::var("KUNCEN_OMP_PATH") {
        let p = PathBuf::from(p.trim());
        if p.is_file() {
            return Some(p);
        }
    }
    if let Some(paths) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&paths) {
            let cand = dir.join("omp");
            if cand.is_file() {
                return Some(cand);
            }
        }
    }
    for c in DEFAULT_CANDIDATES {
        let expanded = if let Some(rest) = c.strip_prefix("~/") {
            dirs::home_dir().map(|h| h.join(rest)).unwrap_or_else(|| PathBuf::from(c))
        } else {
            PathBuf::from(c)
        };
        if expanded.is_file() {
            return Some(expanded);
        }
    }
    None
}

#[derive(Debug, Clone)]
pub struct OmpOutput {
    pub status: i32,
    pub stdout: String,
    pub stderr: String,
}

/// Run `omp [--profile <p>] <args>...`. Errors only when the binary cannot run.
pub fn run_omp(profile: Option<&str>, args: &[&str]) -> Result<OmpOutput> {
    let bin = find_omp()
        .ok_or_else(|| err("omp binary not found (set KUNCEN_OMP_PATH or add it to PATH)"))?;
    let mut cmd = Command::new(&bin);
    if let Some(p) = profile {
        let p = p.trim();
        if !p.is_empty() && p != "default" {
            cmd.arg("--profile").arg(p);
        }
    }
    cmd.args(args);
    let out = cmd
        .output()
        .map_err(|e| err(format!("failed to run {}: {e}", bin.display())))?;
    Ok(OmpOutput {
        status: out.status.code().unwrap_or(-1),
        stdout: String::from_utf8_lossy(&out.stdout).to_string(),
        stderr: String::from_utf8_lossy(&out.stderr).to_string(),
    })
}

/// Run and require exit status 0; returns stdout.
pub fn run_omp_ok(profile: Option<&str>, args: &[&str]) -> Result<String> {
    let out = run_omp(profile, args)?;
    if out.status != 0 {
        let stderr = out.stderr.trim();
        return Err(err(format!(
            "omp {} failed ({}){}",
            args.join(" "),
            out.status,
            if stderr.is_empty() {
                String::new()
            } else {
                format!(": {stderr}")
            }
        )));
    }
    Ok(out.stdout)
}

/// Run and parse stdout as a JSON document, tolerating a preamble of
/// non-JSON lines before the document (e.g. `Syncing session files...`).
pub fn run_omp_json<T: DeserializeOwned>(profile: Option<&str>, args: &[&str]) -> Result<T> {
    let stdout = run_omp_ok(profile, args)?;
    parse_json_suffix(&stdout)
}

/// Try parsing the whole string as JSON; failing that, try every suffix
/// starting after a newline (preamble skip). Last resort: error with a sample.
pub fn parse_json_suffix<T: DeserializeOwned>(stdout: &str) -> Result<T> {
    let s = stdout.trim();
    if let Ok(v) = serde_json::from_str(s) {
        return Ok(v);
    }
    for (i, _) in s.match_indices('\n') {
        let candidate = s[i + 1..].trim_start();
        if let Ok(v) = serde_json::from_str(candidate) {
            return Ok(v);
        }
    }
    Err(err(format!(
        "omp output is not valid JSON: {}",
        truncate(s)
    )))
}

fn truncate(s: &str) -> String {
    let chars: Vec<char> = s.chars().take(240).collect();
    if s.chars().count() > 240 {
        let mut t: String = chars.into_iter().collect();
        t.push('…');
        t
    } else {
        chars.into_iter().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::parse_json_suffix;
    use serde_json::Value;

    #[test]
    fn plain_json() {
        let v: Value = parse_json_suffix(r#"{"a":1}"#).unwrap();
        assert_eq!(v["a"], 1);
    }

    #[test]
    fn preamble_json() {
        let v: Value = parse_json_suffix("Syncing session files...\n{\"a\":2}\n").unwrap();
        assert_eq!(v["a"], 2);
    }

    #[test]
    fn array_with_preamble() {
        let v: Vec<Value> = parse_json_suffix("note\n[1,2,3]").unwrap();
        assert_eq!(v.len(), 3);
    }

    #[test]
    fn garbage_fails() {
        assert!(parse_json_suffix::<Value>("not json at all").is_err());
    }
}