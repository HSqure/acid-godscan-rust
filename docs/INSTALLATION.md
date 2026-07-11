# Installation

## Package and command names

- Registry package: `acid-godscan`
- Installed executable: `godscan`

Registry installation commands become available after the corresponding version is published. GODSCAN delegates installation, upgrades and removal to package managers. There is no repository-provided `install.sh`, no `curl | sh` path and no documented manual copy into system directories.

## Recommended: Cargo

```bash
cargo install acid-godscan
godscan --version
```

Cargo manages installed binaries under its installation root, normally `$HOME/.cargo/bin`. Ensure that directory is on `PATH`.

```bash
printf '%s\n' "$PATH" | tr ':' '\n' | grep -Fx "$HOME/.cargo/bin"
```

Upgrade or reinstall:

```bash
cargo install acid-godscan --force
```

Uninstall:

```bash
cargo uninstall acid-godscan
```

## Optional: cargo-binstall

When a matching prebuilt release artifact exists:

```bash
cargo binstall acid-godscan
```

If cargo-binstall cannot find a compatible artifact, use Cargo's source installation.

## Ubuntu and WSL prerequisites

A source installation needs a C linker frontend and LLVM's linker:

```bash
sudo apt update
sudo apt install -y build-essential lld pkg-config
```

Verify the environment:

```bash
type -a cc gcc ld.lld
cc --version
ld.lld --version
```

If Cargo reports `could not exec the linker cc`, inspect invalid PATH entries:

```bash
while IFS= read -r entry; do
  [[ -d "$entry" ]] || printf 'INVALID PATH ENTRY: %q\n' "$entry"
done < <(printf '%s' "$PATH" | tr ':' '\n')
```

PATH entries must be directories. Do not add paths ending in executable names such as `gh.exe`.

## Contributor workflows

Run without installing:

```bash
cargo run -p acid-godscan -- --help
cargo run -p acid-godscan -- tui --root . --src src
```

Install an unpublished checkout for local testing only:

```bash
cargo install --path crates/godscan-cli --force
```

When developing from a Windows-mounted path under WSL, redirect build artifacts to the Linux filesystem:

```bash
export CARGO_TARGET_DIR="$HOME/.cache/acid-godscan-target"
cargo build --release
```

This changes the build cache location only. It does not install the command.

## Agent hosts

Agent integrations should check availability without mutating the system:

```bash
command -v godscan >/dev/null 2>&1 && godscan --version
```

If unavailable, present `cargo install acid-godscan` as a prerequisite. Do not run privileged installation, remote shell scripts or manual binary copies unless the user explicitly requests that action.
