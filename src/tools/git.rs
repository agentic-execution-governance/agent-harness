use anyhow::Result;
use tokio::process::Command;

pub async fn git_log(n: u32, working_dir: &str) -> Result<String> {
    let output = Command::new("git")
        .args([
            "log",
            "--oneline",
            "--decorate",
            "-n",
            &n.to_string(),
        ])
        .current_dir(working_dir)
        .output()
        .await?;

    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);

    if !stderr.is_empty() && stdout.is_empty() {
        return Ok(format!("git log error: {}", stderr.trim()));
    }

    Ok(stdout.into_owned())
}

pub async fn git_diff(reference: &str, working_dir: &str) -> Result<String> {
    let output = Command::new("git")
        .args(["diff", reference])
        .current_dir(working_dir)
        .output()
        .await?;

    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);

    if !stderr.is_empty() && stdout.is_empty() {
        return Ok(format!("git diff error: {}", stderr.trim()));
    }

    if stdout.is_empty() {
        return Ok(format!("No diff against '{}'", reference));
    }

    Ok(stdout.into_owned())
}
