# Publishing and merging

Ask your agent to publish when the specification reads right; the `loft-spec` skill knows the
steps below and when they apply.

## Publishing

`loft publish`, run on the publish branch (`main` unless `spec/loftspec.yaml` names another) over
a committed tree, allocates labels to new nodes in `spec/labels.yaml` and writes
`loft.lock.json`, which pins the specification's state, content and binding roots. Commit both
together. `loft verify` recomputes those roots and compares them with the lock, so CI can check
that `main` carries only published states. A second `loft publish` with nothing changed writes
nothing.

Until a publish, nodes have keys but no labels (`RQ-12`, `AC-40`). Work on other branches is a
candidate; the published state, the one the lock pins, is the contract.

## Connected documents

A document connected to a Loft server publishes through it. The server holds the document's
published states in order and gives its labels, so a team publishes one document from any clone
and any branch, and never meets the label collisions described below.

`loft remote set <address>` connects the document to its remote: the document's own address on
your Loft server, not the server's address. A Loft server gives each document the address

```
https://<host>/loft/t/<organization-slug>/api/v2/documents/<documentKey>/remote
```

where `<host>` is your Loft server, `<organization-slug>` is your organization's slug on it, and
`<documentKey>` is the `documentKey` in `spec/loftspec.yaml`. `loft` uses the address whole and
adds each call's path under it, as in `<address>/head`. Run beside `spec/`, `loft remote set --help`
gives the form with your `documentKey` filled in. A sign-in asks the document's head for the
server's challenge, or, where the head answers without one, as it does for a public document, the
document's drafts. An address that gives no sign-in challenge back is refused, naming the request
and its status. Where the answer is one a wrong
address gives, such as 404, the error also gives the form with your `documentKey`; a rate limit,
a timeout or a server error does not cast doubt on the address.

The command signs you in, creates the document on the server and imports every state the
repository has already published, so every label keeps its node. It then names the remote in
`spec/loftspec.yaml`, as `remote` beside `connected: true`. Commit that file, and every clone
shares the connection. The sign-in is standard OAuth in your browser (`--no-browser` prints the
address to open instead).
It is yours alone: `loft` keeps it by address in `loft/remotes.json` in your configuration
directory, readable only by you, and refreshes it before it expires. Run `loft remote login` in
a fresh clone, or once a sign-in has lapsed.

The address must lie on the origin, the scheme, host and port, on which the server serves its
sign-in metadata and its documents. `loft` refuses to sign in where the server names another
origin, so that an address committed to a manifest cannot lead you to sign in to one server and
hand its token to another. A server reached through another name than its own is refused for
the same reason: a port forward to `127.0.0.1`, `localhost` for `127.0.0.1`, a name with a
trailing dot, or a CNAME. The refusal names the origin the server expects; run
`loft remote set` with the document's address on that origin, which signs you in to it, and
commit `spec/loftspec.yaml`. A sign-in an earlier `loft` kept for such an address is not used:
`loft publish` says so and names the origin it was for, and so does `loft pull` where the server
will not serve the document without a sign-in.

A server may serve a document to anyone: a public document, whose published states are read
without signing in. `loft pull` needs no sign-in for one. It sends the sign-in kept for the
address where it can. Where it has none it can send (none is kept, there is no configuration
directory, the one kept is for another origin, or its refresh is refused) and
`LOFT_REMOTE_TOKEN` is unset, it asks the server without a token, and reads a public document as
it would with one. Where the server serves the document only to those it admits, it answers
`401`: the pull stops, writes nothing, and reports the server's answer beside the error for the
sign-in it could not send, which says that `loft remote login` signs in, or signs in again for a
lapsed one. Every other command still needs a sign-in. Before a document's first publish to a
server, `loft publish` says on standard error to whom the server serves it, and so does
`loft remote set` before it imports the states the repository has already published: anyone, or
only those the server admits. Where the server does not answer that question, `loft remote set`
says so and imports all the same.

A server may also offer companion resources beside the document: other services on its origin,
under the same sign-in, which its protected resource metadata lists. `loft remote set` and
`loft remote login` then ask your consent once for the document and every companion resource,
and keep the sign-in with them in `loft/remotes.json`. `loft yard flush` sends Yard Log to the one
of the kind `yard`, a Yard Server, once `git config loft.yardServer true` turns connected mode on;
`loft publish` and `loft pull` use the document's own access token. A companion resource on
another origin than the address, or whose own metadata does not vouch for it, is left out with a
warning; one whose metadata cannot be reached is left out with every one listed after it, so a
stalled server holds the sign-in back for one time limit at most. A sign-in made for a resource the
server no longer serves stops working, and so does one whose recorded refresh for a companion
resource the server refuses: `loft` says so, and `loft remote login` signs you in again.

`loft publish` of a connected document runs on any branch over a committed `spec/`. It sends the
change since the state its lock names, and writes the labels and the lock the server returns;
commit both together. A publish whose answer was lost is replayed safely. When someone else has
published since your lock, the server refuses the publish, and `loft pull` brings your tree up to
its head: it merges the head into your tree three ways, writes any conflict as a conflict record
(see below), and writes the head's labels and lock. Settle any conflict, commit, and publish
again. `loft pull --sequence <n>` writes an earlier published state, and
`loft pull --branch <name>` a branch's draft from the server, over a tree still at its lock.

A lock without `stateView` does not pin `spec/lint.yaml`. Where your tree holds the file over such a
lock, these two pulls ask the server for the state the lock names, and write nothing where yours is
not the file in it or the server does not hold that state. To pull all the same, move the file out
of `spec/` first. A file you deleted since goes unnoticed, and the pull may bring it back.

`loft pull` takes `spec/lint.yaml`, `spec/berth.yaml` and each copy of another document's
Interface whole, from the side that changed it since your lock. Where both sides added
`spec/lint.yaml` and one of them left it empty, it keeps the other's, as the merge driver does.
Where both sides otherwise changed one to different contents, it names each such file and writes
nothing, and it goes on refusing a file you merge by hand. Keep your version of the file outside
`spec/`, and undo each change of yours to it that no publish holds yet: put the file back as it was
before them, or remove it if you added it. Run `loft pull` again, and make your change in the pulled
file. A copy is never edited: undo the move of its pin, with each reference to a node that only your
copy holds, and after the pull run `loft interface update` and put those references back.

`loft remote remove` disconnects the document and forgets your sign-in to the server; commit
`spec/loftspec.yaml` again. `LOFT_REMOTE_TIMEOUT` sets how long a call may take (30 seconds by
default), and `LOFT_REMOTE_WAIT` how long a command may wait, once, when the server asks it to try
again later.

## Publishing from CI

A CI job has no person at it to sign in, so it publishes with a token of its own. An
administrator of your organization registers a system client for the document on your Loft
server, with the scope `loft:write` (`loft:read` alone reads the document and cannot publish),
and the server shows the client's identifier and its secret once: keep both as the job's secrets.
The job asks the server's token endpoint for a token with the client credentials grant, naming
the resource of your organization's API, and gives `loft` the token in `LOFT_REMOTE_TOKEN` and
the document's address in `LOFT_REMOTE_ENDPOINT`. The token endpoint and the resource below are
a Loft server's usual ones; the server names its own in its metadata, the resource in the
document's protected resource metadata and the token endpoint in its authorization server's, as
`loft remote login` reads them:

```sh
address="https://<host>/loft/t/<organization-slug>/api/v2/documents/<documentKey>/remote"
token="$(printf '%s' "$LOFT_CLIENT_SECRET" | curl -fsS https://<host>/loft/oauth/token \
  --data-urlencode grant_type=client_credentials \
  --data-urlencode "client_id=$LOFT_CLIENT_ID" \
  --data-urlencode client_secret@- \
  --data-urlencode "resource=https://<host>/loft/t/<organization-slug>/api" \
  | jq -er .access_token)" || exit 1
[ -n "$token" ] || exit 1
LOFT_REMOTE_ENDPOINT="$address" LOFT_REMOTE_TOKEN="$token" loft publish
```

The token endpoint answers with `access_token` and `expires_in`: the token lasts an hour at most
and comes with no refresh token, so each run asks for its own. The secret reaches `curl` on its
standard input, so it never shows in the runner's process list. The job stops when the token
request fails: `curl -f` fails on an error status, `jq -e` on an answer with no `access_token`,
and the test after it on an empty one. Do not let it go on without a token: `loft` treats an
empty `LOFT_REMOTE_TOKEN` as unset, and on a runner where someone once signed in it would publish
under that person's sign-in.

Set both variables: a token from the environment goes only to an address from the environment,
never to the one `spec/loftspec.yaml` names, and a command refuses `LOFT_REMOTE_TOKEN` alone.
With them set, `loft` reads no sign-in and refreshes nothing for the document's own remote;
`loft remote set` and `loft remote login` use neither, so connect the document as yourself, not
in CI. The token reaches that document's remote alone: it publishes and pulls the document, and
the server refuses it at any other document. The published state names the client as its
publisher.

A document that holds a copy of another document's Interface cannot publish from CI yet. Before
it sends anything, `loft publish` confirms each copy at the other document's remote with the
sign-in kept for that remote's address, never with `LOFT_REMOTE_TOKEN`; a runner that keeps none
is refused. Publish such a document at your desk.

A publish writes the files the remote returns, such as `spec/labels.yaml`, and `loft.lock.json`,
so the job commits `spec/` and `loft.lock.json` back to the branch, as you would at your desk; a
tree whose lock is behind the server's head is refused and needs `loft pull` first. Withdrawing
the client or its secret refuses the job's next run at once; a rotated secret keeps working
through its overlap, so replace the job's secret within it.

## The merge driver

`loft merge-driver --install`, run once in each clone, registers Loft as git's merge driver for
`spec/` and `.yard/`: it adds `spec/**/*.yaml merge=loft` and `.yard/**/*.yaml merge=loft` to
`.gitattributes` and sets `merge.loft.driver` in the clone's configuration. Commit
`.gitattributes`, so that every clone routes both to the driver. git then merges each file of the tree by key,
and each Yard Log record by record. Where two branches change one field apart, the file gains a
conflict record in place of conflict markers, git reports the path as conflicted, and
`loft check` reports the record until it is removed.

`spec/lint.yaml`, `spec/berth.yaml` and each copy of another document's Interface are taken
whole instead, from the branch that changed one. Where both branches did, git reports the path as
conflicted too, but the file holds one branch's text alone, with no conflict record and no
conflict markers, and `loft check` does not report it. `git show :3:./<file>` prints the other
branch's text: bring its change in by hand before you run `git add`. Of two branches' copies, take
the one with the higher `publishSequence` as it is, and run `loft check`. Where one branch removed
the file and the other changed it, git runs no driver and leaves the changed text in the tree:
`git rm` keeps the removal, and `git add` the change.

git runs the driver through the shell, from the top of the working tree, with its own search
path, which a dev dependency is not on. Give the command that starts `loft` there with
`--command`: `loft merge-driver --install --command "npx --no-install loft"`, `"pnpm exec loft"`,
`"uv run loft"`, or a path such as `node_modules/.bin/loft`. The install runs
`<command> --version` as git would and refuses when it fails. The setting lives in the clone's
`.git/config`, so a project runs the install in its setup step, such as npm's `prepare` script.
If the command cannot run during a merge, the driver merges the file as text with conflict
markers and leaves it conflicted; make the command run, then `git checkout -m <file>` merges it
again.

## Two publishes that meet

Two clones that publish apart can give one label to two nodes. When one pulls the other, by
`git pull` (a merge) or `git pull --rebase`, the merge driver keeps the disputed bindings out of
`spec/labels.yaml` in one conflict record and git stops. `loft publish`, run there on the
publish branch, settles them: the pulled side keeps its labels, the other side's colliding
labels are withdrawn and their nodes get fresh ones, citations of a withdrawn label are
rewritten in every element that mentions its node, and the lock is written anew. It then prints
the git command that finishes, `git add -A && git commit --no-edit` after a merge or
`git add -A && git rebase --continue` after a rebase; Loft itself never changes the repository.
