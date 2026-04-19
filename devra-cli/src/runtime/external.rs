use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

use crate::error::{DevraError, Result};
use crate::output::{ExecuteData, ExecuteErrorData, ExecuteOutput, Meta};
use crate::runtime::plugin::{Plugin, PluginInfo};
use crate::runtime::registry::PluginRegistry;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PluginManifest {
    pub name: String,
    pub version: String,
    pub description: Option<String>,
    pub author: Option<String>,
    #[serde(default = "default_namespace")]
    pub namespace: String,
    pub capabilities: Vec<String>,
    pub entry: String,
    #[serde(default)]
    pub config: Option<serde_json::Map<String, serde_json::Value>>,
}

fn default_namespace() -> String {
    "devra".to_string()
}

impl PluginManifest {
    pub fn config_key(&self) -> String {
        format!("{}.{}", self.namespace, self.name)
    }

    pub fn validate_namespace(ns: &str) -> std::result::Result<(), String> {
        if ns.is_empty() {
            return Err("namespace cannot be empty".to_string());
        }
        for ch in ns.chars() {
            if !ch.is_ascii_lowercase() && !ch.is_ascii_digit() && ch != '.' && ch != '-' {
                return Err(format!(
                    "namespace contains invalid character '{ch}'. Only lowercase letters, digits, dots, and hyphens allowed"
                ));
            }
        }
        if ns.starts_with('.') || ns.ends_with('.') {
            return Err("namespace cannot start or end with a dot".to_string());
        }
        Ok(())
    }
}

pub struct ExternalPlugin {
    manifest: PluginManifest,
    plugin_dir: PathBuf,
}

impl ExternalPlugin {
    fn validate_manifest(manifest: &PluginManifest) -> Result<()> {
        PluginManifest::validate_namespace(&manifest.namespace).map_err(|e| {
            DevraError::InvalidArguments(format!("Invalid namespace in manifest: {e}"))
        })?;
        Ok(())
    }

    pub fn load(plugin_dir: &Path) -> Result<Self> {
        let manifest_path = plugin_dir.join("manifest.json");
        let content = std::fs::read_to_string(&manifest_path).map_err(|e| {
            DevraError::ExecutionFailed(format!(
                "Failed to read manifest at {}: {e}",
                manifest_path.display()
            ))
        })?;

        let manifest: PluginManifest = serde_json::from_str(&content).map_err(|e| {
            DevraError::ExecutionFailed(format!("Invalid manifest.json: {e}"))
        })?;

        Self::validate_manifest(&manifest)?;

        Ok(Self {
            manifest,
            plugin_dir: plugin_dir.to_path_buf(),
        })
    }
}

impl Plugin for ExternalPlugin {
    fn name(&self) -> &str { &self.manifest.name }
    fn version(&self) -> &str { &self.manifest.version }
    fn namespace(&self) -> &str { &self.manifest.namespace }

    fn capabilities(&self) -> Vec<&str> {
        self.manifest.capabilities.iter().map(|s| s.as_str()).collect()
    }

    fn execute(&self, args: &[String], _backend_override: Option<&str>, authorize: bool, config: Option<&serde_json::Map<String, serde_json::Value>>) -> Result<ExecuteOutput> {
        let entry_path = self.plugin_dir.join(&self.manifest.entry);

        if !entry_path.exists() {
            return Ok(ExecuteOutput::Error(
                ExecuteErrorData::new(
                    &self.manifest.name, "external", "ENTRY_NOT_FOUND",
                    &format!("Plugin entry not found: {}", entry_path.display()),
                ),
            ));
        }

        let mut cmd = std::process::Command::new(&entry_path);
        cmd.args(args);

        if let Some(cfg) = config {
            cmd.env("DEVRA_PLUGIN_CONFIG", super::config::config_to_env(cfg));
        }

        if authorize {
            cmd.env("DEVRA_AUTHORIZE", "true");
        }

        let output = cmd.output()
            .map_err(|e| DevraError::ExecutionFailed(
                format!("Failed to execute plugin '{}': {e}", self.manifest.name)
            ))?;

        let stdout = String::from_utf8_lossy(&output.stdout).to_string();

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr).to_string();
            if let Ok(parsed) = serde_json::from_str::<serde_json::Value>(&stdout) {
                if parsed.get("success").and_then(|v| v.as_bool()) == Some(false) {
                    return Ok(ExecuteOutput::Error(ExecuteErrorData {
                        success: false,
                        data: None,
                        error: crate::output::ExecuteError {
                            code: parsed.get("error").and_then(|e| e.get("code"))
                                .and_then(|c| c.as_str()).unwrap_or("PLUGIN_ERROR").to_string(),
                            message: parsed.get("error").and_then(|e| e.get("message"))
                                .and_then(|m| m.as_str()).unwrap_or("Unknown plugin error").to_string(),
                            authorization: None,
                        },
                        meta: Meta {
                            provider: self.manifest.name.clone(),
                            backend: "external".to_string(),
                            duration_ms: None,
                        },
                    }));
                }
            }
            return Ok(ExecuteOutput::Error(
                ExecuteErrorData::new(
                    &self.manifest.name, "external", "PLUGIN_EXIT_ERROR",
                    &format!("Plugin exited with code {:?}: {}", output.status.code(), stderr.trim()),
                ),
            ));
        }

        // Parse stdout as Execution Contract JSON
        if let Ok(parsed) = serde_json::from_str::<serde_json::Value>(&stdout) {
            if parsed.get("success").and_then(|v| v.as_bool()) == Some(true) {
                let data = parsed.get("data").cloned().unwrap_or(serde_json::Value::Null);
                return Ok(ExecuteOutput::Success(
                    ExecuteData::new(&self.manifest.name, "external", data),
                ));
            } else {
                return Ok(ExecuteOutput::Error(ExecuteErrorData {
                    success: false,
                    data: None,
                    error: crate::output::ExecuteError {
                        code: parsed.get("error").and_then(|e| e.get("code"))
                            .and_then(|c| c.as_str()).unwrap_or("PLUGIN_ERROR").to_string(),
                        message: parsed.get("error").and_then(|e| e.get("message"))
                            .and_then(|m| m.as_str()).unwrap_or("Unknown error").to_string(),
                        authorization: None,
                    },
                    meta: Meta {
                        provider: self.manifest.name.clone(),
                        backend: "external".to_string(),
                        duration_ms: None,
                    },
                }));
            }
        }

        // Fallback: wrap raw output
        Ok(ExecuteOutput::Success(
            ExecuteData::new(&self.manifest.name, "external", serde_json::json!({ "output": stdout.trim() })),
        ))
    }

    fn available_backends(&self) -> Vec<String> {
        vec!["external".to_string()]
    }

    fn info(&self) -> PluginInfo {
        PluginInfo {
            name: self.manifest.name.clone(),
            namespace: self.manifest.namespace.clone(),
            version: self.manifest.version.clone(),
            capabilities: self.manifest.capabilities.clone(),
            backends: vec!["external".to_string()],
            builtin: false,
        }
    }
}

// --- Plugin storage ---

fn home_dir() -> PathBuf {
    std::env::var("HOME")
        .or_else(|_| std::env::var("USERPROFILE"))
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("."))
}

pub fn plugins_dir() -> PathBuf {
    home_dir().join(".devra").join("plugins")
}

pub fn discover_and_register(registry: &mut PluginRegistry) {
    let base = plugins_dir();
    if !base.exists() {
        return;
    }

    // Walk namespace directories: ~/.devra/plugins/<namespace>/<plugin>/
    let Ok(ns_entries) = std::fs::read_dir(&base) else { return };
    for ns_entry in ns_entries.flatten() {
        if !ns_entry.file_type().map(|t| t.is_dir()).unwrap_or(false) {
            continue;
        }
        let ns_path = ns_entry.path();
        let Ok(plugin_entries) = std::fs::read_dir(&ns_path) else { continue };
        for plugin_entry in plugin_entries.flatten() {
            if !plugin_entry.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                continue;
            }
            let manifest_path = plugin_entry.path().join("manifest.json");
            if manifest_path.exists() {
                if let Ok(plugin) = ExternalPlugin::load(&plugin_entry.path()) {
                    registry.register(Box::new(plugin));
                }
            }
        }
    }
}

/// Install result
pub struct InstallResult {
    pub namespace: String,
    pub name: String,
}

/// Install a plugin. `target` can be:
/// - A path (e.g. `./my-plugin`, `/path/to/plugin`)
/// - A name (e.g. `redis`) — looks for `./redis/` directory first
pub fn install_plugin(target: &str) -> Result<InstallResult> {
    let source_dir = resolve_plugin_source(target)?;

    let manifest_path = source_dir.join("manifest.json");
    if !manifest_path.exists() {
        return Err(DevraError::InvalidArguments(
            format!("No manifest.json found in {}", source_dir.display())
        ));
    }

    let content = std::fs::read_to_string(&manifest_path)?;
    let manifest: PluginManifest = serde_json::from_str(&content).map_err(|e| {
        DevraError::ExecutionFailed(format!("Invalid manifest.json: {e}"))
    })?;
    PluginManifest::validate_namespace(&manifest.namespace).map_err(|e| {
        DevraError::InvalidArguments(format!("Invalid namespace: {e}"))
    })?;

    let target_dir = plugins_dir().join(&manifest.namespace).join(&manifest.name);

    if target_dir.exists() {
        std::fs::remove_dir_all(&target_dir)?;
    }

    copy_dir_recursive(&source_dir, &target_dir)?;

    // Make entry executable on Unix
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let entry_path = target_dir.join(&manifest.entry);
        if entry_path.exists() {
            let perms = std::fs::Permissions::from_mode(0o755);
            let _ = std::fs::set_permissions(&entry_path, perms);
        }
    }

    // Generate default config if manifest declares config schema
    if let Some(ref schema) = manifest.config {
        if !schema.is_empty() {
            let defaults = super::config::defaults_from_schema(schema);
            if !defaults.is_empty() {
                let _ = super::config::set_global_config(&manifest.namespace, &manifest.name, &defaults);
            }
        }
    }

    Ok(InstallResult {
        namespace: manifest.namespace.clone(),
        name: manifest.name.clone(),
    })
}

fn resolve_plugin_source(target: &str) -> Result<PathBuf> {
    let path = Path::new(target);

    // If it looks like a path (contains / or starts with . or is absolute), use directly
    if target.starts_with('.') || target.starts_with('/') || target.contains(std::path::MAIN_SEPARATOR) {
        let canonical = path.canonicalize().map_err(|e| {
            DevraError::InvalidArguments(format!("Path not found: {target} ({e})"))
        })?;
        return Ok(canonical);
    }

    // It's a name — look for `./<name>/` directory in current working directory
    let local_dir = std::env::current_dir()
        .unwrap_or_default()
        .join(target);

    if local_dir.exists() && local_dir.join("manifest.json").exists() {
        return Ok(local_dir);
    }

    // Future: search hub
    Err(DevraError::InvalidArguments(
        format!(
            "Plugin '{target}' not found. Looked for ./{target}/manifest.json.\n\
            Hint: Provide a path (devra install ./my-plugin) or a name with a local directory."
        )
    ))
}

/// Remove a plugin. `target` can be "namespace.name" or just "name" (if unambiguous).
pub fn remove_plugin(target: &str) -> Result<()> {
    let base = plugins_dir();

    // Try namespace.name format
    if let Some((ns, name)) = target.rsplit_once('.') {
        let dir = base.join(ns).join(name);
        if dir.exists() {
            std::fs::remove_dir_all(&dir)?;
            return Ok(());
        }
        return Err(DevraError::PluginNotFound(
            format!("Plugin '{target}' not found in {}", base.display())
        ));
    }

    // Just a name — search all namespaces
    let mut found = Vec::new();
    if base.exists() {
        if let Ok(entries) = std::fs::read_dir(&base) {
            for ns_entry in entries.flatten() {
                if !ns_entry.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                    continue;
                }
                let plugin_dir = ns_entry.path().join(target);
                if plugin_dir.exists() && plugin_dir.join("manifest.json").exists() {
                    let ns = ns_entry.file_name().to_string_lossy().to_string();
                    found.push((ns, plugin_dir));
                }
            }
        }
    }

    match found.len() {
        0 => Err(DevraError::PluginNotFound(
            format!("Plugin '{target}' not found")
        )),
        1 => {
            std::fs::remove_dir_all(&found[0].1)?;
            Ok(())
        }
        _ => {
            let options: Vec<String> = found.iter()
                .map(|(ns, _)| format!("{ns}.{target}"))
                .collect();
            Err(DevraError::ExecutionFailed(format!(
                "Multiple plugins named '{target}'. Specify which one:\n{}",
                options.iter().map(|o| format!("  devra uninstall {o}")).collect::<Vec<_>>().join("\n")
            )))
        }
    }
}

fn copy_dir_recursive(src: &Path, dst: &Path) -> Result<()> {
    std::fs::create_dir_all(dst)?;
    for entry in std::fs::read_dir(src)? {
        let entry = entry?;
        let src_path = entry.path();
        let dst_path = dst.join(entry.file_name());
        if src_path.is_dir() {
            copy_dir_recursive(&src_path, &dst_path)?;
        } else {
            std::fs::copy(&src_path, &dst_path)?;
        }
    }
    Ok(())
}
