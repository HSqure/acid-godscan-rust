# Validation status

The source bundle has passed the checks available in the artifact environment:

- TOML and YAML parsing;
- repository/package invariant checks;
- crates.io package metadata and path-dependency version checks;
- `include_str!` path validation;
- Rust delimiter, string, raw-string and comment-balance checks across all source files;
- shell syntax validation for the smoke script;
- English/Chinese installation-command consistency;
- Agent Skill copy synchronization;
- JSONL terminal-event, cancellation-token and protocol-version invariants;
- removal of repository-level installer-script references.

A native `cargo check` was not executable in the artifact environment because the Rust toolchain was unavailable. The included GitHub Actions workflow runs the authoritative build, tests, formatting, Clippy and package dry-runs. On a local machine with Rust installed, run:

```bash
make check
make test
make lint
make package
./scripts/smoke.sh
```

Before publishing v0.2.2, also run the ordered registry checks in `docs/RELEASING.md`. Do not treat static validation as a replacement for the Rust compiler or Cargo's package verifier.
