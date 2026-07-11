# Agent Protocol

## Two surfaces

The human surface is visual and stateful: `godscan tui`.

The executable is installed separately through a package manager. Agent hosts should treat tool availability as a prerequisite and must not silently install, upgrade, copy or replace the binary.

The agent surface is deterministic and composable:

- `scan` creates evidence;
- `query` narrows evidence into compact projections;
- `explain` turns one record into a refactor handoff;
- `check` provides a quality gate;
- `schema` enables generated clients and validation;
- `agent` exports the bundled Skill.

## JSON Lines events

`godscan scan --output jsonl` emits tagged records:

```json
{"event":"started","protocol_version":"2.0.0","tool_version":"0.2.2","root":"...","source_dir":"..."}
{"event":"discovered","files":842}
{"event":"progress","phase":"parse","done":37,"total":842,"path":"src/a.tsx","cache_hit":false}
{"event":"warning","code":"FILE_ANALYSIS_FAILED","message":"...","path":"src/b.tsx"}
{"event":"completed","report":{"schema_version":"2.0.0"}}
```

Consumers must:

1. validate `protocol_version` from the first `started` record;
2. branch on `event`;
3. tolerate additional fields;
4. treat `completed` as authoritative;
5. record report `schema_version` before persisting;
6. surface warnings instead of silently dropping them.

## Context-efficient retrieval

Full reports may be large. Agent orchestration should save the report outside context and use compact query projections. A practical sequence is:

```text
summary → query(limit=10) → explain(single path) → edit → check
```

This also makes actions auditable: each recommendation can be traced to a bounded JSON response.

## Output stability

- field names are snake_case;
- risk values are SCREAMING_SNAKE_CASE;
- report schema major version changes only for breaking changes;
- paths use `/` separators;
- order is deterministic: score descending, then LOC/path tie-breaks;
- JSON output contains no ANSI escape codes.

## Compact query projection

`query` intentionally omits the complete per-file metric object. Each result contains the ranking fields, coupling surface, side-effect surface, test proximity and at most four reasons. Use `explain` when an Agent needs the full metric record for one file.

## Installation boundary

- Package name: `acid-godscan`.
- Executable name: `godscan`.
- Recommended installation: `cargo install acid-godscan`.
- `godscan agent --export <dir>` writes the bundled Skill contract only. It does not install or upgrade GODSCAN itself.
- Agent integrations should check `command -v godscan` and `godscan --version` before running a workflow.
- Missing tools should produce an actionable prerequisite message, not an automatic privileged or remote-script installation.
