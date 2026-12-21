# ACID GODSCAN — Rust 版

[![License: MITNC-1.0](https://img.shields.io/badge/License-MITNC--1.0-red.svg)](LICENSE)

[English](README.md) | **简体中文**

ACID GODSCAN 是一款面向 React、TypeScript、TypeScript JSX（TSX）、JavaScript 和 JavaScript XML（JSX）项目的纯 Rust 仓库诊断工具。

它将酸性霓虹风格的 Ratatui 终端用户界面（Terminal User Interface，TUI）与 Oxc（The JavaScript Oxidation Compiler）解析核心、Rayon 并行计算、Petgraph 依赖图分析、Git 热点分析、确定性的无头命令、JSON Lines（JSONL，逐行 JSON）事件流，以及内置的 Agent Skill 结合在一起。

## 安装

包仓库中的包名是 `acid-godscan`，安装后的命令名是 `godscan`。对应版本发布到包仓库后，才能使用仓库安装命令。安装流程统一交给包管理器维护；仓库不再提供 Shell 安装脚本，也不要求用户手工把二进制复制到 `/usr/local/bin`。

### Cargo（推荐）

基础要求：

- Rust 1.97.0 或更高版本
- Git

Cargo（Rust Package Manager，Rust 包管理器）会把命令安装到自己管理的二进制目录，通常为 `$HOME/.cargo/bin`：

```bash
cargo install acid-godscan
godscan --version
```

升级或强制重装：

```bash
cargo install acid-godscan --force
```

卸载：

```bash
cargo uninstall acid-godscan
```

### cargo-binstall（存在预编译包时）

若对应版本发布了与你的平台匹配的预编译产物，cargo-binstall 可以直接安装二进制，无需在本机编译整个项目：

```bash
cargo binstall acid-godscan
```

没有匹配产物时，使用 `cargo install acid-godscan`。

### Ubuntu / WSL 构建依赖

Cargo 从源码编译安装时，需要 Linux 原生链接工具链：

```bash
sudo apt update
sudo apt install -y build-essential lld pkg-config
```

安装前确认链接器可用：

```bash
type -a cc
cc --version
ld.lld --version
```

### 本地编译安装

通过本地包管理器cargo编译安装：

```bash
cargo install --path crates/godscan-cli --force
```

日常开发通常无需安装，可直接运行工作区中的包：

```bash
cargo run -p acid-godscan -- --help
cargo run -p acid-godscan -- tui --root . --src src
```


详见 [`docs/INSTALLATION.md`](docs/INSTALLATION.md)，其中包含 PATH、升级、卸载和发布渠道说明。

## 交互模型

终端架构参考 Claude Code 等 Agent 编程命令行工具公开呈现的交互范式：

- 界面立即出现，不等待完整扫描结束
- 长时间任务持续发送增量事件
- 后台任务与前台渲染解耦
- 扫描可以取消和重新执行
- 面向机器的命令不依赖终端画面
- Agent 无需解析 ANSI（American National Standards Institute，美国国家标准协会）转义序列

本项目是独立的 Rust 实现，不依赖 Claude Code 的内部代码或私有接口。

## 交互式 TUI

```bash
godscan tui \
  --root /mnt/e/workspace/story/visual-story-writing-remote \
  --src src
```

在仓库根目录直接运行 `godscan`，默认会为当前仓库打开 TUI。

### 快捷键

| 按键 | 功能 |
|---|---|
| `1`–`4` | 切换总览、文件、耦合、Agent 页面 |
| `j` / `k` | 向下 / 向上选择 |
| 方向键 | 移动选择 |
| `/` | 按路径或模块过滤 |
| `x` | 取消当前后台扫描 |
| `r` | 扫描结束或取消后重新扫描 |
| `q` | 取消任务并退出 |

TUI 启动后会立即渲染，同时在后台线程中使用 Oxc 分析源码，并消费增量扫描事件。

界面包含：

- 动态关键绩效指标（Key Performance Indicator，KPI）卡片
- 上帝组件风险条形图
- 文件体量衰减折线图
- 风险等级饼图
- 重构优先级表格
- 循环依赖视图
- 高扇入与高扇出文件视图
- Agent 命令参考页
- 扫描进度与缓存状态

## 无头模式与 Agent 接口

ACID GODSCAN 同时提供面向人类和 Agent 的两套使用表面。TUI 用于探索；`scan`、`query`、`explain`、`check`、`schema` 和 `agent` 用于自动化调用。

### 快速扫描摘要

```bash
godscan scan \
  --root . \
  --src src \
  --output summary
```

适合人类快速查看，也适合 Agent 获取项目概况。

### 保存完整 JSON 报告

```bash
godscan scan \
  --root . \
  --src src \
  --output json \
  --report .godscan/report.json
```

后续 `query` 和 `explain` 可以复用该报告，无需重新扫描整个仓库。

### 实时 JSONL 事件流

```bash
godscan scan \
  --root . \
  --src src \
  --output jsonl
```

事件流使用版本化协议，适合 Agent、编辑器插件或外部进程实时消费：

```json
{"event":"started","protocol_version":"2.0.0","tool_version":"0.2.2"}
{"event":"discovered","files":842}
{"event":"progress","phase":"parse","done":37,"total":842}
{"event":"file_analyzed","file":{"path":"src/App.tsx"},"provisional":true}
{"event":"completed","report":{"schema_version":"2.0.0"}}
```

扫描失败时也会输出确定性的终止事件：

```json
{
  "event": "failed",
  "code": "SCAN_FAILED",
  "message": "..."
}
```

这样 Agent 可以可靠判断任务已经结束，不需要根据标准错误输出猜测状态。

### 查询高风险候选文件

```bash
godscan query \
  --report .godscan/report.json \
  --min-risk high \
  --sort hotspot \
  --limit 10 \
  --output json
```

`query` 只返回有限数量的紧凑候选结果，适合控制 Agent 上下文长度。

### 解释单个文件

```bash
godscan explain \
  --report .godscan/report.json \
  src/modules/wiki/pages/WikiWorkspacePage.tsx \
  --output markdown
```

解释结果包括：

- 六维风险评分
- 上帝组件证据
- 最大函数与结构复杂度
- React Hooks 与副作用表面积
- 扇入、扇出与循环依赖
- 职责混合程度
- Git 变更热点
- 测试邻近性
- 推荐拆分边界
- 适合 Agent 执行重构的上下文信息

### CI 质量门禁

```bash
godscan check \
  --root . \
  --src src \
  --fail-on critical \
  --max-cycles 0
```

更完整的示例：

```bash
godscan check \
  --root . \
  --src src \
  --fail-on critical \
  --max-god-components 8 \
  --max-cycles 0 \
  --report .godscan/ci-report.json
```

### 输出数据模式

```bash
godscan schema report
godscan schema event
godscan schema query
godscan schema explain
godscan schema contract
```

JSON Schema（JSON 模式）可用于：

- Agent 工具调用校验
- 编辑器插件开发
- CI 报告验证
- 外部可视化工具接入
- 协议版本兼容检查

### 导出内置 Agent Skill

Claude Code：

```bash
godscan agent --export .claude/skills/godscan
```

Codex：

```bash
godscan agent --export .codex/skills/godscan
```

导出后的 Skill 会指导 Agent 优先使用：

1. `scan` 生成持久化报告
2. `query` 获取有限候选集
3. `explain` 获取单文件证据
4. 修改后重新扫描或执行 `check`

这样可以避免 Agent 直接读取超大的完整 JSON 报告，降低上下文浪费。

## 退出码

| 退出码 | 含义 |
|---:|---|
| `0` | 命令成功，质量门禁通过 |
| `2` | 命令行参数错误 |
| `3` | 扫描、报告读取或输入输出失败 |
| `4` | 质量门禁未通过 |
| `5` | `explain` 目标不存在，或路径匹配存在歧义 |

Agent 和 CI 应优先依据退出码及结构化输出判断结果。

## 诊断指标

风险评分由六个维度组成。

### 1. 体量 Size

- 代码行数（Lines of Code，LOC）
- 最大函数长度
- 函数数量
- 文件体积

### 2. 结构 Structure

- 认知复杂度代理值
- 分支数量
- JSX 最大嵌套深度
- Props 表面积
- 组件数量
- 超长函数

### 3. React 状态 React State

- Hooks 数量
- 状态 Hooks 数量
- 副作用 Hooks 数量
- 超长 `useEffect`
- 状态与副作用密度

### 4. 耦合 Coupling

- Fan-in（传入耦合）
- Fan-out（传出耦合）
- 跨模块导入比例
- PageRank 中心性
- 循环依赖
- 架构分层违规
- 不稳定度

不稳定度的基本形式为：

```text
I = Ce / (Ca + Ce)
```

其中：

- `Ca`：Afferent Coupling（传入耦合）
- `Ce`：Efferent Coupling（传出耦合）
- `I` 越接近 `1`，文件越依赖外部且越容易变化

### 5. 维护性 Maintenance

- Git 提交次数
- 代码增删量
- 作者数量
- 作者熵
- 文件共同变更关系
- TypeScript 抑制指令
- ESLint 抑制指令
- 解析错误

### 6. 职责 Responsibility

检测单文件是否同时承担多类职责，例如：

- 状态管理
- 副作用管理
- 网络请求
- 数据持久化
- 路由
- Canvas 绘制
- Worker 通信
- 文档对象模型（Document Object Model，DOM）操作
- 键盘事件
- 定时器

同时评估测试文件是否位于风险组件附近。

## 项目级诊断

除单文件评分外，报告还包括：

- 前十大文件 LOC 集中度
- 跨模块依赖边比例
- 强连通分量（Strongly Connected Components，SCC）
- 循环依赖数量
- 模块代码量分布
- 解析失败文件
- 缓存命中数
- 架构分层违规
- 高中心性文件
- Git 变更热点
- 文件共同变更网络

风险评分用于确定重构优先级，不能替代语义测试、运行时分析和领域审查。

## 配置

复制示例配置：

```bash
cp godscan.toml.example godscan.toml
```

架构规则是可选的。启用后，每个文件会分配给第一个匹配的规则；导入目标不在 `may_import` 范围内时，会被计为分层违规。

示意配置：

```toml
[[architecture.layers]]
name = "shared"
patterns = ["src/modules/shared/**"]
may_import = ["shared"]

[[architecture.layers]]
name = "feature"
patterns = ["src/features/**"]
may_import = ["feature", "shared"]

[[architecture.layers]]
name = "page"
patterns = ["src/**/pages/**"]
may_import = ["page", "feature", "shared"]
```

## 架构设计

```text
┌──────────────────────────────────────────────────────────┐
│ godscan-cli                                              │
│ Ratatui TUI │ scan/query/explain/check/schema/agent      │
└───────────────────────┬──────────────────────────────────┘
                        │ 版本化 ScanEvent / ScanReport
┌───────────────────────▼──────────────────────────────────┐
│ godscan-core                                             │
│ ignore 遍历 → 缓存 → Oxc 解析 → 路径解析 → Petgraph     │
│ → Git 共同变更 → 风险评分 → 报告                         │
└──────────────────────────────────────────────────────────┘
```

### 核心原则

- TUI 渲染与扫描核心解耦
- 前台采用单向事件流更新状态
- 扫描任务可以取消
- 文件级工作可并行执行
- Agent 接口有明确版本
- 标准输出用于机器数据
- 标准错误输出用于诊断信息
- 结果排序保持确定性
- 单个异常文件不应破坏完整报告协议

## Agent 友好性设计

公开的 Agent 接口与终端渲染完全分离。`scan`、`query`、`explain`、`check`、`schema` 和 `agent` 都无需抓取 TUI 画面。

推荐的 Agent 工作流：

```text
scan --report
      ↓
query --limit N
      ↓
explain <file>
      ↓
修改代码
      ↓
check 或重新 scan
```

这种分层接口具有以下优势：

- 避免把整个仓库报告放入上下文
- 输出结构稳定且可验证
- 支持并行 Agent 工作流
- 支持 CI 自动门禁
- 支持后续编辑器与 Model Context Protocol（MCP，模型上下文协议）适配

## 冒烟测试

```bash
./scripts/smoke.sh
```

测试夹具中的 `tsconfig.json` 会故意包含 JSON with Comments（JSONC，带注释 JSON）风格的尾逗号，用于验证 TypeScript 路径别名解析兼容性。

## 开发与质量检查

```bash
cargo fmt --all -- --check
cargo check --workspace --all-targets
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
```

构建发布版：

```bash
cargo build --release
```

## 相关文档

- `docs/INSTALLATION.md`：包管理器安装、升级、卸载与 PATH 排查
- `docs/RELEASING.md`：crates.io 发布顺序与发布前检查
- `docs/ARCHITECTURE.md`：架构与事件流设计
- `docs/AGENT_PROTOCOL.md`：Agent 协议、输出格式与退出码
- `docs/METRICS.md`：指标定义和评分逻辑
- `AGENT_SKILL.md`：Skill 使用说明
- `godscan.toml.example`：配置示例

## 许可证

本项目采用 [MITNC-1.0（MIT + NO CLAUDE）](LICENSE)。
