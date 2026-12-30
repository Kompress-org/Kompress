# client-gui2 ↔ server gaps

Audit date: 2026-10-25. What the server (`server/`, `common/proto`) offers that client-gui2 does not expose.

States: **MISSING** — no Tauri command; **BACKEND-ONLY** — Tauri command exists, no UI calls it; **PARTIAL** — UI exists but drops options or response fields the server supports. Evidence paths are relative to `client-gui2/` unless stated.

## Top gaps

1. XML imports: mappings, import, create tables from sample, list/inspect/revise imports — Tauri commands only, no UI.
2. Journal corrections: `CorrectJournal`, `SoftDeleteJournalLine`, `PostJournal` missing; journal view hides deleted/superseded lines and reasons.
3. Internal closing periods: `ConfigureClosingPeriod`, `ListClosingPeriods` missing.
4. Unbalanced-journal queue and `GetAccountingStatus`: backend-only; balancing suggestions unused.
5. Documents: no `FinalizeDocument`, draft/finalized state not shown; plain-text templates and `RenderTextDocument` missing (Typst hardcoded).
6. Financial reports: `first_period_id` hardcoded `"0"` (no multi-period); source rows discarded.
7. Search: text or one equality filter only; no combined filters, ranges, null checks, ordering; archived search has no UI.
8. Validation: rules/sets cannot be deleted, existing definitions not loaded, save selects every property and can overwrite unrelated settings.
9. Pricing: conversion options never sent; `CreatePricingTables` has no UI.
10. Admin: no per-user sessions/SSH keys for admins, no `SetTimezone`, no e-invoice format editor.


## TableDefinition

Evidence paths below are relative to `client-gui2/`.

| RPC | state | evidence | note |
|---|---|---|---|
| PostTableDefinition | PARTIAL | src/pages/BuilderPage.tsx:362 | Ordinary builder hardcodes Boolean ledger off; server supports ANY/ALL. |
| CreateCustomExchangeRatesTable | MISSING | none | Cannot explicitly provision the managed custom-rate table. |
| CreateInvoiceTemplateTable | MISSING | none | Automatic template-derived table creation absent; reviewed mapping through ApplyInvoiceTemplateTable exists. |
| AddTableColumns | PARTIAL | src/pages/DesignPage.tsx:919 | No Boolean ledger selection; generated aliases always empty. |
| PutTableDefinition | PARTIAL | src/pages/DesignPage.tsx:965 | Replacement/reordering supported, but new-column options omit Boolean ledgers and generated aliases. |
| GetAliasChangeHistory | PARTIAL | src-tauri/src/commands/design.rs:438; src/pages/DesignPage.tsx:3183 | Hardcodes column aliases only; omits option-alias history, column/value filters, configurable limit. |
| ResetModuleDefaults | MISSING | none | Cannot clear selected module label, required-setting, or row-display overrides. |

OK: CreateProfile, GetModuleConfiguration, SetModuleConfiguration, ApplyInvoiceTemplateTable, GetProfileTree, GetTableCatalog, ListColumnTypes, GetProfileDetails, CopyProfile, ExportProfileBlueprint, PlanProfileBlueprintImport, ImportProfileBlueprint, SetColumnPresentation, SetRowDisplayColumns, SetTableIndexes, SetColumnRequired, SetColumnUnique, SetColumnOptionAliases, SetColumnFormVisibility, DeleteTable, DeleteProfile.

## TableStructureService

| RPC | state | evidence | note |
|---|---|---|---|
| GetTableStructure | PARTIAL | src-tauri/src/commands/catalog.rs:55; src/pages/LogicPage.tsx:173 | Command accepts one table; server supports batched table introspection. |

OK: GetTableImportDescriptor.

## TableValidationService

| RPC | state | evidence | note |
|---|---|---|---|
| UpdateFieldValidation | PARTIAL | src/pages/ValidationPage.tsx:104; src-tauri/src/commands/validation.rs:44 | No mask storage-mode choice or selective field-mask editing; shared wrapper selects every property, potentially replacing unrelated settings. |
| ReplaceTableValidation | MISSING | none | No atomic whole-table replacement/removal workflow. |
| UpsertValidationRule | PARTIAL | src/pages/ValidationPage.tsx:181 | Mask storage mode unavailable; existing rule definitions are not loaded into the editor. |
| ListValidationRules | PARTIAL | src/pages/ValidationPage.tsx:65 | Retains names only; ignores IDs, descriptions, validation definitions. |
| DeleteValidationRule | MISSING | none | Cannot delete reusable rules. |
| UpsertValidationSet | PARTIAL | src/pages/ValidationPage.tsx:193 | Only ordered global-rule names; no inline validation fragments, ID references, or per-item descriptions. |
| ListValidationSets | PARTIAL | src/pages/ValidationPage.tsx:69 | Retains names only; ignores composition, descriptions, resolved validation. |
| DeleteValidationSet | MISSING | none | Cannot delete reusable sets. |
| LockFieldValidation | MISSING | none | Dedicated operation absent; locking is nevertheless exposed through UpdateFieldValidation’s `locked` field. |

OK: GetTableValidation, ApplyValidationSet.

## TableScript

OK: PostTableScript, GetTableScripts, HydrateScriptDependencies.

Hydration is reached indirectly through `src-tauri/src/commands/record_scripts.rs:37` and `src/lib/forms/useComputedScripts.ts:9`; it is covered.

## TablesData

| RPC | state | evidence | note |
|---|---|---|---|
| StageTableDataImport | PARTIAL | src-tauri/src/commands/import_workflow.rs:953; src/pages/ImportPage.tsx:270 | UI stages one destination table per import; server can stage multiple tables into one atomic import. |
| AbortTableDataImport | PARTIAL | src-tauri/src/commands/import_workflow.rs:988 | Automatic failure cleanup only; no user cancellation of an active staged import. |

OK: PostTableData, PostAccountingTableData, BeginTableDataImport, CommitTableDataImport, PutTableData, PutAccountingTableData, PutTableDataConfirmed, GetTableUpdateImpact, SaveRowVersion, DeleteTableData, GetTableData, GetTableDataVersion, GetTableDataCount, GetLastTableData, GetAdjacentTableData, GetTableDataByPosition.

## Searcher

| RPC | state | evidence | note |
|---|---|---|---|
| Search | PARTIAL | src-tauri/src/commands/search.rs:40; src/components/records/RecordSearch.tsx:248 | Drops column constraints and ordering. Archived/all-version search command exists at `search.rs:147`, but has no UI caller. |
| GetFilteredRow | PARTIAL | src-tauri/src/commands/record.rs:272; src/pages/RecordPage.tsx:1350 | Free query and offset only; constraints empty, ordering absent, current versions fixed. |
| BatchCount | PARTIAL | src-tauri/src/commands/record.rs:301; src/pages/RecordPage.tsx:416 | Exposes child counts using one exact column constraint; no general search criteria or archived/all scope. |
| Count | MISSING | none | Shared client method exists, but no Tauri command reaches it. |

## SearchHealth

OK: GetHealth.

## SearchAdmin

OK: ReindexTableChunk, ReindexTable, ReindexProfile.

## Search2

| RPC | state | evidence | note |
|---|---|---|---|
| SearchTable | PARTIAL | src-tauri/src/commands/search.rs:76; src-tauri/src/commands/search.rs:119; src/components/records/grid/RecordGridView.tsx:359 | Text search or one equality filter only. No combined filters, ranges, contains/prefix/suffix, inequalities, null checks, or selectable ordering; fixed ID ascending. |

## DocumentDataService

| RPC | state | evidence | note |
|---|---|---|---|
| RegisterDocumentTemplate | PARTIAL | src-tauri/src/commands/documents.rs:125; src/pages/DesignPage.tsx:519 | Hardcodes Typst; plain-text template registration absent. |
| ListDocumentTemplates | PARTIAL | src-tauri/src/commands/documents.rs:91; src/pages/DesignPage.tsx:423 | Hardcodes Typst and limit 500; no format/limit controls. |
| ListEnabledDocumentTemplates | PARTIAL | src/pages/PrintPage.tsx:121 | Templates feed an invoice/PDF workflow; format does not select a plain-text workflow. |
| SaveDocument | PARTIAL | src/pages/PrintPage.tsx:353 | Reachable through invoice generation; no plain-text generation workflow. |
| UpdateDocument | PARTIAL | src/pages/DocumentsPage.tsx:184 | Adjustment requires successful Typst PDF compilation first, blocking plain-text documents. |
| RenderTextDocument | MISSING | none | Cannot invoke server text rendering or obtain its renderer/hash result. |
| FinalizeDocument | MISSING | none | Cannot explicitly freeze a draft at its expected revision. |
| GetDocuments | PARTIAL | src-tauri/src/commands/documents.rs:291; src/pages/DocumentsPage.tsx:87 | Fixed limit 500; schema/template filters unavailable. Draft/finalized state and finalization time not displayed. |
| GetDocument | PARTIAL | src/pages/DocumentsPage.tsx:140 | Loads snapshot JSON, but ignores state, finalization time, and data hash. |
| GetDocumentVersion | PARTIAL | src/pages/DocumentsPage.tsx:140 | Historical snapshots reachable; lifecycle/hash metadata omitted. |
| GetDocumentTemplateVersion | PARTIAL | src/pages/DocumentsPage.tsx:205 | Uses source and renderer version for PDF compilation; ignores format and source hash. |

## Xml

| RPC | state | evidence | note |
|---|---|---|---|
| PutXmlMapping | BACKEND-ONLY | src-tauri/src/commands/xml.rs:54 | No mapping editor: namespaces, paths, directions, constants, linked values, repeats inaccessible. |
| GetXmlMapping | BACKEND-ONLY | src-tauri/src/commands/xml.rs:39 | No UI inspection of mapping definitions. |
| DeleteXmlMapping | BACKEND-ONLY | src-tauri/src/commands/xml.rs:69 | No UI deletion. |
| ImportXml | BACKEND-ONLY | src-tauri/src/commands/xml.rs:99 | API wrapper exists, but no UI caller. |
| CreateTablesFromXml | BACKEND-ONLY | src-tauri/src/commands/xml.rs:114 | No sample-driven table/mapping creation or repeat-path selection. |
| ListXmlImports | BACKEND-ONLY | src-tauri/src/commands/xml.rs:129 | No retained-import browser, revision filter, or pagination UI. |
| GetXmlImport | BACKEND-ONLY | src-tauri/src/commands/xml.rs:144 | No UI retrieval of retained XML and import diagnostics. |
| ReviseXmlImport | BACKEND-ONLY | src-tauri/src/commands/xml.rs:159 | Cannot acknowledge/revise partial or rejected imports. |

OK: ListXmlMappings, ExportXml.

### Top gaps

- XML import lifecycle is unreachable: import files, inspect partial/rejected results, retrieve originals, mark revised.
- Document finalization is missing; existing screens also hide draft/finalized state and finalization timestamps.
- Plain-text documents lack registration, generation, rendering, and usable adjustment workflows.
- Search lacks structured filters and selectable ordering; archived/all-version search has no UI caller.
- XML mapping creation/editing and sample-driven table creation exist only in Tauri.
- Validation editing cannot preserve selected properties through field masks or configure formatted mask storage; reusable definitions cannot be inspected/deleted fully.
- Ordinary table editors omit Boolean ledgers; appended columns cannot receive generated aliases during creation.
- Administrative recovery/configuration gaps: no custom-rate table provisioning, module-default reset, or option-alias history.

## AuthService

| RPC | state | evidence | note |
|---|---|---|---|
| SetTimezone | MISSING | none | Server can update the authenticated user’s timezone; desktop only supplies it during registration. |

OK: GetServerIdentity, Register, Login, ChangePassword, GetAuthorization, Logout, RevokeUserSessions, ListRoles, AddRole, RemoveRole, GrantPermission, RevokePermission, ListRolePermissions, ListGrantableObjects, ListInternalErrors, GetInternalError, AssignUserRole, ResetUserPassword, ListUsers.

Non-RPC: server records authentication/security events in `auth_events` (`server/src/auth/audit.rs:180`); no dedicated desktop audit viewer or scoped RPC exposes that history.

Passkeys: no passkey/WebAuthn implementation or contract found in the current server/proto sources; no server feature to classify as a desktop gap.

## TwoFactorAuth

| RPC | state | evidence | note |
|---|---|---|---|
| BeginSetup | PARTIAL | `client-gui2/src/features/two_factor/AuthenticatorPanel.tsx:80` | Shows QR and secret; ignores setup expiration and does not expose `otpauth_uri` directly. |

OK: GetStatus, ConfirmSetup, CancelSetup, Disable, RegenerateRecoveryCodes, CompleteLogin, CancelLogin, GetSecuritySettings, SetSecuritySettings, RevokeOtherSessions, VerifySensitiveAction.

## SshAuth

| RPC | state | evidence | note |
|---|---|---|---|
| List | PARTIAL | `client-gui2/src-tauri/src/ssh_auth/mod.rs:63`; `client-gui2/src/features/ssh_auth/SshKeysPanel.tsx:32` | Backend accepts another user’s ID; UI lists only own keys. `created_at` and `last_used_at` are omitted from the frontend type/display. |
| Remove | PARTIAL | `client-gui2/src-tauri/src/ssh_auth/mod.rs:74`; `client-gui2/src/features/ssh_auth/SshKeysPanel.tsx:62` | Backend supports removing another user’s key; UI only removes own keys. Current-session revocation is handled. |

OK: BeginLogin, BeginRegistration, Finish, Cancel.

## ConnectionManagement

| RPC | state | evidence | note |
|---|---|---|---|
| ListSessions | PARTIAL | `client-gui2/src-tauri/src/connection_management/mod.rs:651`; `client-gui2/src/features/connection_management/DevicesPanel.tsx:28` | Backend accepts another user’s ID; UI always selects self. Session kind, client version and creation time are not displayed. |
| RevokeSession | PARTIAL | `client-gui2/src-tauri/src/connection_management/mod.rs:665`; `client-gui2/src/features/connection_management/DevicesPanel.tsx:44` | Server permits individual revocation for lower-ranked users; UI offers only own sessions. Admin-wide user revocation exists separately. |

OK: RefreshSession, RevokeAllSessions, TouchSession.

## BackupService / database administration

| RPC | state | evidence | note |
|---|---|---|---|
| StartBackup | PARTIAL | `client-gui2/src/pages/ServerPage.tsx:704`; `client-gui2/src/pages/ServerPage.tsx:147` | Full/diff/incremental supported; operation start/finish timestamps are not displayed. |
| StartCheck | PARTIAL | `client-gui2/src/pages/ServerPage.tsx:725`; `client-gui2/src/pages/ServerPage.tsx:147` | Operation timestamps omitted. |
| StartDump | PARTIAL | `client-gui2/src/pages/ServerPage.tsx:895`; `client-gui2/src/pages/ServerPage.tsx:147` | Artifact path/hash shown; operation timestamps omitted. |
| StartPgBackRestSetup | PARTIAL | `client-gui2/src/pages/ServerPage.tsx:684`; `client-gui2/src/pages/ServerPage.tsx:147` | Configuration options exposed; operation timestamps omitted. |
| GetOperationStatus | PARTIAL | `client-gui2/src/pages/ServerPage.tsx:357`; `client-gui2/src/pages/ServerPage.tsx:89` | Tauri preserves `started_at`/`finished_at`; UI operation type and card ignore both. |
| ListDatabaseDumps | PARTIAL | `client-gui2/src/pages/ServerPage.tsx:251`; `client-gui2/src/pages/ServerPage.tsx:934` | Shows filename, size, permissions, owner and readability; ignores `modified_at`. |

OK: GetBackupInfo, DisablePgBackRest, ListDatabases, CreateDatabase, RunDatabaseMigrations, RestoreDatabase.

## Companies

| RPC | state | evidence | note |
|---|---|---|---|
| SearchCompanies | PARTIAL | `client-gui2/src-tauri/src/commands/search.rs:213`; `client-gui2/src/components/records/CompanyInput.tsx:47` | No user-selectable `registry_lookup`: desktop automatically queries registries directly, then uses server fallback. Server’s saved-only mode cannot be selected independently. |

OK: SelectCompany.

Non-RPC: both company directories, registry-unavailable feedback and changed-preview reconfirmation are exposed. Capability module configuration is reachable through `client-gui2/src/components/modules/ModuleSettings.tsx:37`; no separate scoped capability service.

### Top gaps

- Administrators cannot inspect or selectively revoke another user’s device sessions; only revoke all sessions.
- Administrators cannot inspect or remove another user’s SSH keys despite backend support.
- Existing users cannot update their server-stored timezone.
- Authentication/security audit history is recorded server-side but has no dedicated desktop viewer or scoped retrieval RPC.
- SSH key creation and last-use timestamps are hidden, limiting credential review.
- Company search cannot be restricted to saved records; desktop initiates external registry lookup automatically.
- Backup operation timestamps and dump modification dates are hidden, limiting freshness/duration assessment.
- TOTP setup expiry is not shown, leaving users unaware when the displayed setup expires.

## Accounting

Evidence paths are relative to `client-gui2/`.

| RPC | state | evidence | note |
|---|---|---|---|
| EnsureAccount | MISSING | none | No direct account-path creation command, including denomination selection. |
| PostJournal | MISSING | none | No direct journal creation/append RPC; table-based posting is available separately. |
| GetJournal | PARTIAL | src-tauri/src/commands/accounting.rs:53; src/lib/forms/journalPreview.ts:86 | Command cannot request `include_deleted`; normalization removes deleted lines and drops correction reasons, supersession links, correction actors and timestamps. |
| GetAccountingStatus | BACKEND-ONLY | src-tauri/src/commands/accounting.rs:129 | API wrapper exists; no UI caller for profile-wide balanced/unbalanced counts. |
| ListUnbalancedJournals | BACKEND-ONLY | src-tauri/src/commands/accounting.rs:141 | UI filters searched journals instead; dedicated oldest-first queue, currency filter and suggested balancing side/amount are unused. |
| SoftDeleteJournalLine | MISSING | none | No RPC command for audited line deletion. |
| CorrectJournal | MISSING | none | No atomic replacement workflow, including corrections to closed balanced journals. |
| ConfigureClosingPeriod | MISSING | none | Cannot configure internal monthly/partial closing periods. |
| ListClosingPeriods | MISSING | none | Internal closing periods cannot be browsed or selected for lifecycle actions. |

OK: CloseJournal, ReopenJournal, SearchJournals, ConfigureAccountingPeriod, CloseAccountingPeriod, ReopenAccountingPeriod, ApproveProfile, GetProfileApproval, GetAccountingPeriod, ListAccountingPeriods, ListPeriodBalances, GetTrialBalance, ListCarryForward.

## FinancialReports

OK: PreviewFinancialReports, FinalizeFinancialReports, GetFinancialReport, ListFinancialReports.

## SingleEntryAccounting

| RPC | state | evidence | note |
|---|---|---|---|
| GetWorkspace | PARTIAL | src/components/accounting/SingleEntryWorkspace.tsx:117; src/components/accounting/SingleEntryWorkspace.tsx:204 | Only latest inventory count is displayed; posting rows omit exchange-rate evidence and reversal/closing relationship IDs. |
| ExecuteBatch | BACKEND-ONLY | src-tauri/src/commands/single_entry_accounting.rs:461; src/api/tauri.ts:308 | No UI caller for submitting a batch of posting, obligation and reversal commands. |

OK: SaveSettings, SaveComparatives, OpenPeriod, SaveCashAccount, SaveCategory, SaveBookClass, SaveRevaluationRule, SaveFormLine, Post, Reverse, Revalue, SaveObligation, SaveRegisterItem, GetStatements, ClosePeriod, ReopenPeriod, GetTableWorkflow, SaveTableWorkflow, GetBookSummary, GetClosingChecklist, SaveInventoryCount.

## PostingTemplates

OK: DescribePostingTemplate, PreviewPostingTemplate, ApplyPostingTemplate.

## BankReconciliation

| RPC | state | evidence | note |
|---|---|---|---|
| GetStatement | PARTIAL | src/pages/BankReconciliationPage.tsx:279 | Statement detail renders audit history only; returned statement metadata, entries and matches have no statement-detail view. Entries/matches remain accessible through account review. |
| ConfirmMatch | BACKEND-ONLY | src-tauri/src/commands/bank_reconciliation.rs:197 | UI uses ResolveTransaction instead; matching capability is substantially covered there. |
| Reconcile | BACKEND-ONLY | src-tauri/src/commands/bank_reconciliation.rs:245 | ReviewAccount supplies reconciliation automatically; UI cannot choose an explicit `through_date`. |
| SuggestMatches | PARTIAL | src/components/modules/BankTransactionReview.tsx:36 | Candidates are used, but response `ambiguous` is ignored. |

OK: GetWorkspace, SaveConfiguration, PreviewImport, CommitImport, GetSourceFile, UndoMatch, ReviewAccount, ResolveTransaction.

## ExchangeRateService

| RPC | state | evidence | note |
|---|---|---|---|
| PreviewDirectConversion | PARTIAL | src/components/modules/ConversionPreview.tsx:41 | Request selections exposed; result omits rounding method, applied source/date-rule fields and typed provenance fields, while offering provider evidence JSON. |
| ListConversionEvidence | PARTIAL | src/pages/RatesPage.tsx:473 | Fetches first 50 only; shows `has_more` notice without requesting `before_evidence_id`. Audit display also omits selecting user and rounding method. |

OK: ListRateSources, GetProfileExchangeRateSettings.

## EcbService

| RPC | state | evidence | note |
|---|---|---|---|
| GetEcbPipelineStatus | PARTIAL | src/pages/RatesPage.tsx:141 | Overall status and batches exposed; `currency_coverage` and `latest_verifiable_date` are not displayed. |

## Other scoped server behavior

| capability | state | evidence | note |
|---|---|---|---|
| Boolean ledger configuration | PARTIAL | src/pages/BuilderPage.tsx:362; src/pages/DesignPage.tsx:919; src/components/invoices/InvoiceTemplateMappingEditor.tsx:475 | Server supports ANY/ALL aggregation and contribution reversal. Invoice mapping exposes the operator; general table creation/design omits it or forces zero. |
| Boolean-ledger blueprint editing | PARTIAL | src/lib/blueprintDraft.ts:191 | Draft conversion explicitly rejects nonzero `boolean_ledger`, limiting editing of server-supported definitions. |

### Top gaps

- Add atomic journal correction and deleted/superseded-line history, with reasons, actors and conversion evidence.
- Expose internal closing periods so users can freeze and reopen portions of a financial year.
- Expose the dedicated unbalanced-journal queue, balancing suggestions and profile-wide status.
- Add direct journal creation/append and explicit account-denomination creation.
- Add conversion-history pagination so evidence older than 50 records remains accessible.
- Allow reconciliation through a user-selected date.
- Show historical inventory counts and single-entry posting rate evidence.
- Expose Boolean ANY/ALL ledger configuration consistently in table design and blueprint editing.

## Einvoicing

The manual workflow uses `ListPreparedInvoices`, `PreviewOutgoingInvoice`,
`IssueOutgoingInvoice`, `ListIssuedInvoices`, `GetIssuedInvoice` and
`MarkInvoiceSent`. See `src/modules/einvoicing/outgoing/` and
`src-tauri/src/commands/einvoicing.rs`. The user delivers the invoice
separately. The desktop has no outgoing submission, provider validation,
customer lookup or sandbox upload action. Ordinary Documents can use the
same invoice rows without closing the invoice or the order.

| RPC | state | evidence (client-gui2) | note |
|---|---|---|---|
| PutFormat | MISSING | none | The server lets superadmins manage formats. The desktop has no format editor. |
| GetFormat | MISSING | none | No individual format lookup. ListFormats provides an alternative data path. |
| DeleteFormat | MISSING | none | No format deletion. |
| ListFormats | PARTIAL | src/modules/einvoicing/postman/ChannelEditor.tsx | The selector shows only format names. Descriptions, root elements and namespaces are hidden. |
| DeleteChannel | MISSING | src-tauri/src/commands/einvoicing.rs | The desktop manages the active connection with PutChannel. |
| ListDeliveries | PARTIAL | src/modules/einvoicing/outgoing/History.tsx, src/modules/einvoicing/DeliveryRecovery.tsx | History filters by channel. The request keeps record_id at zero. Recovery shows the document hash. |
| GetReceivedDocument | PARTIAL | src-tauri/src/commands/einvoicing.rs, src/modules/einvoicing/received/page/SupportDetails.tsx | The command returns XML or evidence. The inbox supplies the displayed identifiers separately. |

The desktop also uses `PutChannel`, `ListChannels`, `TestChannel`, `ReceiveDocuments`,
`ListReceivedDocuments`, `ListProviders` and `ListPresets`.

## Eshop

| RPC | state | evidence (client-gui2) | note |
|---|---|---|---|
| GetWorkspace | PARTIAL | src/features/eshop/EshopPage.tsx:51,115,200 | Persistent `last_error` hidden; resource keys, create/delete capabilities, field kinds/nullability omitted from resource inspection. |
| Publish | PARTIAL | src/features/eshop/EshopPage.tsx:139 | Always passes empty `row_ids`; cannot publish selected records. |
| UploadImage | PARTIAL | src/features/eshop/EshopPage.tsx:179 | Shows filename only; returned image URL unused. |

OK: ConfigureConnection, CreateTables, Synchronize, RefreshTable, Resolve, OrderAction, WatchSync.

## Sales

| RPC | state | evidence (client-gui2) | note |
|---|---|---|---|

OK: GetSetup.

Server workflow guards are reached through ordinary record writes: draft-only editing/deletion and line locking after progression. UI provides state transitions and configuration-table access (`src/features/sales/SalesRecordTools.tsx:62`; `src/features/sales/SalesPage.tsx:60`). No additional confirmed gap.

## Pricing

| RPC | state | evidence (client-gui2) | note |
|---|---|---|---|
| CreatePricingTables | BACKEND-ONLY | src-tauri/src/commands/pricing.rs:186; src/api/tauri.ts:281 | Command and wrapper exist; no UI caller for starter entry/assignment tables. |
| PreviewPricing | PARTIAL | src/hooks/useRecordPricing.ts:52 | UI never supplies per-binding currency conversion options; wrapper defaults to `[]`. Conversion method also hidden. |
| PostPricedRecord | PARTIAL | src-tauri/src/commands/record.rs:491; src/lib/forms/pricingState.ts:72 | Record creation reaches RPC; pricing choices always use null conversion options. |
| PutPricedRecord | PARTIAL | src-tauri/src/commands/record.rs:582; src/hooks/useRecordPricing.ts:96 | Record update reaches RPC; same missing pricing conversion controls. |
| GetPricingHistory | PARTIAL | src/components/records/PriceFieldTools.tsx:88 | History paginates, but hides `selected_by`, `previous_decision_id` and conversion method. |

OK: GetPricingSetup.

## Inventory valuation

| RPC | state | evidence (client-gui2) | note |
|---|---|---|---|
| PreviewOperation | PARTIAL | src/pages/InventoryPage.tsx:217,230 | One pool/receipt and one cost portion per request; no batch acceptance, mixed final/provisional portions or separate estimate reason. |
| GetOperation | PARTIAL | src/pages/InventoryPage.tsx:342,350 | Review omits accounting business date and posting delta; displays carrying delta instead. |

OK: GetWorkspace, RefreshInventory, CreatePool, ApplyOperation, CancelOperation, GetPosition, AdoptLocation.

The actual server handler rejects PreviewOperation kinds other than AcceptCosts (`server/src/modules/inventory_valuation/grpc.rs:100`). Manual movements/corrections advertised by the proto are therefore not counted as frontend gaps; document workflows handle them.

## Legal archive

| RPC | state | evidence (client-gui2) | note |
|---|---|---|---|
| StoreFile | PARTIAL | src/features/legal_archive/ArchivePage.tsx:52 | File picker supplies filename/inferred MIME only; no custom title, MIME, search text, source-record association or metadata entry. |
| StoreDocument | PARTIAL | src/pages/DocumentsPage.tsx:229 | Reachable through PDF-save toast; no plain-text archive flow or custom archive title. |
| StoreXml | BACKEND-ONLY | src-tauri/src/commands/legal_archive.rs:61; src/features/legal_archive/api.ts:13 | No UI caller to archive a mapped record directly as XML. |
| GetEntry | PARTIAL | src/features/legal_archive/ArchivePage.tsx:94 | Content export and hash available; metadata, archived-by identity, byte size and detailed provenance hidden. |
| ListEntries | PARTIAL | src/features/legal_archive/ArchivePage.tsx:45 | Kind and pagination available; source-record filter never supplied. Text filter searches loaded entries only. |

OK: none.

## Documents text / Typst

No separate proto services in these module directories; shared document behavior exposes these gaps:

| Capability | state | evidence (client-gui2) | note |
|---|---|---|---|
| Plain-text template registration/listing | PARTIAL | src-tauri/src/commands/documents.rs:87,117 | Shared commands hardcode Typst; server text templates support fields and nested collections. |
| Plain-text rendering | MISSING | none | No Tauri call to RenderTextDocument. |
| Format-aware document preview/export | PARTIAL | src/pages/DocumentsPage.tsx:201,209 | Always compiles template source as Typst/PDF; no text render/export branch. |

### Top gaps

- Expose pricing conversion choices so foreign-currency prices can use the server’s supported conversion options.
- Add plain-text template registration, rendering, export and archiving.
- Expose direct XML archiving; StoreXml currently has no UI caller.
- Let superadmins edit e-invoice format names, descriptions, XML root elements and namespaces.
- Allow scanned/uploaded archive files to link to business records and carry searchable text.
- Show archive provenance and support filtering entries by source record.
- Add batch inventory cost acceptance and multiple cost portions.
- Connect pricing starter-table creation to the setup UI.

## Analytics — AnalyticsService

| RPC | state | evidence | note |
|---|---|---|---|
| ExecuteAnalyticsQuery | PARTIAL | client-gui2/src/pages/AnalyticsPage.tsx:191 | Executes SQL with row cap and completion statistics, but reduces result columns to names and cells to text; result `data_type` and column currency metadata are not displayed. Tauri collects the entire stream before showing results. |

OK: GetAnalyticsCatalog.

## Reporting — ReportingService

| RPC | state | evidence | note |
|---|---|---|---|
| GetAsset | PARTIAL | client-gui2/src/components/reporting/ReportDesigner.tsx:123; client-gui2/src/api/tauri.ts:473 | UI reads drafts/latest publications; no caller selects `ReadMode.Version`. History offers restoration rather than historical inspection. |
| Validate | BACKEND-ONLY | client-gui2/src-tauri/src/commands/reporting.rs:50; client-gui2/src/api/tauri.ts:475 | Wrapper exists, but no UI calls `validateReport`. Publication validates implicitly. |
| DeleteAsset | PARTIAL | client-gui2/src/pages/ReportsPage.tsx:125,141 | Delete actions belong to the library filtered to dashboards. Standalone datasets can be selected in the designer, but have no delete action. |
| ExecuteDataset | PARTIAL | client-gui2/src/components/reporting/useReportResults.ts:15; client-gui2/src/components/reporting/ReportPanelView.tsx:102 | Dashboard execution, previews, exports and drilling are wired. Standalone published datasets lack a viewer entry in the library; result elapsed time is not shown. Streaming is buffered by Tauri. |
| SavePersonalView | PARTIAL | client-gui2/src/components/reporting/DashboardViewer.tsx:183,306 | Personal layout supports visibility, ordering and widths 4/6/12; server accepts widths 1–12 and heights 160–1200. No personal height control. |

OK: ListAssets, SaveDraft, Publish, ListVersions, RestoreDraft, SetArchived, GetPersonalViews, DeletePersonalView.

The designer’s full-definition JSON editor exposes advanced definition fields; lack of a dedicated form alone is not counted as a gap (`client-gui2/src/components/reporting/ReportDesigner.tsx:193`).

## Financial reports — FinancialReports

| RPC | state | evidence | note |
|---|---|---|---|
| PreviewFinancialReports | PARTIAL | client-gui2/src/components/accounting/FinancialReports.tsx:70,96 | Always sends `first_period_id: "0"`; server supports consecutive-period reports. Parser discards detailed `source.rows`. |
| FinalizeFinancialReports | PARTIAL | client-gui2/src/components/accounting/FinancialReports.tsx:70,158 | Same single-period restriction; returned source detail is discarded. |
| GetFinancialReport | PARTIAL | client-gui2/src/components/accounting/FinancialReports.tsx:144; client-gui2/src/lib/financialReports.ts:75 | Saved results and period-change warnings appear, but source rows—including classifications, denomination currencies and excluded closing movements—are discarded. Calculation version is parsed but not displayed. |
| ListFinancialReports | PARTIAL | client-gui2/src/components/accounting/FinancialReports.tsx:130,282 | History and cursor pagination work; response `calculation_version` is not displayed. |

OK: none.

## App, CLI and whole-service sweep

| Registered service | state | evidence | note |
|---|---|---|---|
| gRPC reflection | MISSING | none | Registered at `server/src/app/bootstrap.rs:262`; desktop has no reflection consumer. Developer tooling, not an end-user gap. |

No whole-business-service gaps found across registrations in `server/src/app/bootstrap.rs:174–262`, including conditional Searcher and Eshop services. Client usage includes shared `kompress-app` implementations.

The CLI provides server/database administration and ECB maintenance (`server/src/cli/mod.rs:4`); no separate end-user feature gap identified.

### Top gaps

- Multi-period financial reports: frontend hardcodes `first_period_id = 0`, preventing consecutive-period preview and saved snapshots.
- Financial-report audit detail: client discards source rows, including classifications and excluded technical-closing movements.
- Historical report inspection: server supports reading a specific version; UI only lists versions and restores them into the draft.
- Standalone dataset deletion: server supports it, but desktop delete controls only expose dashboards.
- Standalone published datasets lack a library viewer; users must enter the designer/preview workflow.
- Explicit report validation is backend-only; users cannot invoke the available validation RPC independently.
- Personal layouts cannot change panel heights or choose the full supported width range.
- Analytics/report results are buffered before display; raw analytics also hides returned column types.
