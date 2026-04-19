use serde_json::Value;
use std::path::{Path, PathBuf};

use crate::error::{DevraError, Result};

/// Load merged config for a plugin.
/// Config structure: { "<namespace>": { "<plugin-name>": { ... } } }
/// Merges global + project-level, project overrides global.
pub fn load_plugin_config(config_key: &str) -> Option<serde_json::Map<String, Value>> {
    let (namespace, name) = config_key.rsplit_once('.')?;
    let global = load_settings_file(&global_settings_path());
    let project = find_project_settings().and_then(|p| load_settings_file(&p));

    let get_section = |settings: &Value| -> Option<serde_json::Map<String, Value>> {
        settings.get(namespace)?.get(name)?.as_object().cloned()
    };

    match (global, project) {
        (None, None) => None,
        (Some(g), None) => get_section(&g),
        (None, Some(p)) => get_section(&p),
        (Some(g), Some(p)) => {
            let base = get_section(&g);
            let overlay = get_section(&p);
            match (base, overlay) {
                (None, None) => None,
                (Some(b), None) => Some(b),
                (None, Some(o)) => Some(o),
                (Some(b), Some(o)) => Some(merge_maps(&b, &o)),
            }
        }
    }
}

pub fn config_to_env(map: &serde_json::Map<String, Value>) -> String {
    serde_json::Value::Object(map.clone()).to_string()
}

pub fn defaults_from_schema(schema: &serde_json::Map<String, Value>) -> serde_json::Map<String, Value> {
    let mut defaults = serde_json::Map::new();
    for (key, def) in schema {
        if let Some(val) = def.get("default") {
            defaults.insert(key.clone(), val.clone());
        }
    }
    defaults
}

pub fn set_global_config(namespace: &str, name: &str, defaults: &serde_json::Map<String, Value>) -> Result<()> {
    let path = global_settings_path();
    let mut settings = load_settings_file(&path).unwrap_or_else(|| Value::Object(serde_json::Map::new()));

    if let Value::Object(ref mut map) = settings {
        let ns_entry = map.entry(namespace.to_string())
            .or_insert_with(|| Value::Object(serde_json::Map::new()));
        if let Value::Object(ns_map) = ns_entry {
            ns_map.insert(name.to_string(), Value::Object(defaults.clone()));
        }
    }

    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let json = serde_json::to_string_pretty(&settings)
        .map_err(|e| DevraError::ExecutionFailed(e.to_string()))?;
    std::fs::write(&path, json)?;
    Ok(())
}

fn global_settings_path() -> PathBuf {
    home_dir().join(".devra").join("settings.json")
}

fn home_dir() -> PathBuf {
    std::env::var("HOME")
        .or_else(|_| std::env::var("USERPROFILE"))
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("."))
}

fn find_project_settings() -> Option<PathBuf> {
    let cwd = std::env::current_dir().ok()?;
    let home = home_dir();
    let mut current = cwd.as_path();
    for _ in 0..20 {
        let settings = current.join(".devra").join("settings.json");
        if settings.exists() {
            return Some(settings);
        }
        if current == home {
            break;
        }
        current = current.parent()?;
    }
    None
}

fn load_settings_file(path: &Path) -> Option<Value> {
    let content = std::fs::read_to_string(path).ok()?;
    serde_json::from_str(&content).ok()
}

fn merge_maps(base: &serde_json::Map<String, Value>, overlay: &serde_json::Map<String, Value>) -> serde_json::Map<String, Value> {
    let mut merged = base.clone();
    for (k, v) in overlay {
        if let (Some(Value::Object(b)), Value::Object(o)) = (merged.get(k), v) {
            merged.insert(k.clone(), Value::Object(merge_maps(b, o)));
        } else {
            merged.insert(k.clone(), v.clone());
        }
    }
    merged
}
