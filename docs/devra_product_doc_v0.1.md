# Devra 产品设计文档 v0.1

## 一、产品定位

Devra 是一个面向 AI 与开发者的 **跨平台开发命令运行时（Dev Command Runtime）**，用于统一执行开发环境能力（http / db / file / redis 等），解决多平台环境不一致问题。

一句话定位：
> 让 AI 与开发者在任何机器上稳定执行开发操作。

---

## 二、核心价值

### 1. 解决的问题
- 不同操作系统工具不一致（curl / mysql / redis-cli）
- MCP / 工具生态混乱（依赖 node / python / 环境）
- AI 能调用但无法稳定执行

### 2. 核心能力
- 跨平台统一命令
- 无环境依赖执行能力
- 标准化输出（JSON）
- 插件扩展能力

---

## 三、系统架构

### 3.1 分层结构

AI / 用户
↓
Devra CLI
↓
Execution Contract（执行契约）
↓
Driver / Plugin（native / adapter）
↓
实际能力（http / db / file）

---

## 四、核心模块设计

### 4.1 CLI 核心命令

```bash
devra http get
devra db query
devra file read
devra plug run xxx
```

---

### 4.2 Capability Model（能力模型）

统一能力抽象：

- http(method, url, headers, body)
- db(query, params, profile)
- file(read/write/path)

---

### 4.3 Execution Contract（执行契约）

统一插件调用方式：

输入：
- argv
- stdin JSON
- env

输出：
```json
{
  "success": true,
  "data": {},
  "error": null,
  "meta": {}
}
```

---

### 4.4 插件系统

#### 插件类型
- Adapter Plugin（适配已有工具）
- Native Plugin（原生实现）

#### Plugin Manifest 示例

```json
{
  "name": "curl-adapter",
  "version": "0.1.0",
  "entry": "./run.sh",
  "capabilities": ["http"]
}
```

---

## 五、配置系统设计

### 5.1 三层模型

- 零配置（默认可运行）
- 命令生成配置（init / add）
- 手写配置（高级）

---

### 5.2 配置分层

优先级：
```
CLI > 项目配置 > 全局配置 > 默认配置
```

---

### 5.3 配置对象模型

- Profile（连接）
- Policy（权限）
- Preference（偏好）

---

## 六、安全模型（基础版）

- 文件访问白名单
- 环境变量隔离
- 插件执行隔离（后期增强）

---

## 七、产品路线图

### v0.1（当前）
- http / db 命令
- plugin run
- JSON输出

### v0.2
- 配置系统
- plugin manifest
- profile支持

### v0.3
- GUI（devra ui）
- 权限模型
- 插件生态

---

## 八、开源与商业策略

### 开源部分（永久）
- CLI 核心
- 插件系统
- 配置系统
- Execution Contract

### 商业化方向
- GUI Pro
- 团队协作
- 安全审计
- 云执行

---

## 九、关键设计原则

1. 不依赖系统环境
2. 不统一实现，只统一调用
3. 输出必须结构化
4. 配置必须低心智负担
5. 插件必须易接入

---

## 十、一句话总结

> Devra 是 AI 与开发者统一操作开发环境的执行层。
