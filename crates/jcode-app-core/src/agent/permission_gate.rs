//! Optional permission gate for interactive agent turns.
//!
//! Before a mutating tool runs, the gate enqueues a request through the
//! file-based `SafetySystem` API (`~/.jcode/safety/`). The TUI permissions app
//! (`jcode-tui-permissions`) or any external tool polls that queue, records the
//! decision, and this gate reads the recorded decision and fails closed.
//!
//! The gate is opt-in because no wiring currently auto-launches the permissions
//! UI for every session: with `JCODE_PERMISSION_GATE=1` (or `true`/`yes`) a
//! queued request that nobody answers denies the tool call instead of hanging
//! the agent forever.

use jcode_base::safety::{
    self, ActionTier, PermissionRequest, PermissionResult, SafetySystem, Urgency,
};
use std::time::Duration;
use tokio::time::{sleep, timeout};

/// How long to wait for a human decision before failing closed.
const PERMISSION_TIMEOUT: Duration = Duration::from_secs(120);
const POLL_INTERVAL: Duration = Duration::from_millis(500);

const GATE_ENV: &str = "JCODE_PERMISSION_GATE";

/// Outcome of gating one tool call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GateOutcome {
    /// Tool may run.
    Allowed,
    /// Tool must not run; the string is shown to the model.
    Denied(String),
}

/// True when interactive gating is enabled for this process.
pub fn enabled() -> bool {
    std::env::var(GATE_ENV)
        .map(|value| matches!(value.trim().to_ascii_lowercase().as_str(), "1" | "true" | "yes"))
        .unwrap_or(false)
}

/// Read-only tools are auto-allowed; everything else needs a decision.
pub fn requires_permission(tool_name: &str) -> bool {
    matches!(
        SafetySystem::new().classify(tool_name),
        ActionTier::RequiresPermission
    )
}

/// Ask for permission for one tool call and wait for the recorded decision.
pub async fn request_permission(
    session_id: &str,
    tool_name: &str,
    intent: Option<&str>,
    model: &str,
) -> GateOutcome {
    let system = SafetySystem::new();
    if !matches!(system.classify(tool_name), ActionTier::RequiresPermission) {
        return GateOutcome::Allowed;
    }

    let summary = intent.unwrap_or(tool_name);
    let request = PermissionRequest {
        id: safety::new_request_id(),
        action: tool_name.to_string(),
        description: format!("'{}' wants to run: {}", model, summary),
        rationale: intent.unwrap_or_default().to_string(),
        urgency: Urgency::Normal,
        wait: true,
        created_at: chrono::Utc::now(),
        context: Some(serde_json::json!({
            "session_id": session_id,
            "tool": tool_name,
        })),
    };
    let request_id = request.id.clone();

    match system.request_permission(request) {
        PermissionResult::Approved { .. } => GateOutcome::Allowed,
        PermissionResult::Denied { reason } => GateOutcome::Denied(format!(
            "Permission denied for '{}': {}",
            tool_name,
            reason.unwrap_or_else(|| "no reason given".to_string())
        )),
        PermissionResult::Queued { .. } | PermissionResult::Timeout => {
            let waiting = async {
                loop {
                    // Re-read from disk: the decision may be written by another
                    // process (TUI, companion, CLI).
                    if let Some(decision) = SafetySystem::new().decision_for(&request_id) {
                        return decision.approved;
                    }
                    sleep(POLL_INTERVAL).await;
                }
            };

            match timeout(PERMISSION_TIMEOUT, waiting).await {
                Ok(true) => GateOutcome::Allowed,
                Ok(false) => GateOutcome::Denied(format!(
                    "Permission denied for '{}' by the user",
                    tool_name
                )),
                Err(_) => GateOutcome::Denied(format!(
                    "Permission timed out for '{}': no decision in {}s",
                    tool_name,
                    PERMISSION_TIMEOUT.as_secs()
                )),
            }
        }
    }
}
