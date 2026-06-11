use std::collections::HashSet;

/// Tracks all tool names the harness exposes. Used to validate configuration
/// references at startup.
pub struct ToolRegistry {
    tools: HashSet<&'static str>,
}

impl ToolRegistry {
    pub fn new() -> Self {
        Self {
            tools: [
                "set_task",
                "search",
                "read_file",
                "write_file",
                "shell",
                "git_log",
                "git_diff",
            ]
            .into_iter()
            .collect(),
        }
    }

    pub fn is_registered(&self, name: &str) -> bool {
        self.tools.contains(name)
    }

    #[allow(dead_code)]
    pub fn all(&self) -> impl Iterator<Item = &&'static str> {
        self.tools.iter()
    }
}
