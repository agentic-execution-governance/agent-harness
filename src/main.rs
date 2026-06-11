mod policy;
mod registry;
mod server;
mod tools;

use anyhow::{Context, Result};
use rmcp::{ServiceExt, transport::stdio};
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .with_writer(std::io::stderr)
        .with_ansi(false)
        .init();

    let config_path = std::env::var("HARNESS_CONFIG")
        .unwrap_or_else(|_| "harness.toml".to_string());

    tracing::info!(config = %config_path, "loading harness config");

    let raw = std::fs::read_to_string(&config_path)
        .with_context(|| format!("cannot read config '{}'", config_path))?;

    let config: policy::HarnessConfig = toml::from_str(&raw)
        .with_context(|| format!("cannot parse config '{}'", config_path))?;

    // Warn about task tools that aren't registered in the harness.
    let registry = registry::ToolRegistry::new();
    for (task_name, task) in &config.tasks {
        for tool in &task.tools {
            if !registry.is_registered(tool) {
                tracing::warn!(
                    task = %task_name,
                    tool = %tool,
                    "tool listed in task is not registered in the harness"
                );
            }
        }
    }

    tracing::info!(
        world = %config.world.name,
        working_dir = %config.world.working_dir,
        tasks = config.tasks.len(),
        "starting agent harness"
    );

    let engine = policy::PolicyEngine::new(config);
    let harness = server::HarnessServer::new(engine);

    let service = harness
        .serve(stdio())
        .await
        .inspect_err(|e| tracing::error!("serve error: {:?}", e))?;

    service.waiting().await?;
    Ok(())
}
