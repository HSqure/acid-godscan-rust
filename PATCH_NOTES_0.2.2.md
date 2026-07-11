# ACID GODSCAN 0.2.2

## Distribution and installation

- Removes the repository-level `scripts/install.sh`.
- Makes Cargo the primary supported installation and lifecycle manager.
- Documents cargo-binstall as an optional prebuilt-binary route when matching release artifacts exist.
- Adds package-manager upgrade, uninstall, PATH and WSL linker guidance in English and Chinese.
- Adds crates.io packaging metadata and a registry version for the `godscan-core` path dependency.
- Adds package dry-run checks to CI and the Makefile.
- Adds `docs/INSTALLATION.md` and `docs/RELEASING.md`.

## Agent interface

- Renames the documented Agent Skill output flag from `--install` to `--export`.
- Retains `--install` as a hidden compatibility alias.
- Clarifies that Agent hosts must not silently install, replace or copy the GODSCAN executable.
- Adds package availability checks and package/command name distinctions to the bundled Skill.
