# Devra

**AI-Oriented Dev Command Runtime**

[![License: AGPL-3.0](https://img.shields.io/badge/License-AGPL%20v3-blue.svg)](LICENSE)

[中文文档](README_CN.md)

---

## What is Devra?

Devra is a cross-platform dev command runtime that provides **unified, structured execution** of development operations. It's not a collection of tools — it's the **protocol layer** between AI agents (and developers) and the development environment.

```
AI Agent / Developer
        ↓
    Devra CLI
        ↓
  Execution Contract (JSON)
        ↓
  Plugin (Adapter / Native)
        ↓
  Actual Capability (curl / reqwest / mysql...)
```

## Why Devra?

### The Problem

Today's AI agents can call tools — but the tools themselves are the bottleneck:

**Environment fragility.** AI generates `curl` commands that work on Linux but fail on macOS (different flags) or don't exist on Windows. Same story for `mysql`, `redis-cli`, and every other CLI tool.

**No structured output.** When AI runs a command, it gets back a wall of text — different formats, different error messages, different exit codes. Parsing this is fragile and error-prone.

**No unified interface.** Every tool speaks its own language: different argument styles, different auth mechanisms, different output formats. There's no single, consistent way for AI to interact with the dev environment.

**Dependency chaos.** MCP tools require Node.js or Python runtimes. Other tools need specific versions. Setting up the environment takes longer than doing the actual work.

### The Solution

Devra is the **protocol layer** between AI and the dev environment:

```bash
# One command format for everything
devra run http get https://api.com/data
devra run file read ./config.json
devra run file grep "TODO" ./src/

# Always returns the same JSON structure
{
  "success": true,
  "data": { ... },
  "error": null,
  "meta": { "provider": "http", "backend": "curl", "duration_ms": 150 }
}
```

## Design Principles

- **Everything is a plugin** — Even built-in capabilities (like HTTP) are plugins
- **Namespace isolation** — Each plugin has a namespace (e.g., `devra.http`) to prevent conflicts
- **System tools first, built-in fallback** — Use curl if available, fall back to reqwest
- **Structured output always** — JSON Execution Contract, never free-form text
- **No environment dependency** — Single binary, no runtime required
- **Low cognitive load** — Simple, predictable command patterns
- **Dual-layer config** — Global (`~/.devra/settings.json`) + project (`.devra/settings.json`) configuration

## Architecture

```
┌─────────────────────────────────────────────┐
│                  CLI (clap)                  │
│        devra run / install / doctor          │
├─────────────────────────────────────────────┤
│              Plugin Runtime                  │
│        ┌───────────┐ ┌────────────┐         │
│        │ Discover  │ │  Adapter   │         │
│        │ & Execute │ │   Layer    │         │
│        └───────────┘ └────────────┘         │
├─────────────────────────────────────────────┤
│           Plugin Interface (Trait)           │
├──────────┬──────────┬───────────────────────┤
│ Built-in │ External │      Adapter          │
│ Plugins  │ Plugins  │   (system tools)      │
│ (http)   │ (any)    │   curl → http         │
│          │          │   mysql → db           │
└──────────┴──────────┴───────────────────────┘
       ↕                ↕
 ~/.devra/plugins/   Plugin Registry
                    (like Docker Hub)
```

## Installation

### From Source

```bash
git clone https://github.com/your-org/devra.git
cd devra/devra-cli
cargo build --release

# The binary is at target/release/devra
cp target/release/devra /usr/local/bin/
```

### Verify

```bash
devra --version
devra doctor
```

## Quick Start

```bash
# GET request
devra run http get https://httpbin.org/get

# POST with JSON body
devra run http post https://httpbin.org/post \
  -b '{"message": "hello"}' \
  -H "Content-Type: application/json"

# Upload a file
devra run http post https://httpbin.org/post -F "file=@photo.png"

# Download response to file
devra run http get https://example.com -o output.html

# Check environment
devra doctor

# List available plugins
devra list
```

## Execution Contract

Every Devra command outputs the same structured JSON format:

**Success:**
```json
{
  "success": true,
  "data": {
    "status": 200,
    "headers": { "content-type": "application/json" },
    "body": { "message": "ok" }
  },
  "error": null,
  "meta": {
    "provider": "http",
    "backend": "curl",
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
    "code": "HTTP_ERROR",
    "message": "HTTP 404",
    "authorization": null
  },
  "meta": {
    "provider": "http",
    "backend": "curl",
    "duration_ms": 100
  }
}
```

**Permission Error (Authorization Required):**
```json
{
  "success": false,
  "data": null,
  "error": {
    "code": "PERMISSION_DENIED",
    "message": "WRITE access to /path/to/file requires authorization",
    "authorization": {
      "capability": "file.write",
      "path": "/path/to/file",
      "required_permission": "write",
      "current_permission": "read",
      "suggested_actions": ["grant_permission", "retry_with_authorize"]
    }
  },
  "meta": {
    "provider": "file",
    "backend": "native",
    "duration_ms": 1
  }
}
```

**Exit Codes:** `0` = success, `1` = execution error, `2` = invalid arguments

## Official Plugins

### HTTP Plugin

Full REST support with dual backend (curl adapter + reqwest native).

```bash
devra run http <method> <url> [options]
```

**Methods:** `get`, `post`, `put`, `delete`, `patch`, `head`, `options`

| Option | Description | Example |
|--------|-------------|---------|
| `-H "Key: Value"` | Custom header (repeatable) | `-H "Authorization: Bearer token"` |
| `-b <body>` | Request body | `-b '{"key":"val"}'` |
| `-b @<file>` | Request body from file | `-b @payload.json` |
| `-F "key=value"` | Form field (repeatable) | `-F "name=test"` |
| `-F "key=@file"` | File upload (repeatable) | `-F "file=@doc.pdf"` |
| `-o <file>` | Save response to file | `-o output.html` |
| `--timeout <sec>` | Request timeout (default 30) | `--timeout 10` |

**Backend Selection** (place before capability):

```bash
devra run http get <url>                          # auto (curl if available, else native)
devra run --backend curl http get <url>           # force curl
devra run --backend native http get <url>         # force built-in reqwest
```

**Examples:**

```bash
# API call with authentication
devra run http get https://api.github.com/user \
  -H "Authorization: Bearer ghp_xxx"

# Submit form data
devra run http post https://api.com/submit \
  -F "title=Hello" -F "content=World"

# Send JSON from file
devra run http put https://api.com/resource/1 \
  -b @update.json \
  -H "Content-Type: application/json"

# Download large file with timeout
devra run http get https://example.com/large.zip \
  -o /tmp/large.zip --timeout 120
```

### File Plugin

Local file system access with permission control and AI authorization flow.

```bash
devra run file <command> [args...]
```

**Commands:**

| Command | Permission | Description |
|---------|-----------|-------------|
| `read <path>` | read | Read file content |
| `write <path> -b <content>` | write | Create/overwrite file |
| `write <path> -b @<file>` | write | Write from file |
| `append <path> -b <content>` | write | Append to file |
| `list <path>` | read | List directory entries |
| `stat <path>` | read | File/directory metadata |
| `tree <path>` | read | Directory tree structure |
| `mkdir <path>` | write | Create directory (recursive) |
| `rm <path>` | write | Delete file or directory |
| `mv <src> <dst>` | write | Move/rename |
| `cp <src> <dst>` | write | Copy file or directory |
| `grep <pattern> <path>` | read | Search file contents |
| `glob <pattern> <path>` | read | Pattern match file paths |

**Permission Model:**

- **Two levels**: `read` (read/list/stat/tree/grep/glob) and `write` (create/modify/delete/mkdir/mv/cp)
- **Default policy**: Current working directory is read-only; all other paths are denied
- **`deny_patterns`**: Blocks access to sensitive files (default: `.env`, `*.key`, `*.pem`)

**Authorization Flow (for AI):**

When an operation requires higher permission, the error response includes structured `authorization` info:

```bash
# Without permission — returns PERMISSION_DENIED with authorization info
devra run file write ./output.txt -b "content"

# One-time authorize (elevates read→write for this invocation only)
devra run --authorize file write ./output.txt -b "content"
```

This is a **universal mechanism** — any plugin (built-in or external) can use it. The `--authorize` flag is a standard CLI option, not plugin-specific.

**Configuration:**

```json
{
  "devra": {
    "file": {
      "paths": [
        { "path": ".", "permission": "write" },
        { "path": "/tmp", "permission": "write" }
      ],
      "max_file_size_mb": 10,
      "deny_patterns": [".env", "*.key", "*.pem"]
    }
  }
}
```

**Examples:**

```bash
# Read a file
devra run file read src/main.rs

# List directory
devra run file list .

# Search code
devra run file grep "fn main" src/

# Find all Rust files
devra run file glob "**/*.rs" .

# Directory tree
devra run file tree src/ --max-depth 2

# Write with authorization
devra run --authorize file write ./output.txt -b "hello"
```

> **Coming Soon:** DB Plugin, Redis Plugin — see [Roadmap](#roadmap)

## External Plugins

Devra supports external plugins written in **any language** — Bash, Python, Rust, Go, anything. No recompilation needed.

### How It Works

An external plugin is a directory with a `manifest.json` and an executable entry:

```
my-plugin/
├── manifest.json   # Plugin metadata
└── run.sh          # Entry point (executable)
```

**manifest.json:**
```json
{
  "name": "echo",
  "version": "0.1.0",
  "description": "A simple echo plugin",
  "namespace": "mytools",
  "capabilities": ["echo"],
  "entry": "run.sh"
}
```

The `namespace` field prevents naming conflicts between plugins from different authors. Built-in plugins use `devra` as namespace.

**run.sh (or any executable):**
```bash
#!/bin/bash
# Your plugin logic here
# Receive args from Devra, output Execution Contract JSON
# Config is available via DEVRA_PLUGIN_CONFIG env var (JSON string)

cat << JSON
{
  "success": true,
  "data": {
    "message": "$*"
  },
  "error": null
}
JSON
```

That's it. Devra runs your executable, passes arguments, and parses your JSON output.

### Namespace Resolution

Plugins are referenced by `<namespace>.<capability>`. When there's no ambiguity, just use `<capability>`:

```bash
# Explicit: namespace.capability
devra run mytools.echo hello

# Short form (if no other plugin provides "echo")
devra run echo hello

# If multiple plugins provide the same capability, Devra tells you which ones exist
```

### Install & Uninstall

```bash
# Install from a local path
devra install /path/to/my-plugin

# Install by name (looks for ./<name>/ directory in current working dir)
devra install my-plugin

# Uninstall by namespace.name
devra uninstall mytools.echo

# Or just by name (if unambiguous)
devra uninstall echo
```

Plugins are stored at `~/.devra/plugins/<namespace>/<name>/`.

### Plugin Configuration

Plugins can declare a config schema in their manifest. Devra generates defaults and passes merged config via the `DEVRA_PLUGIN_CONFIG` environment variable.

**manifest.json with config schema:**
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

**Configuration layers** (project overrides global):

- **Global:** `~/.devra/settings.json`
- **Project:** `<project>/.devra/settings.json`

**settings.json structure:**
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

At runtime, config is passed as a JSON string in `DEVRA_PLUGIN_CONFIG`:

```bash
# Devra sets this automatically:
DEVRA_PLUGIN_CONFIG='{"allowed_dirs":["/home/user/projects","/tmp"],"max_file_size_mb":50}'
```

### Rules for External Plugins

1. **Must have `manifest.json`** with `name`, `version`, `capabilities`, `entry`, and `namespace`
2. **Namespace** must contain only lowercase letters, digits, dots, and hyphens (e.g., `io.github.user`)
3. **Entry must be executable** (`chmod +x run.sh`)
4. **Output must be valid JSON** following the Execution Contract format
5. **Success response:** `{"success": true, "data": {...}, "error": null}`
6. **Error response:** `{"success": false, "data": null, "error": {"code": "...", "message": "..."}}`
7. **Arguments** are passed as command-line args to your entry executable
8. **Config** is passed via `DEVRA_PLUGIN_CONFIG` environment variable as JSON
9. **Authorization** is passed via `DEVRA_AUTHORIZE` environment variable (`"true"` when `--authorize` is used)
10. **Plugins are stored** in `~/.devra/plugins/<namespace>/<name>/`

## Plugin Development

Devra is plugin-first. Anyone can build plugins to extend Devra's capabilities.

### Plugin Architecture

Every plugin implements the `Plugin` trait:

```rust
pub trait Plugin: Send + Sync {
    fn name(&self) -> &str;
    fn version(&self) -> &str;
    fn namespace(&self) -> &str;
    fn capabilities(&self) -> Vec<&str>;
    fn execute(&self, args: &[String], backend_override: Option<&str>, authorize: bool, config: Option<&serde_json::Map<String, serde_json::Value>>) -> Result<ExecuteOutput>;
    fn available_backends(&self) -> Vec<String>;
    fn info(&self) -> PluginInfo;
}
```

If your plugin wraps a system tool, also implement the `Adapter` trait:

```rust
pub trait Adapter: Send + Sync {
    fn command_name(&self) -> &str;
    fn detect(&self) -> bool;            // Check if system tool exists
    fn build_command(&self, args: &[String]) -> Command;
}
```

### Two Backend Strategies

| Strategy | When to use | How it works |
|----------|-------------|--------------|
| **Adapter** | A system tool already does the job (curl, mysql) | Detect → Build command → Execute → Parse output → Execution Contract |
| **Native** | No system tool available, or need pure Rust impl | Implement directly in Rust using libraries (reqwest, sqlx, etc.) |

**Recommended:** Implement both — adapter as primary, native as fallback. This is the "system-first, built-in fallback" pattern.

### Quick Example: Creating a Plugin

See the detailed guide at [docs/plugin-development.md](docs/plugin-development.md) for a complete walkthrough.

For AI-assisted plugin development, see the skill at [skills/devra-plugin-development/](skills/devra-plugin-development/).

## Roadmap

| Version | Focus |
|---------|-------|
| **v0.1** ✅ | CLI core + HTTP plugin (curl adapter + reqwest native) + external plugin support + namespace isolation + dual-layer config |
| **v0.2** ✅ | File plugin + Authorization system + Permission model |
| **v0.3** | DB plugin (mysql/psql adapter) |
| **v0.4** | Plugin hub (Registry API) — `devra install <name>` searches hub |
| **v0.5** | Plugin publish + version management |
| **v1.0** | MCP Server support + GUI + full ecosystem |

## Contributing

Contributions are welcome! Whether it's:

- Building a new plugin
- Improving existing adapters
- Adding platform support
- Writing documentation

Please read [docs/plugin-development.md](docs/plugin-development.md) to get started.

## License

Licensed under the [GNU Affero General Public License v3.0](LICENSE). Free to use and modify, but all derivative works must be open-sourced under the same license.
