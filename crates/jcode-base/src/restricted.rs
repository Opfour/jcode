//! Restricted mode for swarm sub-agents.
//!
//! When a swarm sub-agent is spawned, the coordinator sets
//! `JCODE_RESTRICTED_MODE=1` to signal that this session should run with a
//! reduced tool set (no bash, write, edit, patch, mcp connect, or spawn).
//!
//! Enforcement lives in the agent tool loop, next to `validate_tool_allowed`.

use std::env;

const RESTRICTED_MODE_ENV: &str = "JCODE_RESTRICTED_MODE";

/// Returns true when the current session is a swarm sub-agent that should
/// have restricted tool access.
pub fn is_restricted_mode() -> bool {
    env::var(RESTRICTED_MODE_ENV)
        .map(|v| v == "1")
        .unwrap_or(false)
}

/// Tools that should be blocked in restricted mode.
pub const RESTRICTED_TOOLS: &[&str] = &[
    "bash",
    "write",
    "edit",
    "patch",
    "multiedit",
    "apply_patch",
    "mcp",
    "mcp_connect",
    "spawn_terminal",
];

/// Checks whether a tool name is allowed in restricted mode.
pub fn tool_allowed_in_restricted_mode(name: &str) -> bool {
    let name = name.strip_prefix("functions.").unwrap_or(name);
    !RESTRICTED_TOOLS.contains(&name)
}
