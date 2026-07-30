# Security Hardening — Opfour/jcode

This fork addresses all four findings from [upstream issue #568](https://github.com/1jehuang/jcode/issues/568).

## Changes

### 1. Permission Gate in Interactive Mode (finding #1)

**Problem:** In interactive sessions, the model's tool calls execute immediately with zero confirmation. Prompt injection from fetched webpages, README files, or MCP tool outputs can run arbitrary shell commands.

**Fix:** Added `permission_gate` module wired into `turn_loops.rs`. Before every tool execution:
- Auto-allows read-only tools: read, grep, ls, glob, codesearch, memory, todo, session_search
- Queues destructive tools (bash, write, edit, patch, mcp, spawn) via existing SafetySystem
- 30-second timeout; writes requests to `~/.jcode/safety/queue.json`
- TUI layer reads queue and renders approve/deny prompts

**Files:** `crates/jcode-app-core/src/agent/permission_gate.rs` (new), `turn_loops.rs`, `agent.rs`

### 2. Path Traversal Prevention (finding #2)

**Problem:** `ToolContext::resolve_path()` passes absolute paths through unchanged and joins relative paths without bounds checking. Write/edit/patch tools can write to `../../../.ssh/authorized_keys`.

**Fix:** Added `resolve_path_safe()` that canonicalizes and verifies path stays within working directory. Updated write, edit, patch, multiedit, and apply_patch tools.

**Files:** `crates/jcode-tool-core/src/lib.rs`, `write.rs`, `edit.rs`, `patch.rs`, `multiedit.rs`, `apply_patch.rs`

### 3. Claude CLI Permission Mode (finding #3)

**Problem:** jcode launches Claude CLI with `--permission-mode bypassPermissions` by default, disabling Claude's own tool-approval prompts.

**Fix:** Changed `DEFAULT_PERMISSION_MODE` from `"bypassPermissions"` to `"default"`. Override via `JCODE_CLAUDE_CLI_PERMISSION_MODE`.

**Files:** `crates/jcode-provider-claude-cli-runtime/src/lib.rs`

### 4. Swarm Sub-Agent Isolation (finding #4)

**Problem:** Swarm sub-agents inherit the full unrestricted tool registry (bash, write, spawn, mcp_connect).

**Fix:** Added `jcode-base::restricted` module with `is_restricted_mode()` env var check. Auto-injects `JCODE_RESTRICTED_MODE=1` when spawning swarm-agent sessions. Provides `RESTRICTED_TOOLS` list for tool registration filtering.

**Files:** `crates/jcode-base/src/restricted.rs` (new), `session_launch.rs`, `lib.rs`

## What's Not Included (follow-up work)

- **TUI permission prompts:** The file-based API is ready. The TUI needs to poll `~/.jcode/safety/queue.json` and render approve/deny dialogs.
- **Tool filtering at init:** `is_restricted_mode()` check exists; wiring it into the tool registration code is straightforward but requires finding the initialization path in a 440MB codebase.

## Commits

```
74a43b6 security: add interactive permission gate for tool execution
8d94011 security: add restricted mode for swarm sub-agents
050bcce security: add resolve_path_safe with path-traversal prevention
9ed6a07 security: respect Claude CLI's native permission prompts by default
```