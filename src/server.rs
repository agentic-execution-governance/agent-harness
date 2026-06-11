use std::sync::Arc;
use tokio::sync::Mutex;

use rmcp::{
    Error as McpError,
    ServerHandler,
    model::*,
    schemars,
    tool,
};

use crate::policy::PolicyEngine;

// ── Shared state ──────────────────────────────────────────────────────────────

pub struct HarnessState {
    pub policy: PolicyEngine,
    pub active_task: Option<String>,
    pub step_count: usize,
}

// ── Server struct ─────────────────────────────────────────────────────────────

#[derive(Clone)]
pub struct HarnessServer {
    state: Arc<Mutex<HarnessState>>,
}

impl HarnessServer {
    pub fn new(policy: PolicyEngine) -> Self {
        Self {
            state: Arc::new(Mutex::new(HarnessState {
                policy,
                active_task: None,
                step_count: 0,
            })),
        }
    }

    /// Enforces rules 1–3: active task, step limit, tool whitelist.
    /// Increments step count on success and returns (task_name, working_dir).
    async fn enforce_policy(&self, tool_name: &str) -> Result<(String, String), McpError> {
        let mut state = self.state.lock().await;

        let task_name = state.active_task.clone().ok_or_else(|| {
            McpError::invalid_params("no active task — call set_task first", None)
        })?;

        state
            .policy
            .check_tool(&task_name, tool_name, state.step_count)
            .map_err(|e| McpError::invalid_params(e, None))?;

        let working_dir = state.policy.working_dir().to_string();
        state.step_count += 1;
        Ok((task_name, working_dir))
    }

    fn ok(text: impl Into<String>) -> Result<CallToolResult, McpError> {
        Ok(CallToolResult::success(vec![Content::text(text.into())]))
    }

    fn err_result(text: impl std::fmt::Display) -> Result<CallToolResult, McpError> {
        Ok(CallToolResult::error(vec![Content::text(text.to_string())]))
    }
}

// ── Parameter types ───────────────────────────────────────────────────────────

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct SetTaskParams {
    #[schemars(description = "Name of the task to activate (e.g. triage, refactor, review)")]
    pub task: String,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct SearchParams {
    #[schemars(description = "Grep pattern to search for")]
    pub query: String,
    #[schemars(description = "Directory or file path to search in")]
    pub path: String,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct ReadFileParams {
    #[schemars(description = "Absolute or relative path to the file")]
    pub path: String,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct WriteFileParams {
    #[schemars(description = "Path to write to (must satisfy paths_whitelist)")]
    pub path: String,
    #[schemars(description = "Content to write")]
    pub content: String,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct ShellParams {
    #[schemars(description = "Shell command to execute")]
    pub command: String,
    #[schemars(description = "Working directory override (defaults to world.working_dir)")]
    pub path: Option<String>,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct GitLogParams {
    #[schemars(description = "Number of commits to show")]
    pub n: u32,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct GitDiffParams {
    #[schemars(description = "Git ref to diff against (HEAD, branch name, commit hash, …)")]
    #[serde(rename = "ref")]
    pub reference: String,
}

// ── Tool implementations ──────────────────────────────────────────────────────

#[tool(tool_box)]
impl HarnessServer {
    /// Meta-tool: bypasses policy enforcement, sets the active task.
    #[tool(description = "Activate a task context. Must be called before any other tool.")]
    async fn set_task(
        &self,
        #[tool(aggr)] params: SetTaskParams,
    ) -> Result<CallToolResult, McpError> {
        let description = {
            let state = self.state.lock().await;
            let task = state.policy.get_task(&params.task).ok_or_else(|| {
                let available = state.policy.task_names().join(", ");
                McpError::invalid_params(
                    format!(
                        "unknown task '{}'; available: {}",
                        params.task, available
                    ),
                    None,
                )
            })?;
            task.description.clone()
        };

        {
            let mut state = self.state.lock().await;
            state.active_task = Some(params.task.clone());
            state.step_count = 0;
        }

        tracing::info!(task = %params.task, "active task set");
        Self::ok(format!("task '{}' activated — {}", params.task, description))
    }

    #[tool(description = "Recursively search file contents (grep). Returns matching lines with path:line prefixes.")]
    async fn search(
        &self,
        #[tool(aggr)] params: SearchParams,
    ) -> Result<CallToolResult, McpError> {
        self.enforce_policy("search").await?;
        match crate::tools::search::search(&params.query, &params.path).await {
            Ok(out) => Self::ok(out),
            Err(e) => Self::err_result(e),
        }
    }

    #[tool(description = "Read the full contents of a file.")]
    async fn read_file(
        &self,
        #[tool(aggr)] params: ReadFileParams,
    ) -> Result<CallToolResult, McpError> {
        self.enforce_policy("read_file").await?;
        match tokio::fs::read_to_string(&params.path).await {
            Ok(content) => Self::ok(content),
            Err(e) => Self::err_result(format!("cannot read '{}': {}", params.path, e)),
        }
    }

    /// Rule 4: allow_write; Rule 5: paths_whitelist; Rule 6: require_approval.
    #[tool(description = "Write content to a file. Requires allow_write policy and path in whitelist.")]
    async fn write_file(
        &self,
        #[tool(aggr)] params: WriteFileParams,
    ) -> Result<CallToolResult, McpError> {
        let (task_name, _) = self.enforce_policy("write_file").await?;
        {
            let state = self.state.lock().await;
            if let Err(e) = state.policy.check_allow_write(&task_name) {
                return Self::err_result(format!("policy: {}", e));
            }
            if let Err(e) = state.policy.check_path(&task_name, &params.path) {
                return Self::err_result(format!("policy: {}", e));
            }
            state.policy.check_require_approval(&task_name, "write_file");
        }
        match tokio::fs::write(&params.path, &params.content).await {
            Ok(_) => Self::ok(format!(
                "wrote {} bytes to '{}'",
                params.content.len(),
                params.path
            )),
            Err(e) => Self::err_result(format!("cannot write '{}': {}", params.path, e)),
        }
    }

    /// Rule 5: paths_whitelist on the run directory; Rule 6: require_approval.
    #[tool(description = "Execute a shell command. Run directory must be within paths_whitelist (if set).")]
    async fn shell(
        &self,
        #[tool(aggr)] params: ShellParams,
    ) -> Result<CallToolResult, McpError> {
        let (task_name, working_dir) = self.enforce_policy("shell").await?;
        let run_dir = params.path.as_deref().unwrap_or(&working_dir).to_string();
        {
            let state = self.state.lock().await;
            if let Err(e) = state.policy.check_path(&task_name, &run_dir) {
                return Self::err_result(format!("policy: {}", e));
            }
            state.policy.check_require_approval(&task_name, "shell");
        }
        match crate::tools::shell::run_command(&params.command, &run_dir).await {
            Ok(out) => Self::ok(out),
            Err(e) => Self::err_result(e),
        }
    }

    #[tool(description = "Show the last N git commits (git log --oneline).")]
    async fn git_log(
        &self,
        #[tool(aggr)] params: GitLogParams,
    ) -> Result<CallToolResult, McpError> {
        let (_, working_dir) = self.enforce_policy("git_log").await?;
        match crate::tools::git::git_log(params.n, &working_dir).await {
            Ok(out) => Self::ok(out),
            Err(e) => Self::err_result(e),
        }
    }

    #[tool(description = "Show a git diff against a ref (HEAD, branch, commit hash, etc.).")]
    async fn git_diff(
        &self,
        #[tool(aggr)] params: GitDiffParams,
    ) -> Result<CallToolResult, McpError> {
        let (_, working_dir) = self.enforce_policy("git_diff").await?;
        match crate::tools::git::git_diff(&params.reference, &working_dir).await {
            Ok(out) => Self::ok(out),
            Err(e) => Self::err_result(e),
        }
    }
}

// ── ServerHandler ─────────────────────────────────────────────────────────────

impl ServerHandler for HarnessServer {
    rmcp::tool_box!(@derive);

    fn get_info(&self) -> ServerInfo {
        ServerInfo {
            protocol_version: ProtocolVersion::default(),
            capabilities: ServerCapabilities {
                tools: Some(ToolsCapability::default()),
                ..Default::default()
            },
            server_info: Implementation::from_build_env(),
            instructions: Some(
                "IMPORTANT: call set_task before any other tool.\n\
                 The harness enforces per-task tool whitelists, step limits, \
                 write permissions, and path restrictions.\n\
                 Principle: we do not make agents safe — we make the world they live in safe."
                    .to_string(),
            ),
        }
    }
}
