---
name: devra-plugin-development
description: Create external plugins for the Devra CLI runtime. Use this skill whenever the user wants to build a Devra plugin, create a new Devra capability, extend Devra with a new command, or wrap an existing tool as a Devra plugin. Also trigger when the user mentions "devra plugin", "devra capability", "devra extension", or asks how to add new functionality to Devra.
---

# Devra External Plugin Development

You are creating an **external plugin** for Devra — a cross-platform dev command runtime. The plugin will be a standalone directory that can be installed via `devra install ./plugin-dir` and executed via `devra run <capability> args...`.

The plugin can be written in **any language** (Bash, Python, Rust, Go, etc.). The only contract is: receive args via command line, read config from `DEVRA_PLUGIN_CONFIG` env var, read authorization status from `DEVRA_AUTHORIZE` env var, output Execution Contract JSON to stdout.

## What You Must Produce

A directory containing at minimum:

```
<plugin-name>/
├── manifest.json   # Required — plugin metadata
└── <entry>         # Required — executable file (any language)
```

After creation, the user must be able to:

```bash
devra install ./<plugin-name>
devra run <capability> arg1 arg2
devra run <namespace>.<capability> arg1 arg2
devra run --authorize <capability> arg1 arg2   # with authorization
devra uninstall <namespace>.<name>
```

## Step 1: Clarify Requirements

Before writing code, confirm with the user:

1. **Plugin name** — used in manifest and as the install directory name
2. **Namespace** — used for isolation and config. Pick something unique like `io.github.yourname` or a short identifier like `mytools`. Only lowercase letters, digits, dots, and hyphens allowed.
3. **Capability name** — used in `devra run <capability>`. Often same as plugin name, but can differ
4. **What it does** — what operation does this plugin perform?
5. **Language preference** — Bash for simple things, Python for logic, etc.
6. **Does a system tool already exist?** — If yes, the plugin should wrap it (adapter pattern)
7. **Does it need configuration?** — whitelist paths, connection strings, limits, etc.
8. **Does it need authorization?** — Should some operations require user consent? (e.g. write, delete, execute)

## Step 2: Create manifest.json

```json
{
  "name": "<plugin-name>",
  "version": "0.1.0",
  "description": "<one-line description>",
  "namespace": "<your-namespace>",
  "capabilities": ["<capability-name>"],
  "entry": "<entry-filename>",
  "config": {}
}
```

Fields:
- `name` (required) — Plugin identifier
- `version` (required) — Semantic version
- `namespace` (required) — Isolation namespace. Only lowercase letters, digits, dots, hyphens. Cannot start/end with dot. Cannot be empty. Built-in plugins use `"devra"`.
- `capabilities` (required) — Array of capability names. This is what users type after `devra run`
- `entry` (required) — Path to the executable, relative to the plugin directory
- `description` (optional but recommended)
- `author` (optional)
- `config` (optional) — Config schema object. Each key is a config field with `type`, `default`, and `description`.

**Config schema example:**

```json
{
  "config": {
    "allowed_dirs": {
      "type": "array",
      "default": ["/tmp"],
      "description": "Directories this plugin is allowed to access"
    }
  }
}
```

## Step 3: Create the Entry Executable

The entry file receives:
- **Arguments** via command-line
- **Config** via `DEVRA_PLUGIN_CONFIG` environment variable (JSON string)
- **Authorization status** via `DEVRA_AUTHORIZE` environment variable (`"true"` if `--authorize` was passed, absent otherwise)

It must print Execution Contract JSON to **stdout**.

### Bash Template

```bash
#!/bin/bash
set -e

# Read config and authorization from environment
CONFIG="${DEVRA_PLUGIN_CONFIG:-\{\}}"
AUTHORIZE="${DEVRA_AUTHORIZE:-false}"

# Helper: output success
success() {
  cat << JSON
{"success": true, "data": $1, "error": null}
JSON
  exit 0
}

# Helper: output error
error() {
  cat << JSON
{"success": false, "data": null, "error": {"code": "$1", "message": "$2", "authorization": null}}
JSON
  exit 0
}

# Helper: output permission denied
perm_denied() {
  cat << JSON
{
  "success": false,
  "data": null,
  "error": {
    "code": "PERMISSION_DENIED",
    "message": "$1",
    "authorization": {
      "capability": "$2",
      "path": "$3",
      "required_permission": "$4",
      "current_permission": "$5",
      "suggested_actions": ["grant_permission", "retry_with_authorize"]
    }
  }
}
JSON
  exit 0
}

# Helper: read body (-b parameter, supports stdin via -)
read_body() {
  local val="$1"
  if [ "$val" = "-" ]; then
    cat
  elif [[ "$val" == @* ]]; then
    cat "${val#@}"
  else
    echo "$val"
  fi
}

COMMAND="${1:-}"
shift 2>/dev/null || true

case "$COMMAND" in
  "")
    error "MISSING_COMMAND" "Usage: devra run <capability> <command> [args...]"
    ;;
  # Define your commands here
  *)
    error "UNKNOWN_COMMAND" "Unknown command: $COMMAND"
    ;;
esac
```

### Python Template

```python
#!/usr/bin/env python3
import sys, json, os

config = json.loads(os.environ.get("DEVRA_PLUGIN_CONFIG", "{}"))
authorize = os.environ.get("DEVRA_AUTHORIZE", "false") == "true"

def success(data):
    print(json.dumps({"success": True, "data": data, "error": None}))
    sys.exit(0)

def error(code, message):
    print(json.dumps({"success": False, "data": None, "error": {"code": code, "message": message, "authorization": None}}))
    sys.exit(0)

def perm_denied(message, capability, path, required, current="none"):
    print(json.dumps({
        "success": False,
        "data": None,
        "error": {
            "code": "PERMISSION_DENIED",
            "message": message,
            "authorization": {
                "capability": capability,
                "path": path,
                "required_permission": required,
                "current_permission": current,
                "suggested_actions": ["grant_permission", "retry_with_authorize"]
            }
        }
    }))
    sys.exit(0)

def read_body(value):
    """Read body content: string, @file, or - (stdin)"""
    if value == "-":
        return sys.stdin.read()
    elif value.startswith("@"):
        with open(value[1:]) as f:
            return f.read()
    return value

def main():
    args = sys.argv[1:]
    if not args:
        error("MISSING_ARGS", "Usage: devra run <capability> <command> [args...]")
    command = args[0]
    # Implement your commands here

if __name__ == "__main__":
    main()
```

### Adapter Pattern (Wrapping System Tools)

If the plugin wraps an existing system tool (e.g., `mysql`, `redis-cli`, `docker`):

1. **Check if the tool exists** — exit gracefully if not found
2. **Read config** — get connection params, limits, etc. from `DEVRA_PLUGIN_CONFIG`
3. **Check authorization** — for destructive operations, check `DEVRA_AUTHORIZE`
4. **Build the command** — map Devra args to the tool's CLI
5. **Execute** — run the tool, capture output
6. **Parse** — convert the tool's output into structured JSON
7. **Output Execution Contract**

Example — wrapping `redis-cli`:

```bash
#!/bin/bash
set -e

CONFIG="${DEVRA_PLUGIN_CONFIG:-\{\}}"
AUTHORIZE="${DEVRA_AUTHORIZE:-false}"
HOST=$(echo "$CONFIG" | jq -r '.host // "localhost"')
PORT=$(echo "$CONFIG" | jq -r '.port // 6379')

COMMAND="${1:-}"
KEY="${2:-}"

if ! command -v redis-cli &>/dev/null; then
  echo '{"success":false,"data":null,"error":{"code":"TOOL_NOT_FOUND","message":"redis-cli is not installed","authorization":null}}'
  exit 0
fi

case "$COMMAND" in
  get)
    RESULT=$(redis-cli -h "$HOST" -p "$PORT" GET "$KEY")
    echo "{\"success\":true,\"data\":{\"key\":\"$KEY\",\"value\":\"$RESULT\"},\"error\":null}"
    ;;
  set)
    # SET is a write operation — check authorization
    if [ "$AUTHORIZE" != "true" ]; then
      cat << JSON
{"success":false,"data":null,"error":{"code":"PERMISSION_DENIED","message":"SET requires authorization","authorization":{"capability":"redis.write","path":"$KEY","required_permission":"write","current_permission":"read","suggested_actions":["grant_permission","retry_with_authorize"]}}}
JSON
      exit 0
    fi
    VALUE="${3:-}"
    redis-cli -h "$HOST" -p "$PORT" SET "$KEY" "$VALUE" > /dev/null
    echo "{\"success\":true,\"data\":{\"key\":\"$KEY\",\"value\":\"$VALUE\",\"set\":true},\"error\":null}"
    ;;
  *)
    echo "{\"success\":false,\"data\":null,\"error\":{\"code\":\"UNKNOWN_COMMAND\",\"message\":\"Unknown command: $COMMAND. Supported: get, set\",\"authorization\":null}}"
    ;;
esac
```

## Step 4: Make Executable and Test

```bash
chmod +x <entry-file>

# Test directly
./<entry-file> arg1 arg2

# Then install and use via Devra
devra install ./<plugin-name>
devra run <capability> arg1 arg2
devra run --authorize <capability> arg1 arg2
devra uninstall <namespace>.<name>
```

## Plugin Development Standards

All plugins must follow these conventions:

### 1. Execution Contract

Output valid JSON to stdout. Always.

**Success:**
```json
{
  "success": true,
  "data": { "your": "data" },
  "error": null
}
```

**Error:**
```json
{
  "success": false,
  "data": null,
  "error": {
    "code": "UPPER_SNAKE_CASE",
    "message": "Human-readable description",
    "authorization": null
  }
}
```

**Permission Error:**
```json
{
  "success": false,
  "data": null,
  "error": {
    "code": "PERMISSION_DENIED",
    "message": "Write operation requires authorization",
    "authorization": {
      "capability": "plugin.action",
      "path": "/affected/resource",
      "required_permission": "write",
      "current_permission": "read",
      "suggested_actions": ["grant_permission", "retry_with_authorize"]
    }
  }
}
```

The `authorization` field is `null` for normal errors, and contains structured info for permission errors.

### 2. Error Codes

Use uppercase `SNAKE_CASE`. Common patterns:

| Code | Meaning |
|------|---------|
| `PERMISSION_DENIED` | Operation requires authorization |
| `TOOL_NOT_FOUND` | Required system tool not installed |
| `<CAPABILITY>_ERROR` | Capability-specific runtime error |
| Custom codes | Plugin-defined, uppercase snake_case |

### 3. Body Parameter Convention (`-b`)

If your plugin accepts content input, support three forms:

| Value | Behavior |
|-------|----------|
| `-b "content"` | Direct string |
| `-b @<filepath>` | Read from file |
| `-b -` | Read from **stdin** (pipe support) |

This enables Unix pipelines:
```bash
echo "data" | devra run yourplugin write ./out -b -
devra run file read ./config.json | jq -r '.data.url' | devra run http post https://api.com -b -
```

### 4. Authorization

For sensitive operations (write, delete, execute, etc.):

1. Check `DEVRA_AUTHORIZE` env var (`"true"` or absent)
2. If operation needs permission and `DEVRA_AUTHORIZE` is not `"true"`:
   - Return `PERMISSION_DENIED` error with `authorization` field
   - Include `suggested_actions` so AI knows what to do
3. If `DEVRA_AUTHORIZE` is `"true"`:
   - Execute the operation

### 5. Environment Variables

| Variable | Format | Description |
|----------|--------|-------------|
| `DEVRA_PLUGIN_CONFIG` | JSON string | Merged plugin config (global + project) |
| `DEVRA_AUTHORIZE` | `"true"` or absent | Whether `--authorize` was passed |

### 6. Namespace Rules

- Only lowercase letters, digits, dots (`.`), hyphens (`-`)
- Cannot start or end with a dot
- Cannot be empty
- Built-in plugins use `devra`

## How Config Works

Devra uses a two-layer config system with deep merge:

1. **Global config:** `~/.devra/settings.json`
2. **Project config:** `<project>/.devra/settings.json` (walks up from CWD)

Config is nested by namespace and plugin name:

```json
{
  "mytools": {
    "redis": {
      "host": "localhost",
      "port": 6379
    }
  }
}
```

Project config **overrides** global config (deep merge). The merged result is passed to your plugin as a flat JSON string in `DEVRA_PLUGIN_CONFIG`.

When you `devra install` a plugin that has a `config` schema with defaults, Devra automatically writes those defaults to the global `settings.json`.

## Storage Layout

Installed plugins are stored at `~/.devra/plugins/<namespace>/<name>/`:

```
~/.devra/
├── settings.json                    # Global config
└── plugins/
    ├── mytools/
    │   ├── echo/
    │   │   ├── manifest.json
    │   │   └── run.sh
    │   └── redis/
    │       ├── manifest.json
    │       └── run.sh
    └── io.github.someuser/
        └── mysql/
            ├── manifest.json
            └── run.py
```

## Verification Checklist

Before delivering, verify:

- [ ] `manifest.json` exists with `name`, `version`, `namespace`, `capabilities`, `entry`
- [ ] Namespace contains only lowercase letters, digits, dots, hyphens (no leading/trailing dots)
- [ ] Entry file is executable (`chmod +x`)
- [ ] Running entry directly outputs valid JSON
- [ ] Success: `{"success": true, "data": {...}, "error": null}`
- [ ] Error: `{"success": false, "data": null, "error": {"code": "...", "message": "...", "authorization": null}}`
- [ ] Config read from `DEVRA_PLUGIN_CONFIG` env var (not hardcoded)
- [ ] Authorization checked via `DEVRA_AUTHORIZE` env var for sensitive operations
- [ ] `-b -` (stdin) supported for body/content parameters
- [ ] `-b @<file>` (file input) supported for body/content parameters
- [ ] Permission errors include structured `authorization` field with `suggested_actions`
- [ ] `devra install ./<dir>` succeeds
- [ ] `devra run <capability> args` works
- [ ] `devra run --authorize <capability> args` works (if plugin has auth)
- [ ] `devra uninstall <namespace>.<name>` removes it cleanly
