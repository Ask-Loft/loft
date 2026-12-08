---
kind: added
---
The quality gate and CI fail on an unused dependency, and on an item an internal crate exports that no code uses.

`scripts/shear.sh` runs `cargo shear` at a pinned version. The Plant crate `plant-unused-exports`
reads rust-analyzer's indexes of the workspace for Linux, Windows and macOS and names each unused
export of `loft-common`, `loft-ports`, `yardlog`, `yardlog-store` and the Plant crates.
