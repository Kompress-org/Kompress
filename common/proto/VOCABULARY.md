# Vocabulary

Ten words with one meaning each. Use them in contracts, code and text, and pick
another word for a different concept.

| Word | Meaning |
|---|---|
| Revision | Increments as data changes. |
| Version | An immutable state that was explicitly named, issued or published. |
| Snapshot | An internal captured copy. |
| Lock | Prevents changes, reversible. |
| Seal | Prevents changes, irreversible. |
| Retire | Removes a record from active use. |
| Restore | Returns a retired record to active use. |
| Delete | Removes a record. |
| Issue | Officially issues a document. |
| Archive | Preserves a document in the legal archive. |

## Counters and identifiers

- A save sends back the revision it was based on: `expected_revision` for a
  record or a document, `expected_table_revision` for a table definition and
  `expected_import_revision` for an import contract.
- `row_revision` belongs to a record and `table_revision` to the definition of
  its table.
- A link saves the `revision` of the record it points to. A saved record version
  has a `version_id`.
- A document has a `revision` that advances with every saved draft. Its public
  number is `document_version`.
- A saved document template is a revision with a `template_revision_id`. Its
  public `template_version` is assigned when a document is first issued with it.
- `snapshot_id` names a stored copy, never a version the user made.

E-invoice validation reports problems, which keeps Issue for issuing documents.
