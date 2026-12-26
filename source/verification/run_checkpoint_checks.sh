#!/usr/bin/env bash
set -uo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
OUT="${OUT_DIR:-$ROOT/verification/evidence}"
SUMMARY="$OUT/gate_summary.txt"
FAILED=0
BLOCKED=0

mkdir -p "$OUT" || exit 2
: > "$SUMMARY"
cd "$ROOT" || exit 2

# Bind evidence to a clean tracked revision; archives remain runnable but unbound.
REVISION="$(git rev-parse HEAD 2>/dev/null || echo UNKNOWN)"
TRACKED_STATE="$(git status --porcelain --untracked-files=no -- . ':(exclude)verification/evidence' 2>/dev/null || echo UNKNOWN)"
{
  printf 'revision=%s\n' "$REVISION"
  printf 'platform=%s\n' "$(uname -sm)"
  if [ "$REVISION" != UNKNOWN ] && [ -z "$TRACKED_STATE" ]; then
    echo "source_state=clean_tracked"
  else
    echo "source_state=unbound"
  fi
} > "$OUT/01_provenance.log" || exit 2

{
  for tool in python3 cargo rustc rustfmt cargo-clippy; do
    if command -v "$tool" >/dev/null 2>&1; then
      printf '%s: %s\n' "$tool" "$("$tool" --version 2>&1 | head -n 1)"
    else
      printf '%s: MISSING\n' "$tool"
    fi
  done
  printf 'crates_index_dns: '
  if python3 -c "import socket; socket.getaddrinfo('index.crates.io', 443)" >/dev/null 2>&1; then
    echo resolvable
  else
    echo unresolvable
  fi
} > "$OUT/00_toolchain.log" 2>&1

run_gate() {
  local label="$1"
  shift
  local tool="$1"
  if ! command -v "$tool" >/dev/null 2>&1; then
    rm -f "$OUT/$label.log"
    echo "$label NOT_EXECUTED missing-tool=$tool" >> "$SUMMARY"
    BLOCKED=$((BLOCKED + 1))
    return 0
  fi
  "$@" > "$OUT/$label.log" 2>&1
  local code=$?
  echo "$label exit=$code" >> "$SUMMARY"
  if [ "$code" -ne 0 ]; then
    FAILED=$((FAILED + 1))
  fi
  return 0
}

run_gate 10_contract_checker python3 verification/contract_checker.py

if [ ! -f Cargo.lock ]; then
  echo "20_lockfile NOT_EXECUTED missing-committed-lockfile" >> "$SUMMARY"
  BLOCKED=$((BLOCKED + 1))
fi
run_gate 21_fmt cargo fmt --all -- --check
run_gate 22_check cargo check --workspace --locked
run_gate 23_clippy cargo clippy --workspace --all-targets --locked -- -D warnings
run_gate 24_test cargo test --workspace --locked
run_gate 25_release_build cargo build --workspace --release --locked

echo "failed=$FAILED blocked=$BLOCKED" >> "$SUMMARY"
cat "$SUMMARY"
if [ "$FAILED" -ne 0 ] || [ "$BLOCKED" -ne 0 ]; then
  exit 1
fi
exit 0
