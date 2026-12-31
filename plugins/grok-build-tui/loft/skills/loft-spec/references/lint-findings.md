# Lint findings

Use this workflow for what `loft check` reports: each kind of error, and each
lint rule with its meaning, its usual fix and a wrong example. It owns the meaning of errors and
findings and when to suppress one. The craft that the rules point at belongs to
`writing-rules.md`, and the fields to `format.md`. Never restate or override them here.

`loft check --format json` prints one document. Its `errors` stop the check: no finding is
reported until the tree reads and validates. Each finding names its `rule`, its `severity`
(`warning`, `info` or `hint`), a `message`, the place it names, and where it has them a `term`
and a `bodyLine`. CI usually runs `loft check --fail-on warning`.

Fix the text a finding points at, never only its wording: a rule rephrased into silence still
breaks the craft it checks. Suppress a finding only when the rule does not apply to that node,
with the reason in `spec/lint.yaml`:

```yaml fragment
suppressions:
  - rule: SH-002
    key: 01a1342c-8f1e-7b3a-9d40-5c2e8a71f0b4
    reason: "The parser is realized by the import Feature of another product."
```

The wrong examples below are checked: each is written over the small document that follows and
raises its rule, and no other rule at warning.

## Contents

- Errors
- Against a base
- The small document
- Structural rules
- Language rules
- Rules of the text form
- Rules of the writing craft
- Rules of decision history
- Rules of Interfaces
- Rules of monitoring bindings
- Rules of the term report

## Errors

| `kind` | Means | Usual fix |
|---|---|---|
| `read` | A file breaks the YAML subset, holds an unknown or missing field, a bad value, or sits at a path the format does not allow | Fix the file at the line and column given; see `the-loop.md` for the subset and `format.md` for the fields |
| `validation` | The tree reads but breaks a rule across nodes: a reference to a key that is not there, a decision incomplete for its state, a tag listed twice, a conflict record left by a merge | Fix the reference or complete the node; a conflict record is settled as `publishing-and-merging.md` says |
| `lint-config` | `spec/lint.yaml` names a rule, severity or option that does not exist | Fix the entry at the line given |
| `store` | `spec/` cannot be read: missing, unreadable, or not a tree; `loft init` over an existing `spec/` is one too | Run `loft` from the directory that holds `spec/` |
| `refused` | The command refused to act, such as `loft publish` off the publish branch, or `loft render` asked to write under `spec/` | Read the message; it names what to change |
| `integrity` | A reference does not resolve, or the edges form a cycle, so the document cannot be rendered | Only `loft render` reports it; run `loft check` and fix what it reports |
| `base` | The `--baseline` revision names no commit, shares no history with HEAD, or its tree does not read, or the command ran outside a git repository | Name a revision HEAD descends from, such as `develop`, or fix the base's file at the line given |

`loft verify` reports one more kind, `lock`, where there is no lock or it does not read; run
`loft publish` on the publish branch, as `publishing-and-merging.md` says. A tree that differs
from the lock is not an error: `loft verify` exits 1 with the outcome `mismatch`.

## Against a base

`loft check --baseline <revision>` lints two trees, the working tree and the one at
`git merge-base HEAD <revision>`, both with the working tree's `spec/lint.yaml` and each with its
own `spec/berth.yaml`, and marks each finding `introduced` or `preexisting`; those only the base
has are listed as `resolved`. The document's `baseline` names the base commit and whether the
base's lint configuration was the same.

A finding is the same at both sides when its rule, the keys of its subjects and its term agree;
for a rule that a body can raise twice, its line in the body pairs them first. So a finding of a
node that only moved, or whose key is kept through a rename that leaves the reported term as it
was, is `preexisting`. `--fail-on` with `--baseline` counts only the introduced findings.

## The small document

```yaml path=spec/products/notes/product.yaml
name: "Notes"
body: "A place to keep short notes."
featureGroups:
  - name: "Writing"
    body: "Creating and changing notes."
```

```yaml path=spec/components/note-store.yaml
key: 00000000-0000-7000-8000-000000000101
name: "Note store"
body: "Where notes are kept."
constraints:
  - name: "The note store shall keep each note on the device."
    verificationFate: proved
qualityAttributes:
  - key: 00000000-0000-7000-8000-000000000102
    name: "Saving a note completes within 200 milliseconds at the 95th percentile."
    qaKind: latency
    qualityTarget:
      metric: "save.wall-time"
      band:
        kind: at_most
        upper: "200"
      unit: "ms"
      aggregation: p95
      scenario: "saving one note"
      environment: "a phone in use"
    verificationFate: monitored
```

```yaml path=spec/products/notes/writing/write-a-note.yaml
name: "Write a note"
body: "Saving a short note."
realizes:
  - 00000000-0000-7000-8000-000000000101
requirements:
  - statement:
      form: event_driven
      when: "the user saves a note"
      system: "the note store"
      shall: "keep the note."
    criteria:
      - name: "The note is listed after it is saved."
      - name: "An empty note is not kept."
```

## Structural rules

| Rule | Default | Reports | Usual fix |
|---|---|---|---|
| `SH-001` | warning | A Feature with no `realizes` | Add the Components that implement it |
| `SH-002` | info | A leaf Component no Feature realizes; an `external` one is exempt | Realize it from its Feature, or remove it |
| `SH-003` | warning | A Requirement with no criterion | Write its criteria |
| `SH-004` | warning | A Feature with no Requirement | Write its Requirements |
| `SH-005` | info | A Product with no Feature Group, or a Feature Group with no Feature | Fill it or remove it |
| `SH-006` | info | A tag in the registry that no node lists | List it where it applies, or remove it |
| `SH-007` | warning | Two siblings with the same name | Name each for what distinguishes it |
| `SH-008` | info | A root Component with no Constraint or Quality Attribute in its subtree | State the rules it keeps |
| `SH-009` | warning | A node lists a tag that the registry does not define | Define it in `spec/tags.yaml` |
| `SH-010` | hint | A Component named like a file path | Name the part, not the file |
| `SH-011` | warning | A name or alias that two terms of `spec/terms.yaml` carry, or an alias equal to its own term's name; names are compared as `LQ-010` compares an alias, but a capital keeps `Windows` only from `window`, not `Invoices` from `Invoice`, and an alias is compared with its own term's name whatever its capitals | Keep the name on the one term it denotes |

```yaml rule=SH-001 path=spec/products/notes/writing/write-a-note.yaml
name: "Write a note"
body: "Saving a short note."
requirements:
  - statement:
      form: event_driven
      when: "the user saves a note"
      system: "the note store"
      shall: "keep the note."
    criteria:
      - name: "The note is listed after it is saved."
```

```yaml rule=SH-002 path=spec/components/note-index.yaml
name: "Note index"
body: "The index of notes by title."
```

```yaml rule=SH-003 path=spec/products/notes/writing/write-a-note.yaml
name: "Write a note"
body: "Saving a short note."
realizes:
  - 00000000-0000-7000-8000-000000000101
requirements:
  - statement:
      form: event_driven
      when: "the user saves a note"
      system: "the note store"
      shall: "keep the note."
```

```yaml rule=SH-004 path=spec/products/notes/writing/write-a-note.yaml
name: "Write a note"
body: "Saving a short note."
realizes:
  - 00000000-0000-7000-8000-000000000101
```

```yaml rule=SH-005 path=spec/products/notes/product.yaml
name: "Notes"
body: "A place to keep short notes."
featureGroups:
  - name: "Writing"
    body: "Creating and changing notes."
  - name: "Sharing"
    body: "Sending notes to other people."
```

```yaml rule=SH-006 path=spec/tags.yaml
- name: synced
  definition: "Behavior that copies notes between devices."
```

```yaml rule=SH-007 path=spec/products/notes/writing/write-a-note.yaml
name: "Write a note"
body: "Saving a short note."
realizes:
  - 00000000-0000-7000-8000-000000000101
requirements:
  - statement:
      form: event_driven
      when: "the user saves a note"
      system: "the note store"
      shall: "keep the note."
    criteria:
      - name: "The note is listed after it is saved."
      - name: "The note is listed after it is saved."
```

```yaml rule=SH-008 path=spec/components/note-store.yaml
key: 00000000-0000-7000-8000-000000000101
name: "Note store"
body: "Where notes are kept."
```

```yaml rule=SH-009 path=spec/products/notes/writing/write-a-note.yaml
name: "Write a note"
body: "Saving a short note."
tags:
  - offline
realizes:
  - 00000000-0000-7000-8000-000000000101
requirements:
  - statement:
      form: event_driven
      when: "the user saves a note"
      system: "the note store"
      shall: "keep the note."
    criteria:
      - name: "The note is listed after it is saved."
```

```yaml rule=SH-011 path=spec/terms.yaml
- name: "note"
  definition: "A short text the user keeps."
  aliases:
    - "jotting"
- name: "reminder"
  definition: "A note with a time to show it."
  aliases:
    - "jotting"
```

```yaml rule=SH-010 path=spec/components/note-store.yaml
key: 00000000-0000-7000-8000-000000000101
name: "src/note_store.rs"
body: "Where notes are kept."
constraints:
  - name: "The note store shall keep each note on the device."
    verificationFate: proved
```

## Language rules

They read statements, criteria, Constraints and Quality Attributes, and the bodies of those
nodes; text in code spans and code blocks is not prose. `LQ-001`..`LQ-004` take a `lexicon` that
`spec/lint.yaml` can `replace`, or `extend` and `remove`.

| Rule | Default | Reports | Usual fix |
|---|---|---|---|
| `LQ-001` | warning | A weak term such as "fast", "robust", "user friendly" | State the measurable outcome |
| `LQ-002` | warning | A vague quantifier such as "some", "several", "many"; "at most 3" is a bound | State the number or the set |
| `LQ-003` | warning | An escape clause such as "if possible", "as required" | State when it applies, or drop it |
| `LQ-004` | info, off | An absolute such as "all", "always", "never" | Check the absolute is meant |
| `LQ-005` | info | A text with two modal verbs or three conjunctions (`modalLexicon`, `conjunctionLexicon`, `conjunctionThreshold`) | Split it into one obligation each |
| `LQ-006` | warning | A Quality Attribute with no target; it never fires, since the target is required | None: a Quality Attribute without `qualityTarget` is a `read` error first |
| `LQ-007` | info, off | A statement stored as text that matches none of the five forms | Write it as slots |
| `LQ-008` | info | Two names of one kind nearly alike (`minTokens`, `threshold`) | Name each for what distinguishes it |
| `LQ-009` | hint | Prose that uses a tag's name where neither the node nor a node above it lists the tag; a one-word tag matches its word, a hyphenated one only its hyphenated form | List the tag, or reword |
| `LQ-010` | warning | An alias of a term from `spec/terms.yaml` in the name, statement or body of any node, in any case, in the singular or the plural. A one-word alias with a capital, such as `Windows`, is not found as `window`; in lower case, `records` is found as `record`, but a word that is no plural, such as `news`, is never found as `new` | Write the term's name; if the alias names another concept, ask the user and make it a term of its own |

```yaml rule=LQ-001 path=spec/products/notes/writing/write-a-note.yaml
name: "Write a note"
body: "Saving a short note."
realizes:
  - 00000000-0000-7000-8000-000000000101
requirements:
  - statement:
      form: event_driven
      when: "the user saves a note"
      system: "the note store"
      shall: "keep the note."
    criteria:
      - name: "The note is saved fast."
```

```yaml rule=LQ-002 path=spec/products/notes/writing/write-a-note.yaml
name: "Write a note"
body: "Saving a short note."
realizes:
  - 00000000-0000-7000-8000-000000000101
requirements:
  - statement:
      form: event_driven
      when: "the user saves a note"
      system: "the note store"
      shall: "keep the note."
    criteria:
      - name: "Some notes are listed first."
```

```yaml rule=LQ-003 path=spec/products/notes/writing/write-a-note.yaml
name: "Write a note"
body: "Saving a short note."
realizes:
  - 00000000-0000-7000-8000-000000000101
requirements:
  - statement:
      form: event_driven
      when: "the user saves a note"
      system: "the note store"
      shall: "keep the note."
    criteria:
      - name: "The note is copied to the server if possible."
```

```yaml rule=LQ-004 path=spec/lint.yaml
rules:
  - rule: LQ-004
    enabled: true
```

```yaml rule=LQ-004 path=spec/products/notes/writing/write-a-note.yaml
name: "Write a note"
body: "Saving a short note."
realizes:
  - 00000000-0000-7000-8000-000000000101
requirements:
  - statement:
      form: event_driven
      when: "the user saves a note"
      system: "the note store"
      shall: "keep the note."
    criteria:
      - name: "The note is always listed."
```

```yaml rule=LQ-005 path=spec/products/notes/writing/write-a-note.yaml
name: "Write a note"
body: "Saving a short note."
realizes:
  - 00000000-0000-7000-8000-000000000101
requirements:
  - statement:
      form: event_driven
      when: "the user saves a note"
      system: "the note store"
      shall: "keep the note and list it and sort it and count it."
    criteria:
      - name: "The note is listed after it is saved."
```

```yaml rule=LQ-007 path=spec/lint.yaml
rules:
  - rule: LQ-007
    enabled: true
```

```yaml rule=LQ-007 path=spec/products/notes/writing/write-a-note.yaml
name: "Write a note"
body: "Saving a short note."
realizes:
  - 00000000-0000-7000-8000-000000000101
requirements:
  - statement:
      text: "Notes are kept."
    criteria:
      - name: "The note is listed after it is saved."
```

```yaml rule=LQ-008 path=spec/products/notes/product.yaml
name: "Notes"
body: "A place to keep short notes."
featureGroups:
  - name: "Writing"
    body: "Creating and changing notes."
  - name: "Sharing"
    body: "Sending notes to other people."
```

```yaml rule=LQ-008 path=spec/products/notes/sharing/write-a-note.yaml
name: "Write a note"
body: "Writing a note to another person."
realizes:
  - 00000000-0000-7000-8000-000000000101
requirements:
  - statement:
      form: event_driven
      when: "the user sends a note"
      system: "the note store"
      shall: "keep a copy of it."
    criteria:
      - name: "A copy of the sent note is listed."
```

```yaml rule=LQ-009 path=spec/tags.yaml
- name: offline
  definition: "Behavior that works without a network connection."
```

```yaml rule=LQ-009 path=spec/products/notes/product.yaml
name: "Notes"
body: "A place to keep short notes, offline as well."
featureGroups:
  - name: "Writing"
    body: "Creating and changing notes."
```

```yaml rule=LQ-010 path=spec/terms.yaml
- name: "note"
  definition: "A short text the user keeps."
  aliases:
    - "memo"
```

```yaml rule=LQ-010 path=spec/products/notes/product.yaml
name: "Notes"
body: "A place to keep short memos."
featureGroups:
  - name: "Writing"
    body: "Creating and changing notes."
```

## Rules of the text form

| Rule | Default | Reports | Usual fix |
|---|---|---|---|
| `V2-001` | info | A heading inside a body | Move the text under it into a Section |
| `V2-002` | info | A statement stored as `text`; when the sentence follows a form in other wording, such as `SHALL`, the term names the form | Write it as `form` and slots |
| `V2-003` | warning | A label cited in prose without a `mentions` edge to its node, a label that names nothing, or a label withdrawn from a mentioned node, which the next publish rewrites | Add the `mentions` edge, or fix the label |
| `V2-004` | warning | A withdrawn label the next publish cannot rewrite, because the node mentions two candidates | Cite the node by its live label |
| `V2-009` | info | A Markdown construct in a body outside the subset: raw HTML, a block quote, a table, an image, a thematic break, an indented code block, a footnote, a task list item or struck-through text | Rewrite it as paragraphs, lists, code spans, fenced code blocks, emphasis and links |

`V2-003` and `V2-004` concern labels, so they arise only in a published tree. A citation of
another document's label, `<handle>:<label>`, is matched only against the copies under that
handle: `V2-003` reports it until the element mentions the node the copy binds to the label, and
a publish never rewrites it.

```yaml rule=V2-001 path=spec/products/notes/writing/write-a-note.yaml
name: "Write a note"
body: |
  Saving a short note.

  # Why short

  Short notes are read.
realizes:
  - 00000000-0000-7000-8000-000000000101
requirements:
  - statement:
      form: event_driven
      when: "the user saves a note"
      system: "the note store"
      shall: "keep the note."
    criteria:
      - name: "The note is listed after it is saved."
```

```yaml rule=V2-002 path=spec/products/notes/writing/write-a-note.yaml
name: "Write a note"
body: "Saving a short note."
realizes:
  - 00000000-0000-7000-8000-000000000101
requirements:
  - statement:
      text: "When the user saves a note, the note store shall keep the note."
    criteria:
      - name: "The note is listed after it is saved."
```

```yaml rule=V2-009 path=spec/products/notes/writing/write-a-note.yaml
name: "Write a note"
body: |
  Saving a short note.

  > Short notes are read.
realizes:
  - 00000000-0000-7000-8000-000000000101
requirements:
  - statement:
      form: event_driven
      when: "the user saves a note"
      system: "the note store"
      shall: "keep the note."
    criteria:
      - name: "The note is listed after it is saved."
```

## Rules of the writing craft

| Rule | Default | Reports | Usual fix |
|---|---|---|---|
| `V2-005` | warning | A criterion name with a semicolon or more than one sentence | Split it into one criterion for each outcome |
| `V2-006` | info | A Requirement with more than `maxCriteria` criteria (20) or a body of more than `maxBodyWords` words (150) | Promote it to a Feature, as `writing-rules.md` says |
| `V2-007` | warning | A word of its `lexicon` ("shall", "must") in a body, outside code | Move the obligation into a statement or a criterion |
| `V2-008` | info | A statement whose system is "the" and a name in `properNames` | Drop the article |
| `V2-014` | warning | A quantity in a decimal byte unit (`kB`, `KB`, `MB`, `GB`, `TB`) in a node, decision or term, where the document also states one in a binary byte unit (`KiB`, `MiB`, `GiB`, `TiB`) and does not define that unit; code is not read | State every quantity in one family, or define each decimal unit the document uses once: a definition settles the units of its own power (`kB` and `KB` alike) and no other, and two definitions that give one power both 1000^k and 1024^k bytes settle neither. A term named after it (`MB`, or `MB` as an alias) defines it where its definition opens on the value (`1,000,000 bytes.`) or on the full name, `of` and the value (`A megabyte of 1,000,000 bytes.`); `A megabyte.` defines nothing. A count of bytes is written as digits (`1000000`), as comma groups of three (`1,000,000`) or as a power (`10^6`, `2^20`), never with a full stop or a space between digits. A text defines a unit with a count equal to 1000^k or 1024^k that ends its sentence, never before a `,` or `;`, so define one unit per sentence (`KB = 1,000 bytes. MB = 1,000,000 bytes.`, not one list of them): `1 MB = 1,000,000 bytes`, `MB: 2^20 bytes` or `A megabyte is 10^6 bytes` where the unit opens a clause, or `Sizes are in MB (10^6 bytes).` where no number but `1` comes before the unit. A decision defines a unit only where it is accepted, outside the options it did not select. |

```yaml rule=V2-005 path=spec/products/notes/writing/write-a-note.yaml
name: "Write a note"
body: "Saving a short note."
realizes:
  - 00000000-0000-7000-8000-000000000101
requirements:
  - statement:
      form: event_driven
      when: "the user saves a note"
      system: "the note store"
      shall: "keep the note."
    criteria:
      - name: "The note is listed; the count goes up."
```

The example sets `maxCriteria` low to keep it short.

```yaml rule=V2-006 path=spec/lint.yaml
rules:
  - rule: V2-006
    maxCriteria: 1
```

```yaml rule=V2-007 path=spec/products/notes/writing/write-a-note.yaml
name: "Write a note"
body: "Saving a short note. A note must never be lost."
realizes:
  - 00000000-0000-7000-8000-000000000101
requirements:
  - statement:
      form: event_driven
      when: "the user saves a note"
      system: "the note store"
      shall: "keep the note."
    criteria:
      - name: "The note is listed after it is saved."
```

```yaml rule=V2-008 path=spec/lint.yaml
rules:
  - rule: V2-008
    properNames:
      - "Notes"
```

```yaml rule=V2-008 path=spec/products/notes/writing/write-a-note.yaml
name: "Write a note"
body: "Saving a short note."
realizes:
  - 00000000-0000-7000-8000-000000000101
requirements:
  - statement:
      form: event_driven
      when: "the user saves a note"
      system: "the Notes"
      shall: "keep the note."
    criteria:
      - name: "The note is listed after it is saved."
```

A reader cannot tell whether `512 MB` beside `4 KiB` means 512,000,000 bytes or 536,870,912.

```yaml rule=V2-014 path=spec/products/notes/writing/write-a-note.yaml
name: "Write a note"
body: "Saving a short note of up to 4 KiB in a store of 512 MB."
realizes:
  - 00000000-0000-7000-8000-000000000101
requirements:
  - statement:
      form: event_driven
      when: "the user saves a note"
      system: "the note store"
      shall: "keep the note."
    criteria:
      - name: "The note is listed after it is saved."
```

A term named after a decimal unit, or with one as an alias, whose definition opens on the unit's
full name or its value, settles every decimal unit of the document, decisions included, which are
not edited once resolved:

```yaml fragment
- name: "MB"
  definition: "A megabyte: 1,000,000 bytes."
```

## Rules of decision history

Each publish records in a decision's binding in `spec/labels.yaml` the kind of its state and,
for a resolved decision, its history hash. These rules compare the tree's decisions with those
records, so they arise only in a published tree. Editing a node a decision names, or its subjects
and mentions, is no edit to the decision. Neither rule refuses a publish; once a publish records
an edited decision, it is judged against that record.

| Rule | Default | Reports | Usual fix |
|---|---|---|---|
| `V2-010` | warning | A decision published as accepted, rejected, superseded or retired whose meaning has changed since: its title, context, drivers, options, assessments, consequences or what its state records | Undo the edit, and record the new choice as a new decision that supersedes it, as `writing-rules.md` says |
| `V2-011` | warning | A decision whose state moved in a way its published state does not allow: only a proposed decision may be accepted or rejected, and only an accepted one superseded or retired; or a resolved decision deleted from the tree | Restore the decision as it was published; end an accepted one by superseding or retiring it, and record any other change as a new decision |

## Rules of Interfaces

An Interface is a promise that a Component provides and others require, as `format.md` says.
These rules report a promise that says nothing, and one that nothing in the document keeps or
relies on.

| Rule | Default | Reports | Usual fix |
|---|---|---|---|
| `V2-012` | warning | An Interface that holds no Requirement, and so promises nothing | Write the Requirements that a Component providing it meets |
| `V2-013` | info | An Interface that no Component of the document provides or requires | Add `provides` to the Component that keeps the promise, or `requires` to one that relies on it |

```yaml rule=V2-012 path=spec/interfaces/note-export.yaml
name: "Note export"
body: "What a reader of exported notes may rely on."
```

```yaml rule=V2-013 path=spec/interfaces/note-export.yaml
name: "Note export"
body: "What a reader of exported notes may rely on."
requirements:
  - statement:
      form: event_driven
      when: "a reader asks for the notes"
      system: "the note export"
      shall: "list every kept note."
    criteria:
      - name: "Each kept note is listed once."
```

## Rules of monitoring bindings

A monitoring binding of `spec/berth.yaml` says how events become one number for a Quality
Attribute, as `format.md` says. One that `V2-015` to `V2-019` report does not apply: it reads no
events, so the promise it was written for goes unmeasured. A finding stands at the line of that
file to put right. Its `term` is the path to the fault: the name of the binding, the field and,
where the field is a list, the entry, such as `time_to_save.reads.outcom`. Its subject is the key
that `qualityAttribute` gives, so a suppression with that key silences the rule for every binding
of the Quality Attribute. None refuses a publish, and a monitored Quality Attribute that no binding
reads is no finding.

| Rule | Default | Reports | Usual fix |
|---|---|---|---|
| `V2-015` | warning | A `qualityAttribute` that is the key of no Quality Attribute of the document, or of one that takes no binding: its `verificationFate` is not `monitored`, or its `aggregation` is `single` | Give the key that `loft find` prints for the Quality Attribute meant. Where that one takes no binding, ask which of the two is wrong before you change the promise. Where a test or a sample settles it, remove the binding. Where the running system is to be watched for it, set its `verificationFate` to `monitored` and its `aggregation` to one that events can give, such as `p95` |
| `V2-016` | warning | A name that the declaration does not declare: the `event`, the `measure` or a `dimension` of `reads` or `counts`, which the binding's own event kind has to declare, or an entry of `sources`. Also a binding without `sources` where more than one event source is declared. `text: true` declares no dimension | Correct the name, or declare it. Name in `sources` the event sources whose events the binding reads |
| `V2-017` | warning | A `reading` that the `aggregation` of the Quality Attribute does not take, which for `each` depends on the `kind` of its band: `format.md` lists what takes what | Give the binding a reading that the aggregation takes. Where the reading is the one meant, the promise is worded wrong: change its `aggregation` |
| `V2-018` | warning | A `unit` of the target that does not agree with the number the reading gives: `share` and `share_over` give `%`, and any other reading is in the unit its measure's name ends in. Units are compared as they are written, so `seconds` agrees with no measure in `_ms` | Read a measure in a unit that agrees, or write the target's unit as `format.md` lists it. A target in `%` is read by `share` or `share_over`, which the `aggregation` `mean` alone takes |
| `V2-019` | warning | Bindings of one Quality Attribute that do not go together, so that none of them applies: a `window` that differs from that of its first binding in the file, or an `aggregation` that takes both `maximum` and `minimum` and a binding with only one of the two | Give every binding of the Quality Attribute one window, and write the binding with the reading that is missing |
| `V2-020` | warning | A value listed in `reads` or `counts` that looks like a pattern and is none: `5XX` in capitals, another sign or letter that looks like `x`, or a space or an invisible character beside a pattern. The binding applies, and the value stands for itself alone | Write the pattern with digits and the letter `x`. Where the system does send the value as it is written, suppress the finding with that reason |

The key below is the Note store's own, not its Quality Attribute's.

```yaml rule=V2-015 path=spec/berth.yaml
sources:
  - name: notes-app
events:
  - name: note_saved
    measures:
      - name: duration_ms
bindings:
  - name: time_to_save
    qualityAttribute: 00000000-0000-7000-8000-000000000101
    event: note_saved
    reading: p95
    measure: duration_ms
    window: 24h
```

The misspelled dimension below stands under `not`, so it would match every event.

```yaml rule=V2-016 path=spec/berth.yaml
sources:
  - name: notes-app
events:
  - name: note_saved
    dimensions:
      - outcome
    measures:
      - name: duration_ms
bindings:
  - name: time_to_save
    qualityAttribute: 00000000-0000-7000-8000-000000000102
    event: note_saved
    reading: p95
    measure: duration_ms
    window: 24h
    reads:
      - dimension: outcom
        not:
          - failed
```

The promise is about the 95th percentile, and the mean below may keep within the bound while one
note in ten does not.

```yaml rule=V2-017 path=spec/berth.yaml
sources:
  - name: notes-app
events:
  - name: note_saved
    measures:
      - name: duration_ms
bindings:
  - name: time_to_save
    qualityAttribute: 00000000-0000-7000-8000-000000000102
    event: note_saved
    reading: mean
    measure: duration_ms
    window: 24h
```

The target is in `ms`, and the measure below in bytes.

```yaml rule=V2-018 path=spec/berth.yaml
sources:
  - name: notes-app
events:
  - name: note_saved
    measures:
      - name: note_bytes
bindings:
  - name: time_to_save
    qualityAttribute: 00000000-0000-7000-8000-000000000102
    event: note_saved
    reading: p95
    measure: note_bytes
    window: 24h
```

The two bindings below read one promise over two lengths of time.

```yaml rule=V2-019 path=spec/berth.yaml
sources:
  - name: notes-app
events:
  - name: note_saved
    dimensions:
      - device
    measures:
      - name: duration_ms
bindings:
  - name: time_to_save
    qualityAttribute: 00000000-0000-7000-8000-000000000102
    event: note_saved
    reading: p95
    measure: duration_ms
    window: 24h
  - name: time_to_save_on_a_phone
    qualityAttribute: 00000000-0000-7000-8000-000000000102
    event: note_saved
    reading: p95
    measure: duration_ms
    window: 1h
    reads:
      - dimension: device
        is:
          - phone
```

The binding below means to leave out the saves that failed, and leaves out none.

```yaml rule=V2-020 path=spec/berth.yaml
sources:
  - name: notes-app
events:
  - name: note_saved
    dimensions:
      - status
    measures:
      - name: duration_ms
bindings:
  - name: time_to_save
    qualityAttribute: 00000000-0000-7000-8000-000000000102
    event: note_saved
    reading: p95
    measure: duration_ms
    window: 24h
    reads:
      - dimension: status
        not:
          - 5XX
```

## Rules of the term report

`loft terms` runs these rules, and `loft check` never does. A group is a candidate: names that
may denote one concept, which the user decides. `writing-rules.md` says how to put a group to
the user and record the choice in `spec/terms.yaml`; a group whose every phrase is then a term's
name or alias is not reported again. The rules read the names, statements and bodies of every
node, without code, and count runs of one to three words that neither begin nor end with a
function word.

| Rule | Default | Reports | Usual fix |
|---|---|---|---|
| `TD-001` | hint | One qualifier followed by head nouns of one noun group, such as `audit entry` and `audit row`, used three times or more in all (`nounGroups`: record, view, identifier, failure, request, document, system) | Choose one head noun and make the others aliases, or define each as a term of its own |
| `TD-002` | hint | One name written as one word and as two or more, such as `change set` and `changeset`, used three times or more in all; a camel-case word is an identifier written as prose | Write one spelling and make the other an alias; put an identifier in a code span |
| `TD-003` | hint | One phrase written with an abbreviation and in full, such as `tenant admin` and `tenant administrator` (`pairs`: the short form and its long forms) | Write one form and make the other an alias |

`spec/lint.yaml` edits `nounGroups` and `pairs` with `replace`, or with `extend` and `remove`,
each entry a `name` and its `words`; `remove` without `words` drops the whole group:

```yaml fragment
rules:
  - rule: TD-001
    nounGroups:
      remove:
        - name: "identifier"
          words:
            - "key"
            - "label"
```
