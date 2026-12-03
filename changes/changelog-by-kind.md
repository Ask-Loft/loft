---
kind: changed
---
The changelog groups each release's changes under Breaking, Security, Added, Changed and Fixed,
each opening with a one-sentence lead.

Each change is a file under `changes/` that `scripts/changelog.sh` gathers at a release, so
branches no longer edit `CHANGELOG.md`, and every earlier entry is rewritten in the same
shape.
