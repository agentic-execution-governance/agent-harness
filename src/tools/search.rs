use anyhow::Result;
use tokio::process::Command;

/// Recursive grep-like search. Returns matching lines with file:line prefixes.
pub async fn search(query: &str, path: &str) -> Result<String> {
    let output = Command::new("grep")
        .args(["-r", "-n", "--color=never", query, path])
        .output()
        .await?;

    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);

    if !stderr.is_empty() && stdout.is_empty() {
        return Ok(format!("grep error: {}", stderr.trim()));
    }

    if stdout.is_empty() {
        return Ok(format!("No matches for '{}' in '{}'", query, path));
    }

    Ok(stdout.into_owned())
}
