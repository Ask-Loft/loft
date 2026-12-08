---
kind: breaking
---
The libraries' modules are regrouped by layer, with no alias left at the old paths.

`loftspec` groups its modules under `base`, `model`, `inspect`, `change`, `compare` and
`interop`, and `yardlog` under `actor`, `record`, `write`, `session` and `stages`, where many of
its methods become functions. `loft-ports` and `yardlog-store` move a few items, among them
`yardlog-store`'s `lock` module, which is now `loft_ports::lock` and fails with `PortError`. The
names each crate's root gives are unchanged, and so is the command line.

Migration: change each import and call as `docs/migrating-to-3.0.md` lists them; for example,
`loftspec::document::Document` is `loftspec::model::document::Document`.
