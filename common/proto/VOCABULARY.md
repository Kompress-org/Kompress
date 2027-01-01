# Vocabulary

One meaning per word. Use these words in contracts, code and text, and pick
another word for a different concept.

| Word | Meaning |
|---|---|
| ID | Stable identity of one thing within its scope. A recreated thing has another one. |
| Number | What people read and quote, counted within one owner, such as an invoice number. |
| Revision | Counter of one thing that the server raises when it changes. |
| Version | A state somebody decided to keep, issue or publish. Its content never changes. |
| Snapshot | A captured copy of a state. |
| Fingerprint | Digest of a defined content, to compare or to verify it. |
| Token | Opaque value the server hands out and the caller only hands back. |
| Operation ID | Identity of one intended operation across its retries. |
| Lock | Prevents changes, reversible. |
| Seal | Prevents changes, irreversible. |
| Retire | Takes something out of active use. References and history stay. |
| Restore | Returns something retired to active use. Name what is restored. |
| Delete | Removes something. |
| Issue | Officially issues a document. |
| Archive | Preserves evidence in the legal archive. |
| Problem | Something a check found. Never an issue. |

## Revisions

- A revision belongs to one thing. It can rise several times in one operation,
  and the states in between need not be readable.
- `record_revision` counts the changes of a business record. Its column is called
  `row_revision`, which is also its name in the values of a record.
- `table_revision` counts the changes of a table definition, and
  `import_revision` those of the import contract. A script changes only the
  second one.
- `document_revision` is a position in the snapshots of a document, discarded
  drafts included. `draft_revision` is the position within one draft.
- A saved document template is a revision with a `template_revision_id`. A
  posting template has a `template_revision`, which covers its own record only.
- `list_revision` of a price list rises with every save by itself. It would be a
  version if somebody published it on purpose.
- `expected_…_revision` refuses a change when the thing has moved on since. A
  field that only selects what to read has no `expected_`.

## Versions

- A named record version has a `version_id` and a number within its record.
- A document has issued versions and at most one draft. The draft has a
  `prospective_version`, which nobody has received yet.
- `template_version` is the public number of a template. It is assigned when a
  document is first issued with it, and absent before.
- A report has a draft revision and published versions. A request names one of
  them, never just a number.
- Formats, calculations and programs say whose version it is, such as
  `renderer_version`.

## Reviewed operations

An operation that a person confirms after a preview carries the identity of what
they saw and the token of that preview. The server computes the token again under
the locks of the operation and refuses another one. The token covers everything
the operation does, so a counter of one part never stands in for it.

| Operation | Identity | Precondition |
|---|---|---|
| Delete a table | `table_id` | `review_token` of the deletion plan |
| Delete a document template | its revision and each generated table | `review_token` of each generated table |
| Stage an import | `table_id` | `expected_import_revision` |
| Post a template | `template_id` and the filled in values | `review_token` of the preview |
| Accept a linked record | `id` | `reviewed_revision` |
| Change the validators | the one setting of the server | `settings_token` |
| Resolve an invoice answer | the received document | `answer_token` |

A name finds a thing, and its identity decides. A missing identity is an error
and is never looked up by name instead.

A repeated operation with the same operation ID returns its first result, before
any precondition is checked.

## Links

- A link value is the record it points to and nothing else.
- Accepting the values of a linked record is an instruction with its own
  `accept_link`.
- A read link has `effective` values that count now, `accepted` values the person
  took over, and an `available_update` with other values to take over.
  `source_revision` is the record revision they were read at.

## Protection

- The state of a record is open, locked or sealed. Open says that nothing protects
  the whole record. Single columns still can be protected.
- A record can have several locks. A person adds or removes their manual lock, and
  the record can stay locked by another one.
- Unlock is reserved for switching the protection of a record off for a while.
- The server decides which actions are available and returns the resulting state.
  Clients show it and do not work it out again.
- Freeze stays with accounting balances and held values.

## Layers

- Contract types cross the network. `common::domain` has the typed values they
  are turned into, which cannot be confused with each other.
- Saved JSON, hashes, archive metadata and blueprints have types and keys of their
  own. Renaming a field of the contract must never change them.
- Names of tables, columns and script functions that users see are part of their
  data and stay.

In Slovak, Czech and Hungarian a revision is also an inspection of the books, so
texts on the screen say what happened instead.
