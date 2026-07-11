.PHONY: build release check test lint package
build:
	cargo build --workspace
release:
	cargo build --workspace --release
check:
	cargo fmt --all -- --check
	cargo check --workspace --all-targets
test:
	cargo test --workspace
lint:
	cargo clippy --workspace --all-targets -- -D warnings
package:
	cargo package -p godscan-core
	cargo package -p acid-godscan --no-verify
