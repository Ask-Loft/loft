# Publishing and merging

Use this workflow for starting and updating a branch, connecting a document to a Loft server,
linking it to another document's Interface with `loft interface`, `loft publish`, `loft pull`,
`loft verify`, merging `spec/` in git, and two publishes that meet. It owns a branch's base, the
publish branch, the lock, the document's remote, its copies of other documents' Interfaces and
the merge driver. The edit cycle belongs to `the-loop.md`; what an error means to
`lint-findings.md`. Never restate or override them here.

## Contents

- Start a branch and bring it up to date
- Connect to a Loft server
- Link to another document's Interface
- Publish
- Pull from the remote
- Verify in CI
- Merge with the merge driver
- Settle a conflict record
- Settle two publishes that meet

## Start a branch and bring it up to date

- Name the base of every branch explicitly, and start it from the integration branch, such as
  `develop`, where the project has one, else from the publish branch, or from the branch the
  user names.
- When the base moves on, rebase onto it or merge it in with the merge driver installed, below,
  and settle each conflict once.
- When a git step that discards work fails, such as a reset, a checkout over changes or a forced
  push, stop and report it; never retry it without asking the user.

## Connect to a Loft server

A document connected to a Loft server publishes through it: the server holds its published
states in order and gives its labels, so a whole team publishes one document.

- Run `loft remote set <address>` only when the user asks to connect the document. The command
  signs the user in, creates the document on the server and imports every state the repository
  has published.
- The address is the document's own address on the server, never the server's address or
  another endpoint of it. A Loft server gives each document the address
  `https://<host>/loft/t/<organization-slug>/api/v2/documents/<documentKey>/remote`. Take
  `<documentKey>` from `documentKey` in `spec/loftspec.yaml`.
- Ask the user for the server's host and the organization slug where they have not given them, and
  never guess either. Where the user gives a whole document address, use it as it is.
- When `loft remote set` says the address may not be a document's remote, check the address
  against the form with the user rather than try another address.
- After `loft remote set` or `loft remote remove`, commit `spec/loftspec.yaml`, which names the
  remote and marks the document `connected: true`, or no longer does.
- When a command reports that the sign-in to the remote has lapsed, been refused, was made for a
  former resource of the remote or does not cover a resource, ask the user to run
  `loft remote login`: the sign-in opens the user's browser, so it is theirs to complete.
- When a command reports that the sign-in kept for the address is for a protected resource on
  another origin, ask the user to run `loft remote login` first: it signs in again where the
  remote now serves its resource on the address's origin. Where that login is refused for the
  same reason, the manifest names the remote by another name than its own: ask the user to run
  `loft remote set` with the remote's address on the origin the error names, which signs them in
  through their browser, then commit `spec/loftspec.yaml`.

## Link to another document's Interface

A connected document links to an Interface that another connected document publishes through a
copy of it under `spec/documents/<handle>/`, pinned at one of that document's publishes. The
manifest's `documents` lists the other document under the handle, with the address of its
remote, and only `loft interface` writes either.

- Run `loft interface add <handle>:<label>` only for an Interface the user names. The first time
  a handle is used, pass `--remote <address>` with the address the user gives. Never invent or
  guess an address.
- Never edit a copy under `spec/documents/`: an edited copy no longer reads. To move its pin, run
  `loft interface update`; to drop it, `loft interface remove`, which refuses while a reference
  names one of its nodes.
- After `loft interface add`, `update` or `remove`, commit `spec/`: the copies and the manifest
  together.
- `loft interface update` reports each node of each promise that the move added, changed or
  removed. Read the report with the user. Where it names a dangling reference, change or remove
  that reference with the user and run the loop before committing. Then run `loft reconcile`,
  review each trace link the move turned stale against its criterion as it now reads, and accept
  it only once the test still proves it.
- `loft interface status` compares each copy with its remote and writes nothing; a connected
  `loft publish` refuses a copy that is not the one its remote published.
- When the sign-in to another document's remote has lapsed, was made for a former resource of the
  remote or does not cover a resource, ask the user to run `loft interface login <handle>`: the
  sign-in opens the user's browser.

## Publish

Run `loft publish` only when the user asks for it. It runs on the publish branch, `main` unless
`spec/loftspec.yaml` names another as `publishBranch`, over a `spec/` with no uncommitted
change. It gives each new node a label in `spec/labels.yaml`, and writes `loft.lock.json`, which
pins the tree. Commit those two files together, and nothing else, as the publish commit. A second
`loft publish` with nothing changed writes nothing. Run `loft status` first: it reports the
branch, any uncommitted path under `spec/`, and whether the tree matches the lock.

A connected document's `loft publish` publishes through its remote instead. It runs on any
branch, over a `spec/` with no uncommitted change, and its labels come from the remote, which
returns them with the lock; commit `spec/labels.yaml` and `loft.lock.json` together as for any
publish.

A publish refuses over uncommitted changes, over a tree with errors or a lock that does not read,
where git cannot be run, off the publish branch for a document that is not connected, and, for a
connected document, where its remote cannot be reached or refuses the change. Read the refusal
and report it rather than working around it.

## Pull from the remote

When a connected publish is refused because the remote has moved on, run `loft pull`. It merges
the remote's head into the tree three ways, from the state the lock names, and writes the head's
labels and lock. Settle each conflict record it writes, as below, run the loop, commit the tree,
and only then publish again. `loft pull --sequence <n>` and `loft pull --branch <name>` write a
published state or a branch's draft over a tree still at its lock; run them only when the user
asks. Over a lock without `stateView` they also refuse a `spec/lint.yaml` that is not the one in
the state the lock names, or that they cannot compare because the remote does not hold that state.
Report the refusal, and move the file out of `spec/` to pull all the same only when the user
agrees.

`spec/lint.yaml`, `spec/berth.yaml` and each copy of another document's Interface are not merged
by key. Where your tree and the head both added `spec/lint.yaml` and one of them left it empty,
`loft pull` keeps the other's. Where they otherwise changed one to different contents since the
lock, `loft pull` names it and writes nothing, and goes on refusing a file you merge by hand:

1. Keep your version of the file outside `spec/`.
2. Undo each change to the file that no publish holds yet: put it back as it was before them, or
   remove it if the tree added it. The commit that holds the lock may hold your version too, when
   an earlier `loft pull` wrote that lock.
3. Run `loft pull` again.
4. Make your change again in the pulled file.

Never edit a copy. In step 2 undo the move of its pin, with each reference to a node that only
your copy holds; in step 4 run `loft interface update` instead, then put those references back.

## Verify in CI

`loft verify` recomputes the tree's roots and compares them with the lock. CI runs it on the
publish branch, where every commit carries a published state. Other branches hold changes the
next publish makes normative, so they run `loft fmt --check` and
`loft check --fail-on warning` instead.

## Merge with the merge driver

Run `loft merge-driver --install` once in each clone. git then merges each file of `spec/` by
key, and each record of `.yard/`: two branches that edit different nodes, or different fields of
one node, merge cleanly. `spec/lint.yaml`, `spec/berth.yaml` and each copy of another document's
Interface are taken whole, from the branch that changed one. Where both did, git reports the file
as conflicted, but it holds one branch's text alone, with no conflict record or marker, and
`loft check` does not report it. `git show :3:./<file>` prints the other branch's text: bring its
change in by hand before `git add`. Of two branches' copies, take the one with the higher
`publishSequence` as it is, then run `loft check`, which reports a reference that it cannot
answer. Where one branch removed such a file and the other changed it, git runs no driver and
leaves the changed text in the tree: ask the user whether to keep the removal, with `git rm`, or
the change, with `git add`.

When git runs the driver through something other than a `loft` on its search path, pass the
command that starts it: `loft merge-driver --install --command "npx --no-install loft"`. When
the install writes `.gitattributes`, commit it: every clone needs the attribute, while the driver
itself is set in each clone's own configuration.

## Settle a conflict record

Where two branches change one field apart, the merged file holds a conflict record in place of
conflict markers, naming the field and each side's value, and `loft check` reports it. Decide the
value with the user, write it into the node, remove the record, and run the loop. If git could
not run the driver and left text conflict markers, make the driver's command run, then run
`git checkout -m <file>` to merge the file again.

A conflict over `position` keeps a record that the branches moved apart within one list at its
place in the base, each side naming the key of the record it follows there, or `first`. A
conflict over `parent` keeps a record that the branches put at different parents in one file at
its base parent, or where git's `ours` side put it when neither branch holds that parent or the
record is new, each side naming the key of the parent it chose; settle it by moving the record.
A conflict over `record` keeps a record that one branch deleted and the other changed or moved,
or beneath which the merge keeps a record, as the other branch wrote it, with the deleting side
`null`. The driver merges each file alone, so a node moved to another file in one branch and
changed in the other is written in both files, the old copy with a `record` conflict, and
`loft check` reports its key carried twice; keep one copy.

A conflict over `recordKind` marks a record that a branch turned into another kind, such as a
Driver into an Option, where the merged record is not of that kind. Each side names the record's
kind there. The merged record holds what both branches changed in the fields that the kinds share,
and lacks the fields that only another kind has. To keep its kind, remove the conflict record. To
give it a side's kind instead, edit the merged record. Never replace it with that side's copy,
which lacks what the other branch changed:

1. Read the record as that side wrote it, in the file where that side holds it:
   `git show :2:./<file>` for `ours`, `:3:` for `theirs`. `loft pull` runs no git merge: after one,
   read `ours` from your last commit, `git show HEAD:./<file>`, and ask the user for `theirs`.
2. Move the merged record, under its key, to the list of the new kind. Add each field that only
   the new kind has, as that side wrote it, and remove each field that the new kind lacks, with
   the conflict record over it. Never remove a record beneath it that way: where the new kind
   cannot hold one, ask the user where it goes, and move it there first.
3. Settle the conflict records that remain on the record, and remove this one.

## Settle two publishes that meet

Two clones that publish apart can give one label to two nodes. When one pulls the other and git
stops on `spec/labels.yaml`, run `loft publish` in the stopped merge or rebase of the publish
branch. It keeps the pulled side's labels, gives the other side's nodes new ones, rewrites the
citations of each withdrawn label, writes the lock, and prints the git command that finishes the
merge or rebase. Run that command.
