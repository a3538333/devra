mod ops;

use serde::Deserialize;

use crate::error::{DevraError, Result};
use crate::output::{AuthorizationInfo, ExecuteOutput};
use crate::runtime::plugin::{Plugin, PluginInfo};

// ── Permission model ──

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Permission {
    None = 0,
    Read = 1,
    Write = 2,
}

impl Permission {
    fn from_str(s: &str) -> Self {
        match s {
            "write" => Self::Write,
            "read" => Self::Read,
            _ => Self::None,
        }
    }

    fn as_str(&self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Read => "read",
            Self::Write => "write",
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct PathPermission {
    pub path: String,
    pub permission: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct FilePluginConfig {
    #[serde(default)]
    pub paths: Vec<PathPermission>,
    #[serde(default = "default_max_file_size")]
    pub max_file_size_mb: u64,
    #[serde(default = "default_deny_patterns")]
    pub deny_patterns: Vec<String>,
}

fn default_max_file_size() -> u64 {
    10
}

fn default_deny_patterns() -> Vec<String> {
    vec![".env".into(), "*.key".into(), "*.pem".into()]
}

impl Default for FilePluginConfig {
    fn default() -> Self {
        Self {
            paths: Vec::new(),
            max_file_size_mb: default_max_file_size(),
            deny_patterns: default_deny_patterns(),
        }
    }
}

impl FilePluginConfig {
    fn from_config(config: Option<&serde_json::Map<String, serde_json::Value>>) -> Self {
        match config {
            Some(map) => {
                let val = serde_json::Value::Object(map.clone());
                match serde_json::from_value::<Self>(val) {
                    Ok(c) => c,
                    Err(_) => Self::default(),
                }
            }
            None => Self::default(),
        }
    }
}

// ── Args ──

#[derive(Debug)]
pub enum FileCommand {
    Read { path: String },
    Write { path: String, body: String },
    Append { path: String, body: String },
    List { path: String },
    Stat { path: String },
    Tree { path: String, max_depth: Option<usize> },
    Mkdir { path: String },
    Rm { path: String },
    Mv { src: String, dst: String },
    Cp { src: String, dst: String },
    Grep { pattern: String, path: String, max_depth: Option<usize> },
    Glob { pattern: String, path: String },
}

impl FileCommand {
    fn required_permission(&self) -> Permission {
        match self {
            Self::Read { .. }
            | Self::List { .. }
            | Self::Stat { .. }
            | Self::Tree { .. }
            | Self::Grep { .. }
            | Self::Glob { .. } => Permission::Read,

            Self::Write { .. }
            | Self::Append { .. }
            | Self::Mkdir { .. }
            | Self::Rm { .. }
            | Self::Mv { .. }
            | Self::Cp { .. } => Permission::Write,
        }
    }

    fn effective_paths(&self) -> Vec<&str> {
        match self {
            Self::Read { path }
            | Self::Write { path, .. }
            | Self::Append { path, .. }
            | Self::List { path }
            | Self::Stat { path }
            | Self::Tree { path, .. }
            | Self::Mkdir { path }
            | Self::Rm { path }
            | Self::Grep { path, .. }
            | Self::Glob { path, .. } => vec![path],
            Self::Mv { src, dst } | Self::Cp { src, dst } => vec![src, dst],
        }
    }
}

#[derive(Debug)]
pub struct FileArgs {
    pub command: FileCommand,
}

impl FileArgs {
    pub fn parse(args: &[String]) -> Result<Self> {
        if args.is_empty() {
            return Err(DevraError::InvalidArguments(
                "Usage: devra run file <command> [args...]".to_string(),
            ));
        }

        let cmd = &args[0];
        let mut max_depth: Option<usize> = None;

        // Parse --max-depth from the tail
        let mut i = args.len();
        while i > 1 {
            match args[i - 1].as_str() {
                "--max-depth" => {
                    if i < args.len() {
                        max_depth = args[i].parse().ok();
                    }
                    i -= 2;
                }
                _ => break,
            }
        }
        let positional = &args[1..i];

        let command = match cmd.as_str() {
            "read" => {
                if positional.is_empty() {
                    return Err(DevraError::InvalidArguments(
                        "Usage: devra run file read <path>".to_string(),
                    ));
                }
                FileCommand::Read {
                    path: positional[0].clone(),
                }
            }
            "write" => {
                let (path, body) = parse_path_body(positional, "write")?;
                FileCommand::Write { path, body }
            }
            "append" => {
                let (path, body) = parse_path_body(positional, "append")?;
                FileCommand::Append { path, body }
            }
            "list" => {
                if positional.is_empty() {
                    return Err(DevraError::InvalidArguments(
                        "Usage: devra run file list <path>".to_string(),
                    ));
                }
                FileCommand::List {
                    path: positional[0].clone(),
                }
            }
            "stat" => {
                if positional.is_empty() {
                    return Err(DevraError::InvalidArguments(
                        "Usage: devra run file stat <path>".to_string(),
                    ));
                }
                FileCommand::Stat {
                    path: positional[0].clone(),
                }
            }
            "tree" => {
                if positional.is_empty() {
                    return Err(DevraError::InvalidArguments(
                        "Usage: devra run file tree <path>".to_string(),
                    ));
                }
                FileCommand::Tree {
                    path: positional[0].clone(),
                    max_depth,
                }
            }
            "mkdir" => {
                if positional.is_empty() {
                    return Err(DevraError::InvalidArguments(
                        "Usage: devra run file mkdir <path>".to_string(),
                    ));
                }
                FileCommand::Mkdir {
                    path: positional[0].clone(),
                }
            }
            "rm" => {
                if positional.is_empty() {
                    return Err(DevraError::InvalidArguments(
                        "Usage: devra run file rm <path>".to_string(),
                    ));
                }
                FileCommand::Rm {
                    path: positional[0].clone(),
                }
            }
            "mv" => {
                if positional.len() < 2 {
                    return Err(DevraError::InvalidArguments(
                        "Usage: devra run file mv <src> <dst>".to_string(),
                    ));
                }
                FileCommand::Mv {
                    src: positional[0].clone(),
                    dst: positional[1].clone(),
                }
            }
            "cp" => {
                if positional.len() < 2 {
                    return Err(DevraError::InvalidArguments(
                        "Usage: devra run file cp <src> <dst>".to_string(),
                    ));
                }
                FileCommand::Cp {
                    src: positional[0].clone(),
                    dst: positional[1].clone(),
                }
            }
            "grep" => {
                if positional.len() < 2 {
                    return Err(DevraError::InvalidArguments(
                        "Usage: devra run file grep <pattern> <path>".to_string(),
                    ));
                }
                FileCommand::Grep {
                    pattern: positional[0].clone(),
                    path: positional[1].clone(),
                    max_depth,
                }
            }
            "glob" => {
                if positional.len() < 2 {
                    return Err(DevraError::InvalidArguments(
                        "Usage: devra run file glob <pattern> <path>".to_string(),
                    ));
                }
                FileCommand::Glob {
                    pattern: positional[0].clone(),
                    path: positional[1].clone(),
                }
            }
            other => {
                return Err(DevraError::InvalidArguments(format!(
                    "Unknown file command: {other}. Available: read, write, append, list, stat, tree, mkdir, rm, mv, cp, grep, glob"
                )));
            }
        };

        Ok(Self { command })
    }
}

fn parse_path_body(positional: &[String], cmd_name: &str) -> Result<(String, String)> {
    let mut path = None;
    let mut body = None;
    let mut i = 0;
    while i < positional.len() {
        match positional[i].as_str() {
            "-b" | "--body" => {
                if i + 1 >= positional.len() {
                    return Err(DevraError::InvalidArguments(format!(
                        "Missing body value after -b"
                    )));
                }
                let body_val = &positional[i + 1];
                if body_val == "-" {
                    let stdin = std::io::read_to_string(std::io::stdin())
                        .map_err(|e| DevraError::ExecutionFailed(format!("Failed to read stdin: {e}")))?;
                    body = Some(stdin);
                } else if let Some(file_path) = body_val.strip_prefix('@') {
                    let content = std::fs::read_to_string(file_path).map_err(|e| {
                        DevraError::InvalidArguments(format!(
                            "Failed to read body file '{file_path}': {e}"
                        ))
                    })?;
                    body = Some(content);
                } else {
                    body = Some(body_val.clone());
                }
                i += 2;
            }
            _ => {
                if path.is_none() {
                    path = Some(positional[i].clone());
                }
                i += 1;
            }
        }
    }
    let path = path.ok_or_else(|| {
        DevraError::InvalidArguments(format!("Usage: devra run file {cmd_name} <path> -b <body>"))
    })?;
    let body = body.ok_or_else(|| {
        DevraError::InvalidArguments(format!("Missing -b <body> for file {cmd_name}"))
    })?;
    Ok((path, body))
}

// ── Permission check ──

fn check_permission(
    command: &FileCommand,
    config: &FilePluginConfig,
    authorize: bool,
) -> Result<()> {
    let required = command.required_permission();
    let paths = command.effective_paths();

    for raw_path in &paths {
        let canonical = resolve_path(raw_path)?;

        // deny_patterns check
        if matches_deny_pattern(&canonical, &config.deny_patterns) {
            return Err(DevraError::PermissionDenied {
                message: format!(
                    "Access to {} is blocked by deny_patterns",
                    canonical.display()
                ),
                authorization: AuthorizationInfo {
                    capability: format!("file.{}", required.as_str()),
                    path: canonical.to_string_lossy().to_string(),
                    required_permission: required.as_str().to_string(),
                    current_permission: None,
                    suggested_actions: vec![],
                },
            });
        }

        let granted = resolve_permission(&canonical, &config.paths);

        if granted >= required {
            continue;
        }

        // --authorize: allows upgrading Read → Write
        if authorize && required == Permission::Write && granted >= Permission::Read {
            continue;
        }

        return Err(DevraError::PermissionDenied {
            message: format!(
                "{} access to {} requires authorization",
                required.as_str().to_uppercase(),
                canonical.display()
            ),
            authorization: AuthorizationInfo {
                capability: format!("file.{}", required.as_str()),
                path: canonical.to_string_lossy().to_string(),
                required_permission: required.as_str().to_string(),
                current_permission: Some(granted.as_str().to_string()),
                suggested_actions: if granted == Permission::Read {
                    vec![
                        "grant_permission".to_string(),
                        "retry_with_authorize".to_string(),
                    ]
                } else {
                    vec!["grant_permission".to_string()]
                },
            },
        });
    }

    Ok(())
}

fn resolve_path(raw: &str) -> Result<std::path::PathBuf> {
    let path = std::path::Path::new(raw);
    // First try canonicalize (works for existing paths)
    let try_canonical = if path.is_absolute() {
        path.canonicalize()
    } else {
        std::env::current_dir()
            .map(|d| d.join(path))
            .and_then(|p| p.canonicalize())
    };
    if let Ok(canonical) = try_canonical {
        return Ok(canonical);
    }
    // For non-existent paths, resolve to absolute and normalize manually
    let absolute = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir()
            .map(|d| d.join(path))
            .unwrap_or_else(|_| path.to_path_buf())
    };
    // Simplify .. and . components
    let mut normalized = std::path::PathBuf::new();
    for component in absolute.components() {
        match component {
            std::path::Component::ParentDir => {
                normalized.pop();
            }
            std::path::Component::CurDir => {}
            c => normalized.push(c),
        }
    }
    Ok(normalized)
}

fn resolve_permission(canonical: &std::path::Path, paths: &[PathPermission]) -> Permission {
    let cwd = std::env::current_dir().unwrap_or_default();
    let mut best = Permission::None;
    let mut best_len = 0usize;

    for pp in paths {
        let base = if std::path::Path::new(&pp.path).is_absolute() {
            std::path::PathBuf::from(&pp.path)
        } else {
            cwd.join(&pp.path)
        };
        // Normalize the base path (don't require it to exist)
        let base_normalized = normalize_path(&base);

        if canonical.starts_with(&base_normalized) {
            let len = base_normalized.to_string_lossy().len();
            if len > best_len {
                best_len = len;
                best = Permission::from_str(&pp.permission);
            }
        }
    }

    // Default: if no paths configured, CWD is read-only
    if best == Permission::None && paths.is_empty() && canonical.starts_with(&cwd) {
        return Permission::Read;
    }

    best
}

fn normalize_path(path: &std::path::Path) -> std::path::PathBuf {
    // Try canonicalize first for existing paths
    if let Ok(canonical) = path.canonicalize() {
        return canonical;
    }
    // Fallback: normalize .. and . manually
    let mut normalized = std::path::PathBuf::new();
    for component in path.components() {
        match component {
            std::path::Component::ParentDir => {
                normalized.pop();
            }
            std::path::Component::CurDir => {}
            c => normalized.push(c),
        }
    }
    normalized
}

fn matches_deny_pattern(path: &std::path::Path, patterns: &[String]) -> bool {
    let file_name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
    let path_str = path.to_string_lossy();

    for pattern in patterns {
        if pattern.contains('/') {
            // path-based pattern
            if let Ok(glob) = glob::Pattern::new(pattern) {
                if glob.matches(&path_str) {
                    return true;
                }
            }
        } else {
            // filename-based pattern
            if let Ok(glob) = glob::Pattern::new(pattern) {
                if glob.matches(file_name) {
                    return true;
                }
            }
        }
    }
    false
}

// ── Plugin ──

pub struct FilePlugin;

impl FilePlugin {
    pub fn new() -> Self {
        Self
    }
}

impl Plugin for FilePlugin {
    fn name(&self) -> &str {
        "file"
    }
    fn version(&self) -> &str {
        "0.1.0"
    }
    fn namespace(&self) -> &str {
        "devra"
    }
    fn capabilities(&self) -> Vec<&str> {
        vec!["file"]
    }

    fn execute(
        &self,
        args: &[String],
        _backend_override: Option<&str>,
        authorize: bool,
        config: Option<&serde_json::Map<String, serde_json::Value>>,
    ) -> Result<ExecuteOutput> {
        let parsed = FileArgs::parse(args)?;
        let file_config = FilePluginConfig::from_config(config);

        check_permission(&parsed.command, &file_config, authorize)?;

        match &parsed.command {
            FileCommand::Read { path } => ops::read_file(path, &file_config),
            FileCommand::Write { path, body } => ops::write_file(path, body, &file_config),
            FileCommand::Append { path, body } => ops::append_file(path, body, &file_config),
            FileCommand::List { path } => ops::list_dir(path),
            FileCommand::Stat { path } => ops::stat_path(path),
            FileCommand::Tree { path, max_depth } => ops::tree_dir(path, *max_depth),
            FileCommand::Mkdir { path } => ops::mkdir_path(path),
            FileCommand::Rm { path } => ops::rm_path(path),
            FileCommand::Mv { src, dst } => ops::mv_path(src, dst),
            FileCommand::Cp { src, dst } => ops::cp_path(src, dst),
            FileCommand::Grep {
                pattern,
                path,
                max_depth,
            } => ops::grep_content(pattern, path, *max_depth),
            FileCommand::Glob { pattern, path } => ops::glob_match(pattern, path),
        }
    }

    fn available_backends(&self) -> Vec<String> {
        vec!["native".to_string()]
    }

    fn info(&self) -> PluginInfo {
        PluginInfo {
            name: "file".to_string(),
            namespace: "devra".to_string(),
            version: "0.1.0".to_string(),
            capabilities: vec!["file".to_string()],
            backends: vec!["native".to_string()],
            builtin: true,
        }
    }
}
