# ACID GODSCAN 0.2.1

Compiler compatibility fixes for Rust 1.97 / Oxc 0.139:

- Use `ParserReturn::diagnostics` instead of removed `errors` field.
- Iterate mutable file slices with `files.iter_mut()` so the slice remains available for sorting.
