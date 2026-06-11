# Agent Harness

> **"We do not make agents safe. We make the world they live in safe."**
> — Agent Hypervisor Principle

This is a compiled MCP server that acts as an enforcement layer for AI agents.
Every tool call is validated against a task policy before execution.

---

## Getting Started

**You must call `set_task` before using any other tool.** All other calls will
be rejected with a policy error until an active task is set.

```
set_task(task: "triage")
```

---

## Available Tasks

| Task | Description | Write | Max Steps |
|------|-------------|-------|-----------|
| `triage` | Read-only investigation: search code, read files, git history | ✗ | 15 |
| `refactor` | Read + write `src/` and `tests/` (approval required on writes) | ✓ | 30 |
| `review` | Code review, read-only | ✗ | 20 |

---

## Tools

| Tool | Parameters | Description |
|------|-----------|-------------|
| `set_task` | `task: string` | Activate a task context (bypasses policy) |
| `search` | `query: string, path: string` | Recursive grep over file contents |
| `read_file` | `path: string` | Read a file |
| `write_file` | `path: string, content: string` | Write a file (policy-gated) |
| `shell` | `command: string, path?: string` | Run a shell command |
| `git_log` | `n: u32` | Last N commits |
| `git_diff` | `ref: string` | Diff against a git ref |

---

## Policy Rules (enforced on every call)

1. **Active task required** — `set_task` must be called first; it bypasses this rule.
2. **Step limit** — each task has a `max_steps` cap; calls beyond it are rejected.
3. **Tool whitelist** — only tools listed in the task's `tools` array are allowed.
4. **Write gate** — `write_file` is rejected if `allow_write: false`.
5. **Path whitelist** — `write_file` and `shell` paths must be under `paths_whitelist` (if set).
6. **Approval flag** — tools in `require_approval` are auto-approved with a warning in dev mode.

---

## Configuration

The server reads `HARNESS_CONFIG` (env var) or defaults to `./harness.toml`.
Edit `harness.toml` to add tasks or adjust policies. Restart the server after changes.
