#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

cargo run -p acid-godscan -- scan \
  --root examples/fixture \
  --src src \
  --no-git \
  --no-cache \
  --output summary \
  --report examples/fixture/godscan-report.json

cargo run -p acid-godscan -- query \
  --report examples/fixture/godscan-report.json \
  --limit 5 \
  --output json
