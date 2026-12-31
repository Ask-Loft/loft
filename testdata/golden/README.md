# Golden vectors

These vectors are published with the Loft Specification Format so that a second implementation
can check its hashing byte for byte (AC-48). They were computed by an implementation independent
of the `loftspec` crate. A failing vector is a bug in the code or a deliberate format change,
never a reason to regenerate the file.

Each vector names a view, the domain string it is digested under, the view's RFC 8785 canonical
JSON, and the digest: SHA-256 over the domain string, one zero byte and the canonical bytes
(RQ-12). Digests inside views are 64 lowercase hexadecimal digits; keys are lowercase hyphenated
UUIDs.

## Views

Every view whose fields have an order is a JSON array, because RFC 8785 sorts object members.
Absent values are `null`; an empty string is not absent.

| View | Domain | Shape |
| --- | --- | --- |
| Node | `loftspec/node/1` | `[kind, text, body, tags, qaKind, qualityTarget, constraintBinding, conservationKind, verificationFate, boundary, children]` |
| Edges root | `loftspec/edges/1` | `[[sourceHash, type, targetHash, role], …]` |
| Registry root | `loftspec/registry/1` | `[registryName, [[name, definition], …]]` |
| Decision | `loftspec/decision/1` | `[title, context, state, drivers, options, assessments, consequences]` |
| Decisions root | `loftspec/decisions/1` | `[decisionHash, …]` |
| Content root | `loftspec/content/1` | `[productHashes, componentHashes, edgesRoot, tagsRoot, categoriesRoot, decisionsRoot]`, then optional members |
| Binding root | `loftspec/bindings/1` | `[[key, label, aliases, contentHash], …]` |
| State root | `loftspec/state/1` | `[format, algorithm, documentKey, contentRoot, bindingRoot, derivedFrom]`, then optional members |
| Pins | `loftspec/pins/1` | `[[documentKey, interfaceKey, publishSequence, stateRoot, interfaceHash], …]` |
| Monitoring declaration | `loftspec/monitoring-declaration/1` | the text of `spec/berth.yaml`, as one string |
| Conflict | `loftspec/conflict/1` | `[holder, field, base, ours, theirs]` |

### Node

- `kind` is the kind name: `product`, `feature_group`, `feature`, `requirement`, `criterion`,
  `component`, `constraint`, `quality_attribute`, `section` or `interface`.
- `text` is a Requirement's statement rendered by its form's template, or any other node's name.
  A statement stored as `text` and the same sentence stored as slots give one view.
- `body` is the body byte for byte, or `null`.
- `tags` is the set of tag names sorted by their UTF-8 bytes, each name once.
- `qaKind`, `conservationKind` and `verificationFate` are their lowercase names or `null`;
  `qualityTarget` is `{metric, band, unit, aggregation, scenario, environment}` with `band` as
  `{kind: "at_most" | "at_least" | "exactly" | "between", upper?, lower?, value?}`;
  `constraintBinding` is `{category, requiredValue}`. Each is `null` when absent.
- `boundary` is a Component's `boundary` field as written, `private` or `external`, and `null`
  when the field is absent or the node is not a Component. A Component's inherited boundary is
  not part of its view.
- `children` is the children's content hashes, grouped by kind and in order within each kind: a
  Feature Group's Features, then its Constraints; a Feature's Requirements, then its Quality
  Attributes; a Component's Components, then its Constraints, then its Quality Attributes; an
  Interface's Requirements, then its Constraints, then its Quality Attributes; and last, the
  node's Sections. The key, the label, the aliases, the node's position among its siblings and
  every confirmation flag are not in the view.

### Edges root

Each edge is its source's hash, its type (`realizes`, `scoped_to`, `mentions`, `subject`,
`provides` or `requires`), its
target's hash and its role (`affected`, `outcome` or `null`). An endpoint's hash is a node's
content hash or a decision's view hash. A target in another document, a node of a copy of that
document's Interface, enters by its content hash as its own document computes it; no handle is
hashed. The tuples are sorted by their canonical bytes and two
equal tuples both appear.

### Registry root

`registryName` is `tags` or `categories`. Entries are `[name, definition]`, sorted by name and
then definition, by UTF-8 bytes. Entry keys are not in the view.

The term list root view is `["terms", [[name, definition, aliases], …]]`, the aliases sorted and
the entries sorted by name, then definition, then aliases, by UTF-8 bytes. A document whose term
list is empty has no term list root.

### Decision

- `state` is `{kind: "proposed"}`, `{kind: "accepted", selectedOption, outcome}`,
  `{kind: "rejected", rationale}`, `{kind: "superseded", selectedOption, outcome, successor}` or
  `{kind: "retired", selectedOption, outcome, rationale}`. `selectedOption` is the option's
  position; `successor` is the successor decision's view hash.
- `drivers` keep their order: `{kind: "local", label, statement}` or `{kind: "subject",
  subject}` with the subject node's content hash.
- `options` keep their order as `[title, description]`.
- `assessments` are `[optionPosition, driverPosition, rating, rationale]`, sorted by option
  position and then driver position.
- `consequences` keep their order as `[kind, statement, subjectHash]`, the subject `null` when
  there is none.

No key of the decision or of its elements is in the view. The decisions root is the sorted list
of decision view hashes.

### Content, binding and state roots

`productHashes` are the Product content hashes in the manifest's order; `componentHashes` are the
root Component content hashes sorted. The content view is `[productHashes, componentHashes,
edgesRoot, tagsRoot, categoriesRoot, decisionsRoot]`, followed by the term list root when the
document has a term, and then by the Interface content hashes, sorted, as one array, when the
document has an Interface. A document without an Interface has the content view it had before
Interfaces existed. Binding rows are sorted by key; `aliases` keep the order in
which they were recorded; `contentHash` is computed from the tree, never read from a file. The
state view's `format` is `loftspec/1`, its `algorithm` `sha256-jcs/1`, and `derivedFrom` is
`{authoredStateId, contentAddress, publishSequence}` or `null`.

A tree that holds a monitoring declaration, `spec/berth.yaml`, adds the member
`{"monitoringDeclaration": <declaration digest>}` to its state view under every state view, after
the extensions root where there is one and before the lint configuration's member. A tree without
the file has the state view it had before the Format defined the file.

A tree that holds a copy of another document's Interface adds a last member to its state view,
`{"pins": <pins digest>}`, after the lint configuration's member where there is one. The pins
view lists each copy as the other document's key, the Interface's key, the publish sequence it
was copied at, that state's root and the Interface's content hash, sorted by document key and
then by Interface key. A copy's nodes enter no other view: no node view, no content root and no
binding root. A tree without a copy has the state view it had before copies existed.

### Conflict

A conflict record's identifier is the digest of its view; no file holds it. `holder` is the key
of the record whose `conflicts` list holds the record, `spec/loftspec.yaml` for the manifest and
`spec/labels.yaml` for the bindings. `field` is the record's `field` as written. Each side is
JSON as the conflict record writes it, so that it is computed from the record alone: every
scalar a string of its text, a number or a flag included; a sequence an array of its items in
written order; a mapping an object of its fields; extension data the JSON value it holds; and
`null` for a side written as deleted or on which the field is absent. The rules apply within
sequences and mappings too.

## `small-document.json`

One Product, `Example Product` (body `The example.`, tag `portable`), holds the Feature Group
`Identity`, which holds the Feature `Keys` (body `Keys address nodes.`) and then a Constraint
with the fate `proved`. The Feature holds a Requirement stored as the ubiquitous form with
`system` `The writer` and `shall` `write a key on every node.`, which holds the criterion
``Every node record carries a `key` field.``, and then a latency Quality Attribute with a p99
target and the fate `sampled`. One root
Component, `Document model`, has a body with a tab, a trailing space and a final line break, a
Constraint with a technical binding (`runtime.language` = `rust`) and the fate `proved`, and a
latency Quality Attribute with a target and the fate `sampled`. Five edges: the Feature realizes
the Component, the Component is scoped to the Product, the criterion mentions the Requirement,
and the decision's two subject edges (`outcome` to the Requirement, `affected` to the Component).
Two tags, one constraint category, one accepted decision with two drivers (one local, one naming
the Requirement), two options, four assessments and two consequences. Ten bindings, the
Requirement's with one alias. Key `n` is `00000000-0000-7000-8000-` followed by `n` as twelve
hexadecimal digits; the document key is key 0.

## `small-document-interface.json`

`small-document` with one root Interface, `Document lookup` (key `0x1c0`, body `What a reader of
the document may rely on.`), holding the Requirement `The lookup shall answer a document by its
key.` (key `0x1c1`, stored as text), which holds the criterion `The answer names the document.`
(key `0x1c2`), and a sixth edge: the root Component `Document model` provides the Interface. The
Interface has no label, so the binding root is the one `small-document.json` gives. Every view
the Interface does not touch is the same as in `small-document.json`; the edges root gains the
`provides` tuple, and the content view ends with `[interfaceHash]`.

## `small-document-pin.json`

`small-document`, connected, listing another document (key `0x300`) under the handle `format` and
holding a copy of that document's Interface `Document lookup` pinned at publish sequence 3, whose
state root is `03` repeated 32 times. The copied Interface is the one `small-document-interface`
holds, with the same keys and content hashes, and the root Component `Document model` provides it.
Every node and decision view is the one `small-document.json` gives; the edges root gains the
`provides` tuple, whose target is the copied Interface's content hash; the content view takes the
new edges root and no Interface member; the binding root is unchanged; `root:pins` holds the one
pin; and the state view ends with `{"pins": <pins digest>}`.

## `small-document-state-view-2.json`

The state root of `small-document` under state view 2, for a tree whose `spec/lint.yaml` holds
the text `lintConfiguration` gives. The vector `lint` is that text as one JSON string, digested
under `loftspec/lint/1`; the vector `root:state` is the state view of `small-document.json`
followed by `{"lintConfiguration": <lint digest>}`, digested under `loftspec/state/1`. Under state
view 1, and under state view 2 for a tree without `spec/lint.yaml`, the state view is the one
`small-document.json` gives.

## `small-document-monitoring.json`

The state root of `small-document` for a tree whose `spec/berth.yaml` holds the text
`monitoringDeclaration` gives and whose `spec/lint.yaml` holds the text `lintConfiguration` gives,
the one of `small-document-state-view-2.json`. The vector `monitoring` is the declaration's text as
one JSON string, digested under `loftspec/monitoring-declaration/1`. Each vector `root:state` is
the state view under the state view `stateView` names: the one `small-document.json` gives,
followed by `{"monitoringDeclaration": <declaration digest>}` and, under state view 2 alone, by the
lint configuration's member. A tree without `spec/lint.yaml` has the first of the two under both
state views.

## `conflict-identifiers.json`

The identifiers of seven conflict records, each written alone into the tree of `small-document`:
`yaml` is inserted into the file at `path` after the line `after`, or at its end where `after` is
`null`. They cover a field of an unkeyed record inside a Requirement, a `record` conflict with a
deleting side, manifest conflicts with absent sides, over text and over a flag, a counter of
`spec/labels.yaml`, a Requirement's `ext`, and a decision's `assessments` with a list of records on
each side. Each
vector gives the conflict view's canonical JSON and its digest under `loftspec/conflict/1`.

## `lint-defaults.yaml`

The linter's default configuration, written as a `spec/lint.yaml` that states every default: each
rule's `enabled` and `severity`, the lexicons of `LQ-001`..`LQ-005` as `replace` lists, the
`LQ-005` conjunction threshold, and the `LQ-008` minimum token count and similarity threshold.
A tree without `spec/lint.yaml` is linted as if it held this file. The Interface rules `V2-012`
and `V2-013` joined it with Interfaces, a deliberate change of the defaults: a tree that holds no
Interface raises neither. The rules of monitoring bindings, from `V2-015`, joined it the same way:
a tree without `spec/berth.yaml` raises none of them. `rules` and `suppressions` are
lists of records: a rule's record names it in `rule`; a suppression names `rule`, `key` and a
non-blank `reason`.

The language rules read text as tokens: a text splits on Unicode word boundaries (UAX #29), and
each piece that holds a letter or a decimal digit is a token, lower-cased, so `65,536`,
`read_graph` and `don't` are one token each and punctuation is none. A body is read as a
Markdown reader shows it, CommonMark without extensions: code blocks, HTML blocks and code spans
are left out, and the text pieces are joined by single spaces. `LQ-005` reads a body sentence by
sentence (Unicode sentence boundaries). `LQ-008` measures two names as the size of their tokens'
multiset intersection over the size of its union.

## `small-document.export.json`

The canonical JSON export of `small-document`, RFC 8785 bytes. Its top level is `format`,
`stateRoot`, `nodes` (each `{key, label, kind, view}` in document order, `label` `null` where a
node has none), `decisions` (each `{key, label, view}` by key), `edges` (each `{type, source,
target, role}` sorted by canonical bytes; `role` is `null` except on `subject` edges, and a
`subject` edge to a node the document no longer holds has the target `{formerLabel}`), `tags`
and `categories` (each `{key, name, definition}` by name), then `terms` (each `{key, name,
definition, aliases}` by name, its aliases sorted) only when the document has a term. Every
`view` is the content view or decision view the hasher digests.

## `function-words.txt`

The words a phrase of the term report neither begins nor ends with, one a line, sorted by UTF-8
bytes. The term report reads every run of one to three words between punctuation, code and
possessives, and leaves out a run that begins or ends with one of them.

## `words-in-s.txt`

The words that end in `s` and are no plural, though the word without the `s` is a word or a name
a text may use, such as `news`, one a line, sorted by UTF-8 bytes. `LQ-010` and `SH-011` take none
of them for the plural of another word.
