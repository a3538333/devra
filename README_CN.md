# Devra

**面向 AI 的开发命令运行时**

[![License: AGPL-3.0](https://img.shields.io/badge/License-AGPL%20v3-blue.svg)](LICENSE)

[English](README.md)

---

## Devra 是什么？

Devra 是一个跨平台的开发命令运行时，为开发操作提供**统一、结构化的执行能力**。它不是工具集合，而是 AI 代理（和开发者）与开发环境之间的**协议层**。

```
AI 代理 / 开发者
       ↓
   Devra CLI
       ↓
 Execution Contract（JSON）
       ↓
 插件（适配器 / 原生实现）
       ↓
 实际能力（curl / reqwest / mysql...）
```

## 为什么需要 Devra？

### 痛点

如今的 AI 代理已经能调用工具了——但工具本身才是瓶颈：

**环境脆弱。** AI 生成的 `curl` 命令在 Linux 上能跑，在 macOS 上因为参数不同而失败，在 Windows 上可能根本不存在。`mysql`、`redis-cli` 等所有 CLI 工具都是同样的困境。

**输出不结构化。** AI 执行命令后拿到的是一坨文本——格式不同、错误信息不同、退出码不同。解析这些输出既脆弱又容易出错。

**没有统一接口。** 每个工具都说自己的语言：参数风格不同、认证方式不同、输出格式不同。AI 没有一个统一的、一致的方式来操作开发环境。

**依赖混乱。** MCP 工具需要 Node.js 或 Python 运行时，其他工具依赖特定版本。搭环境的时间比干活还长。

### 解决方案

Devra 是 AI 与开发环境之间的**协议层**：

```bash
# 一种命令格式覆盖所有操作
devra run http get https://api.com/data
devra run file read ./config.json
devra run file grep "TODO" ./src/

# 始终返回相同的 JSON 结构
{
  "success": true,
  "data": { ... },
  "error": null,
  "meta": { "provider": "http", "backend": "curl", "duration_ms": 150 }
}
```

## 设计原则

- **一切都是插件** — 即使内置能力（如 HTTP）也是插件形态
- **命名空间隔离** — 每个插件都有命名空间（如 `devra.http`），防止冲突
- **系统工具优先，内置兜底** — 有 curl 用 curl，没有就用 reqwest
- **输出始终结构化** — JSON Execution Contract，永远不是自由文本
- **无环境依赖** — 单一二进制，无运行时要求
- **低心智负担** — 简单、可预测的命令模式
- **双层配置** — 全局（`~/.devra/settings.json`）+ 项目级（`.devra/settings.json`）配置

## 架构

```
┌─────────────────────────────────────────────┐
│                  CLI (clap)                  │
│        devra run / install / doctor          │
├─────────────────────────────────────────────┤
│              插件运行时（Plugin Runtime）       │
│        ┌───────────┐ ┌────────────┐         │
│        │  发现     │ │  适配层    │         │
│        │  & 执行   │ │  (Adapter) │         │
│        └───────────┘ └────────────┘         │
├─────────────────────────────────────────────┤
│           插件接口（Plugin Trait）             │
├──────────┬──────────┬───────────────────────┤
│  内置    │  外部    │      适配器            │
│  插件    │  插件    │   （系统工具）          │
│  (http)  │ (任意)   │   curl → http         │
│          │          │   mysql → db           │
└──────────┴──────────┴───────────────────────┘
       ↕                ↕
 ~/.devra/plugins/   插件市场
                    （类似 Docker Hub）
```

## 安装

### 从源码构建

```bash
git clone https://github.com/your-org/devra.git
cd devra/devra-cli
cargo build --release

# 二进制文件在 target/release/devra
cp target/release/devra /usr/local/bin/
```

### 验证安装

```bash
devra --version
devra doctor
```

## 快速开始

```bash
# GET 请求
devra run http get https://httpbin.org/get

# POST JSON 数据
devra run http post https://httpbin.org/post \
  -b '{"message": "hello"}' \
  -H "Content-Type: application/json"

# 上传文件
devra run http post https://httpbin.org/post -F "file=@photo.png"

# 下载响应到文件
devra run http get https://example.com -o output.html

# 检查环境
devra doctor

# 查看已安装的插件
devra list
```

## Execution Contract（执行契约）

每条 Devra 命令都输出相同的结构化 JSON 格式：

**成功：**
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

**错误：**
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

**权限错误（需要授权）：**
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

**退出码：** `0` = 成功, `1` = 执行错误, `2` = 参数错误

## 官方插件

### HTTP 插件

完整 REST 支持，双后端（curl 适配器 + reqwest 原生实现）。

```bash
devra run http <方法> <URL> [选项]
```

**方法：** `get`, `post`, `put`, `delete`, `patch`, `head`, `options`

| 选项 | 说明 | 示例 |
|------|------|------|
| `-H "Key: Value"` | 自定义请求头（可重复） | `-H "Authorization: Bearer token"` |
| `-b <body>` | 请求体 | `-b '{"key":"val"}'` |
| `-b @<file>` | 从文件读取请求体 | `-b @payload.json` |
| `-F "key=value"` | 表单字段（可重复） | `-F "name=test"` |
| `-F "key=@file"` | 文件上传（可重复） | `-F "file=@doc.pdf"` |
| `-o <file>` | 保存响应到文件 | `-o output.html` |
| `--timeout <秒>` | 请求超时（默认 30） | `--timeout 10` |

**后端选择**（放在 capability 前面）：

```bash
devra run http get <url>                          # 自动（有 curl 用 curl，没有用 native）
devra run --backend curl http get <url>           # 强制使用 curl
devra run --backend native http get <url>         # 强制使用 reqwest 内置实现
```

**示例：**

```bash
# 带认证的 API 调用
devra run http get https://api.github.com/user \
  -H "Authorization: Bearer ghp_xxx"

# 提交表单数据
devra run http post https://api.com/submit \
  -F "title=Hello" -F "content=World"

# 从文件发送 JSON
devra run http put https://api.com/resource/1 \
  -b @update.json \
  -H "Content-Type: application/json"

# 下载大文件并设置超时
devra run http get https://example.com/large.zip \
  -o /tmp/large.zip --timeout 120
```

### File 插件

本地文件系统访问，支持权限控制和 AI 授权流程。

```bash
devra run file <命令> [参数...]
```

**命令列表：**

| 命令 | 权限 | 说明 |
|------|------|------|
| `read <path>` | read | 读取文件内容 |
| `write <path> -b <content>` | write | 创建/覆盖文件 |
| `write <path> -b @<file>` | write | 从文件写入 |
| `append <path> -b <content>` | write | 追加到文件 |
| `list <path>` | read | 列出目录内容 |
| `stat <path>` | read | 文件/目录元信息 |
| `tree <path>` | read | 目录树结构 |
| `mkdir <path>` | write | 创建目录（递归） |
| `rm <path>` | write | 删除文件或目录 |
| `mv <src> <dst>` | write | 移动/重命名 |
| `cp <src> <dst>` | write | 复制文件或目录 |
| `grep <pattern> <path>` | read | 搜索文件内容 |
| `glob <pattern> <path>` | read | 模式匹配文件路径 |

**权限模型：**

- **两级权限**：`read`（read/list/stat/tree/grep/glob）和 `write`（create/modify/delete/mkdir/mv/cp）
- **默认策略**：当前工作目录只读；其他路径禁止访问
- **`deny_patterns`**：阻止访问敏感文件（默认：`.env`、`*.key`、`*.pem`）

**授权流程（面向 AI）：**

当操作需要更高权限时，错误响应中包含结构化的 `authorization` 信息：

```bash
# 无权限 — 返回 PERMISSION_DENIED 及授权信息
devra run file write ./output.txt -b "content"

# 单次授权（仅本次调用提升 read→write）
devra run --authorize file write ./output.txt -b "content"
```

这是一个**通用机制** — 任何插件（内置或外部）都可以使用。`--authorize` 是标准 CLI 选项，不是插件特定的。

**配置示例：**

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

**示例：**

```bash
# 读取文件
devra run file read src/main.rs

# 列出目录
devra run file list .

# 搜索代码
devra run file grep "fn main" src/

# 查找所有 Rust 文件
devra run file glob "**/*.rs" .

# 目录树
devra run file tree src/ --max-depth 2

# 授权写入
devra run --authorize file write ./output.txt -b "hello"
```

> **即将推出：** DB 插件、Redis 插件 — 见 [路线图](#路线图)

## 外部插件

Devra 支持**任何语言**编写的外部插件 — Bash、Python、Rust、Go，都可以。无需重新编译。

### 工作原理

外部插件就是一个包含 `manifest.json` 和可执行入口的目录：

```
my-plugin/
├── manifest.json   # 插件元数据
└── run.sh          # 入口（可执行文件）
```

**manifest.json：**
```json
{
  "name": "echo",
  "version": "0.1.0",
  "description": "一个简单的 echo 插件",
  "namespace": "mytools",
  "capabilities": ["echo"],
  "entry": "run.sh"
}
```

`namespace` 字段用于防止不同作者的插件命名冲突。内置插件使用 `devra` 作为命名空间。

**run.sh（或任何可执行文件）：**
```bash
#!/bin/bash
# 你的插件逻辑
# 从 Devra 接收参数，输出 Execution Contract JSON
# 配置通过 DEVRA_PLUGIN_CONFIG 环境变量获取（JSON 字符串）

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

就这样。Devra 运行你的可执行文件、传入参数、解析你的 JSON 输出。

### 命名空间解析

插件通过 `<namespace>.<capability>` 引用。没有歧义时，可以直接用 `<capability>`：

```bash
# 完整形式：namespace.capability
devra run mytools.echo hello

# 简写形式（没有其他插件提供 "echo" 能力时）
devra run echo hello

# 如果多个插件提供相同能力，Devra 会列出所有匹配项
```

### 安装与卸载

```bash
# 从本地路径安装
devra install /path/to/my-plugin

# 按名称安装（在当前目录查找 ./<name>/ 目录）
devra install my-plugin

# 按 namespace.name 卸载
devra uninstall mytools.echo

# 或按名称卸载（无歧义时）
devra uninstall echo
```

插件存储在 `~/.devra/plugins/<namespace>/<name>/`。

### 插件配置

插件可以在 manifest 中声明配置项。Devra 生成默认值并通过 `DEVRA_PLUGIN_CONFIG` 环境变量传递合并后的配置。

**带配置项的 manifest.json：**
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
      "description": "允许访问的目录列表"
    },
    "max_file_size_mb": {
      "type": "number",
      "default": 10,
      "description": "最大文件大小（MB）"
    }
  }
}
```

**配置层级**（项目级覆盖全局）：

- **全局：** `~/.devra/settings.json`
- **项目级：** `<项目目录>/.devra/settings.json`

**settings.json 结构：**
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

运行时，配置通过 `DEVRA_PLUGIN_CONFIG` 环境变量以 JSON 字符串传入：

```bash
# Devra 自动设置：
DEVRA_PLUGIN_CONFIG='{"allowed_dirs":["/home/user/projects","/tmp"],"max_file_size_mb":50}'
```

### 外部插件规则

1. **必须有 `manifest.json`**，包含 `name`、`version`、`capabilities`、`entry` 和 `namespace`
2. **命名空间** 只能包含小写字母、数字、点和连字符（如 `io.github.user`）
3. **入口文件必须可执行**（`chmod +x run.sh`）
4. **输出必须是合法 JSON**，遵循 Execution Contract 格式
5. **成功响应：** `{"success": true, "data": {...}, "error": null}`
6. **错误响应：** `{"success": false, "data": null, "error": {"code": "...", "message": "..."}}`
7. **参数** 通过命令行参数传递给入口可执行文件
8. **配置** 通过 `DEVRA_PLUGIN_CONFIG` 环境变量以 JSON 字符串传入
9. **授权状态** 通过 `DEVRA_AUTHORIZE` 环境变量传入（使用 `--authorize` 时值为 `"true"`）
10. **插件存储位置** `~/.devra/plugins/<namespace>/<name>/`

## 插件开发

Devra 是插件优先的。任何人都可以构建插件来扩展 Devra 的能力。

### 插件架构

每个插件实现 `Plugin` trait：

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

如果你的插件包装系统工具，还需实现 `Adapter` trait：

```rust
pub trait Adapter: Send + Sync {
    fn command_name(&self) -> &str;
    fn detect(&self) -> bool;            // 检测系统工具是否存在
    fn build_command(&self, args: &[String]) -> Command;
}
```

### 两种后端策略

| 策略 | 适用场景 | 工作方式 |
|------|---------|---------|
| **适配器（Adapter）** | 系统已有对应工具（curl、mysql） | 检测 → 构造命令 → 执行 → 解析输出 → Execution Contract |
| **原生（Native）** | 无系统工具可用，或需要纯 Rust 实现 | 直接用 Rust 库实现（reqwest、sqlx 等） |

**推荐做法：** 两种都实现 — 适配器为主，原生兜底。这就是"系统优先，内置兜底"模式。

### 快速示例

详细的插件开发教程见 [docs/plugin-development.md](docs/plugin-development.md)。

AI 辅助插件开发的技能说明见 [skills/devra-plugin-development/](skills/devra-plugin-development/)。

## 路线图

| 版本 | 重点 |
|------|------|
| **v0.1** ✅ | CLI 核心 + HTTP 插件（curl 适配器 + reqwest 原生）+ 外部插件支持 + 命名空间隔离 + 双层配置 |
| **v0.2** ✅ | File 插件 + 授权体系 + 权限模型 |
| **v0.3** | DB 插件（mysql/psql 适配器） |
| **v0.4** | 插件市场（Registry API）— `devra install <name>` 从市场搜索安装 |
| **v0.5** | 插件发布 + 版本管理 |
| **v1.0** | MCP Server 支持 + GUI + 完整生态 |

## 参与贡献

欢迎贡献！无论是：

- 开发新插件
- 改进现有适配器
- 增加平台支持
- 编写文档

请阅读 [docs/plugin-development.md](docs/plugin-development.md) 开始。

## 许可证

## 许可证

采用 [GNU Affero General Public License v3.0](LICENSE) 许可。可免费使用和修改，但所有基于 Devra 的二次开发产物必须以相同协议开源。
