#!/bin/sh
# Holds the workspace to the dependencies it uses: cargo-shear reports each dependency that a
# crate declares and no code of that crate names, and each workspace dependency no crate takes.
# It reads the sources and the manifests and builds nothing. A finding is fixed by removing the
# dependency, never by listing it as ignored.
#
# `scripts/shear.sh install` installs the pinned version from crates.io. The pin is the line below
# and nowhere else: raise it in a change of its own that fixes whatever the new release reports.
set -eu
cd "$(dirname "$0")/.."
version=1.14.1
installed() {
  [ "$(cargo shear --version 2>/dev/null || true)" = "Version: $version" ]
}
if [ "${1:-}" = install ]; then
  installed || cargo install cargo-shear --locked --version "$version"
  exit 0
fi
if ! installed; then
  echo "shear.sh: needs cargo-shear $version; run: scripts/shear.sh install" >&2
  exit 1
fi
echo "cargo shear --deny-warnings --locked" >&2
exec cargo shear --deny-warnings --locked
