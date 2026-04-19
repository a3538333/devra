use std::path::Path;

use base64::Engine;
use regex::Regex;

use crate::error::{DevraError, Result};
use crate::output::{ExecuteData, ExecuteErrorData, ExecuteOutput};

use super::FilePluginConfig;

fn to_execution_output(
    _operation: &str,
    result: std::result::Result<serde_json::Value, String>,
) -> Result<ExecuteOutput> {
    match result {
        Ok(data) => Ok(ExecuteOutput::Success(ExecuteData::new(
            "file", "native", data,
        ))),
        Err(msg) => Ok(ExecuteOutput::Error(ExecuteErrorData::new(
            "file",
            "native",
            "FILE_ERROR",
            &msg,
        ))),
    }
}

fn resolve_and_check_size(path: &str, config: &FilePluginConfig) -> Result<std::path::PathBuf> {
    let p = Path::new(path);
    let canonical = if p.is_absolute() {
        p.canonicalize()
    } else {
        std::env::current_dir()
            .map(|d| d.join(p))
            .and_then(|full| full.canonicalize())
    }
    .map_err(|e| DevraError::InvalidArguments(format!("Path not found: {path} ({e})")))?;

    if canonical.is_file() {
        let size = std::fs::metadata(&canonical)
            .map(|m| m.len())
            .unwrap_or(0);
        let max_bytes = config.max_file_size_mb * 1024 * 1024;
        if size > max_bytes {
            return Err(DevraError::ExecutionFailed(format!(
                "File size {} bytes exceeds limit {} bytes ({}MB)",
                size,
                max_bytes,
                config.max_file_size_mb
            )));
        }
    }
    Ok(canonical)
}

fn ensure_parent(path: &Path) -> std::result::Result<(), String> {
    if let Some(parent) = path.parent() {
        if !parent.exists() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("Failed to create parent directory: {e}"))?;
        }
    }
    Ok(())
}

fn file_err(action: &str, path: &Path, e: std::io::Error) -> String {
    format!("Failed to {} {}: {e}", action, path.display())
}

// ── read ──

pub fn read_file(path: &str, config: &FilePluginConfig) -> Result<ExecuteOutput> {
    let canonical = resolve_and_check_size(path, config)?;
    let bytes = std::fs::read(&canonical).map_err(|e| {
        DevraError::ExecutionFailed(file_err("read", &canonical, e))
    })?;

    // Try UTF-8; fall back to base64 for binary
    let content = match String::from_utf8(bytes.clone()) {
        Ok(text) => serde_json::json!({
            "path": path,
            "content": text,
            "encoding": "utf-8",
            "size": bytes.len(),
        }),
        Err(_) => {
            let encoded = base64::engine::general_purpose::STANDARD.encode(&bytes);
            serde_json::json!({
                "path": path,
                "content": encoded,
                "encoding": "base64",
                "size": bytes.len(),
            })
        }
    };

    to_execution_output("read", Ok(content))
}

// ── write ──

pub fn write_file(path: &str, body: &str, _config: &FilePluginConfig) -> Result<ExecuteOutput> {
    let p = Path::new(path);
    ensure_parent(p).map_err(DevraError::ExecutionFailed)?;
    std::fs::write(p, body).map_err(|e| {
        DevraError::ExecutionFailed(file_err("write", p, e))
    })?;
    let size = body.len();
    to_execution_output(
        "write",
        Ok(serde_json::json!({
            "path": path,
            "size": size,
            "created": !p.exists(),
        })),
    )
}

// ── append ──

pub fn append_file(path: &str, body: &str, _config: &FilePluginConfig) -> Result<ExecuteOutput> {
    let p = Path::new(path);
    ensure_parent(p).map_err(DevraError::ExecutionFailed)?;

    use std::io::Write;
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(p)
        .map_err(|e| DevraError::ExecutionFailed(file_err("open", p, e)))?;

    file.write_all(body.as_bytes())
        .map_err(|e| DevraError::ExecutionFailed(file_err("append", p, e)))?;

    to_execution_output(
        "append",
        Ok(serde_json::json!({
            "path": path,
            "appended_bytes": body.len(),
        })),
    )
}

// ── list ──

pub fn list_dir(path: &str) -> Result<ExecuteOutput> {
    let p = Path::new(path);
    if !p.is_dir() {
        return to_execution_output("list", Err(format!("{} is not a directory", path)));
    }

    let mut entries = Vec::new();
    let read_dir = std::fs::read_dir(p).map_err(|e| {
        DevraError::ExecutionFailed(file_err("list", p, e))
    })?;

    for entry in read_dir.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        let metadata = entry.metadata().ok();
        let is_dir = metadata.as_ref().map(|m| m.is_dir()).unwrap_or(false);
        let size = metadata.as_ref().map(|m| m.len()).unwrap_or(0);
        entries.push(serde_json::json!({
            "name": name,
            "type": if is_dir { "dir" } else { "file" },
            "size": size,
        }));
    }

    entries.sort_by(|a, b| {
        let a_type = a.get("type").and_then(|v| v.as_str()).unwrap_or("");
        let b_type = b.get("type").and_then(|v| v.as_str()).unwrap_or("");
        let type_cmp = a_type.cmp(b_type);
        if type_cmp != std::cmp::Ordering::Equal {
            return type_cmp;
        }
        let a_name = a.get("name").and_then(|v| v.as_str()).unwrap_or("");
        let b_name = b.get("name").and_then(|v| v.as_str()).unwrap_or("");
        a_name.cmp(b_name)
    });

    to_execution_output(
        "list",
        Ok(serde_json::json!({
            "path": path,
            "entries": entries,
            "total": entries.len(),
        })),
    )
}

// ── stat ──

pub fn stat_path(path: &str) -> Result<ExecuteOutput> {
    let p = Path::new(path);
    let metadata = std::fs::symlink_metadata(p).map_err(|e| {
        DevraError::ExecutionFailed(file_err("stat", p, e))
    })?;

    let file_type = if metadata.is_symlink() {
        "symlink"
    } else if metadata.is_dir() {
        "dir"
    } else {
        "file"
    };

    let modified = metadata
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs());

    let result = serde_json::json!({
        "path": path,
        "type": file_type,
        "size": metadata.len(),
        "readonly": metadata.permissions().readonly(),
        "modified_unix_ts": modified,
    });

    to_execution_output("stat", Ok(result))
}

// ── tree ──

pub fn tree_dir(path: &str, max_depth: Option<usize>) -> Result<ExecuteOutput> {
    let p = Path::new(path);
    if !p.is_dir() {
        return to_execution_output("tree", Err(format!("{} is not a directory", path)));
    }

    let tree = build_tree(p, 0, max_depth.unwrap_or(10));
    to_execution_output("tree", Ok(tree))
}

fn build_tree(dir: &Path, depth: usize, max_depth: usize) -> serde_json::Value {
    if depth > max_depth {
        return serde_json::json!({ "name": dir.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default(), "type": "dir", "truncated": true });
    }

    let mut children = Vec::new();
    let Ok(read_dir) = std::fs::read_dir(dir) else {
        return serde_json::json!({
            "name": dir.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default(),
            "type": "dir",
            "error": "permission denied",
        });
    };

    let mut dir_entries: Vec<_> = read_dir.flatten().collect();
    dir_entries.sort_by_key(|e| e.file_name());

    for entry in dir_entries {
        let name = entry.file_name().to_string_lossy().to_string();
        let metadata = entry.metadata().ok();
        let is_dir = metadata.as_ref().map(|m| m.is_dir()).unwrap_or(false);
        let size = metadata.as_ref().map(|m| m.len()).unwrap_or(0);

        if is_dir {
            children.push(build_tree(&entry.path(), depth + 1, max_depth));
        } else {
            children.push(serde_json::json!({
                "name": name,
                "type": "file",
                "size": size,
            }));
        }
    }

    serde_json::json!({
        "name": dir.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or(dir.to_string_lossy().to_string()),
        "type": "dir",
        "children": children,
    })
}

// ── mkdir ──

pub fn mkdir_path(path: &str) -> Result<ExecuteOutput> {
    let p = Path::new(path);
    std::fs::create_dir_all(p).map_err(|e| {
        DevraError::ExecutionFailed(file_err("create directory", p, e))
    })?;
    to_execution_output(
        "mkdir",
        Ok(serde_json::json!({ "path": path, "created": true })),
    )
}

// ── rm ──

pub fn rm_path(path: &str) -> Result<ExecuteOutput> {
    let p = Path::new(path);
    if !p.exists() {
        return to_execution_output("rm", Err(format!("{} does not exist", path)));
    }
    if p.is_dir() {
        std::fs::remove_dir_all(p)
    } else {
        std::fs::remove_file(p)
    }
    .map_err(|e| DevraError::ExecutionFailed(file_err("remove", p, e)))?;

    to_execution_output(
        "rm",
        Ok(serde_json::json!({ "path": path, "removed": true })),
    )
}

// ── mv ──

pub fn mv_path(src: &str, dst: &str) -> Result<ExecuteOutput> {
    let src_p = Path::new(src);
    let dst_p = Path::new(dst);
    if !src_p.exists() {
        return to_execution_output("mv", Err(format!("{} does not exist", src)));
    }
    ensure_parent(dst_p).map_err(DevraError::ExecutionFailed)?;
    std::fs::rename(src_p, dst_p).map_err(|e| {
        DevraError::ExecutionFailed(format!("Failed to move {} to {}: {e}", src, dst))
    })?;
    to_execution_output(
        "mv",
        Ok(serde_json::json!({ "from": src, "to": dst })),
    )
}

// ── cp ──

pub fn cp_path(src: &str, dst: &str) -> Result<ExecuteOutput> {
    let src_p = Path::new(src);
    let dst_p = Path::new(dst);
    if !src_p.exists() {
        return to_execution_output("cp", Err(format!("{} does not exist", src)));
    }
    ensure_parent(dst_p).map_err(DevraError::ExecutionFailed)?;

    if src_p.is_dir() {
        copy_dir_recursive(src_p, dst_p).map_err(DevraError::ExecutionFailed)?;
    } else {
        std::fs::copy(src_p, dst_p).map_err(|e| {
            DevraError::ExecutionFailed(format!("Failed to copy {} to {}: {e}", src, dst))
        })?;
    }

    to_execution_output(
        "cp",
        Ok(serde_json::json!({ "from": src, "to": dst })),
    )
}

fn copy_dir_recursive(src: &Path, dst: &Path) -> std::result::Result<(), String> {
    std::fs::create_dir_all(dst).map_err(|e| format!("Failed to create {}: {e}", dst.display()))?;
    for entry in std::fs::read_dir(src).map_err(|e| format!("Failed to read {}: {e}", src.display()))? {
        let entry = entry.map_err(|e| format!("Dir entry error: {e}"))?;
        let src_path = entry.path();
        let dst_path = dst.join(entry.file_name());
        if src_path.is_dir() {
            copy_dir_recursive(&src_path, &dst_path)?;
        } else {
            std::fs::copy(&src_path, &dst_path)
                .map_err(|e| format!("Failed to copy {}: {e}", src_path.display()))?;
        }
    }
    Ok(())
}

// ── grep ──

pub fn grep_content(pattern: &str, path: &str, max_depth: Option<usize>) -> Result<ExecuteOutput> {
    let p = Path::new(path);
    if !p.exists() {
        return to_execution_output("grep", Err(format!("{} does not exist", path)));
    }

    let regex = Regex::new(pattern).map_err(|e| {
        DevraError::InvalidArguments(format!("Invalid regex pattern '{}': {e}", pattern))
    })?;

    let max_depth = max_depth.unwrap_or(10);
    let mut matches = Vec::new();
    let mut files_searched = 0u64;

    grep_recursive(p, &regex, 0, max_depth, &mut matches, &mut files_searched);

    to_execution_output(
        "grep",
        Ok(serde_json::json!({
            "pattern": pattern,
            "path": path,
            "matches": matches,
            "total_matches": matches.len(),
            "files_searched": files_searched,
        })),
    )
}

fn grep_recursive(
    dir: &Path,
    regex: &regex::Regex,
    depth: usize,
    max_depth: usize,
    matches: &mut Vec<serde_json::Value>,
    files_searched: &mut u64,
) {
    if depth > max_depth {
        return;
    }
    let Ok(read_dir) = std::fs::read_dir(dir) else { return };
    for entry in read_dir.flatten() {
        let path = entry.path();
        if path.is_dir() {
            grep_recursive(&path, regex, depth + 1, max_depth, matches, files_searched);
        } else {
            *files_searched += 1;
            if let Ok(content) = std::fs::read_to_string(&path) {
                for (line_num, line) in content.lines().enumerate() {
                    if regex.is_match(line) {
                        matches.push(serde_json::json!({
                            "file": path.to_string_lossy().to_string(),
                            "line": line_num + 1,
                            "content": line,
                        }));
                    }
                }
            }
        }
    }
}

// ── glob ──

pub fn glob_match(pattern: &str, base_path: &str) -> Result<ExecuteOutput> {
    let p = Path::new(base_path);
    if !p.is_dir() {
        return to_execution_output("glob", Err(format!("{} is not a directory", base_path)));
    }

    let full_pattern = if pattern.starts_with('/') {
        pattern.to_string()
    } else {
        format!("{}/{}", p.to_string_lossy(), pattern)
    };

    // Validate the pattern
    let _ =
        glob::Pattern::new(&full_pattern).map_err(|e| {
            DevraError::InvalidArguments(format!("Invalid glob pattern '{}': {e}", pattern))
        })?;

    let walker = glob::glob_with(
        &full_pattern,
        glob::MatchOptions {
            case_sensitive: true,
            require_literal_separator: false,
            require_literal_leading_dot: false,
        },
    )
    .map_err(|e| DevraError::InvalidArguments(format!("Glob error: {e}")))?;

    let mut files = Vec::new();
    for entry in walker {
        match entry {
            Ok(path) => {
                let is_dir = path.is_dir();
                let size = path.metadata().map(|m| m.len()).unwrap_or(0);
                files.push(serde_json::json!({
                    "path": path.to_string_lossy().to_string(),
                    "type": if is_dir { "dir" } else { "file" },
                    "size": size,
                }));
            }
            Err(e) => {
                files.push(serde_json::json!({
                    "path": e.path().to_string_lossy().to_string(),
                    "error": e.to_string(),
                }));
            }
        }
    }

    to_execution_output(
        "glob",
        Ok(serde_json::json!({
            "pattern": pattern,
            "base_path": base_path,
            "files": files,
            "total": files.len(),
        })),
    )
}
