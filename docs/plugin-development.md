# Devra Plugin Development Guide

This guide covers two ways to build Devra plugins:

1. **External Plugin** — Any language, no recompilation, install with `devra install`
2. **Built-in Plugin** — Rust, compiled into the binary, full adapter/native dual backend

## Overview

Every Devra capability is a plugin. The simplest form is an external plugin: a directory with `manifest.json` and an executable. The most powerful form is a built-in Rust plugin with dual backends.

All plugins have a **namespace** that prevents naming conflicts. Built-in plugins use `devra` as their namespace. External plugins define their own.

---

## Plugin Development Standards

This section defines the conventions and standards that **all plugins** (built-in and external) must follow. These are the contract between Devra and its plugin ecosystem.

### 1. Execution Contract

Every plugin **must** output valid JSON to stdout, following the Execution Contract format.

**Success:**
```json
{
  "success": true,
  "data": { "your": "data" },
  "error": null,
  "meta": {
    "provider": "plugin-name",
    "backend": "backend-name",
    "duration_ms": 150
  }
}
```

**Error:**
```json
{
  "success": false,
  "data": null,
  "error": {
    "code": "ERROR_CODE",
    "message": "Human-readable description",
    "authorization": null
  },
  "meta": {
    "provider": "plugin-name",
    "backend": "backend-name",
    "duration_ms": 100
  }
}
```

**Rules:**
- `success` is always `true` or `false`
- On success: `data` contains the result, `error` is `null`
- On error: `data` is `null`, `error` contains `code`, `message`, and optionally `authorization`
- If stdout is not valid JSON, Devra wraps it as `{"output": "raw text"}`
- Non-zero exit code + non-JSON stdout is treated as an error

### 2. Error Codes

Use uppercase `SNAKE_CASE` error codes. Follow these conventions:

| Code Pattern | Meaning | Example |
|-------------|---------|---------|
| `<CAPABILITY>_ERROR` | Capability-specific runtime error | `HTTP_ERROR`, `REDIS_ERROR`, `FILE_ERROR` |
| `PERMISSION_DENIED` | Operation requires higher permission | See [Authorization System](#authorization-system) |
| `ENTRY_NOT_FOUND` | Plugin entry file missing | External plugin only |
| `PLUGIN_EXIT_ERROR` | Plugin exited with non-zero code | External plugin only |
| `BACKEND_NOT_AVAILABLE` | Required system tool not found | Built-in adapter plugins |
| Custom codes | Plugin-defined errors | Any uppercase snake_case |

### 3. Body Parameter Convention (`-b`)

Plugins that accept body/content input **should** support the `-b` / `--body` parameter with three value forms:

| Value | Behavior |
|-------|----------|
| `-b "content"` | Direct string content |
| `-b @<filepath>` | Read content from file |
| `-b -` | Read content from **stdin** (pipe support) |

**Why stdin matters:** Devra is designed to work in Unix pipelines. The `-b -` convention enables:

```bash
# Shell pipe
echo "hello" | devra run file write ./out.txt -b -

# Devra chaining via jq
devra run file read ./config.json | jq -r '.data.content' | devra run http post https://api.com -b -

# Tool integration
cat payload.json | devra run http post https://api.com -b -
```

**Implementation (Built-in / Rust):**
```rust
let body_val = &args[i + 1];
if body_val == "-" {
    let stdin = std::io::read_to_string(std::io::stdin())
        .map_err(|e| DevraError::ExecutionFailed(format!("Failed to read stdin: {e}")))?;
    body = Some(stdin);
} else if let Some(path) = body_val.strip_prefix('@') {
    let content = std::fs::read_to_string(path)?;
    body = Some(content);
} else {
    body = Some(body_val.clone());
}
```

**Implementation (External / Any Language):**
```bash
#!/bin/bash
BODY="${1:-}"
if [ "$BODY" = "-" ]; then
    BODY=$(cat)
elif [[ "$BODY" == @* ]]; then
    BODY=$(cat "${BODY#@}")
fi
```

```python
import sys

def read_body(value):
    if value == "-":
        return sys.stdin.read()
    elif value.startswith("@"):
        with open(value[1:]) as f:
            return f.read()
    return value
```

### 4. Authorization System

Devra provides a **universal authorization mechanism** at the Execution Contract level. Any plugin (built-in or external) **should** implement authorization for sensitive operations.

#### How It Works

1. Plugin checks if the user has sufficient permission for the operation
2. If not, return `PERMISSION_DENIED` error with structured `authorization` info
3. AI or user reads the authorization info and decides how to proceed
4. Two resolution paths:
   - **Persistent**: Update `settings.json` to grant the permission
   - **One-time**: Retry with `devra run --authorize` flag

#### Authorization Response Format

The `authorization` field in the error response:

```json
{
  "code": "PERMISSION_DENIED",
  "message": "WRITE access to /path/to/resource requires authorization",
  "authorization": {
    "capability": "plugin.action",
    "path": "/affected/resource",
    "required_permission": "write",
    "current_permission": "read",
    "suggested_actions": ["grant_permission", "retry_with_authorize"]
  }
}
```

| Field | Required | Description |
|-------|----------|-------------|
| `capability` | Yes | Plugin-defined identifier, format: `<plugin>.<action>` (e.g. `file.write`, `db.execute`) |
| `path` | Yes | The resource that requires authorization |
| `required_permission` | Yes | Permission level needed — **plugin-defined** (e.g. `write`, `execute`, `admin`) |
| `current_permission` | No | What permission level the user currently has (`null` if none) |
| `suggested_actions` | Yes | How to resolve — typically `["grant_permission", "retry_with_authorize"]` |

#### Receiving Authorization Status

**Built-in plugins (Rust):** The `authorize: bool` parameter in `execute()`:

```rust
fn execute(
    &self,
    args: &[String],
    backend_override: Option<&str>,
    authorize: bool,           // Runtime passes --authorize flag
    config: Option<&serde_json::Map<String, serde_json::Value>>,
) -> Result<ExecuteOutput> {
    if needs_elevation && !has_permission {
        if authorize && can_elevate {
            // Allow one-time elevation
        } else {
            return Err(DevraError::PermissionDenied {
                message: format!("..."),
                authorization: AuthorizationInfo { ... },
            });
        }
    }
    // Execute the operation
}
```

**External plugins:** Check `DEVRA_AUTHORIZE` environment variable:

```bash
#!/bin/bash
AUTHORIZE="${DEVRA_AUTHORIZE:-false}"

if [ "$NEEDS_WRITE" = "true" ] && [ "$HAS_WRITE" = "false" ]; then
    if [ "$AUTHORIZE" = "true" ] && [ "$HAS_READ" = "true" ]; then
        # Allow one-time elevation
        :
    else
        cat << JSON
{
  "success": false,
  "data": null,
  "error": {
    "code": "PERMISSION_DENIED",
    "message": "Write operation requires authorization",
    "authorization": {
      "capability": "myplugin.write",
      "path": "/some/resource",
      "required_permission": "write",
      "current_permission": "read",
      "suggested_actions": ["grant_permission", "retry_with_authorize"]
    }
  }
}
JSON
        exit 0
    fi
fi
```

#### CLI Usage

```bash
# Without authorization — may return PERMISSION_DENIED
devra run file write ./output.txt -b "content"

# One-time authorization
devra run --authorize file write ./output.txt -b "content"

# Works for any plugin that implements authorization
devra run --authorize db execute "DROP TABLE users"
devra run --authorize deploy production
```

**Note:** The `--authorize` flag is placed after `run` and before the capability name.

### 5. Environment Variables

Devra passes runtime context to plugins via environment variables:

| Variable | Format | Description |
|----------|--------|-------------|
| `DEVRA_PLUGIN_CONFIG` | JSON string | Merged plugin configuration (global + project) |
| `DEVRA_AUTHORIZE` | `"true"` or absent | Whether `--authorize` flag was passed |

**Reading config:**

```bash
CONFIG="${DEVRA_PLUGIN_CONFIG:-\{\}}"
ALLOWED_DIRS=$(echo "$CONFIG" | jq -r '.allowed_dirs[0]')
```

```python
import os, json
config = json.loads(os.environ.get("DEVRA_PLUGIN_CONFIG", "{}"))
```

### 6. Namespace Rules

Every plugin must declare a namespace to prevent naming conflicts.

**Rules:**
- Only lowercase letters, digits, dots (`.`), and hyphens (`-`)
- Cannot start or end with a dot
- Cannot be empty
- Built-in plugins use `devra`

**Examples:**
- `devra.http` — Built-in HTTP plugin
- `mytools.redis` — Your custom Redis plugin
- `io.github.someuser.mysql` — Community plugin

### 7. Plugin Trait Interface (Rust)

Built-in plugins implement the `Plugin` trait:

```rust
pub trait Plugin: Send + Sync {
    fn name(&self) -> &str;
    fn version(&self) -> &str;
    fn namespace(&self) -> &str;
    fn capabilities(&self) -> Vec<&str>;
    fn execute(
        &self,
        args: &[String],
        backend_override: Option<&str>,
        authorize: bool,
        config: Option<&serde_json::Map<String, serde_json::Value>>,
    ) -> Result<ExecuteOutput>;
    fn available_backends(&self) -> Vec<String>;
    fn info(&self) -> PluginInfo;
}
```

Adapter plugins should also implement:

```rust
pub trait Adapter: Send + Sync {
    fn command_name(&self) -> &str;
    fn detect(&self) -> bool;
    fn build_command(&self, args: &[String]) -> Command;
}
```

### Summary: Plugin Checklist

Every plugin (built-in or external) should:

- [ ] Output valid JSON to stdout following the Execution Contract format
- [ ] Define a unique namespace
- [ ] Support `-b <string>`, `-b @<file>`, and `-b -` (stdin) for body parameters
- [ ] Implement authorization for sensitive operations (return `PERMISSION_DENIED` with `authorization` field)
- [ ] Honor the `authorize` flag (built-in: `authorize` param; external: `DEVRA_AUTHORIZE` env var)
- [ ] Read configuration from `DEVRA_PLUGIN_CONFIG` (external) or `config` parameter (built-in)
- [ ] Use uppercase `SNAKE_CASE` error codes
- [ ] Handle errors gracefully — never panic or output non-JSON to stdout

---

## Part 1: External Plugin (Any Language)

External plugins are the fastest way to extend Devra. No Rust knowledge needed.

### Minimal Example

Create a directory:

```
my-plugin/
├── manifest.json
└── run.sh
```

**manifest.json:**
```json
{
  "name": "echo",
  "version": "0.1.0",
  "description": "Echo plugin",
  "namespace": "mytools",
  "capabilities": ["echo"],
  "entry": "run.sh"
}
```

**run.sh:**
```bash
#!/bin/bash
# Config via DEVRA_PLUGIN_CONFIG, authorization via DEVRA_AUTHORIZE

cat << JSON
{
  "success": true,
  "data": { "message": "$*" },
  "error": null
}
JSON
```

```bash
chmod +x run.sh
devra install ./my-plugin
devra run echo hello world           # short form
devra run mytools.echo hello world   # explicit namespace form
```

### Manifest Fields

| Field | Required | Description |
|-------|----------|-------------|
| `name` | Yes | Plugin name |
| `version` | Yes | Semantic version |
| `namespace` | Yes | Plugin namespace. Defaults to `"devra"` if omitted. |
| `capabilities` | Yes | Array of capability names this plugin provides |
| `entry` | Yes | Path to executable (relative to plugin directory) |
| `description` | No | Human-readable description |
| `author` | No | Author name |
| `config` | No | Config schema — object where each key is a config field with `type`, `default`, and `description` |

### Namespace Resolution

When running a plugin, you can use either form:

```bash
# Explicit (always works)
devra run mytools.echo hello

# Short form (works when no ambiguity)
devra run echo hello
```

If multiple plugins provide the same capability name, the short form fails with a message listing all matching plugins. Use the explicit `namespace.capability` form to disambiguate.

### Plugin Configuration

Plugins can declare configuration items in their manifest. Devra handles storage and merging automatically.

**manifest.json with config:**
```json
{
  "name": "fileops",
  "version": "0.1.0",
  "namespace": "mytools",
  "capabilities": ["fileops"],
  "entry": "run.sh",
  "config": {
    "allowed_dirs": {
      "type": "array",
      "default": ["/tmp"],
      "description": "Directories this plugin is allowed to access"
    },
    "max_file_size_mb": {
      "type": "number",
      "default": 10,
      "description": "Maximum file size in MB"
    }
  }
}
```

When you `devra install` a plugin with config, Devra automatically writes defaults to `~/.devra/settings.json`.

**Configuration layers** (project overrides global, deep merge):

- **Global:** `~/.devra/settings.json`
- **Project:** `<project>/.devra/settings.json` (walks up from CWD)

**settings.json structure** (nested by namespace and plugin name):
```json
{
  "mytools": {
    "fileops": {
      "allowed_dirs": ["/home/user/projects", "/tmp"],
      "max_file_size_mb": 50
    }
  }
}
```

### Storage

Installed plugins are stored at:

```
~/.devra/
├── settings.json                          # Global config
└── plugins/
    ├── devra/                             # Built-in namespace (if any external plugins use it)
    │   └── http/
    ├── mytools/                           # Your namespace
    │   ├── echo/
    │   │   ├── manifest.json
    │   │   └── run.sh
    │   └── fileops/
    │       ├── manifest.json
    │       └── run.sh
    └── io.github.someuser/               # Community namespace
        └── mysql/
            ├── manifest.json
            └── run.sh
```

### Python Example

```python
#!/usr/bin/env python3
import sys, json, os

config = json.loads(os.environ.get("DEVRA_PLUGIN_CONFIG", "{}"))
authorize = os.environ.get("DEVRA_AUTHORIZE", "false") == "true"

args = sys.argv[1:]
if not args:
    print(json.dumps({
        "success": False,
        "data": None,
        "error": {"code": "NO_ARGS", "message": "No arguments provided"}
    }))
    sys.exit(0)

command = args[0]

# Handle -b - (stdin)
body = None
if "-b" in args:
    idx = args.index("-b")
    if idx + 1 < len(args):
        val = args[idx + 1]
        if val == "-":
            body = sys.stdin.read()
        elif val.startswith("@"):
            with open(val[1:]) as f:
                body = f.read()
        else:
            body = val

# Handle authorization
if command == "write" and not authorize:
    print(json.dumps({
        "success": False,
        "data": None,
        "error": {
            "code": "PERMISSION_DENIED",
            "message": "Write operation requires authorization",
            "authorization": {
                "capability": "myplugin.write",
                "path": args[1] if len(args) > 1 else "",
                "required_permission": "write",
                "current_permission": "read",
                "suggested_actions": ["grant_permission", "retry_with_authorize"]
            }
        }
    }))
    sys.exit(0)

result = {"success": True, "data": {"command": command, "args": args[1:], "body": body}, "error": None}
print(json.dumps(result))
```

### Install & Uninstall

```bash
# Install from path
devra install /path/to/plugin-dir

# Install by name (looks in current directory)
devra install my-plugin

# Remove by namespace.name
devra uninstall mytools.echo

# Remove by name (if unambiguous)
devra uninstall echo
```

---

## Part 2: Built-in Plugin (Rust)

Built-in plugins are compiled into the Devra binary. They support dual backends (adapter + native).

```
src/plugins/
├── mod.rs                 # Registry — registers all built-in plugins
├── http/                  # HTTP plugin
│   ├── mod.rs             # Plugin entry + arg parsing
│   ├── curl_adapter.rs    # curl adapter backend
│   └── native.rs          # reqwest native backend
└── file/                  # File plugin
    ├── mod.rs             # Plugin entry + permission model + arg parsing
    └── ops.rs             # File operations implementation
```

## Step-by-Step: Creating a New Plugin

Let's walk through creating a hypothetical `redis` plugin.

### Step 1: Create the Plugin Directory

```
src/plugins/
└── redis/
    ├── mod.rs
    ├── cli_adapter.rs     # redis-cli adapter
    └── native.rs          # Native Rust implementation
```

### Step 2: Define Your Argument Parser

In `src/plugins/redis/mod.rs`:

```rust
use crate::error::{DevraError, Result};
use crate::output::ExecuteOutput;
use crate::runtime::adapter::Adapter;
use crate::runtime::plugin::{Plugin, PluginInfo};

mod cli_adapter;
mod native;

pub struct RedisPlugin {
    cli: cli_adapter::RedisCliAdapter,
}

impl Plugin for RedisPlugin {
    fn name(&self) -> &str { "redis" }
    fn version(&self) -> &str { "0.1.0" }
    fn namespace(&self) -> &str { "devra" }
    fn capabilities(&self) -> Vec<&str> { vec!["redis"] }

    fn execute(&self, args: &[String], backend_override: Option<&str>, _authorize: bool, _config: Option<&serde_json::Map<String, serde_json::Value>>) -> Result<ExecuteOutput> {
        let parsed = RedisArgs::parse(args)?;

        let use_cli = match backend_override {
            Some("redis-cli") => true,
            Some("native") => false,
            _ => self.cli.detect(),
        };

        if use_cli {
            if !self.cli.detect() {
                return Err(DevraError::BackendNotAvailable(
                    "redis-cli not found".to_string()
                ));
            }
            self.cli.execute(&parsed)
        } else {
            native::execute(&parsed)
        }
    }

    fn available_backends(&self) -> Vec<String> {
        let mut backends = vec!["native".to_string()];
        if self.cli.detect() {
            backends.push("redis-cli".to_string());
        }
        backends
    }

    fn info(&self) -> PluginInfo {
        PluginInfo {
            name: "redis".to_string(),
            namespace: "devra".to_string(),
            version: "0.1.0".to_string(),
            capabilities: vec!["redis".to_string()],
            backends: self.available_backends(),
            builtin: true,
        }
    }
}

#[derive(Debug)]
pub struct RedisArgs {
    pub command: String,
    pub key: String,
    pub value: Option<String>,
    pub profile: Option<String>,
}

impl RedisArgs {
    pub fn parse(args: &[String]) -> Result<Self> {
        if args.is_empty() {
            return Err(DevraError::InvalidArguments(
                "Usage: devra run redis <command> <key> [value]".to_string()
            ));
        }
        todo!()
    }
}
```

### Step 3: Implement the Adapter Backend

In `src/plugins/redis/cli_adapter.rs`:

```rust
use std::process::Command;
use crate::error::{DevraError, Result};
use crate::output::{ExecuteData, ExecuteErrorData, ExecuteOutput};
use crate::runtime::adapter::Adapter;
use super::RedisArgs;

pub struct RedisCliAdapter;

impl Adapter for RedisCliAdapter {
    fn command_name(&self) -> &str { "redis-cli" }

    fn build_command(&self, args: &[String]) -> Command {
        let mut cmd = Command::new("redis-cli");
        cmd.args(args);
        cmd
    }
}

impl RedisCliAdapter {
    pub fn execute(&self, args: &RedisArgs) -> Result<ExecuteOutput> {
        let mut cmd = Command::new("redis-cli");

        match args.command.to_uppercase().as_str() {
            "GET" => { cmd.arg("GET").arg(&args.key); }
            "SET" => {
                cmd.arg("SET").arg(&args.key);
                if let Some(v) = &args.value {
                    cmd.arg(v);
                }
            }
            "DEL" => { cmd.arg("DEL").arg(&args.key); }
            other => return Err(DevraError::InvalidArguments(
                format!("Unsupported redis command: {other}")
            )),
        }

        let output = cmd.output().map_err(|e| {
            DevraError::ExecutionFailed(format!("Failed to run redis-cli: {e}"))
        })?;

        let stdout = String::from_utf8_lossy(&output.stdout).to_string();

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr).to_string();
            return Ok(ExecuteOutput::Error(
                ExecuteErrorData::new("redis", "redis-cli", "REDIS_ERROR", &stderr)
            ));
        }

        Ok(ExecuteOutput::Success(
            ExecuteData::new("redis", "redis-cli", serde_json::json!({
                "command": args.command,
                "key": args.key,
                "result": stdout.trim(),
            }))
        ))
    }
}
```

### Step 4: Implement the Native Backend

In `src/plugins/redis/native.rs`:

```rust
use crate::error::{DevraError, Result};
use crate::output::{ExecuteData, ExecuteErrorData, ExecuteOutput};
use super::RedisArgs;

pub fn execute(args: &RedisArgs) -> Result<ExecuteOutput> {
    // Use a Rust Redis library (e.g., `redis` crate)
    // This is the fallback when redis-cli is not installed
    todo!("Implement using redis crate")
}
```

### Step 5: Register the Plugin

In `src/plugins/mod.rs`, add:

```rust
pub mod redis;

pub fn register_builtins(registry: &mut PluginRegistry) {
    registry.register(Box::new(http::HttpPlugin::new()));
    registry.register(Box::new(redis::RedisPlugin::new()));
}
```

## The Execution Contract (Rust API)

Use the provided types for built-in plugins:

```rust
// Success
ExecuteOutput::Success(
    ExecuteData::new("plugin-name", "backend-name", serde_json::json!({
        "your": "data",
    }))
)

// Error
ExecuteOutput::Error(
    ExecuteErrorData::new("plugin-name", "backend-name", "ERROR_CODE", "Human-readable message")
)

// Permission denied with authorization info
ExecuteOutput::Error(
    ExecuteErrorData::new("plugin-name", "backend-name", "PERMISSION_DENIED", "message")
        .with_authorization(AuthorizationInfo {
            capability: "plugin.action".to_string(),
            path: "/resource".to_string(),
            required_permission: "write".to_string(),
            current_permission: Some("read".to_string()),
            suggested_actions: vec!["grant_permission".to_string(), "retry_with_authorize".to_string()],
        })
)
```
