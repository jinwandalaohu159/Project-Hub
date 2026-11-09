//! Connecting Claude Code to Project Hub's MCP server for the user: finding the `claude` program,
//! and adding the server to its user-level settings, the same as running
//! `claude mcp add --transport http --scope user project-hub <url>` in a terminal.
//!
//! An app started from the desktop does not see the PATH a terminal sets up (macOS especially), so
//! the usual install places are looked at too, and they go on the PATH `claude` runs with: an npm
//! install is a Node script that needs `node` next to it.

use serde::Serialize;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const SERVER_NAME: &str = "project-hub";

#[derive(Debug, Clone, Serialize)]
pub struct ClaudeCodeStatus {
    /// Where `claude` is; None when it is not installed (or not where it usually is).
    pub cli: Option<String>,
    /// Claude Code's user settings already point at `url`.
    pub connected: bool,
}

pub fn status(url: &str) -> ClaudeCodeStatus {
    ClaudeCodeStatus { cli: find_cli().map(|path| path.display().to_string()), connected: connected(url) }
}

/// Adds the server at `url` to Claude Code's user settings, replacing an earlier one (say, from
/// before the port changed).
pub fn connect(url: &str) -> Result<ClaudeCodeStatus, String> {
    let cli = find_cli().ok_or_else(|| "CLAUDE_CODE_NOT_FOUND".to_string())?;
    // Fails when there is none, which is fine.
    let _ = run(&cli, &["mcp", "remove", "--scope", "user", SERVER_NAME]);
    run(&cli, &["mcp", "add", "--transport", "http", "--scope", "user", SERVER_NAME, url])?;
    Ok(status(url))
}

fn run(cli: &Path, args: &[&str]) -> Result<(), String> {
    let mut command = Command::new(cli);
    command.args(args).env("PATH", search_path(cli)).stdin(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x08000000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    let output = command.output().map_err(|error| format!("CLAUDE_CODE_FAILED:{error}"))?;
    if output.status.success() {
        return Ok(());
    }
    let said = String::from_utf8_lossy(&output.stderr).trim().to_string();
    let said = if said.is_empty() { String::from_utf8_lossy(&output.stdout).trim().to_string() } else { said };
    Err(format!("CLAUDE_CODE_FAILED:{said}"))
}

/// Whether Claude Code's user settings (`~/.claude.json`) have this server at `url`.
fn connected(url: &str) -> bool {
    let Some(file) = settings_file() else {
        return false;
    };
    let Ok(text) = std::fs::read_to_string(file) else {
        return false;
    };
    serde_json::from_str::<serde_json::Value>(&text)
        .ok()
        .and_then(|settings| settings["mcpServers"][SERVER_NAME]["url"].as_str().map(|found| found == url))
        .unwrap_or(false)
}

fn settings_file() -> Option<PathBuf> {
    match std::env::var_os("CLAUDE_CONFIG_DIR") {
        Some(dir) => Some(PathBuf::from(dir).join(".claude.json")),
        None => Some(dirs::home_dir()?.join(".claude.json")),
    }
}

/// The places `claude` is usually installed besides the PATH: the native installer, npm (and the
/// folders Node version managers and Homebrew put programs in).
fn install_dirs() -> Vec<PathBuf> {
    let mut dirs_found = Vec::new();
    if let Some(home) = dirs::home_dir() {
        dirs_found.push(home.join(".local").join("bin"));
        dirs_found.push(home.join(".claude").join("local"));
        dirs_found.push(home.join(".npm-global").join("bin"));
        dirs_found.push(home.join(".bun").join("bin"));
        dirs_found.push(home.join(".volta").join("bin"));
    }
    if cfg!(windows) {
        if let Some(appdata) = std::env::var_os("APPDATA") {
            dirs_found.push(PathBuf::from(appdata).join("npm"));
        }
    } else {
        dirs_found.push(PathBuf::from("/opt/homebrew/bin"));
        dirs_found.push(PathBuf::from("/usr/local/bin"));
        dirs_found.push(PathBuf::from("/usr/bin"));
    }
    dirs_found
}

fn names() -> &'static [&'static str] {
    if cfg!(windows) {
        &["claude.exe", "claude.cmd"]
    } else {
        &["claude"]
    }
}

fn find_cli() -> Option<PathBuf> {
    let path_dirs: Vec<PathBuf> = std::env::var_os("PATH").map(|paths| std::env::split_paths(&paths).collect()).unwrap_or_default();
    path_dirs
        .into_iter()
        .chain(install_dirs())
        .flat_map(|dir| names().iter().map(move |name| dir.join(name)))
        .find(|candidate| candidate.is_file())
}

/// The PATH `claude` runs with: its own folder and the install places first, then the app's own.
fn search_path(cli: &Path) -> std::ffi::OsString {
    let mut dirs_list: Vec<PathBuf> = cli.parent().map(Path::to_path_buf).into_iter().collect();
    dirs_list.extend(install_dirs());
    if let Some(paths) = std::env::var_os("PATH") {
        dirs_list.extend(std::env::split_paths(&paths));
    }
    std::env::join_paths(dirs_list).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_server_counts_as_connected_only_at_this_address() {
        let dir = tempfile::TempDir::new().unwrap();
        let file = dir.path().join(".claude.json");
        std::fs::write(&file, r#"{ "mcpServers": { "project-hub": { "type": "http", "url": "http://127.0.0.1:47821/mcp" } } }"#).unwrap();
        std::env::set_var("CLAUDE_CONFIG_DIR", dir.path());
        assert!(connected("http://127.0.0.1:47821/mcp"));
        assert!(!connected("http://127.0.0.1:50000/mcp"));
        std::fs::write(&file, "{}").unwrap();
        assert!(!connected("http://127.0.0.1:47821/mcp"));
        std::env::remove_var("CLAUDE_CONFIG_DIR");
    }

    #[test]
    fn claude_runs_with_its_own_folder_first() {
        let cli = PathBuf::from("/somewhere/bin/claude");
        let path = search_path(&cli);
        assert_eq!(std::env::split_paths(&path).next().unwrap(), PathBuf::from("/somewhere/bin"));
    }
}
