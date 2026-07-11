# Architecture

## Runtime model

The TUI follows a reducer-oriented event architecture:

1. `App::start_scan` launches one background scan thread.
2. `godscan-core` runs file analysis in a bounded Rayon pool.
3. workers emit immutable `ScanEvent` values through a thread-safe sink.
4. the TUI drains events, updates local state, and renders a frame.
5. terminal input produces UI actions and can trip a shared cancellation token; it never mutates parser state.

This keeps rendering responsive, makes scan progress observable from the first frame, and preserves the same core for headless use.

## Scan pipeline

```text
discover
  ignore::WalkBuilder + .gitignore
      ↓
parse/cache
  one Oxc allocator/parser per file, Rayon parallel map
      ↓
resolve
  relative imports, @/, ~/, src/, tsconfig paths
      ↓
graph
  Petgraph fan-in/fan-out, SCC cycles, PageRank
      ↓
git
  one git-log pass, churn/authors/co-change
      ↓
score
  normalized dimensions + evidence strings
      ↓
report
  schema_version 2.0.0
```

## Failure boundaries

- file read/parse failures become warning events and report notes;
- Rust panics during a file analysis are caught at the file task boundary in unwind builds;
- one failed file cannot discard successful metrics for the rest of the repository;
- CLI failures are sent to stderr; machine payload remains on stdout;
- TUI terminal setup/restoration is owned by `ratatui::run`.

## Cache

Cache entries contain pre-graph `FileMetrics`, keyed by tool version, normalized path, size and modification timestamp. Graph, Git and score fields are recomputed on each scan. This means dependency changes in other files cannot leave fan-in or cycles stale.

A future cache revision can switch to full BLAKE3 content keys when network or generated files routinely preserve timestamps.

## Extension points

- additional languages can implement the same `FileMetrics` producer;
- semantic TypeScript type analysis can be added as an optional second pass;
- watch mode can feed changed paths into the existing event surface;
- Model Context Protocol support can wrap `scan/query/explain/schema` without coupling to the TUI;
- scoring policies can move from constants to versioned profiles.
