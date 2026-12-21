# ACID GODSCAN — Rust Edition

[![License: MITNC-1.0](https://img.shields.io/badge/License-MITNC--1.0-red.svg)](LICENSE)

**English** | [简体中文](README.zh-CN.md)

A pure-Rust repository diagnostic tool for React, TypeScript, TSX, JavaScript and JSX projects. It combines an acid-neon Ratatui terminal UI with an Oxc parser core, Rayon parallelism, Petgraph dependency analysis, Git hotspot analysis, deterministic headless commands, JSON Lines event streaming and a bundled Agent Skill.

## Why this edition exists

The Python prototype delegated TypeScript parsing to a native Tree-sitter binding. A malformed or edge-case node traversal could terminate the entire process with `SIGSEGV`. This edition removes Python and the binding boundary. Parsing, traversal, graph analysis, scoring, caching, CLI and TUI are Rust.

## Installation

The registry package is named `acid-godscan`; the installed command is `godscan`. Registry commands apply after the corresponding version has been published. Installation is intentionally delegated to package managers. The repository does not ship a shell installer and does not ask users to copy binaries into `/usr/local/bin`.

### Cargo (recommended)

Prerequisites: Rust 1.97.0 or newer and Git. Cargo installs the binary into its managed binary directory, normally `$HOME/.cargo/bin`.

```bash
cargo install acid-godscan
godscan --version
```

Upgrade or reinstall:

```bash
cargo install acid-godscan --force
```

Uninstall:

```bash
cargo uninstall acid-godscan
```

### cargo-binstall (prebuilt binary, when available)

If the release publishes a matching prebuilt artifact, `cargo-binstall` can install it without compiling the project locally:

```bash
cargo binstall acid-godscan
```

If no compatible artifact is available, use `cargo install acid-godscan`.

### Build dependencies on Ubuntu / WSL

Source-based Cargo installation requires a native linker toolchain:

```bash
sudo apt update
sudo apt install -y build-essential lld pkg-config
```

Verify the linker before installation:

```bash
type -a cc
cc --version
ld.lld --version
```

### Contributor checkout

Repository-local installation is only for contributors testing an unpublished checkout:

```bash
cargo install --path crates/godscan-cli --force
```

For normal development, avoid installing altogether:

```bash
cargo run -p acid-godscan -- --help
cargo run -p acid-godscan -- tui --root . --src src
```

See [`docs/INSTALLATION.md`](docs/INSTALLATION.md) for package-manager behavior, PATH troubleshooting and release-channel policy.

## Interaction model

The terminal architecture follows the public interaction pattern popularized by agentic coding CLIs such as Claude Code: the visual interface appears immediately, long-running work emits incremental events, and machine-oriented commands remain independent from terminal rendering. This project is an original Rust implementation and does not depend on Claude Code internals.

## Interactive TUI

```bash
godscan tui \
  --root /mnt/e/workspace/story/visual-story-writing-remote \
  --src src
```

Running `godscan` without a subcommand opens the TUI for the current repository.

Keys:

- `1`–`4`: Overview, Files, Coupling, Agent
- `j` / `k` or arrow keys: selection
- `/`: path/module filter
- `x`: cancel the active background scan
- `r`: rescan after completion or cancellation
- `q`: cancel and quit

The UI starts immediately and consumes scan events while Oxc parses in a background thread. It contains animated KPI cards, a risk bar chart, source-size decay line chart, risk pie chart, priority table, cycle view and Agent command reference.

## Headless and Agent surfaces

```bash
# Compact human/agent orientation
godscan scan --root . --src src --output summary

# Durable full report
godscan scan --root . --src src \
  --output json \
  --report .godscan/report.json

# Live versioned event stream
godscan scan --root . --src src --output jsonl

# Bounded compact candidate retrieval
godscan query \
  --report .godscan/report.json \
  --min-risk high \
  --sort hotspot \
  --limit 10 \
  --output json

# One-file evidence and split guidance
godscan explain \
  --report .godscan/report.json \
  src/modules/wiki/pages/WikiWorkspacePage.tsx \
  --output markdown

# CI gate
godscan check --root . --src src \
  --fail-on critical \
  --max-cycles 0

# Schemas
godscan schema report
godscan schema event

# Export the bundled skill for Claude Code
godscan agent --export .claude/skills/godscan

# Or export the same skill contract for Codex
godscan agent --export .codex/skills/godscan
```

## Metrics

The score combines six dimensions:

1. **Size** — LOC, largest function, function count.
2. **Structure** — cognitive-complexity proxy, branches, JSX depth, prop surface, component count.
3. **React state** — hooks, state hooks, effects and large effects.
4. **Coupling** — fan-in, fan-out, cross-module imports, PageRank, cycles and configured layer violations.
5. **Maintenance** — Git commits, churn, authorship entropy, co-change degree, suppressions and parse errors.
6. **Responsibility** — state/effects/network/storage/routing/canvas/workers/DOM/keyboard/timers plus test proximity.

Project diagnostics include top-10 LOC concentration, cross-module edge ratio, strongly connected components, module LOC, parse-error files, cache hits and architecture violations.

The score is a prioritization model. It does not replace semantic tests or domain review.

## Configuration

Copy the example:

```bash
cp godscan.toml.example godscan.toml
```

Architecture rules are optional. When present, a file is assigned to the first matching rule. Imports outside `may_import` are counted as layer violations.

## Design

```text
┌───────────────────────────────────────────────────────┐
│ godscan-cli                                           │
│ Ratatui TUI │ scan/query/explain/check/schema/agent   │
└──────────────────────┬────────────────────────────────┘
                       │ versioned ScanEvent / ScanReport
┌──────────────────────▼────────────────────────────────┐
│ godscan-core                                          │
│ ignore walk → cache → Oxc parse → resolve → Petgraph  │
│ → Git co-change → score → report                      │
└───────────────────────────────────────────────────────┘
```

The public Agent surface is intentionally separate from ANSI (American National Standards Institute) terminal rendering. `scan`, `query`, `explain`, `check`, `schema`, and `agent` never require scraping the TUI; machine payloads are written to stdout and diagnostics to stderr.

## Smoke fixture

```bash
./scripts/smoke.sh
```

The fixture intentionally uses JSONC-style trailing commas in `tsconfig.json` so alias parsing is exercised.

## Development

```bash
cargo fmt --all -- --check
cargo check --workspace --all-targets
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
```

See `docs/INSTALLATION.md`, `docs/RELEASING.md`, `docs/ARCHITECTURE.md`, `docs/AGENT_PROTOCOL.md` and `docs/METRICS.md`.

## License

[MITNC-1.0 (MIT + NO CLAUDE)](LICENSE)
