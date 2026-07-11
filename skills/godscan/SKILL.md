---
name: godscan
version: 0.2.2
description: Analyze TypeScript/TSX repository structure, identify god components, dependency cycles, hotspots, and produce bounded refactor evidence.
allowed-tools: Bash(godscan:*)
---

# ACID GODSCAN Agent Skill

Use `godscan` when a task involves oversized React components, repository architecture, dependency cycles, coupling, refactor prioritization, or validating whether a split improved structure.

## Contract

- Treat `stdout` as the requested payload. Diagnostics use `stderr`.
- The executable must be installed out of band with a package manager. Do not run repository installer scripts, pipe remote scripts into a shell, use `sudo install`, or copy binaries manually.
- Before invoking the tool, verify `command -v godscan` and `godscan --version`. If it is absent, report `cargo install acid-godscan` as the recommended installation command; do not install it unless the user explicitly asks.
- Prefer saved reports. A scan is the expensive operation; `query` and `explain` are cheap deterministic reads.
- Never infer a file is safe from line count alone. Use `god_score`, score dimensions, cycle membership, fan-in/fan-out, responsibility count, effect surface, Git churn, and test proximity together.
- Do not paste the complete report into model context unless the user explicitly requests repository-wide analysis.

## Availability check

```bash
command -v godscan >/dev/null 2>&1 && godscan --version
```

The package name is `acid-godscan`; the executable is `godscan`. Running `godscan agent --export ...` only writes Skill files. It does not install or upgrade the executable.

## Standard workflow

```bash
mkdir -p .godscan
godscan scan \
  --root . \
  --src src \
  --output summary \
  --report .godscan/report.json
```

Retrieve a bounded refactor queue:

```bash
godscan query \
  --report .godscan/report.json \
  --min-risk high \
  --sort hotspot \
  --limit 10 \
  --output json
```

Explain one candidate before editing:

```bash
godscan explain \
  --report .godscan/report.json \
  src/path/Component.tsx \
  --output markdown
```

After refactoring, rescan and check the gate:

```bash
godscan check \
  --root . \
  --src src \
  --fail-on critical \
  --max-cycles 0 \
  --report .godscan/after.json
```

## Streaming mode

Use JSON Lines when a host needs progress or cancellation-aware orchestration:

```bash
godscan scan --root . --src src --output jsonl
```

Events are tagged by `event` and end with either `completed` or `failed`. Read the schema with:

```bash
godscan schema event
```

## Context budgeting

1. `--output summary`: orientation and user-facing status.
2. `query --limit 5..20 --output json`: ranking and planning.
3. `explain <path> --output json|markdown`: single-file implementation handoff.
4. Full report: offline analysis, dashboards, or cross-file tooling.

## Exit codes

- `0`: operation succeeded and quality gate passed.
- `2`: invalid command or argument, emitted by the CLI parser.
- `3`: scan or I/O failure.
- `4`: `check` quality gate failed.
- `5`: requested report entity was not found or the path was ambiguous.

## Guardrails

- Preserve runtime behavior; GODSCAN metrics are prioritization evidence, not proof of semantic equivalence.
- For high fan-in files, establish compatibility exports before moving APIs.
- For cycle members, move contracts downward before extracting broad modules.
- For side-effect-heavy files without nearby tests, add characterization tests first.
- Cite metric values from `query` or `explain` when recommending a split.
- Keep tool installation separate from repository modification. Never add generated binaries, Cargo installation directories, or global PATH changes to the analyzed project.
