//! Static, source-verified guidance. Authorization belongs to the server guards.
pub mod data;
use crate::types::*;
use serde::{Deserialize, Serialize};
use std::collections::{HashSet, VecDeque};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    content = "value",
    rename_all = "snake_case",
    deny_unknown_fields
)]
/// Necessary minimum for showing guidance; the server still authorizes the action itself.
/// Runtime-selected targets require their own permission before the action can succeed.
pub enum Requirement {
    AnyTable(PermissionAction),
    StructuralRole,
    Superadmin,
    Authenticated,
    Area(StructArea),
    Journal(PermissionAction),
    Table {
        table: UserText,
        action: PermissionAction,
    },
    Module(ModuleId),
    AnyOf(Vec<Requirement>),
    AllOf(Vec<Requirement>),
}
/// Adapter implementations call existing RBAC guards. No local role matrix.
/// Empty AnyOf and AllOf are deliberately denied.
pub fn evaluate(requirement: &Requirement, leaf: &impl Fn(&Requirement) -> bool) -> bool {
    match requirement {
        Requirement::AnyOf(items) => !items.is_empty() && items.iter().any(|r| evaluate(r, leaf)),
        Requirement::AllOf(items) => !items.is_empty() && items.iter().all(|r| evaluate(r, leaf)),
        Requirement::AnyTable(_)
        | Requirement::StructuralRole
        | Requirement::Superadmin
        | Requirement::Authenticated
        | Requirement::Area(_)
        | Requirement::Journal(_)
        | Requirement::Table { .. }
        | Requirement::Module(_) => leaf(requirement),
    }
}
#[derive(Clone, Debug, Eq, PartialEq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schemas", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct DestinationRef {
    pub id: DestinationId,
    /// Required only for table-specific destinations; must be authorized independently.
    pub table: Option<UserText>,
}
#[derive(Clone, Debug)]
pub struct Destination {
    pub destination: DestinationRef,
    pub page: PageKind,
    pub label_key: FluentKey,
    /// Exact client locale values; never resolved from caller-provided text.
    pub labels: DestinationLabels,
    pub clients: Vec<ClientKind>,
    pub requirement: Requirement,
}
#[derive(Clone, Copy, Debug)]
pub struct DestinationLabels {
    pub en: &'static str,
    pub sk: &'static str,
    pub cs: &'static str,
}
impl DestinationLabels {
    pub const fn get(self, language: Language) -> &'static str {
        match language {
            Language::English => self.en,
            Language::Slovak => self.sk,
            Language::Czech => self.cs,
        }
    }
}
/// Curated help is static content. The server filters its requirement before projection.
#[derive(Clone, Debug)]
pub struct CuratedHelp {
    pub id: HelpTopicId,
    pub title_key: FluentKey,
    pub text: &'static str,
    pub requirement: Requirement,
    pub destination: Option<DestinationRef>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    content = "value",
    rename_all = "snake_case",
    deny_unknown_fields
)]
pub enum StepKind {
    Action(ActionId),
    Command(CommandAlias),
    Nav(GuiRoute),
    Instruction {
        id: InstructionId,
        /// Curated static catalog text only; never interpolate app state.
        text: String,
    },
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Step {
    pub kind: StepKind,
    /// Filled by the client using current configuration. Server leaves this empty.
    pub keys: Vec<String>,
    /// How a person opens a GUI route, in their language. Filled by the client.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub open: Option<GuiOpen>,
    /// Words to type after pressing `keys`, then Enter. Filled by the client.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub typed: Vec<String>,
}
/// Ways to open a GUI page. There is no address bar, so a route path is useless to a person.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GuiOpen {
    pub sidebar_group: Option<String>,
    pub sidebar_label: Option<String>,
    /// Keys that show or hide the sidebar.
    pub sidebar_keys: Vec<String>,
    /// Typed into the command palette, then Enter.
    pub palette_label: Option<String>,
    /// Empty when the palette key does something else on this page: use the button.
    pub palette_keys: Vec<String>,
    pub palette_button: Option<String>,
    /// A button on the page the user is on.
    pub button_label: Option<String>,
}
#[derive(Clone, Copy, Debug)]
pub struct GuiLabel {
    pub key: &'static str,
    pub labels: DestinationLabels,
}
#[derive(Clone, Copy, Debug)]
pub struct GuiEntry {
    pub sidebar_group: Option<GuiLabel>,
    pub sidebar: Option<GuiLabel>,
    pub palette: Option<GuiLabel>,
    pub button: Option<GuiLabel>,
}
#[derive(Clone, Debug)]
pub struct Edge {
    pub from: DestinationRef,
    pub to: DestinationRef,
    pub client: ClientKind,
    pub step: StepKind,
    /// Static control context shown before the configured action key.
    pub instruction: Option<InstructionId>,
    /// Static text for what to do after the key, such as choosing in a list it opened.
    pub then: Option<InstructionId>,
    pub requirement: Requirement,
}
#[derive(Clone, Debug)]
pub struct Workflow {
    pub id: WorkflowId,
    pub variants: Vec<WorkflowVariant>,
    pub requirement: Requirement,
    pub confirmations: Vec<ConfirmationId>,
    pub effects: Vec<EffectId>,
    pub blockers: Vec<crate::protocol::BlockReason>,
}
#[derive(Clone, Debug)]
pub struct WorkflowVariant {
    pub client: ClientKind,
    pub preconditions: Vec<PreconditionId>,
    pub steps: Vec<StepKind>,
}
#[derive(Clone, Debug, Default)]
pub struct Catalog {
    pub destinations: Vec<Destination>,
    pub edges: Vec<Edge>,
    pub workflows: Vec<Workflow>,
}
impl Catalog {
    /// Missing clients and denied tasks deliberately share the same response.
    pub fn how_to(&self, id: WorkflowId, client: ClientKind, permitted: impl Fn(&Requirement) -> bool) -> crate::protocol::WorkflowHelp {
        let Some(workflow) = self.workflows.iter().find(|w| w.id == id) else {
            return crate::protocol::WorkflowHelp::unavailable();
        };
        let Some(variant) = workflow.variants.iter().find(|v| v.client == client) else {
            return crate::protocol::WorkflowHelp::unavailable();
        };
        if !evaluate(&workflow.requirement, &permitted) {
            return crate::protocol::WorkflowHelp::unavailable();
        }
        crate::protocol::WorkflowHelp {
            available: true,
            steps: variant.steps.iter().cloned().map(|kind| Step { kind, keys: Vec::new(), open: None, typed: Vec::new() }).collect(),
            preconditions: variant.preconditions.clone(),
            confirmations: workflow.confirmations.clone(),
            effects: workflow.effects.clone(),
            blockers: workflow.blockers.iter().cloned().chain(variant.preconditions.iter().map(|id| crate::protocol::BlockReason {
                kind: BlockReasonKind::Precondition, precondition: Some(*id), module: None,
                required_permission: None, remediation: None,
            })).collect(),
        }
    }
    /// Searches only permitted nodes and edges, including the origin and target.
    /// An absent mapping, blocked origin, and unreachable target all return None.
    pub fn route(
        &self,
        from: &DestinationRef,
        to: &DestinationRef,
        client: ClientKind,
        permitted: impl Fn(&Requirement) -> bool,
    ) -> Option<Vec<StepKind>> {
        let allowed = |id: &DestinationRef| {
            let mut matches = self
                .destinations
                .iter()
                .filter(|d| &d.destination == id && d.clients.contains(&client));
            let first = matches.next();
            first.is_some_and(|d| evaluate(&d.requirement, &permitted)) && matches.next().is_none()
        };
        if !from.valid() || !to.valid() || !allowed(from) || !allowed(to) {
            return None;
        }
        let mut visited = HashSet::from([from.clone()]);
        let mut queue = VecDeque::from([(from.clone(), Vec::new())]);
        while let Some((current, path)) = queue.pop_front() {
            if &current == to {
                return Some(path);
            }
            for edge in self
                .edges
                .iter()
                .filter(|e| e.from == current && e.client == client)
            {
                if allowed(&edge.to)
                    && evaluate(&edge.requirement, &permitted)
                    && visited.insert(edge.to.clone())
                {
                    let mut next = path.clone();
                    if let Some(id) = edge.instruction {
                        next.push(StepKind::instruction(id));
                    }
                    next.push(edge.step.clone());
                    if let Some(id) = edge.then {
                        next.push(StepKind::instruction(id));
                    }
                    queue.push_back((edge.to.clone(), next));
                }
            }
        }
        None
    }
    pub fn route_from_page(
        &self,
        page: PageKind,
        table: Option<&UserText>,
        to: &DestinationRef,
        client: ClientKind,
        permitted: impl Fn(&Requirement) -> bool,
    ) -> Option<Vec<StepKind>> {
        self.destinations
            .iter()
            .filter(|d| d.page == page && d.destination.table.as_ref() == table)
            .filter_map(|d| self.route(&d.destination, to, client, &permitted))
            .min_by_key(Vec::len)
    }
    /// Match only trusted static labels and already-authorized table metadata.
    /// Never return, log, or interpolate an unmatched query.
    pub fn search(
        &self,
        query: &str,
        client: ClientKind,
        permitted: impl Fn(&Requirement) -> bool,
    ) -> Vec<&Destination> {
        if query.len() > 512 {
            return Vec::new();
        }
        let words = search_words(query);
        self.destinations
            .iter()
            .filter(|d| d.clients.contains(&client) && evaluate(&d.requirement, &permitted))
            .filter(|d| {
                let table = d.destination.table.as_ref().map_or("", |t| t.as_str());
                let haystack = fold(&format!(
                    "{} {} {} {} {table}",
                    d.destination.id.as_str().replace('_', " "),
                    d.labels.en,
                    d.labels.sk,
                    d.labels.cs,
                ));
                words.iter().all(|word| haystack.contains(word.as_str()))
            })
            .collect()
    }
}

/// Lowercase, without Slovak and Czech accents: people often type without them.
pub fn fold(text: &str) -> String {
    text.to_lowercase()
        .chars()
        .map(|c| match c {
            'á' | 'ä' => 'a',
            'č' => 'c',
            'ď' => 'd',
            'é' | 'ě' => 'e',
            'í' => 'i',
            'ĺ' | 'ľ' => 'l',
            'ň' => 'n',
            'ó' | 'ô' => 'o',
            'ŕ' | 'ř' => 'r',
            'š' => 's',
            'ť' => 't',
            'ú' | 'ů' => 'u',
            'ý' => 'y',
            'ž' => 'z',
            other => other,
        })
        .collect()
}

/// An empty query has no words, so it matches every destination the user may open.
pub fn search_words(query: &str) -> Vec<String> {
    fold(query).split_whitespace().map(str::to_string).collect()
}

impl DestinationRef {
    pub fn valid(&self) -> bool {
        let table_required = match self.id {
            DestinationId::Table => true,
            DestinationId::Intro
            | DestinationId::Accounting
            | DestinationId::Admin
            | DestinationId::Security
            | DestinationId::TableDefinition
            | DestinationId::Validation
            | DestinationId::Scripts
            | DestinationId::Roles
            | DestinationId::Users
            | DestinationId::Profiles
            | DestinationId::Modules
            | DestinationId::Diagnostics
            | DestinationId::Import
            | DestinationId::Export
            | DestinationId::Welcome
            | DestinationId::Connections
            | DestinationId::Auth
            | DestinationId::Login
            | DestinationId::Register
            | DestinationId::ChangePassword
            | DestinationId::SshAuth
            | DestinationId::NonAdmin
            | DestinationId::Print
            | DestinationId::PrintPreview
            | DestinationId::AddValidation
            | DestinationId::AddValidationSet
            | DestinationId::AddValidationRule
            | DestinationId::AddValidationRulePicker
            | DestinationId::AddLogic
            | DestinationId::AddTable
            | DestinationId::Preview
            | DestinationId::Home
            | DestinationId::Tables
            | DestinationId::DataEntrySettings
            | DestinationId::KeybindingDiagnostics
            | DestinationId::Settings
            | DestinationId::Documents
            | DestinationId::History
            | DestinationId::Permissions
            | DestinationId::PostingTemplates
            | DestinationId::TableSettings
            | DestinationId::ProfileSettings
            | DestinationId::CreateTable
            | DestinationId::Logic
            | DestinationId::ExchangeRates
            | DestinationId::Sales
            | DestinationId::Eshop
            | DestinationId::BankReconciliation
            | DestinationId::Pricing
            | DestinationId::Einvoicing
            | DestinationId::LegalArchive
            | DestinationId::Inventory
            | DestinationId::Errors
            | DestinationId::Analytics
            | DestinationId::Server => false,
        };
        (table_required == self.table.is_some())
            && self.table.as_ref().is_none_or(|t| !t.as_str().is_empty())
    }
}
impl InstructionId {
    /// Steps that ask the user to move focus between controls, so they get those keys.
    pub const fn moves_focus(self) -> bool {
        matches!(
            self,
            Self::OpenAdmin
                | Self::OpenAuth
                | Self::OpenLogin
                | Self::OpenRegister
                | Self::OpenChangePassword
                | Self::OpenSshKeys
                | Self::OpenSecurity
                | Self::OpenConnections
                | Self::OpenAddLogic
                | Self::OpenAddValidation
                | Self::OpenAddTable
                | Self::OpenAddRules
                | Self::OpenImport
                | Self::OpenExport
                | Self::OpenValidationRule
                | Self::OpenDocuments
                | Self::OpenCancel
                | Self::OpenReturn
        )
    }
    pub const fn text(self) -> &'static str {
        match self {
            // client-gui2/src/pages/RecordPage.tsx:2252; client-gui2/src/components/accounting/PostingTemplateDialog.tsx:166,203
            Self::PostWithTemplate => "Open the selected table record form, open the posting-template dialog, choose a template and fill its inputs. Wait for the preview, review it, then choose Post.",
            // client-gui2/src/pages/AccountingPage.tsx:318; client-gui2/src/components/accounting/FinancialReports.tsx:197,239,260,280
            Self::FinancialStatements => "In Accounting, select the period and financial reports. Select scope and basis, wait for the refreshed preview, resolve reconciliation issues, then save the snapshot when enabled.",
            // client-gui2/src/pages/BankReconciliationPage.tsx:118,203,235
            Self::BankImport => "Select a configured bank account, upload the statement file, review its preview and choose how to handle duplicates, then choose Import and analyse.",
            // client-gui2/src/pages/BankReconciliationPage.tsx:145,150,253,258; client-gui2/src/components/modules/BankTransactionReview.tsx:58,111
            Self::BankReconcile => "Select the configured account and analyse it. Open an exception, choose the resolution groups and enter a reason, then save the resolution and review the refreshed analysis.",
            // client-gui2/src/pages/BankReconciliationPage.tsx:157,258; client-gui2/src/components/modules/BankTransactionReview.tsx:117
            Self::BankUndoResolution => "Open the resolved transaction in bank review, enter a reason and choose Undo. Review the analysis refreshed after undoing the resolution.",
            // client-gui2/src/pages/PrintPage.tsx:223,370,419,441
            Self::GenerateInvoiceDocument => "In Print, choose the profile, table and template, then load the record. Review hydrated data and acknowledge warnings, generate the document, render the PDF and save it.",
            // client-gui2/src/features/einvoicing/EinvoicingPage.tsx:123,199,203
            Self::SendEinvoice => "Select the channel and source record, choose Check and review the result. Set archive or resend options if needed, then choose Send and inspect delivery history. Archiving additionally requires archive insertion permission.",
            // client-gui2/src/features/einvoicing/EinvoicingPage.tsx:104,114,230,232
            Self::ReceiveEinvoice => "Select a receiving channel and choose Receive. Review the received-document list and open a document in the application. Inbox and mapped target tables require their own import permissions.",
            // client-gui2/src/features/sales/SalesPage.tsx:33; client-gui2/src/features/sales/SalesRecordTools.tsx:70,77
            Self::SalesDocumentTransition => "In Sales, open a bound table and its record. Choose an available state transition, review the transition dialog, then confirm the chosen transition.",
            // client-gui2/src/pages/InventoryPage.tsx:77,326,345
            Self::InventoryValuationOperation => "Select an inventory pool and operation. Fill the operation inputs and reason, choose Preview and review the effects. Choose Accept and apply, or enter a cancellation reason and cancel the preview. Operation-specific tables require their own permissions.",
            // client-gui2/src/pages/DesignPage.tsx:1326,2778; server/src/table_definition/grpc.rs:323
            Self::DeleteProfile => "Select the profile in profile settings, open profile deletion, type the profile name into the confirmation field and choose Delete profile. The global profile cannot be deleted.",
            // client-gui2/src/pages/PermissionsPage.tsx:469,492,762,792
            Self::ManageRolesAndGrants => "In Permissions, create a role with its parent and access preset, or select an existing role. Stage the intended grants and choose Save changes. Only grantable permissions can be assigned.",
            // client-gui2/src/pages/PermissionsPage.tsx:516,957
            Self::AssignUserRole => "In Permissions, select the user, choose the intended role and save the role assignment.",
            // client-gui2/src/pages/PermissionsPage.tsx:547,1023
            Self::ResetUserPassword => "In Permissions, open password reset for the selected user, enter the new password and its confirmation in the application, then submit the reset form.",
            // client-gui2/src/pages/PermissionsPage.tsx:536,970
            Self::RevokeUserSessions => "In Permissions, select the user and choose Revoke sessions. Review the confirmation and confirm revocation.",
            // client-gui2/src/pages/ErrorsPage.tsx:98,193,298; server/src/diagnostics/grpc.rs:124
            Self::ViewInternalErrors => "Open Errors, apply filters and page through the error list. Expand an entry in the application; individual reference lookup requires separate authorization.",
            // client/src/pages/accounting/README.md:20; client/src/pages/accounting/picker.rs:289
            Self::InspectJournalSource => "Open the accounting actions picker, choose Journals and select a journal. In its ledger buffer, use go-to-definition and choose a source record. The selected source table needs its own read permission.",
            // client-gui2/src/pages/AdminPage.tsx:99; server/src/table_definition/grpc.rs:53
            Self::CreateProfile => "In Admin, enter a profile name and accounting currency, then choose Create.",
            // client-gui2/src/pages/DesignPage.tsx:897; server/src/table_definition/grpc.rs:117
            Self::EditTableDefinition => "Select the profile and table in Design. Stage column additions, removals or a table rename, then save the intended operation.",
            // client-gui2/src/pages/DesignPage.tsx:1020,1055,1087,1114,1241; server/src/table_definition/grpc.rs:224
            Self::EditTablePresentation => "Select the table and column in Design. Edit presentation, order, row display, indexes, required flags, aliases or form visibility, then save the edited section.",
            // client-gui2/src/pages/DesignPage.tsx:1385; server/src/table_definition/grpc.rs:184
            Self::CopyTables => "In Design, select the source tables and a different target profile. Resolve conflicts and missing dependencies, then copy the selected tables.",
            // client-gui2/src/pages/DesignPage.tsx:1304; server/src/table_definition/grpc.rs:311
            Self::DeleteTable => "Select the table in Design. Type its name into the deletion confirmation and choose Delete table. System tables cannot be deleted.",
            // client-gui2/src/pages/DesignPage.tsx:1415; server/src/table_definition/grpc.rs:193
            Self::ExportBlueprint => "In Design, select the profile tables to export. Choose blueprint export and a JSON destination in the file dialog.",
            // client-gui2/src/pages/DesignPage.tsx:1452,1481; server/src/table_definition/grpc.rs:203,216
            Self::ImportBlueprint => "In Design, choose a blueprint JSON file and the target profile. Review the import plan, resolve conflicts, then import the reviewed plan.",
            // client-gui2/src/pages/AdminPage.tsx:290; server/src/search/admin.rs:131
            Self::ReindexTable => "In Admin, select the profile and table. Choose whole-table reindex and confirm.",
            // client-gui2/src/pages/AdminPage.tsx:290; server/src/search/admin.rs:156
            Self::ReindexProfile => "In Admin, select the profile. Choose whole-profile reindex and confirm.",
            // client-gui2/src/pages/ServerPage.tsx:266; server/src/dump/grpc.rs:501
            Self::CreateDatabase => "In Server, enter the new database name and choose Create database.",
            // client-gui2/src/pages/ServerPage.tsx:281,294; server/src/dump/grpc.rs:514
            Self::RunMigrations => "In Server, select a managed inactive connectable database with pending clean migrations. Choose Run migrations and confirm.",
            // client-gui2/src/pages/ServerPage.tsx:895; server/src/dump/grpc.rs:268
            Self::CreateDump => "In Server, choose Create dump and confirm. Wait for the operation to finish in the application.",
            // client-gui2/src/pages/ServerPage.tsx:684,704; server/src/dump/grpc.rs:429
            Self::SetupBackup => "In Server, configure pgBackRest, choose setup and confirm. Wait for setup to complete before starting a backup.",
            // client-gui2/src/features/legal_archive/ArchivePage.tsx:52; server/src/modules/legal_archive/grpc.rs:30
            Self::StoreArchiveFile => "In Archive, choose Store file and select a file in the file picker. This stores the selected file without attaching a source record.",
            // client-gui2/src/features/legal_archive/ArchivePage.tsx:47,61; server/src/modules/legal_archive/grpc.rs:117,132
            Self::BrowseArchive => "In Archive, select the entry kind, browse entries and open an entry in the application.",
            Self::TuiCreatePeriod => "Open the accounting actions picker and choose New period. Choose the type and predecessor, enter dates, then save.",
            Self::GuiCreatePeriod => "In Accounting, open Periods and closing and choose Create period. Choose the period type and dates, then save.",
            Self::TuiBookBalances => "Open the accounting actions picker and choose Book balances. Scroll the preview in the application.",
            Self::GuiBookBalances => "In Accounting, select the period, open Balances and choose Book balances.",
            Self::TuiDenominationBalances => "Open the accounting actions picker and choose Denomination balances. Scroll the preview in the application.",
            Self::GuiDenominationBalances => "In Accounting, select the period, open Balances and choose Denomination balances.",
            Self::TuiOpeningBalances => "Open the accounting actions picker and choose Opening balances. Review the preview in the application.",
            Self::GuiOpeningBalances => "In Accounting, select the period and open Opening balances.",
            Self::TuiInspectJournals => "Open the accounting actions picker and choose Journals. Select a journal to inspect its ledger in the application.",
            Self::GuiInspectJournals => "In Accounting, select the period and open Journal. Select a journal to inspect it in the application.",
            Self::CloseSingleEntryPeriod => "In the single-entry workspace, select the period and choose Preview. Review the checklist, resolve blocking checks, choose Close and confirm. A fresh preview is required.",
            Self::ReopenSingleEntryPeriod => "In the single-entry workspace, select the closed period and choose Preview. With reopening enabled, choose Reopen, enter a reason in the application and submit the reason form.",
            // client-gui2/src/pages/AccountingPage.tsx:325; client-gui2/src/components/accounting/OpeningBalanceReview.tsx:60
            Self::PrepareCarryForward => "In Accounting, open Opening balances. Open the carry-forward tables with their edit buttons, edit and save the intended transfer lines and conditions in ordinary record forms, then return to review Opening balances. There is no separate roll-year wizard.",
            Self::OpenDocuments => "Move focus to the Documents button.",
            Self::OpenCancel => "Move focus to the Cancel button.",
            Self::OpenReturn => "Move focus to the Return button.",
            Self::CloseBuffersToIntro => "Repeat until Intro is shown. Each press closes the current buffer and shows another; a buffer with unsaved changes asks first.",
            Self::ChooseTableInPalette => "Type the table name, move to it in the list, and press Enter.",
            Self::AnswerDialog => "A dialog is open. Answer or dismiss it first.",
            Self::OpenAccountingReport => "On the Accounting page this key opens its menu. Choose a report or a journal there.",
            Self::TuiProfileFirst => "With no table open and no profile selected, first run the profile command with the profile name.",
            Self::GuiOpenTable => "Pick the profile in the top bar, open Tables, and press Open on the table's row.",
            Self::TuiMenuReviewClose => "Press that key again to open the Accounting menu, then choose Review close.",
            Self::TuiMenuReopen => "Press that key again to open the Accounting menu, then choose Reopen period.",
            Self::InspectCurrentPage => {
                "Read the current page, mode, focus, and active keys before following a route."
            }
            Self::SelectTable => "Select a permitted table from the table list.",
            Self::SelectProfile => "Select the profile in the application.",
            Self::OpenCommandPalette => "Open the command palette using the configured key.",
            Self::OpenAdmin => "Move focus to the Admin button.",
            Self::OpenAuth => "Move focus to the Authentication button.",
            Self::OpenLogin => "Move focus to the Login button.",
            Self::OpenRegister => "Move focus to the Register button.",
            Self::OpenChangePassword => "Move focus to the Change password button.",
            Self::OpenSshKeys => "Move focus to the SSH keys button.",
            Self::OpenSecurity => "Move focus to the Security button.",
            Self::OpenConnections => "Move focus to the Connections button.",
            Self::OpenAddLogic => "In Admin, select a profile, table and column, then move focus to Add Logic.",
            Self::OpenAddValidation => "In Admin, select a profile and table, then move focus to Add Validation.",
            Self::OpenAddTable => "Move focus to the Add Table button.",
            Self::OpenAddRules => "Move focus to the Add Rules button.",
            Self::OpenImport => "In Admin, select a permitted table, then move focus to Import.",
            Self::OpenExport => "In Admin, select a permitted table, then move focus to Export.",
            Self::OpenValidationRule => "Move focus to Global Rule, or to Private Rule while creating a new set.",
            Self::OpenPrintPreview => "Select a template and map its inputs in Print, then focus Export. Activating it generates the document and opens the preview.",
            Self::ReviewClose => "Select the period. Open Closing & settings and choose Review and close these books. Review the currency adjustments before confirming.",
            Self::ConfirmClose => "Confirm Close period in the confirmation dialog.",
            Self::ConfirmReopen => "Review the reopening warning and confirm in the dialog.",
            Self::ApproveProfile => "Close every configured period, then choose Approve financial statement.",
            Self::ConfirmApproval => "Review the permanent approval warning and confirm. Approved periods cannot be reopened.",
            Self::FullBackup => "In Server, choose Full backup and confirm the operation.",
            Self::DifferentialBackup => "In Server, choose Differential backup and confirm the operation.",
            Self::IncrementalBackup => "In Server, choose Incremental backup and confirm the operation.",
            Self::CheckBackup => "In Server, choose Check backups and confirm the operation.",
            Self::RestoreDump => "In Server, select an empty inactive database and a readable dump. Choose Restore database dump and confirm the destructive operation.",
            Self::CreateTableDefinition => "Enter the table definition in the table builder, review the columns, and save it.",
            Self::CreateLogicScript => "Choose the target table and column in the logic editor. Enter the script in the application and save it.",
            Self::AssignColumnValidation => "Choose the target column and validation rules in the validation editor, then save the assignment.",
            Self::CreateValidationSet => "In the validation set editor, create a set, select its rules, and save it.",
            Self::CreateValidationRule => "Choose the rule type in the rule editor, complete its inputs in the application, and save it.",
            Self::ConfigureProfile => "Choose the profile in the application. Open Profile settings, edit the intended settings, and save.",
            Self::ManagePermissions => "In Permissions, choose the role and resource, review the action and effect, and save the rule.",
            Self::ConfigureModules => "In Profile settings, choose Modules, select the intended modules, and save the configuration.",
            Self::PrintDocument => "In Print, select the template, map its inputs, review the preview, and generate the document.",
            Self::ImportCsv => "Select the target table and CSV file, inspect the file, map source columns and configure import options. Prepare and review the preview, then start import.",
            Self::ExportCsv => "Select the target table and export options, review the preview, choose an output directory and choose Export.",
            Self::TuiTrialBalance => "Open the accounting actions picker and choose Trial balance.",
            Self::GuiTrialBalance => "In Accounting, choose Open trial balance.",
            Self::TuiApproveProfile => "Open the accounting actions picker and choose Approve profile permanently.",
            Self::GuiReviewReopen => "In Closing & settings, choose Reopen for the latest closed period.",
            Self::TuiCreateValidationSet => "In the validation set editor, create a set, select its rules, and save it.",
            Self::GuiCreateValidationSet => "In Validations, open the reusable set editor, enter a name and ordered rule names, then choose Save set.",
            Self::GuiCreateValidationRule => "In Validations, open the reusable rule editor, choose its type and complete its inputs in the application, then choose Save reusable rule.",
            Self::GuiPrintDocument => "In Print, choose the source table and compatible invoice template. Load the saved record, review its inputs and warnings in the application, then choose Generate and archive invoice.",
            Self::TuiPrintDocument => "In Print, select the template and map its inputs. Activate Export to generate the document and open its preview. Review the result in the application.",
            Self::TuiImportCsv => "In Import, enter the CSV path, select Preview and review the header in the application, then select Import.",
            Self::TuiExportCsv => "In Export, select the target table, enter the export path and filename, then select Export.",
        }
    }
}

impl StepKind {
    pub fn instruction(id: InstructionId) -> Self {
        Self::Instruction {
            id,
            text: id.text().into(),
        }
    }
}

impl GuiRoute {
    pub const fn path(self) -> &'static str {
        match self {
            Self::Home => "/home",
            Self::Tables => "/tables",
            Self::DataEntrySettings => "/table-settings/data-entry",
            Self::Record => "/record",
            Self::KeybindingDiagnostics => "/diagnostics/keybindings",
            Self::Settings => "/settings",
            Self::Import => "/import",
            Self::Export => "/export",
            Self::Documents => "/documents",
            Self::History => "/history",
            Self::Print => "/print",
            Self::Permissions => "/permissions",
            Self::Admin => "/admin",
            Self::PostingTemplates => "/posting-templates",
            Self::TableSettings => "/table-settings",
            Self::ProfileSettings => "/profile-settings",
            Self::CreateTable => "/create-table",
            Self::Logic => "/logic",
            Self::Validation => "/validation",
            Self::ExchangeRates => "/exchange-rates",
            Self::Sales => "/sales",
            Self::Eshop => "/eshop",
            Self::BankReconciliation => "/bank-reconciliation",
            Self::Pricing => "/pricing",
            Self::Einvoicing => "/einvoicing",
            Self::LegalArchive => "/legal-archive",
            Self::Inventory => "/inventory",
            Self::Errors => "/errors",
            Self::Analytics => "/analytics",
            Self::Accounting => "/accounting",
            Self::Server => "/server",
            // client-gui2/src/pages/SettingsPage.tsx:451,762: Security is a settings tab, not a standalone route.
            Self::Security => "/settings?tab=security",
        }
    }
}

impl Destination {
    /// English is the server default when the client does not request a language.
    pub fn label(&self, language: Option<Language>) -> &'static str {
        self.labels.get(language.unwrap_or(Language::English))
    }
}
