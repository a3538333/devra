use std::process::Command;

pub trait Adapter: Send + Sync {
    fn command_name(&self) -> &str;
    fn detect(&self) -> bool {
        which::which(self.command_name()).is_ok()
    }
    fn build_command(&self, args: &[String]) -> Command;
}

pub fn run_adapter_command(cmd: &mut Command) -> std::result::Result<(String, String, bool), String> {
    let output = cmd
        .output()
        .map_err(|e| format!("Failed to execute: {e}"))?;

    let stdout = String::from_utf8_lossy(&output.stdout).to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).to_string();
    Ok((stdout, stderr, output.status.success()))
}
