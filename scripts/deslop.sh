#!/bin/sh
# Holds the repository to deslop-please's architectural lints: no module cycle or tangle, no field
# leak, no shallow module, no wide directory and no long file. It reads a language only where the
# repository root holds that language's manifest: `Cargo.toml` for the Rust, and the root
# `jsconfig.json` and `pyproject.toml`, which exist for this alone, for the TypeScript, JavaScript
# and Python. A run sees one Rust configuration, so the Linux run reads every language, and a
# Windows and a macOS run read the Rust code their `cfg` compiles; deslop-please builds nothing, so
# one machine checks them all. Every run goes ahead, and the script fails at the end if any failed.
# A finding is fixed at its cause, never listed in an allow file.
#
# `scripts/deslop.sh install` installs the pinned version from crates.io. The pin is the line
# below and nowhere else: raise it in a change of its own that fixes whatever the new release
# reports.
set -eu
cd "$(dirname "$0")/.."
version=0.2.0
installed() {
  [ "$(deslop-please --version 2>/dev/null || true)" = "deslop-please $version" ]
}
if [ "${1:-}" = install ]; then
  installed || cargo install deslop-please --locked --version "$version"
  exit 0
fi
if ! installed; then
  echo "deslop.sh: needs deslop-please $version; run: scripts/deslop.sh install" >&2
  exit 1
fi
status=0
check() {
  echo "deslop-please $*" >&2
  deslop-please "$@" || status=1
}
check --target x86_64-unknown-linux-gnu
check --lang rust --target x86_64-pc-windows-msvc
check --lang rust --target aarch64-apple-darwin
exit "$status"
