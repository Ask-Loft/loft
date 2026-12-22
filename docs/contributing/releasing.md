# Releasing

How a release of Loft is cut, from this repository, by the maintainer. The rules every change
follows are in [`AGENTS.md`](../../AGENTS.md); this file holds only what a release adds.

A release happens only with the maintainer's approval, and in this order:

0. Run `.github/workflows/build.yml` on `develop` ("Run workflow" on its page, or
   `gh workflow run build.yml --ref develop`) and wait for every platform to build. Ordinary CI
   builds only the host platform, so a change that breaks a cross-build, such as a dependency
   with C code, shows here first.
1. On a branch from `develop`, set the new version in every crate's `Cargo.toml`, in the workspace
   dependencies, in every plugin manifest under `plugins/` and in `PLUGIN_VERSION` of the Claude Code plugin's
   `hooks/adapter/index.tsx`. Where the major version changes, also set the one the `loft-spec`
   skill expects, under "Check availability" in `crates/loft-cli/skill/loft-spec/SKILL.md`, and run
   `scripts/package-skill.sh`, which carries it into all four plugins. `tests/project/plugins/mod.rs`
   fails until they all agree. Then run `scripts/changelog.sh X.Y.Z`, which writes the version's
   dated entry in `CHANGELOG.md` from the change files under `changes/`, above the entries of that
   version's prereleases, which stay as they are, and removes the files. Read the entry it wrote
   before you commit it. Merge the branch
   into `develop`, then `develop` into `main`.
2. On `main`, run `loft publish` over the committed `spec/`, commit `spec/labels.yaml` and
   `loft.lock.json` together as the publish commit, and check that `loft verify` passes. A second
   `loft publish` with nothing changed writes nothing; CI checks both on `main` only, since
   `develop` carries unpublished candidates. Push `main`.
3. On `main`, run `scripts/release-check.sh vX.Y.Z`; it checks `HEAD` while the tag does not
   exist, and refuses it while `changes/` still holds a change file. Then tag `vX.Y.Z` on `main`
   and push the tag.
4. The tag starts `.github/workflows/release.yml`. It runs the release check and the gate, builds
   `loft` for each supported platform through `build.yml`, packs the npm packages into tarballs,
   runs `loft` through the launcher from them (`scripts/npm-smoke.sh`) and checks them with a dry
   run, and packs each binary with `LICENSE` and `NOTICE` into an archive
   (`scripts/release-archives.sh`), then waits for the maintainer to approve: on the run's page,
   "Review deployments", tick `release`, "Approve and deploy". Once approved, the publish job stops
   unless the archives have the SHA-256 they were packed with, and runs the tarballs it downloaded
   once more, `scripts/publish-crates.sh` publishes the crates to crates.io in dependency order,
   without building them again (the check job's dry run built each from its package on the same
   commit), `scripts/publish-npm.sh` publishes the platform packages and then `@ask-loft/loft`, and
   the tag gets a GitHub release with the binaries, whose notes are the version's changelog entry.
   Both registries trust the workflow through Trusted Publishing; no registry token is stored
   anywhere.
5. Merge `main` back into `develop`, so the allocated labels and the release reach it.

When `develop` holds work that is not ready to go out, a release is cut from `main` instead:
branch from `main`, run step 0 on that branch (`gh workflow run build.yml --ref <branch>`), make
the version change of step 1 on it and merge it into `main` alone, then go on from step 2. Step 5
brings the release into `develop` and removes there the change files the release gathered; those
of the work that was not ready stay under `changes/` for the next release.

If a step of the publish job fails, fix its cause and choose "Re-run failed jobs" on the run.
Each step skips what its registry or GitHub already holds, so the run publishes only the rest.

`software-plant` is never published (`publish = false`). CI on `main` runs
`cargo publish --workspace --dry-run`, so a crate that would not package fails before a release.

## Prerelease from `develop`

A prerelease, `vX.Y.Z-alpha.N`, `-beta.N` or `-rc.N`, lets people try what `develop` holds before
the release `X.Y.Z`. It too happens only with the maintainer's approval:

1. Run step 0 on `develop`.
2. On a branch from `develop`, set the version `X.Y.Z-alpha.N` everywhere step 1 sets one, and
   add by hand a dated entry `## X.Y.Z-alpha.N (YYYY-MM-DD)` above the newest entry in
   `CHANGELOG.md`: one short paragraph that says how to install it and what it lets people try.
   The change files stay under `changes/` for the release. Merge it into `develop` and push
   `develop`.
3. On `develop`, run `scripts/release-check.sh vX.Y.Z-alpha.N`, then tag `vX.Y.Z-alpha.N` there
   and push the tag. There is no `loft publish`: `develop`'s specification is published by the
   release that follows, so the workflow skips `loft verify`.
4. Approve the run as in step 4. npm publishes the packages under the dist-tag `alpha` (`beta`,
   `rc`), so `npm install @ask-loft/loft@alpha` installs it and `latest` stays the last release;
   the GitHub release is marked a prerelease; crates.io serves it only to those who name it.

## A minor line beside `develop`

When the next minor version, `X.Y`, needs to be tried for longer while `develop` goes on
releasing the version before it, it lives on its own line, the branch `develop-X.Y`, cut from
`develop` (git refuses `develop/X.Y` beside `develop`). Feature branches for `X.Y` are cut from
the line and merge into it.

- After each release or prerelease of `develop`, merge `develop` into the line, so the line holds
  everything `develop` has released. A command's schema that `develop` moved to a new version
  meanwhile and the line changed too takes the next version on the line, since `develop`'s is
  released first.
- The line's change files lie under `changes/` as `develop`'s do. A merge carries them as
  files in either direction, and a release gathers only the files its branch holds, so a release
  of `develop` merged into the line removes only its own.
- A prerelease of the line follows the steps of a prerelease from `develop` on the line instead:
  step 0 on the line (`gh workflow run build.yml --ref develop-X.Y`), the version
  `X.Y.0-alpha.N` set and its dated entry added above the newest entry in `CHANGELOG.md`, then
  `scripts/release-check.sh vX.Y.0-alpha.N` and the tag on the line. The release check accepts a
  prerelease on the line of its own major and minor numbers, and npm publishes it under the
  dist-tag `next`, so `npm install @ask-loft/loft@next` installs it while `alpha`, `beta` and
  `rc` stay with `develop`'s prereleases.
- Once `X.Y` is ready, and `develop`'s last release before it is out, merge the line into
  `develop` and delete the line; `X.Y.0` is then released from `develop` and `main` as any
  release is.

## Release setup

Set up once, and kept as it is:

- The GitHub environment `release` requires the maintainer's approval, and only tags matching
  `v*` may deploy to it.
- On crates.io, each published crate names the trusted publisher `Ask-Loft/loft`, workflow
  `release.yml`, environment `release`.
- On npmjs.com, each of `@ask-loft/loft` and its platform packages names the same trusted
  publisher, with "Allow npm publish" ticked and "Allow npm dist-tag" left off.

A registry names a trusted publisher only for a package that already exists, and npm requires
2FA for a publish with a token. So a new crate or npm package, such as one for a new platform, is
published by hand the first time, from what the release run built:

- A crate: `cargo publish -p <crate>` from a checkout of the tag, logged in with `cargo login`.
- An npm package: `gh run download <run> -n release`, then
  `scripts/publish-npm.sh release/npm` logged in with `npm login`; npm asks for 2FA for each
  package it publishes and skips those it holds.

Then register its trusted publisher as above, and choose "Re-run failed jobs" on the run, which
completes the release.
