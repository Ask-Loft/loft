# The simulators of the Software Plant

[Software Plant](../../AGENTS.md#software-plant) states the rules every simulator follows. This
page lists each simulator, what a test scripts with it and where its harness lies.

- **git**: `software_plant::GitScenario` scripts a repository: its prefix, its branch or a
  detached HEAD, its porcelain status, its local configuration (a `config` call sets it for the
  calls after it), a merge or rebase stopped on a conflict with the commit it merges or replays,
  the lock each revision holds and the unmerged index entries, and the version each launcher
  command prints when git runs it through the shell. It also scripts the failures Loft
  anticipates: outside a repository, and a scripted git error. `install` writes the scenario into
  the scratch directory, and `Installed::apply` gives a `Command` a search path whose only `git`
  is the simulator. Any call the simulator does not answer exits 2 naming the call, so Loft
  cannot come to depend on git behavior nobody modeled.
- **the clock**: the clock port tells the time and waits. `software_plant::Clock` sets
  `SOURCE_DATE_EPOCH`, which `loft publish` reads as its publish time and the command event as
  its hour, fixed or stepping between runs. `Clock::…().passing()` also sets `LOFT_CLOCK=passing`,
  under which a wait returns at once and moves the run's time on by its length, so a run that
  waits minutes ends in milliseconds; every other scenario clears it.
- **the telemetry collector**: `software_plant::Collector` serves the collector's wire contract
  on a loopback port (accepting, failing with a status, silent, or a refused port) and records
  the requests and the events it accepted. A busy machine can hold a run past the network client's
  time limit, and `loft` then drops its event, so a test that expects one runs `loft` through
  `sent_by` or `until_received` of `tests/common/telemetry.rs`, which make such a run again. A run
  made again finds what the dropped one kept, so a test of a first run, or of what one run leaves
  for the next, makes each in a scratch directory of its own, as `first_check` there does.
- **GitHub's releases**: `software_plant::ReleaseFeed` answers the latest-release request on a
  loopback port with a release, a draft, a prerelease, an error, a rate limit or silence, and
  counts the requests.
- **the remote**: `software_plant::remote::Remote` serves a connected document's wire contract
  on a loopback port from a `RemoteScenario`: the states and drafts it holds, how it answers a
  create, an import or a publish, its problem documents and `Retry-After`, and silence or a
  refused port. The same server is the authorization server: its metadata, registration, an
  authorization endpoint that consents or refuses, and a token endpoint that exchanges a code
  under PKCE and rotates, refuses or lapses a refresh. A scenario can put a Yard Server simulator
  behind a companion resource (`Companion::before_yard_server`), under the access tokens issued for
  that resource; `Remote::records` gives what it holds. It records every request. A test reaches
  it with `LOFT_REMOTE_ENDPOINT` and `LOFT_REMOTE_TOKEN`, which bypass the sign-in, or signs in
  to it as a person would; `tests/common/remote/signed_in.rs` and
  `tests/common/remote/connected.rs` hold the harness.
- **the web browser**: `software_plant::BrowserScenario` installs a program that a test names
  in `BROWSER`. Visiting, it requests the address it is given and follows each redirect, as a
  person who consents does; absent, it fails as a browser that cannot be opened. It records
  each address it was given.
- **Yard Server**: `software_plant::YardServer` takes batches of versions at
  `POST <address>/batches` on a loopback port under one bearer token and answers each version
  with its outcome (`yardlog-answer/1`); it can also fail, ask to come back later, refuse or put
  off the versions a test names, let no batch through that holds a version a test names, answer as
  a proxy would, limit a body's size, stay silent, refuse the connection or hang up, and it records
  every request and record. A test turns connected mode on with `LOFT_YARD_SERVER_ENDPOINT` and
  `LOFT_YARD_SERVER_TOKEN`, or as a person does: with a kept sign-in to a remote simulator that has
  a Yard Server behind its companion resource, and `loft.yardServer` in the test's git scenario.
  `tests/yard/connected/` holds the harness, that of the sign-in in `sign_in/`, the scenarios a
  real server cannot be scripted with and the contract suite, whose real half runs on demand
  against `LOFT_YARD_SERVER_CONTRACT_ADDRESS` and `LOFT_YARD_SERVER_CONTRACT_TOKEN`.
- **the developer's toolchain**: `software_plant::ToolchainScenario` scripts the answer of each
  program the quality gate runs by the longest matching start of its arguments, records each
  call, and exits 2 on an unscripted one. The gate's tests run the unchanged gate in front of it.
- **rust-analyzer**: `AnalyzerScenario`, before the unused-exports check.
