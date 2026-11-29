#!/usr/bin/env bash
# Fails if floating-point types or literals appear in the deterministic core (AGENTS.md §4.1).
set -euo pipefail
cd "$(dirname "$0")/.."
if grep -rnE '\b(f32|f64)\b|[0-9]\.[0-9]+(f32|f64)?\b' --include='*.rs' crates/core/src \
   | grep -vE '^\S+:[0-9]+:\s*//' ; then
  echo "error: floating point found in crates/core (see AGENTS.md §4.1)" >&2
  exit 1
fi
echo "ok: no floating point in crates/core"
