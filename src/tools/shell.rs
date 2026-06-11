use anyhow::Result;
use tokio::process::Command;

/// Run a shell command via `sh -c` in the given working directory.
pub async fn run_command(command: &str, working_dir: &str) -> Result<String> {
    let output = Command::new("sh")
        .arg("-c")
        .arg(command)
        .current_dir(working_dir)
        .output()
        .await?;

    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    let code = output.status.code().unwrap_or(-1);

    Ok(format!(
        "exit_code: {}\nstdout:\n{}\nstderr:\n{}",
        code,
        stdout.trim_end(),
        stderr.trim_end()
    ))
}
