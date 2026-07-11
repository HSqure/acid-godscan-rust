# Releasing

ACID GODSCAN is a two-package Cargo workspace:

1. `godscan-core` — library package
2. `acid-godscan` — binary package that installs the `godscan` command

The binary package declares both a local `path` and a registry `version` for `godscan-core`. Cargo uses the path inside the workspace and the version when packaging for a registry.

## Registry name check

Before the first publication, confirm that the intended registry names are available and owned by the release account:

```bash
cargo search acid-godscan --limit 5
cargo search godscan-core --limit 5
```

## Preflight

```bash
cargo fmt --all -- --check
cargo check --workspace --all-targets
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo package -p godscan-core
cargo package -p acid-godscan --no-verify
```

Inspect packaged file lists before publishing:

```bash
cargo package -p godscan-core --list
cargo package -p acid-godscan --list
```

## Publish order

Publish the library first:

```bash
cargo publish -p godscan-core
```

After the registry index exposes that version, run a verified package build and publish the executable package:

```bash
cargo package -p acid-godscan
cargo publish -p acid-godscan
```

Published versions are immutable. Bump both workspace packages before publishing a replacement.

## Distribution policy

- `cargo install acid-godscan` is the baseline supported installation route.
- `cargo-binstall` is supported when release automation provides compatible prebuilt artifacts.
- Repository shell installers and manual system-directory copies are intentionally excluded.
- OS package-manager manifests may be added later, but documentation should only advertise channels that are actually published and maintained.
