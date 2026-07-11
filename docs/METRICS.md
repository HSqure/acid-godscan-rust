# Metrics and interpretation

## File graph

- **fan_in / afferent coupling**: number of internal files importing the file. High values imply blast radius.
- **fan_out / efferent coupling**: number of internal files imported by the file. High values indicate orchestration breadth.
- **instability**: `fan_out / (fan_in + fan_out)`. Values near 1 are dependency-heavy leaves; values near 0 are depended-upon hubs.
- **PageRank**: recursive dependency centrality.
- **cycle_size**: strongly connected component size. Nonzero values indicate a dependency cycle.
- **cross_module_imports**: internal edges crossing the inferred module boundary.

## React and side effects

Hooks are recognized from call expressions. Responsibility classes cover state, effects, network, storage, routing, canvas, workers, DOM, keyboard and timers. `effect_surface` sums externally observable side-effect signals.

## Change risk

One Git log pass collects commit count, added/deleted churn, unique authors, authorship entropy and co-change peers. Commits touching more than `max_cochange_commit_files` are excluded from co-change because formatting/vendor commits create misleading complete graphs.

## Score caution

The weighting emphasizes size and structure while preserving coupling, maintenance and responsibility signals. Scores are relative diagnostics with explicit thresholds:

- `CRITICAL`: 80–100
- `HIGH`: 65–79.9
- `ELEVATED`: 45–64.9
- `LOW`: below 45

A low score does not prove code quality. A critical score means the file deserves deliberate investigation, not automatic deletion or blind splitting.
