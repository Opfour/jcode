# Security Hardening — Opfour/jcode

Port of the July 2026 hardening patch (`backup/security-hardening-20260730`) onto
current upstream `master`. Upstream moved 6,797 commits in the meantime and
restructured the tool layer, so this is a reimplementation, not a cherry-pick.

Addresses the findings from upstream issue #568 that are still open upstream.

## 1. Path traversal prevention (on by default)

**Problem:** `ToolContext::resolve_path()` passes absolute paths through unchanged
and never collapses `..`. `write`, `edit`, `patch` and `apply_patch` all use it, so
a patch text can name `~/.ssh/authorized_keys` or `../../etc/passwd`.

**Fix:** `ToolContext::resolve_path_safe()` canonicalizes the target, rejects
anything outside the allowed roots, and fails the whole call before any file is
touched.

Two details that differ from the original patch:

- **Non-existent files are allowed.** The original canonicalized the final path,
  which meant creating a new file always failed (canonicalize needs the file to
  exist). This version walks up to the deepest existing ancestor, canonicalizes
  that, and re-attaches the missing tail, so `a/b/new.txt` still works.
- **`~/.jcode` is an allowed root** alongside the session working directory,
  because the agent legitimately edits its own `config.toml`.

Covered by six unit tests in `crates/jcode-tool-core/src/lib.rs`: relative path,
new file under a missing parent, `..` escape, absolute path outside, symlink
escape, and missing working directory.

**Files:** `crates/jcode-tool-core/src/lib.rs`, `tool/write.rs`, `tool/edit.rs`,
`tool/patch.rs` (all targets resolved up front, batch fails closed),
`tool/apply_patch.rs` (single resolution map shared by all hunk kinds).

## 2. Swarm sub-agent isolation (on by default)

**Problem:** swarm sub-agents inherit the full unrestricted tool registry.

**Fix:** `jcode_base::restricted` plus enforcement in the tool loop: when
`JCODE_RESTRICTED_MODE=1`, tools in `RESTRICTED_TOOLS` (bash, write, edit, patch,
multiedit, apply_patch, mcp, mcp_connect, spawn_terminal) return an error to the
model instead of running. `SessionSpawnContext` sets the variable automatically
for `kind == "swarm-agent"`.

**Files:** `crates/jcode-base/src/restricted.rs` (new), `jcode-base/src/lib.rs`,
`jcode-app-core/src/session_launch.rs`, `jcode-app-core/src/agent/turn_loops.rs`.

## 3. Interactive permission gate (opt-in: `JCODE_PERMISSION_GATE=1`)

**Problem:** tool calls execute immediately with no confirmation, so prompt
injection from fetched pages, READMEs or MCP output can run arbitrary commands.

**Fix:** before a mutating tool runs, the gate enqueues a request through the
file-based `SafetySystem` (`~/.jcode/safety/queue.json`), then polls for a recorded
decision and fails closed (deny) if nobody answers within 120 s.

Why it is opt-in: nothing in the current TUI auto-launches the permissions UI
(`jcode-tui-permissions` is a separate app, `run_permissions()` has no caller in
the TUI loop). Enforcing by default would stall every write in a headless or
plain-TUI session for two minutes and then deny it.

`SafetySystem` gained `decisions()` and `decision_for(id)`, since the previous API
exposed only `pending_requests()` and could not distinguish approval from denial
(both dequeue the request).

**Files:** `crates/jcode-app-core/src/agent/permission_gate.rs` (new),
`agent.rs`, `agent/turn_loops.rs`, `crates/jcode-base/src/safety.rs`.

## Dropped from the original patch

- **Claude CLI permission mode.** Upstream deleted
  `crates/jcode-provider-claude-cli-runtime` entirely; there is no
  `bypassPermissions` default left to change.
- **`multiedit` safe resolution.** The upstream `multiedit` tool no longer exists;
  `edit` handles multiple operations internally and is covered.

## Verification

```
cargo check -p jcode-tool-core -p jcode-base -p jcode-app-core   # clean
cargo test  -p jcode-tool-core                                    # 14 passed
cargo build --bin jcode                                           # see below
```

Toolchain note: upstream now requires rustc 1.94.1 (aws-sdk crates); Ubuntu's
1.89.0 fails with a hard MSRV error. A directory override is set for this clone.

## Still open (not in this port)

- TUI wiring: poll `~/.jcode/safety/queue.json` and render approve/deny prompts,
  then the gate can default to on.
- `read`/`grep`/`agentgrep` still use plain `resolve_path`: reads outside the
  working directory are normal, so they are not bounded.
