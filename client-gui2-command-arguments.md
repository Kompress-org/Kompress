# client-gui2: arguments the backend rejects

Audit of 2026-11-14. Each finding is a place where the frontend sends a Tauri
command something its Rust side cannot read, so the call fails with
"invalid args" or a "missing field" error.

How it was done: four codex `sol` jobs compared all 324 backend commands with
their frontend callers. Every finding below was then checked by reading both
sides. Nothing was run, so none is reproduced in the app yet.

Paths are relative to the repository root.

## A. Fails in normal use

These are the same kind of bug as the import page's `"key"` preset (fixed the
same day): the format changed on the Rust side and one frontend spot kept the
old shape.

### 1. Single-entry posting misses two fields

- Commands: `single_entry_post`, `single_entry_save_obligation`
- Backend: `common/src/proto/kompress.single_entry_accounting.rs:177` —
  `Posting` requires `conversion_evidence_id` and
  `conversion_table_definition_id`; neither has a default.
- Frontend: `client-gui2/src/lib/singleEntryDrafts.ts:185` — `newPosting`
  builds the posting without them. Sent from
  `client-gui2/src/components/modules/SingleEntryEditor.tsx:131` and `:140`.
- Fails when: saving a manually entered posting, or a new obligation that has
  an initial posting.

### 2. Validation set sends the rule source under the wrong name

- Command: `upsert_set`
- Backend: `common/src/proto/kompress.table_validation.rs:225` — `Source`
  accepts `{ "GlobalRuleName": "..." }`.
- Frontend: `client-gui2/src/pages/ValidationPage.tsx:198` — sends
  `{ globalRuleName: ... }`.
- Fails when: saving a validation set that contains reusable rules.

### 3. Pattern rules are sent incomplete

- Commands: `update_field_validation`, `upsert_rule`
- Backend: `common/src/proto/kompress.table_validation.rs:90` —
  `PatternPosition` requires `kind`, `single`, `start`, `end` and `positions`;
  `CharacterConstraint` (line 106) requires `one_of`.
- Frontend: `client-gui2/src/pages/ValidationPage.tsx:119` — each position
  carries only the fields of its own kind (for example `{ kind: 1, single }`);
  line 126 sends `one_of` only for the "one-of" constraint.
- Fails when: saving a field validation or a reusable rule that has any
  position-based pattern rule.

### 4. E-invoicing preset omits `keep_existing_tables`

- Commands: `plan_profile_blueprint_import`, `import_profile_blueprint`
- Backend: `common/src/proto/kompress.table_definition.rs:783` and `:868` —
  `keep_existing_tables` is required.
- Frontend: `client-gui2/src/features/einvoicing/EinvoicingPage.tsx:76` and
  `:78` — both calls leave it out.
- Fails when: applying an e-invoicing preset. The planning call fails first.

## B. Fails only on unusual input

The backend wants a whole number (`u32`); the frontend passes whatever
`Number(input)` gives, so a fraction such as `1.5` is rejected instead of
being caught in the form.

| Command | Field | Backend | Frontend |
| --- | --- | --- | --- |
| `execute_query` | `max_rows` | `client-gui2/src-tauri/src/commands/analytics.rs:35` | `client-gui2/src/pages/AnalyticsPage.tsx:180` (free text input, line 471) |
| `render_text_pdf` | font size, margins | `common/src/text_pdf.rs:22` | `client-gui2/src/components/invoices/TextPdfLayoutEditor.tsx:50`, `:70` |
| `register_invoice_template` | same PDF layout | `client-gui2/src-tauri/src/commands/documents.rs:145` | `client-gui2/src/components/invoices/DocumentTemplatesSection.tsx:244` |
| `save_report_draft` | dataset `max_rows` | `common/src/proto/kompress.analytics.rs:262` | `client-gui2/src/components/reporting/DatasetEditor.tsx:106` |
| `execute_report_dataset` | dataset `max_rows` | `client-gui2/src-tauri/src/commands/reporting.rs:151` | `client-gui2/src/components/reporting/ReportDesigner.tsx:151` |
| `start_pgbackrest_setup` | `retention_full` | `client-gui2/src-tauri/src/commands/backup.rs:68` | `client-gui2/src/pages/ServerPage.tsx:833` |

## Not checked

- `preview_csv`, `import_csv`: not registered and never called.
- `search_versions`, `get_table_definition`, `save_document`,
  `xml_get_mapping`, `xml_put_mapping`, `xml_delete_mapping`,
  `xml_create_tables`: a wrapper or command exists but no frontend caller was
  found, so there was nothing to compare.

## Scope

Only arguments going from the frontend to the backend were compared. What the
backend returns and how the frontend reads it was not audited. No mismatch was
found in connection management, two-factor, SSH login, permissions or
settings.
