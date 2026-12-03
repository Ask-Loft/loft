#!/bin/sh
# Holds the workspace to deslop-please's architectural lints: no module cycle or tangle, no field
# leak, no shallow module, no wide directory and no long file, in every language the repository
# holds. A run sees one Rust configuration, so the code behind `cfg(unix)`, `cfg(windows)` and
# `cfg(target_os = "macos")` is checked by one run per platform; deslop-please builds nothing, so
# one machine checks them all. A finding is fixed at its cause, never listed in an allow file.
#
# The version is pinned, as CI installs it, and raised in a change of its own that fixes whatever
# the new release reports: `cargo install deslop-please --locked --version 0.2.0`.
set -eu
cd "$(dirname "$0")/.."
version=0.2.0
found=$(deslop-please --version 2>/dev/null || echo "none")
if [ "$found" != "deslop-please $version" ]; then
  echo "deslop.sh: needs deslop-please $version, found $found;" \
    "run: cargo install deslop-please --locked --version $version" >&2
  exit 1
fi
for target in x86_64-unknown-linux-gnu x86_64-pc-windows-msvc aarch64-apple-darwin; do
  echo "deslop-please --target $target" >&2
  deslop-please --target "$target"
done
