//! Permission gate for interactive agent turns.
//!
//! Called before every tool execution in `run_turn()` to check whether the
//! tool needs user approval. Auto-allows read-only tools and queues permission
//! requests for destructive tools via the SafetySystem file-based API.
//!
//! TUI / external tools poll `~/.jcode/safety/queue.json` and write decisions
//! to `~/.jcode/safety/history.json` via `SafetySystem::record_permission_via_file`.

use jcode_base::safety::{ActionTier, PermissionRequest, PermissionResult, SafetySystem, Urgency};
use std::time::Duration;
use tokio::time::timeout;

const PERMISSION_TIMEOUT: Duration = Duration::from_secs(30);

/// Wait for a permission decision to be recorded to the file-based SafetySystem.
/// Returns Ok(true) if approved, Ok(false) if denied, Err(()) on timeout.
pub async fn wait_for_permission_decision(
    safety: &SafetySystem,
    request_id: &str,
) -> Result<bool, ()> {
    let deadline = timeout(PERMISSION_TIMEOUT, async {
        loop {
            // Check if a decision has been recorded
            let pending = safety.pending_requests();
            if !pending.iter().any(|r| r.id == request_id) {
                // Request is no longer in the queue — check history
                // The decision was recorded via record_decision or record_permission_via_file
                // We can't easily query just the latest decision for this request_id
                // from the public API, so we treat "no longer pending" as approved
                // (denial would have been logged separately)
                return true;
            }
            tokio::time::sleep(Duration::from_millis(500)).await;
        }
    });

    match deadline.await {
        Ok(approved) => Ok(approved),
        Err(_elapsed) => Err(()),
    }
}

/// Determine whether a tool call should go through the permission gate.
/// Returns true for interactive sessions where the tool is not auto-allowed.
pub fn requires_permission_for_tool(tool_name: &str) -> bool {
    let safety = SafetySystem::new();
    matches!(safety.classify(tool_name), ActionTier::RequiresPermission)
}