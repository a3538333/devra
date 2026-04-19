---
name: devra-cli
description: Use Devra CLI to execute development operations with structured JSON output. Trigger this skill whenever you need to make HTTP requests, perform file operations, upload or download files, interact with APIs, check the dev environment, manage plugins, or perform any operation that the Devra CLI supports. Also use when the user mentions "devra", asks to install/remove Devra plugins, or wants structured output from dev operations.
---

# Devra CLI Skill

## Description
Execute development operations (HTTP requests, file operations, database queries) via the Devra CLI runtime. All output is structured JSON following the Execution Contract format.

## When to Use
- Making HTTP requests (GET, POST, PUT, DELETE, PATCH, HEAD, OPTIONS)
- File operations (read, write, list, search, etc.)
- Uploading files via multipart/form-data
- Downloading files from URLs
- Checking the dev environment status
- Listing available Devra plugins
- Managing plugins (install/uninstall)
- Working with namespaced plugins

## Namespace Resolution

Plugins are identified by `<namespace>.<capability>`. When there's no ambiguity, just use `<capability>`:

```bash
devra run http get https://example.com              # short form (built-in, namespace "devra")
devra run file read ./src/main.rs                    # short form
devra run devra.http get https://example.com         # explicit form
devra run mytools.redis get mykey                    # explicit form for third-party plugin
```

If multiple plugins provide the same capability, the short form fails with a list of matching plugins. Use the explicit `namespace.capability` form.

## Universal Flags

These flags go between `run` and the capability name:

| Flag | Description |
|------|-------------|
| `--backend <name>` | Force a specific backend (e.g. `curl`, `native`) |
| `--authorize` | Authorize the operation for this invocation (e.g. elevate read→write) |

```bash
devra run --backend curl http get https://example.com
devra run --authorize file write ./output.txt -b "content"
```

## Commands

### HTTP Requests

```
devra run http <method> <url> [options]
```

**Methods:** get, post, put, delete, patch, head, options

**Options:**
- `-H "Key: Value"` — Custom header (repeatable)
- `-b <body>` — Request body (string)
- `-b @<filepath>` — Request body from file
- `-b -` — Request body from stdin
- `-F "key=value"` — Form field (repeatable)
- `-F "key=@filepath"` — File upload field (repeatable)
- `-o <filepath>` — Save response body to file
- `--timeout <secs>` — Request timeout (default: 30)

### File Operations

```
devra run file <command> [args...]
```

**Commands:**

| Command | Permission | Description |
|---------|-----------|-------------|
| `read <path>` | read | Read file content |
| `write <path> -b <content>` | write | Create/overwrite file |
| `write <path> -b @<file>` | write | Write from file |
| `write <path> -b -` | write | Write from stdin |
| `append <path> -b <content>` | write | Append to file |
| `append <path> -b -` | write | Append from stdin |
| `list <path>` | read | List directory entries |
| `stat <path>` | read | File/directory metadata |
| `tree <path>` | read | Directory tree structure |
| `tree <path> --max-depth <n>` | read | Directory tree with depth limit |
| `mkdir <path>` | write | Create directory (recursive) |
| `rm <path>` | write | Delete file or directory |
| `mv <src> <dst>` | write | Move/rename |
| `cp <src> <dst>` | write | Copy file or directory |
| `grep <pattern> <path>` | read | Search file contents (regex) |
| `grep <pattern> <path> --max-depth <n>` | read | Search with depth limit |
| `glob <pattern> <path>` | read | Pattern match file paths |

**Permission model:**
- Two levels: `read` (read/list/stat/tree/grep/glob) and `write` (create/modify/delete/mkdir/mv/cp)
- Default: current working directory is read-only; other paths denied
- `deny_patterns` blocks sensitive files (default: `.env`, `*.key`, `*.pem`)
- Max file size: 10MB by default (configurable)

**Authorization:** Write operations require `--authorize` flag or config update. See Authorization section below.

### Diagnostics

```
devra doctor    # Show environment info
devra list      # List all plugins
```

### Plugin Management

```
devra install <path>                        # Install from local directory
devra install <name>                        # Install by name (looks in current dir)
devra uninstall <namespace>.<name>          # Remove by full identifier
devra uninstall <name>                      # Remove by name (if unambiguous)
```

## Authorization System

When an operation requires higher permission, Devra returns a `PERMISSION_DENIED` error with structured info:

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
  }
}
```

**How to resolve:**

1. **One-time:** Retry with `--authorize` flag
   ```bash
   devra run --authorize file write ./output.txt -b "content"
   ```

2. **Persistent:** Update `.devra/settings.json` or `~/.devra/settings.json`
   ```json
   {
     "devra": {
       "file": {
         "paths": [
           { "path": ".", "permission": "write" }
         ]
       }
     }
   }
   ```

## Stdin / Pipe Support

Use `-b -` to read body content from stdin. This works for both HTTP and File plugins:

```bash
# Shell pipe
echo "hello" | devra run --authorize file write ./out.txt -b -

# Devra chaining
devra run file read ./config.json | jq -r '.data.content' | devra run http post https://api.com -b -

# HTTP response → file
devra run http get https://api.com/data | jq -r '.data.body' | devra run --authorize file write ./response.txt -b -
```

## Plugin Configuration

**Global config:** `~/.devra/settings.json`
**Project config:** `<project>/.devra/settings.json` (walks up from CWD)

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
  },
  "mytools": {
    "redis": {
      "host": "localhost",
      "port": 6379
    }
  }
}
```

Project config overrides global config (deep merge). At runtime, config is passed to plugins via the `DEVRA_PLUGIN_CONFIG` environment variable.

## Output Format

All commands output JSON following the Execution Contract:

**Success:**
```json
{
  "success": true,
  "data": { ... },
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
    "code": "ERROR_CODE",
    "message": "Description",
    "authorization": null
  },
  "meta": {
    "provider": "http",
    "backend": "curl",
    "duration_ms": 100
  }
}
```

## Exit Codes
- 0: Success
- 1: Execution error (HTTP error, permission denied, etc.)
- 2: Invalid arguments

## Notes
- All output is valid JSON, parseable by AI agents
- `meta.backend` indicates which backend was used
- The `--backend` and `--authorize` flags go between `run` and the capability name
- Use `namespace.capability` form when multiple plugins provide the same capability
