#!/bin/sh
# audit-osi walkthrough: audit a clean Apache Ossie model, then three
# models with one planted defect each, and check every exit code.
# Reads checked-in fixtures only and writes nothing.
set -eu

REPO_ROOT="$(CDPATH='' cd -- "$(dirname -- "$0")/.." && pwd)"
FIXTURES="crates/perishables-semantic/tests/fixtures"

resolve_bin() {
  if [ -n "${PERISHABLES_BIN:-}" ] && [ -f "${PERISHABLES_BIN}" ]; then
    printf '%s\n' "${PERISHABLES_BIN}"
    return 0
  fi
  for candidate in \
    "${CARGO_TARGET_DIR:-${REPO_ROOT}/target}/debug/perishables" \
    "${CARGO_TARGET_DIR:-${REPO_ROOT}/target}/debug/perishables.exe" \
    "${CARGO_TARGET_DIR:-${REPO_ROOT}/target}/release/perishables" \
    "${CARGO_TARGET_DIR:-${REPO_ROOT}/target}/release/perishables.exe"
  do
    if [ -f "${candidate}" ]; then
      printf '%s\n' "${candidate}"
      return 0
    fi
  done
  if command -v perishables >/dev/null 2>&1; then
    command -v perishables
    return 0
  fi
  printf 'osi_audit_walkthrough.sh: perishables binary not found; build with cargo build -p perishables\n' >&2
  exit 2
}

BIN="$(resolve_bin)"
cd "${REPO_ROOT}"

# run EXPECTED_EXIT ARGS...: print the command, run it, print and
# check its exit code.
run() {
  expected="$1"
  shift
  printf '$ perishables %s\n' "$*"
  rc=0
  "${BIN}" "$@" || rc=$?
  printf 'exit %s\n\n' "${rc}"
  if [ "${rc}" -ne "${expected}" ]; then
    printf 'expected exit code %s, got %s\n' "${expected}" "${rc}" >&2
    exit 1
  fi
}

run 0 audit-osi "${FIXTURES}/osi-clean.yaml"
run 1 audit-osi "${FIXTURES}/osi-dangling-relationship.yaml"
run 1 audit-osi "${FIXTURES}/osi-namespace-collision.yaml"
run 1 audit-osi "${FIXTURES}/osi-dangling-key.yaml" --format json
