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
  `SOURCE_DATE_EPOCH`, fixed or stepping between runs, which `loft publish` reads as its publish
  time and a `loft yard` command as the time of what it records. The command event reads its hour
  from the system clock alone. A fixed or stepping run still waits in real time.
  `Clock::…().passing()` also sets `LOFT_CLOCK=passing`, under which a wait returns at once and
  moves the run's time on by its length, so a run that waits minutes ends in milliseconds. Each
  such run has a time of its own, so a test in which one run waits for another, or for the test,
  uses `software_plant::SharedTime` instead: a new directory, which `LOFT_CLOCK` then names, that
  holds one time for all its runs. That time stands still until the test moves it, and a run that
  waits tells the test so, with the lock it waits for. The test then neither sleeps nor guesses:
  it holds a lock, returns from `until_waits_for` once the run has come to it, changes what the
  case is about, lets the lock go and moves the time on with `advance` or `advance_to_next_end`.
  Move the time only once the run waits, as `until_waits` tells: a run that is about to wait
  counts its wait from the time it then reads, and a move just before that is lost on it. In a
  command-line test, `Yard::share_time` puts every later command on such a time. A scenario whose
  time neither passes nor is shared clears `LOFT_CLOCK`, and a `loft yard` command that reads the
  time or waits refuses any other value.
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
  under PKCE and rotates, refuses or lapses a refresh. It records every request. A test reaches
  it with `LOFT_REMOTE_ENDPOINT` and `LOFT_REMOTE_TOKEN`, which bypass the sign-in, or signs in
  to it as a person would; `tests/common/remote/signed_in.rs` and
  `tests/common/remote/connected.rs` hold the harness.
- **the web browser**: `software_plant::BrowserScenario` installs a program that a test names
  in `BROWSER`. Visiting, it requests the address it is given and follows each redirect, as a
  person who consents does; absent, it fails as a browser that cannot be opened. It records
  each address it was given.
- **the developer's toolchain**: `software_plant::ToolchainScenario` scripts the answer of each
  program the quality gate runs by the longest matching start of its arguments, records each
  call, and exits 2 on an unscripted one. The gate's tests run the unchanged gate in front of it.
- **rust-analyzer**: `AnalyzerScenario`, before the unused-exports check.
