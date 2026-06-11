use serde::Deserialize;
use std::collections::HashMap;

#[derive(Debug, Deserialize, Clone)]
pub struct HarnessConfig {
    #[allow(dead_code)]
    pub version: Option<String>,
    pub world: WorldConfig,
    pub tasks: HashMap<String, TaskConfig>,
}

#[derive(Debug, Deserialize, Clone)]
pub struct WorldConfig {
    pub name: String,
    pub working_dir: String,
}

#[derive(Debug, Deserialize, Clone)]
pub struct TaskConfig {
    pub description: String,
    pub tools: Vec<String>,
    #[serde(default)]
    pub policy: TaskPolicy,
}

#[derive(Debug, Deserialize, Clone)]
pub struct TaskPolicy {
    #[serde(default)]
    pub allow_write: bool,
    #[serde(default)]
    pub paths_whitelist: Vec<String>,
    #[serde(default)]
    pub require_approval: Vec<String>,
    #[serde(default = "default_max_steps")]
    pub max_steps: usize,
}

fn default_max_steps() -> usize {
    20
}

impl Default for TaskPolicy {
    fn default() -> Self {
        Self {
            allow_write: false,
            paths_whitelist: vec![],
            require_approval: vec![],
            max_steps: 20,
        }
    }
}

pub struct PolicyEngine {
    pub config: HarnessConfig,
}

impl PolicyEngine {
    pub fn new(config: HarnessConfig) -> Self {
        Self { config }
    }

    pub fn task_names(&self) -> Vec<String> {
        self.config.tasks.keys().cloned().collect()
    }

    pub fn get_task(&self, name: &str) -> Option<&TaskConfig> {
        self.config.tasks.get(name)
    }

    pub fn working_dir(&self) -> &str {
        &self.config.world.working_dir
    }

    /// Rule 2 + 3: step limit and tool whitelist.
    pub fn check_tool(&self, task_name: &str, tool_name: &str, step: usize) -> Result<(), String> {
        let task = self
            .config
            .tasks
            .get(task_name)
            .ok_or_else(|| format!("unknown task '{}'", task_name))?;

        if step >= task.policy.max_steps {
            return Err(format!(
                "step limit {} reached for task '{}'",
                task.policy.max_steps, task_name
            ));
        }

        if !task.tools.contains(&tool_name.to_string()) {
            return Err(format!(
                "tool '{}' not allowed in task '{}'; allowed: {}",
                tool_name,
                task_name,
                task.tools.join(", ")
            ));
        }

        Ok(())
    }

    /// Rule 4: allow_write gate.
    pub fn check_allow_write(&self, task_name: &str) -> Result<(), String> {
        let task = self
            .config
            .tasks
            .get(task_name)
            .ok_or_else(|| format!("unknown task '{}'", task_name))?;

        if !task.policy.allow_write {
            return Err(format!(
                "write operations not allowed in task '{}'",
                task_name
            ));
        }
        Ok(())
    }

    /// Rule 5: paths_whitelist gate (used by both write_file and shell).
    pub fn check_path(&self, task_name: &str, path: &str) -> Result<(), String> {
        let task = self
            .config
            .tasks
            .get(task_name)
            .ok_or_else(|| format!("unknown task '{}'", task_name))?;

        if task.policy.paths_whitelist.is_empty() {
            return Ok(());
        }

        let allowed = task
            .policy
            .paths_whitelist
            .iter()
            .any(|prefix| path.starts_with(prefix.as_str()));

        if !allowed {
            return Err(format!(
                "path '{}' not in paths_whitelist {:?} for task '{}'",
                path, task.policy.paths_whitelist, task_name
            ));
        }
        Ok(())
    }

    /// Rule 6: require_approval check (logs warning, auto-approves in dev mode).
    pub fn check_require_approval(&self, task_name: &str, tool_name: &str) {
        if let Some(task) = self.config.tasks.get(task_name) {
            if task
                .policy
                .require_approval
                .contains(&tool_name.to_string())
            {
                tracing::warn!(
                    task = %task_name,
                    tool = %tool_name,
                    "tool requires approval — auto-approving (dev mode)"
                );
            }
        }
    }
}
