//! Explicit, fallible conversions at the assistance RPC boundary.
use crate::proto::komp_ac::ui_assistance as p;
use ui_guide::{catalog as c, protocol as g, types as t};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidGuideValue;
impl std::fmt::Display for InvalidGuideValue {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("invalid guide value")
    }
}
impl std::error::Error for InvalidGuideValue {}
/// A protobuf enum field as it arrives on the wire, before it is parsed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ProtoEnum(pub i32);
impl From<t::ClientKind> for p::ClientKind {
    fn from(v: t::ClientKind) -> Self {
        match v {
            t::ClientKind::Tui => Self::Tui,
            t::ClientKind::Gui => Self::Gui,
        }
    }
}
impl TryFrom<p::ClientKind> for t::ClientKind {
    type Error = InvalidGuideValue;
    fn try_from(v: p::ClientKind) -> Result<Self, Self::Error> {
        match v {
            p::ClientKind::Unspecified => Err(InvalidGuideValue),
            p::ClientKind::Tui => Ok(Self::Tui),
            p::ClientKind::Gui => Ok(Self::Gui),
        }
    }
}
impl TryFrom<ProtoEnum> for t::ClientKind {
    type Error = InvalidGuideValue;
    fn try_from(v: ProtoEnum) -> Result<Self, Self::Error> {
        p::ClientKind::try_from(v.0)
            .map_err(|_| InvalidGuideValue)?
            .try_into()
    }
}
impl From<t::PageKind> for p::PageKind {
    fn from(v: t::PageKind) -> Self {
        match v {
            t::PageKind::Welcome => Self::Welcome,
            t::PageKind::Connections => Self::Connections,
            t::PageKind::Intro => Self::Intro,
            t::PageKind::Auth => Self::Auth,
            t::PageKind::Login => Self::Login,
            t::PageKind::Register => Self::Register,
            t::PageKind::ChangePassword => Self::ChangePassword,
            t::PageKind::SshAuth => Self::SshAuth,
            t::PageKind::Security => Self::Security,
            t::PageKind::Admin => Self::Admin,
            t::PageKind::NonAdmin => Self::NonAdmin,
            t::PageKind::Print => Self::Print,
            t::PageKind::PrintPreview => Self::PrintPreview,
            t::PageKind::AddValidation => Self::AddValidation,
            t::PageKind::AddValidationSet => Self::AddValidationSet,
            t::PageKind::AddValidationRule => Self::AddValidationRule,
            t::PageKind::AddValidationRulePicker => Self::AddValidationRulePicker,
            t::PageKind::AddLogic => Self::AddLogic,
            t::PageKind::AddTable => Self::AddTable,
            t::PageKind::Import => Self::Import,
            t::PageKind::Export => Self::Export,
            t::PageKind::TableForm => Self::TableForm,
            t::PageKind::Accounting => Self::Accounting,
            t::PageKind::Preview => Self::Preview,
            t::PageKind::Scratch => Self::Scratch,
            t::PageKind::Home => Self::Home,
            t::PageKind::Tables => Self::Tables,
            t::PageKind::DataEntrySettings => Self::DataEntrySettings,
            t::PageKind::KeybindingDiagnostics => Self::KeybindingDiagnostics,
            t::PageKind::Settings => Self::Settings,
            t::PageKind::Documents => Self::Documents,
            t::PageKind::History => Self::History,
            t::PageKind::Permissions => Self::Permissions,
            t::PageKind::PostingTemplates => Self::PostingTemplates,
            t::PageKind::TableSettings => Self::TableSettings,
            t::PageKind::ProfileSettings => Self::ProfileSettings,
            t::PageKind::CreateTable => Self::CreateTable,
            t::PageKind::Logic => Self::Logic,
            t::PageKind::Validation => Self::Validation,
            t::PageKind::ExchangeRates => Self::ExchangeRates,
            t::PageKind::Sales => Self::Sales,
            t::PageKind::Eshop => Self::Eshop,
            t::PageKind::BankReconciliation => Self::BankReconciliation,
            t::PageKind::Pricing => Self::Pricing,
            t::PageKind::Einvoicing => Self::Einvoicing,
            t::PageKind::LegalArchive => Self::LegalArchive,
            t::PageKind::Inventory => Self::Inventory,
            t::PageKind::Errors => Self::Errors,
            t::PageKind::Analytics => Self::Analytics,
            t::PageKind::Server => Self::Server,
        }
    }
}
impl TryFrom<p::PageKind> for t::PageKind {
    type Error = InvalidGuideValue;
    fn try_from(v: p::PageKind) -> Result<Self, Self::Error> {
        match v {
            p::PageKind::Unspecified => Err(InvalidGuideValue),
            p::PageKind::Welcome => Ok(Self::Welcome),
            p::PageKind::Connections => Ok(Self::Connections),
            p::PageKind::Intro => Ok(Self::Intro),
            p::PageKind::Auth => Ok(Self::Auth),
            p::PageKind::Login => Ok(Self::Login),
            p::PageKind::Register => Ok(Self::Register),
            p::PageKind::ChangePassword => Ok(Self::ChangePassword),
            p::PageKind::SshAuth => Ok(Self::SshAuth),
            p::PageKind::Security => Ok(Self::Security),
            p::PageKind::Admin => Ok(Self::Admin),
            p::PageKind::NonAdmin => Ok(Self::NonAdmin),
            p::PageKind::Print => Ok(Self::Print),
            p::PageKind::PrintPreview => Ok(Self::PrintPreview),
            p::PageKind::AddValidation => Ok(Self::AddValidation),
            p::PageKind::AddValidationSet => Ok(Self::AddValidationSet),
            p::PageKind::AddValidationRule => Ok(Self::AddValidationRule),
            p::PageKind::AddValidationRulePicker => Ok(Self::AddValidationRulePicker),
            p::PageKind::AddLogic => Ok(Self::AddLogic),
            p::PageKind::AddTable => Ok(Self::AddTable),
            p::PageKind::Import => Ok(Self::Import),
            p::PageKind::Export => Ok(Self::Export),
            p::PageKind::TableForm => Ok(Self::TableForm),
            p::PageKind::Accounting => Ok(Self::Accounting),
            p::PageKind::Preview => Ok(Self::Preview),
            p::PageKind::Scratch => Ok(Self::Scratch),
            p::PageKind::Home => Ok(Self::Home),
            p::PageKind::Tables => Ok(Self::Tables),
            p::PageKind::DataEntrySettings => Ok(Self::DataEntrySettings),
            p::PageKind::KeybindingDiagnostics => Ok(Self::KeybindingDiagnostics),
            p::PageKind::Settings => Ok(Self::Settings),
            p::PageKind::Documents => Ok(Self::Documents),
            p::PageKind::History => Ok(Self::History),
            p::PageKind::Permissions => Ok(Self::Permissions),
            p::PageKind::PostingTemplates => Ok(Self::PostingTemplates),
            p::PageKind::TableSettings => Ok(Self::TableSettings),
            p::PageKind::ProfileSettings => Ok(Self::ProfileSettings),
            p::PageKind::CreateTable => Ok(Self::CreateTable),
            p::PageKind::Logic => Ok(Self::Logic),
            p::PageKind::Validation => Ok(Self::Validation),
            p::PageKind::ExchangeRates => Ok(Self::ExchangeRates),
            p::PageKind::Sales => Ok(Self::Sales),
            p::PageKind::Eshop => Ok(Self::Eshop),
            p::PageKind::BankReconciliation => Ok(Self::BankReconciliation),
            p::PageKind::Pricing => Ok(Self::Pricing),
            p::PageKind::Einvoicing => Ok(Self::Einvoicing),
            p::PageKind::LegalArchive => Ok(Self::LegalArchive),
            p::PageKind::Inventory => Ok(Self::Inventory),
            p::PageKind::Errors => Ok(Self::Errors),
            p::PageKind::Analytics => Ok(Self::Analytics),
            p::PageKind::Server => Ok(Self::Server),
        }
    }
}
impl TryFrom<ProtoEnum> for t::PageKind {
    type Error = InvalidGuideValue;
    fn try_from(v: ProtoEnum) -> Result<Self, Self::Error> {
        p::PageKind::try_from(v.0)
            .map_err(|_| InvalidGuideValue)?
            .try_into()
    }
}
impl From<t::DestinationId> for p::DestinationId {
    fn from(v: t::DestinationId) -> Self {
        match v {
            t::DestinationId::Intro => Self::Intro,
            t::DestinationId::Table => Self::Table,
            t::DestinationId::Accounting => Self::Accounting,
            t::DestinationId::Admin => Self::Admin,
            t::DestinationId::Security => Self::Security,
            t::DestinationId::TableDefinition => Self::TableDefinition,
            t::DestinationId::Validation => Self::Validation,
            t::DestinationId::Scripts => Self::Scripts,
            t::DestinationId::Roles => Self::Roles,
            t::DestinationId::Users => Self::Users,
            t::DestinationId::Profiles => Self::Profiles,
            t::DestinationId::Modules => Self::Modules,
            t::DestinationId::Diagnostics => Self::Diagnostics,
            t::DestinationId::Import => Self::Import,
            t::DestinationId::Export => Self::Export,
            t::DestinationId::Welcome => Self::Welcome,
            t::DestinationId::Connections => Self::Connections,
            t::DestinationId::Auth => Self::Auth,
            t::DestinationId::Login => Self::Login,
            t::DestinationId::Register => Self::Register,
            t::DestinationId::ChangePassword => Self::ChangePassword,
            t::DestinationId::SshAuth => Self::SshAuth,
            t::DestinationId::NonAdmin => Self::NonAdmin,
            t::DestinationId::Print => Self::Print,
            t::DestinationId::PrintPreview => Self::PrintPreview,
            t::DestinationId::AddValidation => Self::AddValidation,
            t::DestinationId::AddValidationSet => Self::AddValidationSet,
            t::DestinationId::AddValidationRule => Self::AddValidationRule,
            t::DestinationId::AddValidationRulePicker => Self::AddValidationRulePicker,
            t::DestinationId::AddLogic => Self::AddLogic,
            t::DestinationId::AddTable => Self::AddTable,
            t::DestinationId::Preview => Self::Preview,
            t::DestinationId::Home => Self::Home,
            t::DestinationId::Tables => Self::Tables,
            t::DestinationId::DataEntrySettings => Self::DataEntrySettings,
            t::DestinationId::KeybindingDiagnostics => Self::KeybindingDiagnostics,
            t::DestinationId::Settings => Self::Settings,
            t::DestinationId::Documents => Self::Documents,
            t::DestinationId::History => Self::History,
            t::DestinationId::Permissions => Self::Permissions,
            t::DestinationId::PostingTemplates => Self::PostingTemplates,
            t::DestinationId::TableSettings => Self::TableSettings,
            t::DestinationId::ProfileSettings => Self::ProfileSettings,
            t::DestinationId::CreateTable => Self::CreateTable,
            t::DestinationId::Logic => Self::Logic,
            t::DestinationId::ExchangeRates => Self::ExchangeRates,
            t::DestinationId::Sales => Self::Sales,
            t::DestinationId::Eshop => Self::Eshop,
            t::DestinationId::BankReconciliation => Self::BankReconciliation,
            t::DestinationId::Pricing => Self::Pricing,
            t::DestinationId::Einvoicing => Self::Einvoicing,
            t::DestinationId::LegalArchive => Self::LegalArchive,
            t::DestinationId::Inventory => Self::Inventory,
            t::DestinationId::Errors => Self::Errors,
            t::DestinationId::Analytics => Self::Analytics,
            t::DestinationId::Server => Self::Server,
        }
    }
}
impl TryFrom<p::DestinationId> for t::DestinationId {
    type Error = InvalidGuideValue;
    fn try_from(v: p::DestinationId) -> Result<Self, Self::Error> {
        match v {
            p::DestinationId::Unspecified => Err(InvalidGuideValue),
            p::DestinationId::Intro => Ok(Self::Intro),
            p::DestinationId::Table => Ok(Self::Table),
            p::DestinationId::Accounting => Ok(Self::Accounting),
            p::DestinationId::Admin => Ok(Self::Admin),
            p::DestinationId::Security => Ok(Self::Security),
            p::DestinationId::TableDefinition => Ok(Self::TableDefinition),
            p::DestinationId::Validation => Ok(Self::Validation),
            p::DestinationId::Scripts => Ok(Self::Scripts),
            p::DestinationId::Roles => Ok(Self::Roles),
            p::DestinationId::Users => Ok(Self::Users),
            p::DestinationId::Profiles => Ok(Self::Profiles),
            p::DestinationId::Modules => Ok(Self::Modules),
            p::DestinationId::Diagnostics => Ok(Self::Diagnostics),
            p::DestinationId::Import => Ok(Self::Import),
            p::DestinationId::Export => Ok(Self::Export),
            p::DestinationId::Welcome => Ok(Self::Welcome),
            p::DestinationId::Connections => Ok(Self::Connections),
            p::DestinationId::Auth => Ok(Self::Auth),
            p::DestinationId::Login => Ok(Self::Login),
            p::DestinationId::Register => Ok(Self::Register),
            p::DestinationId::ChangePassword => Ok(Self::ChangePassword),
            p::DestinationId::SshAuth => Ok(Self::SshAuth),
            p::DestinationId::NonAdmin => Ok(Self::NonAdmin),
            p::DestinationId::Print => Ok(Self::Print),
            p::DestinationId::PrintPreview => Ok(Self::PrintPreview),
            p::DestinationId::AddValidation => Ok(Self::AddValidation),
            p::DestinationId::AddValidationSet => Ok(Self::AddValidationSet),
            p::DestinationId::AddValidationRule => Ok(Self::AddValidationRule),
            p::DestinationId::AddValidationRulePicker => Ok(Self::AddValidationRulePicker),
            p::DestinationId::AddLogic => Ok(Self::AddLogic),
            p::DestinationId::AddTable => Ok(Self::AddTable),
            p::DestinationId::Preview => Ok(Self::Preview),
            p::DestinationId::Home => Ok(Self::Home),
            p::DestinationId::Tables => Ok(Self::Tables),
            p::DestinationId::DataEntrySettings => Ok(Self::DataEntrySettings),
            p::DestinationId::KeybindingDiagnostics => Ok(Self::KeybindingDiagnostics),
            p::DestinationId::Settings => Ok(Self::Settings),
            p::DestinationId::Documents => Ok(Self::Documents),
            p::DestinationId::History => Ok(Self::History),
            p::DestinationId::Permissions => Ok(Self::Permissions),
            p::DestinationId::PostingTemplates => Ok(Self::PostingTemplates),
            p::DestinationId::TableSettings => Ok(Self::TableSettings),
            p::DestinationId::ProfileSettings => Ok(Self::ProfileSettings),
            p::DestinationId::CreateTable => Ok(Self::CreateTable),
            p::DestinationId::Logic => Ok(Self::Logic),
            p::DestinationId::ExchangeRates => Ok(Self::ExchangeRates),
            p::DestinationId::Sales => Ok(Self::Sales),
            p::DestinationId::Eshop => Ok(Self::Eshop),
            p::DestinationId::BankReconciliation => Ok(Self::BankReconciliation),
            p::DestinationId::Pricing => Ok(Self::Pricing),
            p::DestinationId::Einvoicing => Ok(Self::Einvoicing),
            p::DestinationId::LegalArchive => Ok(Self::LegalArchive),
            p::DestinationId::Inventory => Ok(Self::Inventory),
            p::DestinationId::Errors => Ok(Self::Errors),
            p::DestinationId::Analytics => Ok(Self::Analytics),
            p::DestinationId::Server => Ok(Self::Server),
        }
    }
}
impl TryFrom<ProtoEnum> for t::DestinationId {
    type Error = InvalidGuideValue;
    fn try_from(v: ProtoEnum) -> Result<Self, Self::Error> {
        p::DestinationId::try_from(v.0)
            .map_err(|_| InvalidGuideValue)?
            .try_into()
    }
}
impl From<t::WorkflowId> for p::WorkflowId {
    fn from(v: t::WorkflowId) -> Self {
        match v {
            t::WorkflowId::InspectCurrentLocation => Self::InspectCurrentLocation,
            t::WorkflowId::ClosePeriod => Self::ClosePeriod,
            t::WorkflowId::ReopenPeriod => Self::ReopenPeriod,
            t::WorkflowId::ApproveProfile => Self::ApproveProfile,
            t::WorkflowId::FullBackup => Self::FullBackup,
            t::WorkflowId::DifferentialBackup => Self::DifferentialBackup,
            t::WorkflowId::IncrementalBackup => Self::IncrementalBackup,
            t::WorkflowId::CheckBackup => Self::CheckBackup,
            t::WorkflowId::RestoreDump => Self::RestoreDump,
            t::WorkflowId::CreateTable => Self::CreateTable,
            t::WorkflowId::CreateLogic => Self::CreateLogic,
            t::WorkflowId::AssignValidation => Self::AssignValidation,
            t::WorkflowId::CreateValidationSet => Self::CreateValidationSet,
            t::WorkflowId::CreateValidationRule => Self::CreateValidationRule,
            t::WorkflowId::ConfigureProfile => Self::ConfigureProfile,
            t::WorkflowId::ConfigureModules => Self::ConfigureModules,
            t::WorkflowId::ViewTrialBalance => Self::ViewTrialBalance,
            t::WorkflowId::CreateProfile => Self::CreateProfile,
            t::WorkflowId::EditTableDefinition => Self::EditTableDefinition,
            t::WorkflowId::EditTablePresentation => Self::EditTablePresentation,
            t::WorkflowId::CopyTables => Self::CopyTables,
            t::WorkflowId::DeleteTable => Self::DeleteTable,
            t::WorkflowId::ExportBlueprint => Self::ExportBlueprint,
            t::WorkflowId::ImportBlueprint => Self::ImportBlueprint,
            t::WorkflowId::ReindexTable => Self::ReindexTable,
            t::WorkflowId::ReindexProfile => Self::ReindexProfile,
            t::WorkflowId::CreateDatabase => Self::CreateDatabase,
            t::WorkflowId::RunMigrations => Self::RunMigrations,
            t::WorkflowId::CreateDump => Self::CreateDump,
            t::WorkflowId::SetupBackup => Self::SetupBackup,
            t::WorkflowId::StoreArchiveFile => Self::StoreArchiveFile,
            t::WorkflowId::BrowseArchive => Self::BrowseArchive,
            t::WorkflowId::CreatePeriod => Self::CreatePeriod,
            t::WorkflowId::ViewBookBalances => Self::ViewBookBalances,
            t::WorkflowId::ViewDenominationBalances => Self::ViewDenominationBalances,
            t::WorkflowId::ViewOpeningBalances => Self::ViewOpeningBalances,
            t::WorkflowId::InspectJournals => Self::InspectJournals,
            t::WorkflowId::CloseSingleEntryPeriod => Self::CloseSingleEntryPeriod,
            t::WorkflowId::ReopenSingleEntryPeriod => Self::ReopenSingleEntryPeriod,
            t::WorkflowId::PrepareCarryForward => Self::PrepareCarryForward,
            t::WorkflowId::PostWithTemplate => Self::PostWithTemplate,
            t::WorkflowId::FinancialStatements => Self::FinancialStatements,
            t::WorkflowId::BankImport => Self::BankImport,
            t::WorkflowId::BankReconcile => Self::BankReconcile,
            t::WorkflowId::BankUndoResolution => Self::BankUndoResolution,
            t::WorkflowId::GenerateInvoiceDocument => Self::GenerateInvoiceDocument,
            t::WorkflowId::SendEinvoice => Self::SendEinvoice,
            t::WorkflowId::ReceiveEinvoice => Self::ReceiveEinvoice,
            t::WorkflowId::SalesDocumentTransition => Self::SalesDocumentTransition,
            t::WorkflowId::InventoryValuationOperation => Self::InventoryValuationOperation,
            t::WorkflowId::DeleteProfile => Self::DeleteProfile,
            t::WorkflowId::ManageRolesAndGrants => Self::ManageRolesAndGrants,
            t::WorkflowId::AssignUserRole => Self::AssignUserRole,
            t::WorkflowId::ResetUserPassword => Self::ResetUserPassword,
            t::WorkflowId::RevokeUserSessions => Self::RevokeUserSessions,
            t::WorkflowId::ViewInternalErrors => Self::ViewInternalErrors,
            t::WorkflowId::ImportCsv => Self::ImportCsv,
            t::WorkflowId::ExportCsv => Self::ExportCsv,
            t::WorkflowId::InspectJournalSource => Self::InspectJournalSource,
        }
    }
}
impl TryFrom<p::WorkflowId> for t::WorkflowId {
    type Error = InvalidGuideValue;
    fn try_from(v: p::WorkflowId) -> Result<Self, Self::Error> {
        match v {
            p::WorkflowId::Unspecified => Err(InvalidGuideValue),
            p::WorkflowId::InspectCurrentLocation => Ok(Self::InspectCurrentLocation),
            p::WorkflowId::ClosePeriod => Ok(Self::ClosePeriod),
            p::WorkflowId::ReopenPeriod => Ok(Self::ReopenPeriod),
            p::WorkflowId::ApproveProfile => Ok(Self::ApproveProfile),
            p::WorkflowId::FullBackup => Ok(Self::FullBackup),
            p::WorkflowId::DifferentialBackup => Ok(Self::DifferentialBackup),
            p::WorkflowId::IncrementalBackup => Ok(Self::IncrementalBackup),
            p::WorkflowId::CheckBackup => Ok(Self::CheckBackup),
            p::WorkflowId::RestoreDump => Ok(Self::RestoreDump),
            p::WorkflowId::CreateTable => Ok(Self::CreateTable),
            p::WorkflowId::CreateLogic => Ok(Self::CreateLogic),
            p::WorkflowId::AssignValidation => Ok(Self::AssignValidation),
            p::WorkflowId::CreateValidationSet => Ok(Self::CreateValidationSet),
            p::WorkflowId::CreateValidationRule => Ok(Self::CreateValidationRule),
            p::WorkflowId::ConfigureProfile => Ok(Self::ConfigureProfile),
            p::WorkflowId::ConfigureModules => Ok(Self::ConfigureModules),
            p::WorkflowId::ViewTrialBalance => Ok(Self::ViewTrialBalance),
            p::WorkflowId::CreateProfile => Ok(Self::CreateProfile),
            p::WorkflowId::EditTableDefinition => Ok(Self::EditTableDefinition),
            p::WorkflowId::EditTablePresentation => Ok(Self::EditTablePresentation),
            p::WorkflowId::CopyTables => Ok(Self::CopyTables),
            p::WorkflowId::DeleteTable => Ok(Self::DeleteTable),
            p::WorkflowId::ExportBlueprint => Ok(Self::ExportBlueprint),
            p::WorkflowId::ImportBlueprint => Ok(Self::ImportBlueprint),
            p::WorkflowId::ReindexTable => Ok(Self::ReindexTable),
            p::WorkflowId::ReindexProfile => Ok(Self::ReindexProfile),
            p::WorkflowId::CreateDatabase => Ok(Self::CreateDatabase),
            p::WorkflowId::RunMigrations => Ok(Self::RunMigrations),
            p::WorkflowId::CreateDump => Ok(Self::CreateDump),
            p::WorkflowId::SetupBackup => Ok(Self::SetupBackup),
            p::WorkflowId::StoreArchiveFile => Ok(Self::StoreArchiveFile),
            p::WorkflowId::BrowseArchive => Ok(Self::BrowseArchive),
            p::WorkflowId::CreatePeriod => Ok(Self::CreatePeriod),
            p::WorkflowId::ViewBookBalances => Ok(Self::ViewBookBalances),
            p::WorkflowId::ViewDenominationBalances => Ok(Self::ViewDenominationBalances),
            p::WorkflowId::ViewOpeningBalances => Ok(Self::ViewOpeningBalances),
            p::WorkflowId::InspectJournals => Ok(Self::InspectJournals),
            p::WorkflowId::CloseSingleEntryPeriod => Ok(Self::CloseSingleEntryPeriod),
            p::WorkflowId::ReopenSingleEntryPeriod => Ok(Self::ReopenSingleEntryPeriod),
            p::WorkflowId::PrepareCarryForward => Ok(Self::PrepareCarryForward),
            p::WorkflowId::PostWithTemplate => Ok(Self::PostWithTemplate),
            p::WorkflowId::FinancialStatements => Ok(Self::FinancialStatements),
            p::WorkflowId::BankImport => Ok(Self::BankImport),
            p::WorkflowId::BankReconcile => Ok(Self::BankReconcile),
            p::WorkflowId::BankUndoResolution => Ok(Self::BankUndoResolution),
            p::WorkflowId::GenerateInvoiceDocument => Ok(Self::GenerateInvoiceDocument),
            p::WorkflowId::SendEinvoice => Ok(Self::SendEinvoice),
            p::WorkflowId::ReceiveEinvoice => Ok(Self::ReceiveEinvoice),
            p::WorkflowId::SalesDocumentTransition => Ok(Self::SalesDocumentTransition),
            p::WorkflowId::InventoryValuationOperation => Ok(Self::InventoryValuationOperation),
            p::WorkflowId::DeleteProfile => Ok(Self::DeleteProfile),
            p::WorkflowId::ManageRolesAndGrants => Ok(Self::ManageRolesAndGrants),
            p::WorkflowId::AssignUserRole => Ok(Self::AssignUserRole),
            p::WorkflowId::ResetUserPassword => Ok(Self::ResetUserPassword),
            p::WorkflowId::RevokeUserSessions => Ok(Self::RevokeUserSessions),
            p::WorkflowId::ViewInternalErrors => Ok(Self::ViewInternalErrors),
            p::WorkflowId::ImportCsv => Ok(Self::ImportCsv),
            p::WorkflowId::ExportCsv => Ok(Self::ExportCsv),
            p::WorkflowId::InspectJournalSource => Ok(Self::InspectJournalSource),
        }
    }
}
impl TryFrom<ProtoEnum> for t::WorkflowId {
    type Error = InvalidGuideValue;
    fn try_from(v: ProtoEnum) -> Result<Self, Self::Error> {
        p::WorkflowId::try_from(v.0)
            .map_err(|_| InvalidGuideValue)?
            .try_into()
    }
}
impl From<t::StructArea> for p::StructArea {
    fn from(v: t::StructArea) -> Self {
        match v {
            t::StructArea::Profile => Self::Profile,
            t::StructArea::Table => Self::Table,
            t::StructArea::Script => Self::Script,
            t::StructArea::Validation => Self::Validation,
            t::StructArea::Role => Self::Role,
            t::StructArea::User => Self::User,
            t::StructArea::Accounting => Self::Accounting,
            t::StructArea::Analytics => Self::Analytics,
            t::StructArea::Backup => Self::Backup,
        }
    }
}
impl TryFrom<p::StructArea> for t::StructArea {
    type Error = InvalidGuideValue;
    fn try_from(v: p::StructArea) -> Result<Self, Self::Error> {
        match v {
            p::StructArea::Unspecified => Err(InvalidGuideValue),
            p::StructArea::Profile => Ok(Self::Profile),
            p::StructArea::Table => Ok(Self::Table),
            p::StructArea::Script => Ok(Self::Script),
            p::StructArea::Validation => Ok(Self::Validation),
            p::StructArea::Role => Ok(Self::Role),
            p::StructArea::User => Ok(Self::User),
            p::StructArea::Accounting => Ok(Self::Accounting),
            p::StructArea::Analytics => Ok(Self::Analytics),
            p::StructArea::Backup => Ok(Self::Backup),
        }
    }
}
impl TryFrom<ProtoEnum> for t::StructArea {
    type Error = InvalidGuideValue;
    fn try_from(v: ProtoEnum) -> Result<Self, Self::Error> {
        p::StructArea::try_from(v.0)
            .map_err(|_| InvalidGuideValue)?
            .try_into()
    }
}
impl From<t::PermissionAction> for p::PermissionAction {
    fn from(v: t::PermissionAction) -> Self {
        match v {
            t::PermissionAction::Manage => Self::Manage,
            t::PermissionAction::Read => Self::Read,
            t::PermissionAction::Insert => Self::Insert,
            t::PermissionAction::Update => Self::Update,
            t::PermissionAction::Delete => Self::Delete,
            t::PermissionAction::Export => Self::Export,
            t::PermissionAction::Import => Self::Import,
        }
    }
}
impl TryFrom<p::PermissionAction> for t::PermissionAction {
    type Error = InvalidGuideValue;
    fn try_from(v: p::PermissionAction) -> Result<Self, Self::Error> {
        match v {
            p::PermissionAction::Unspecified => Err(InvalidGuideValue),
            p::PermissionAction::Manage => Ok(Self::Manage),
            p::PermissionAction::Read => Ok(Self::Read),
            p::PermissionAction::Insert => Ok(Self::Insert),
            p::PermissionAction::Update => Ok(Self::Update),
            p::PermissionAction::Delete => Ok(Self::Delete),
            p::PermissionAction::Export => Ok(Self::Export),
            p::PermissionAction::Import => Ok(Self::Import),
        }
    }
}
impl TryFrom<ProtoEnum> for t::PermissionAction {
    type Error = InvalidGuideValue;
    fn try_from(v: ProtoEnum) -> Result<Self, Self::Error> {
        p::PermissionAction::try_from(v.0)
            .map_err(|_| InvalidGuideValue)?
            .try_into()
    }
}
impl From<t::ModuleId> for p::ModuleId {
    fn from(v: t::ModuleId) -> Self {
        match v {
            t::ModuleId::Accounting => Self::Accounting,
            t::ModuleId::ExchangeRates => Self::ExchangeRates,
            t::ModuleId::DocumentsTypst => Self::DocumentsTypst,
            t::ModuleId::DocumentsText => Self::DocumentsText,
            t::ModuleId::FinancialReports => Self::FinancialReports,
            t::ModuleId::PostingTemplates => Self::PostingTemplates,
            t::ModuleId::LegalArchive => Self::LegalArchive,
            t::ModuleId::Xml => Self::Xml,
            t::ModuleId::Einvoicing => Self::Einvoicing,
            t::ModuleId::Eshop => Self::Eshop,
            t::ModuleId::BankReconciliation => Self::BankReconciliation,
            t::ModuleId::SingleEntryAccounting => Self::SingleEntryAccounting,
            t::ModuleId::Sales => Self::Sales,
            t::ModuleId::Companies => Self::Companies,
            t::ModuleId::CompanyDirectory => Self::CompanyDirectory,
            t::ModuleId::InventoryValuation => Self::InventoryValuation,
            t::ModuleId::Pricing => Self::Pricing,
        }
    }
}
impl TryFrom<p::ModuleId> for t::ModuleId {
    type Error = InvalidGuideValue;
    fn try_from(v: p::ModuleId) -> Result<Self, Self::Error> {
        match v {
            p::ModuleId::Unspecified => Err(InvalidGuideValue),
            p::ModuleId::Accounting => Ok(Self::Accounting),
            p::ModuleId::ExchangeRates => Ok(Self::ExchangeRates),
            p::ModuleId::DocumentsTypst => Ok(Self::DocumentsTypst),
            p::ModuleId::DocumentsText => Ok(Self::DocumentsText),
            p::ModuleId::FinancialReports => Ok(Self::FinancialReports),
            p::ModuleId::PostingTemplates => Ok(Self::PostingTemplates),
            p::ModuleId::LegalArchive => Ok(Self::LegalArchive),
            p::ModuleId::Xml => Ok(Self::Xml),
            p::ModuleId::Einvoicing => Ok(Self::Einvoicing),
            p::ModuleId::Eshop => Ok(Self::Eshop),
            p::ModuleId::BankReconciliation => Ok(Self::BankReconciliation),
            p::ModuleId::SingleEntryAccounting => Ok(Self::SingleEntryAccounting),
            p::ModuleId::Sales => Ok(Self::Sales),
            p::ModuleId::Companies => Ok(Self::Companies),
            p::ModuleId::CompanyDirectory => Ok(Self::CompanyDirectory),
            p::ModuleId::InventoryValuation => Ok(Self::InventoryValuation),
            p::ModuleId::Pricing => Ok(Self::Pricing),
        }
    }
}
impl TryFrom<ProtoEnum> for t::ModuleId {
    type Error = InvalidGuideValue;
    fn try_from(v: ProtoEnum) -> Result<Self, Self::Error> {
        p::ModuleId::try_from(v.0)
            .map_err(|_| InvalidGuideValue)?
            .try_into()
    }
}
impl From<t::BlockReasonKind> for p::BlockReasonKind {
    fn from(v: t::BlockReasonKind) -> Self {
        match v {
            t::BlockReasonKind::MissingPermission => Self::MissingPermission,
            t::BlockReasonKind::ModuleDisabled => Self::ModuleDisabled,
            t::BlockReasonKind::Precondition => Self::Precondition,
        }
    }
}
impl TryFrom<p::BlockReasonKind> for t::BlockReasonKind {
    type Error = InvalidGuideValue;
    fn try_from(v: p::BlockReasonKind) -> Result<Self, Self::Error> {
        match v {
            p::BlockReasonKind::Unspecified => Err(InvalidGuideValue),
            p::BlockReasonKind::MissingPermission => Ok(Self::MissingPermission),
            p::BlockReasonKind::ModuleDisabled => Ok(Self::ModuleDisabled),
            p::BlockReasonKind::Precondition => Ok(Self::Precondition),
        }
    }
}
impl TryFrom<ProtoEnum> for t::BlockReasonKind {
    type Error = InvalidGuideValue;
    fn try_from(v: ProtoEnum) -> Result<Self, Self::Error> {
        p::BlockReasonKind::try_from(v.0)
            .map_err(|_| InvalidGuideValue)?
            .try_into()
    }
}
impl From<t::PreconditionId> for p::PreconditionId {
    fn from(v: t::PreconditionId) -> Self {
        match v {
            t::PreconditionId::LoggedIn => Self::LoggedIn,
            t::PreconditionId::ProfileSelected => Self::ProfileSelected,
            t::PreconditionId::TableSelected => Self::TableSelected,
            t::PreconditionId::ModuleConfigured => Self::ModuleConfigured,
            t::PreconditionId::PeriodOpen => Self::PeriodOpen,
            t::PreconditionId::PredecessorClosed => Self::PredecessorClosed,
            t::PreconditionId::ProfileApproved => Self::ProfileApproved,
            t::PreconditionId::ProfileNotApproved => Self::ProfileNotApproved,
            t::PreconditionId::PeriodClosed => Self::PeriodClosed,
            t::PreconditionId::LatestClosedPeriod => Self::LatestClosedPeriod,
            t::PreconditionId::AllPeriodsClosed => Self::AllPeriodsClosed,
            t::PreconditionId::NoBlockingJournals => Self::NoBlockingJournals,
            t::PreconditionId::CloseReviewReady => Self::CloseReviewReady,
            t::PreconditionId::BackupConfigured => Self::BackupConfigured,
            t::PreconditionId::EmptyInactiveDatabase => Self::EmptyInactiveDatabase,
            t::PreconditionId::ReadableDump => Self::ReadableDump,
            t::PreconditionId::DraftSaved => Self::DraftSaved,
            t::PreconditionId::NoUnsavedEdits => Self::NoUnsavedEdits,
            t::PreconditionId::NoOperationRunning => Self::NoOperationRunning,
            t::PreconditionId::TargetPermissionRequired => Self::TargetPermissionRequired,
            t::PreconditionId::TargetHierarchyRequired => Self::TargetHierarchyRequired,
        }
    }
}
impl TryFrom<p::PreconditionId> for t::PreconditionId {
    type Error = InvalidGuideValue;
    fn try_from(v: p::PreconditionId) -> Result<Self, Self::Error> {
        match v {
            p::PreconditionId::Unspecified => Err(InvalidGuideValue),
            p::PreconditionId::LoggedIn => Ok(Self::LoggedIn),
            p::PreconditionId::ProfileSelected => Ok(Self::ProfileSelected),
            p::PreconditionId::TableSelected => Ok(Self::TableSelected),
            p::PreconditionId::ModuleConfigured => Ok(Self::ModuleConfigured),
            p::PreconditionId::PeriodOpen => Ok(Self::PeriodOpen),
            p::PreconditionId::PredecessorClosed => Ok(Self::PredecessorClosed),
            p::PreconditionId::ProfileApproved => Ok(Self::ProfileApproved),
            p::PreconditionId::ProfileNotApproved => Ok(Self::ProfileNotApproved),
            p::PreconditionId::PeriodClosed => Ok(Self::PeriodClosed),
            p::PreconditionId::LatestClosedPeriod => Ok(Self::LatestClosedPeriod),
            p::PreconditionId::AllPeriodsClosed => Ok(Self::AllPeriodsClosed),
            p::PreconditionId::NoBlockingJournals => Ok(Self::NoBlockingJournals),
            p::PreconditionId::CloseReviewReady => Ok(Self::CloseReviewReady),
            p::PreconditionId::BackupConfigured => Ok(Self::BackupConfigured),
            p::PreconditionId::EmptyInactiveDatabase => Ok(Self::EmptyInactiveDatabase),
            p::PreconditionId::ReadableDump => Ok(Self::ReadableDump),
            p::PreconditionId::DraftSaved => Ok(Self::DraftSaved),
            p::PreconditionId::NoUnsavedEdits => Ok(Self::NoUnsavedEdits),
            p::PreconditionId::NoOperationRunning => Ok(Self::NoOperationRunning),
            p::PreconditionId::TargetPermissionRequired => Ok(Self::TargetPermissionRequired),
            p::PreconditionId::TargetHierarchyRequired => Ok(Self::TargetHierarchyRequired),
        }
    }
}
impl TryFrom<ProtoEnum> for t::PreconditionId {
    type Error = InvalidGuideValue;
    fn try_from(v: ProtoEnum) -> Result<Self, Self::Error> {
        p::PreconditionId::try_from(v.0)
            .map_err(|_| InvalidGuideValue)?
            .try_into()
    }
}
impl From<t::ConfirmationId> for p::ConfirmationId {
    fn from(v: t::ConfirmationId) -> Self {
        match v {
            t::ConfirmationId::ConfirmSave => Self::ConfirmSave,
            t::ConfirmationId::ConfirmDelete => Self::ConfirmDelete,
            t::ConfirmationId::ConfirmImport => Self::ConfirmImport,
            t::ConfirmationId::ConfirmExport => Self::ConfirmExport,
            t::ConfirmationId::ConfirmPeriodClose => Self::ConfirmPeriodClose,
            t::ConfirmationId::ConfirmPeriodReopen => Self::ConfirmPeriodReopen,
            t::ConfirmationId::ConfirmProfileApproval => Self::ConfirmProfileApproval,
            t::ConfirmationId::ConfirmBackup => Self::ConfirmBackup,
            t::ConfirmationId::ConfirmRestore => Self::ConfirmRestore,
        }
    }
}
impl TryFrom<p::ConfirmationId> for t::ConfirmationId {
    type Error = InvalidGuideValue;
    fn try_from(v: p::ConfirmationId) -> Result<Self, Self::Error> {
        match v {
            p::ConfirmationId::Unspecified => Err(InvalidGuideValue),
            p::ConfirmationId::ConfirmSave => Ok(Self::ConfirmSave),
            p::ConfirmationId::ConfirmDelete => Ok(Self::ConfirmDelete),
            p::ConfirmationId::ConfirmImport => Ok(Self::ConfirmImport),
            p::ConfirmationId::ConfirmExport => Ok(Self::ConfirmExport),
            p::ConfirmationId::ConfirmPeriodClose => Ok(Self::ConfirmPeriodClose),
            p::ConfirmationId::ConfirmPeriodReopen => Ok(Self::ConfirmPeriodReopen),
            p::ConfirmationId::ConfirmProfileApproval => Ok(Self::ConfirmProfileApproval),
            p::ConfirmationId::ConfirmBackup => Ok(Self::ConfirmBackup),
            p::ConfirmationId::ConfirmRestore => Ok(Self::ConfirmRestore),
        }
    }
}
impl TryFrom<ProtoEnum> for t::ConfirmationId {
    type Error = InvalidGuideValue;
    fn try_from(v: ProtoEnum) -> Result<Self, Self::Error> {
        p::ConfirmationId::try_from(v.0)
            .map_err(|_| InvalidGuideValue)?
            .try_into()
    }
}
impl From<t::EffectId> for p::EffectId {
    fn from(v: t::EffectId) -> Self {
        match v {
            t::EffectId::NavigationOnly => Self::NavigationOnly,
            t::EffectId::ChangesStructure => Self::ChangesStructure,
            t::EffectId::WritesRecords => Self::WritesRecords,
            t::EffectId::ExportsData => Self::ExportsData,
            t::EffectId::ImportsData => Self::ImportsData,
            t::EffectId::ClosesPeriod => Self::ClosesPeriod,
            t::EffectId::ReopensPeriod => Self::ReopensPeriod,
            t::EffectId::ApprovesProfilePermanently => Self::ApprovesProfilePermanently,
            t::EffectId::CreatesBackup => Self::CreatesBackup,
            t::EffectId::ChecksBackup => Self::ChecksBackup,
            t::EffectId::RestoresDatabase => Self::RestoresDatabase,
            t::EffectId::PublishesReport => Self::PublishesReport,
            t::EffectId::SavesDraft => Self::SavesDraft,
            t::EffectId::ValidatesDefinition => Self::ValidatesDefinition,
            t::EffectId::GeneratesDocument => Self::GeneratesDocument,
            t::EffectId::ReindexesSearch => Self::ReindexesSearch,
        }
    }
}
impl TryFrom<p::EffectId> for t::EffectId {
    type Error = InvalidGuideValue;
    fn try_from(v: p::EffectId) -> Result<Self, Self::Error> {
        match v {
            p::EffectId::Unspecified => Err(InvalidGuideValue),
            p::EffectId::NavigationOnly => Ok(Self::NavigationOnly),
            p::EffectId::ChangesStructure => Ok(Self::ChangesStructure),
            p::EffectId::WritesRecords => Ok(Self::WritesRecords),
            p::EffectId::ExportsData => Ok(Self::ExportsData),
            p::EffectId::ImportsData => Ok(Self::ImportsData),
            p::EffectId::ClosesPeriod => Ok(Self::ClosesPeriod),
            p::EffectId::ReopensPeriod => Ok(Self::ReopensPeriod),
            p::EffectId::ApprovesProfilePermanently => Ok(Self::ApprovesProfilePermanently),
            p::EffectId::CreatesBackup => Ok(Self::CreatesBackup),
            p::EffectId::ChecksBackup => Ok(Self::ChecksBackup),
            p::EffectId::RestoresDatabase => Ok(Self::RestoresDatabase),
            p::EffectId::PublishesReport => Ok(Self::PublishesReport),
            p::EffectId::SavesDraft => Ok(Self::SavesDraft),
            p::EffectId::ValidatesDefinition => Ok(Self::ValidatesDefinition),
            p::EffectId::GeneratesDocument => Ok(Self::GeneratesDocument),
            p::EffectId::ReindexesSearch => Ok(Self::ReindexesSearch),
        }
    }
}
impl TryFrom<ProtoEnum> for t::EffectId {
    type Error = InvalidGuideValue;
    fn try_from(v: ProtoEnum) -> Result<Self, Self::Error> {
        p::EffectId::try_from(v.0)
            .map_err(|_| InvalidGuideValue)?
            .try_into()
    }
}
impl From<t::InstructionId> for p::InstructionId {
    fn from(v: t::InstructionId) -> Self {
        match v {
            t::InstructionId::InspectCurrentPage => Self::InspectCurrentPage,
            t::InstructionId::SelectTable => Self::SelectTable,
            t::InstructionId::SelectProfile => Self::SelectProfile,
            t::InstructionId::OpenCommandPalette => Self::OpenCommandPalette,
            t::InstructionId::OpenAdmin => Self::OpenAdmin,
            t::InstructionId::OpenAuth => Self::OpenAuth,
            t::InstructionId::OpenLogin => Self::OpenLogin,
            t::InstructionId::OpenRegister => Self::OpenRegister,
            t::InstructionId::OpenChangePassword => Self::OpenChangePassword,
            t::InstructionId::OpenSshKeys => Self::OpenSshKeys,
            t::InstructionId::OpenSecurity => Self::OpenSecurity,
            t::InstructionId::OpenConnections => Self::OpenConnections,
            t::InstructionId::OpenAddLogic => Self::OpenAddLogic,
            t::InstructionId::OpenAddValidation => Self::OpenAddValidation,
            t::InstructionId::OpenAddTable => Self::OpenAddTable,
            t::InstructionId::OpenAddRules => Self::OpenAddRules,
            t::InstructionId::OpenImport => Self::OpenImport,
            t::InstructionId::OpenExport => Self::OpenExport,
            t::InstructionId::OpenValidationRule => Self::OpenValidationRule,
            t::InstructionId::OpenPrintPreview => Self::OpenPrintPreview,
            t::InstructionId::ReviewClose => Self::ReviewClose,
            t::InstructionId::ConfirmClose => Self::ConfirmClose,
            t::InstructionId::ConfirmReopen => Self::ConfirmReopen,
            t::InstructionId::ApproveProfile => Self::ApproveProfile,
            t::InstructionId::ConfirmApproval => Self::ConfirmApproval,
            t::InstructionId::FullBackup => Self::FullBackup,
            t::InstructionId::DifferentialBackup => Self::DifferentialBackup,
            t::InstructionId::IncrementalBackup => Self::IncrementalBackup,
            t::InstructionId::CheckBackup => Self::CheckBackup,
            t::InstructionId::RestoreDump => Self::RestoreDump,
            t::InstructionId::CreateTableDefinition => Self::CreateTableDefinition,
            t::InstructionId::CreateLogicScript => Self::CreateLogicScript,
            t::InstructionId::AssignColumnValidation => Self::AssignColumnValidation,
            t::InstructionId::CreateValidationSet => Self::CreateValidationSet,
            t::InstructionId::CreateValidationRule => Self::CreateValidationRule,
            t::InstructionId::ConfigureProfile => Self::ConfigureProfile,
            t::InstructionId::ManagePermissions => Self::ManagePermissions,
            t::InstructionId::ConfigureModules => Self::ConfigureModules,
            t::InstructionId::PrintDocument => Self::PrintDocument,
            t::InstructionId::ImportCsv => Self::ImportCsv,
            t::InstructionId::ExportCsv => Self::ExportCsv,
            t::InstructionId::TuiTrialBalance => Self::TuiTrialBalance,
            t::InstructionId::GuiTrialBalance => Self::GuiTrialBalance,
            t::InstructionId::TuiApproveProfile => Self::TuiApproveProfile,
            t::InstructionId::GuiReviewReopen => Self::GuiReviewReopen,
            t::InstructionId::TuiCreateValidationSet => Self::TuiCreateValidationSet,
            t::InstructionId::GuiCreateValidationSet => Self::GuiCreateValidationSet,
            t::InstructionId::GuiCreateValidationRule => Self::GuiCreateValidationRule,
            t::InstructionId::GuiPrintDocument => Self::GuiPrintDocument,
            t::InstructionId::TuiPrintDocument => Self::TuiPrintDocument,
            t::InstructionId::TuiImportCsv => Self::TuiImportCsv,
            t::InstructionId::TuiExportCsv => Self::TuiExportCsv,
            t::InstructionId::CreateProfile => Self::CreateProfile,
            t::InstructionId::EditTableDefinition => Self::EditTableDefinition,
            t::InstructionId::EditTablePresentation => Self::EditTablePresentation,
            t::InstructionId::CopyTables => Self::CopyTables,
            t::InstructionId::DeleteTable => Self::DeleteTable,
            t::InstructionId::ExportBlueprint => Self::ExportBlueprint,
            t::InstructionId::ImportBlueprint => Self::ImportBlueprint,
            t::InstructionId::ReindexTable => Self::ReindexTable,
            t::InstructionId::ReindexProfile => Self::ReindexProfile,
            t::InstructionId::CreateDatabase => Self::CreateDatabase,
            t::InstructionId::RunMigrations => Self::RunMigrations,
            t::InstructionId::CreateDump => Self::CreateDump,
            t::InstructionId::SetupBackup => Self::SetupBackup,
            t::InstructionId::StoreArchiveFile => Self::StoreArchiveFile,
            t::InstructionId::BrowseArchive => Self::BrowseArchive,
            t::InstructionId::TuiCreatePeriod => Self::TuiCreatePeriod,
            t::InstructionId::GuiCreatePeriod => Self::GuiCreatePeriod,
            t::InstructionId::TuiBookBalances => Self::TuiBookBalances,
            t::InstructionId::GuiBookBalances => Self::GuiBookBalances,
            t::InstructionId::TuiDenominationBalances => Self::TuiDenominationBalances,
            t::InstructionId::GuiDenominationBalances => Self::GuiDenominationBalances,
            t::InstructionId::TuiOpeningBalances => Self::TuiOpeningBalances,
            t::InstructionId::GuiOpeningBalances => Self::GuiOpeningBalances,
            t::InstructionId::TuiInspectJournals => Self::TuiInspectJournals,
            t::InstructionId::GuiInspectJournals => Self::GuiInspectJournals,
            t::InstructionId::CloseSingleEntryPeriod => Self::CloseSingleEntryPeriod,
            t::InstructionId::ReopenSingleEntryPeriod => Self::ReopenSingleEntryPeriod,
            t::InstructionId::PrepareCarryForward => Self::PrepareCarryForward,
            t::InstructionId::PostWithTemplate => Self::PostWithTemplate,
            t::InstructionId::FinancialStatements => Self::FinancialStatements,
            t::InstructionId::BankImport => Self::BankImport,
            t::InstructionId::BankReconcile => Self::BankReconcile,
            t::InstructionId::BankUndoResolution => Self::BankUndoResolution,
            t::InstructionId::GenerateInvoiceDocument => Self::GenerateInvoiceDocument,
            t::InstructionId::SendEinvoice => Self::SendEinvoice,
            t::InstructionId::ReceiveEinvoice => Self::ReceiveEinvoice,
            t::InstructionId::SalesDocumentTransition => Self::SalesDocumentTransition,
            t::InstructionId::InventoryValuationOperation => Self::InventoryValuationOperation,
            t::InstructionId::DeleteProfile => Self::DeleteProfile,
            t::InstructionId::ManageRolesAndGrants => Self::ManageRolesAndGrants,
            t::InstructionId::AssignUserRole => Self::AssignUserRole,
            t::InstructionId::ResetUserPassword => Self::ResetUserPassword,
            t::InstructionId::RevokeUserSessions => Self::RevokeUserSessions,
            t::InstructionId::ViewInternalErrors => Self::ViewInternalErrors,
            t::InstructionId::InspectJournalSource => Self::InspectJournalSource,
            t::InstructionId::OpenDocuments => Self::OpenDocuments,
            t::InstructionId::OpenCancel => Self::OpenCancel,
            t::InstructionId::OpenReturn => Self::OpenReturn,
            t::InstructionId::CloseBuffersToIntro => Self::CloseBuffersToIntro,
            t::InstructionId::ChooseTableInPalette => Self::ChooseTableInPalette,
            t::InstructionId::AnswerDialog => Self::AnswerDialog,
            t::InstructionId::OpenAccountingReport => Self::OpenAccountingReport,
            t::InstructionId::TuiProfileFirst => Self::TuiProfileFirst,
            t::InstructionId::GuiOpenTable => Self::GuiOpenTable,
            t::InstructionId::TuiMenuReviewClose => Self::TuiMenuReviewClose,
            t::InstructionId::TuiMenuReopen => Self::TuiMenuReopen,
        }
    }
}
impl TryFrom<p::InstructionId> for t::InstructionId {
    type Error = InvalidGuideValue;
    fn try_from(v: p::InstructionId) -> Result<Self, Self::Error> {
        match v {
            p::InstructionId::Unspecified => Err(InvalidGuideValue),
            p::InstructionId::InspectCurrentPage => Ok(Self::InspectCurrentPage),
            p::InstructionId::SelectTable => Ok(Self::SelectTable),
            p::InstructionId::SelectProfile => Ok(Self::SelectProfile),
            p::InstructionId::OpenCommandPalette => Ok(Self::OpenCommandPalette),
            p::InstructionId::OpenAdmin => Ok(Self::OpenAdmin),
            p::InstructionId::OpenAuth => Ok(Self::OpenAuth),
            p::InstructionId::OpenLogin => Ok(Self::OpenLogin),
            p::InstructionId::OpenRegister => Ok(Self::OpenRegister),
            p::InstructionId::OpenChangePassword => Ok(Self::OpenChangePassword),
            p::InstructionId::OpenSshKeys => Ok(Self::OpenSshKeys),
            p::InstructionId::OpenSecurity => Ok(Self::OpenSecurity),
            p::InstructionId::OpenConnections => Ok(Self::OpenConnections),
            p::InstructionId::OpenAddLogic => Ok(Self::OpenAddLogic),
            p::InstructionId::OpenAddValidation => Ok(Self::OpenAddValidation),
            p::InstructionId::OpenAddTable => Ok(Self::OpenAddTable),
            p::InstructionId::OpenAddRules => Ok(Self::OpenAddRules),
            p::InstructionId::OpenImport => Ok(Self::OpenImport),
            p::InstructionId::OpenExport => Ok(Self::OpenExport),
            p::InstructionId::OpenValidationRule => Ok(Self::OpenValidationRule),
            p::InstructionId::OpenPrintPreview => Ok(Self::OpenPrintPreview),
            p::InstructionId::ReviewClose => Ok(Self::ReviewClose),
            p::InstructionId::ConfirmClose => Ok(Self::ConfirmClose),
            p::InstructionId::ConfirmReopen => Ok(Self::ConfirmReopen),
            p::InstructionId::ApproveProfile => Ok(Self::ApproveProfile),
            p::InstructionId::ConfirmApproval => Ok(Self::ConfirmApproval),
            p::InstructionId::FullBackup => Ok(Self::FullBackup),
            p::InstructionId::DifferentialBackup => Ok(Self::DifferentialBackup),
            p::InstructionId::IncrementalBackup => Ok(Self::IncrementalBackup),
            p::InstructionId::CheckBackup => Ok(Self::CheckBackup),
            p::InstructionId::RestoreDump => Ok(Self::RestoreDump),
            p::InstructionId::CreateTableDefinition => Ok(Self::CreateTableDefinition),
            p::InstructionId::CreateLogicScript => Ok(Self::CreateLogicScript),
            p::InstructionId::AssignColumnValidation => Ok(Self::AssignColumnValidation),
            p::InstructionId::CreateValidationSet => Ok(Self::CreateValidationSet),
            p::InstructionId::CreateValidationRule => Ok(Self::CreateValidationRule),
            p::InstructionId::ConfigureProfile => Ok(Self::ConfigureProfile),
            p::InstructionId::ManagePermissions => Ok(Self::ManagePermissions),
            p::InstructionId::ConfigureModules => Ok(Self::ConfigureModules),
            p::InstructionId::PrintDocument => Ok(Self::PrintDocument),
            p::InstructionId::ImportCsv => Ok(Self::ImportCsv),
            p::InstructionId::ExportCsv => Ok(Self::ExportCsv),
            p::InstructionId::TuiTrialBalance => Ok(Self::TuiTrialBalance),
            p::InstructionId::GuiTrialBalance => Ok(Self::GuiTrialBalance),
            p::InstructionId::TuiApproveProfile => Ok(Self::TuiApproveProfile),
            p::InstructionId::GuiReviewReopen => Ok(Self::GuiReviewReopen),
            p::InstructionId::TuiCreateValidationSet => Ok(Self::TuiCreateValidationSet),
            p::InstructionId::GuiCreateValidationSet => Ok(Self::GuiCreateValidationSet),
            p::InstructionId::GuiCreateValidationRule => Ok(Self::GuiCreateValidationRule),
            p::InstructionId::GuiPrintDocument => Ok(Self::GuiPrintDocument),
            p::InstructionId::TuiPrintDocument => Ok(Self::TuiPrintDocument),
            p::InstructionId::TuiImportCsv => Ok(Self::TuiImportCsv),
            p::InstructionId::TuiExportCsv => Ok(Self::TuiExportCsv),
            p::InstructionId::CreateProfile => Ok(Self::CreateProfile),
            p::InstructionId::EditTableDefinition => Ok(Self::EditTableDefinition),
            p::InstructionId::EditTablePresentation => Ok(Self::EditTablePresentation),
            p::InstructionId::CopyTables => Ok(Self::CopyTables),
            p::InstructionId::DeleteTable => Ok(Self::DeleteTable),
            p::InstructionId::ExportBlueprint => Ok(Self::ExportBlueprint),
            p::InstructionId::ImportBlueprint => Ok(Self::ImportBlueprint),
            p::InstructionId::ReindexTable => Ok(Self::ReindexTable),
            p::InstructionId::ReindexProfile => Ok(Self::ReindexProfile),
            p::InstructionId::CreateDatabase => Ok(Self::CreateDatabase),
            p::InstructionId::RunMigrations => Ok(Self::RunMigrations),
            p::InstructionId::CreateDump => Ok(Self::CreateDump),
            p::InstructionId::SetupBackup => Ok(Self::SetupBackup),
            p::InstructionId::StoreArchiveFile => Ok(Self::StoreArchiveFile),
            p::InstructionId::BrowseArchive => Ok(Self::BrowseArchive),
            p::InstructionId::TuiCreatePeriod => Ok(Self::TuiCreatePeriod),
            p::InstructionId::GuiCreatePeriod => Ok(Self::GuiCreatePeriod),
            p::InstructionId::TuiBookBalances => Ok(Self::TuiBookBalances),
            p::InstructionId::GuiBookBalances => Ok(Self::GuiBookBalances),
            p::InstructionId::TuiDenominationBalances => Ok(Self::TuiDenominationBalances),
            p::InstructionId::GuiDenominationBalances => Ok(Self::GuiDenominationBalances),
            p::InstructionId::TuiOpeningBalances => Ok(Self::TuiOpeningBalances),
            p::InstructionId::GuiOpeningBalances => Ok(Self::GuiOpeningBalances),
            p::InstructionId::TuiInspectJournals => Ok(Self::TuiInspectJournals),
            p::InstructionId::GuiInspectJournals => Ok(Self::GuiInspectJournals),
            p::InstructionId::CloseSingleEntryPeriod => Ok(Self::CloseSingleEntryPeriod),
            p::InstructionId::ReopenSingleEntryPeriod => Ok(Self::ReopenSingleEntryPeriod),
            p::InstructionId::PrepareCarryForward => Ok(Self::PrepareCarryForward),
            p::InstructionId::PostWithTemplate => Ok(Self::PostWithTemplate),
            p::InstructionId::FinancialStatements => Ok(Self::FinancialStatements),
            p::InstructionId::BankImport => Ok(Self::BankImport),
            p::InstructionId::BankReconcile => Ok(Self::BankReconcile),
            p::InstructionId::BankUndoResolution => Ok(Self::BankUndoResolution),
            p::InstructionId::GenerateInvoiceDocument => Ok(Self::GenerateInvoiceDocument),
            p::InstructionId::SendEinvoice => Ok(Self::SendEinvoice),
            p::InstructionId::ReceiveEinvoice => Ok(Self::ReceiveEinvoice),
            p::InstructionId::SalesDocumentTransition => Ok(Self::SalesDocumentTransition),
            p::InstructionId::InventoryValuationOperation => Ok(Self::InventoryValuationOperation),
            p::InstructionId::DeleteProfile => Ok(Self::DeleteProfile),
            p::InstructionId::ManageRolesAndGrants => Ok(Self::ManageRolesAndGrants),
            p::InstructionId::AssignUserRole => Ok(Self::AssignUserRole),
            p::InstructionId::ResetUserPassword => Ok(Self::ResetUserPassword),
            p::InstructionId::RevokeUserSessions => Ok(Self::RevokeUserSessions),
            p::InstructionId::ViewInternalErrors => Ok(Self::ViewInternalErrors),
            p::InstructionId::InspectJournalSource => Ok(Self::InspectJournalSource),
            p::InstructionId::OpenDocuments => Ok(Self::OpenDocuments),
            p::InstructionId::OpenCancel => Ok(Self::OpenCancel),
            p::InstructionId::OpenReturn => Ok(Self::OpenReturn),
            p::InstructionId::CloseBuffersToIntro => Ok(Self::CloseBuffersToIntro),
            p::InstructionId::ChooseTableInPalette => Ok(Self::ChooseTableInPalette),
            p::InstructionId::AnswerDialog => Ok(Self::AnswerDialog),
            p::InstructionId::OpenAccountingReport => Ok(Self::OpenAccountingReport),
            p::InstructionId::TuiProfileFirst => Ok(Self::TuiProfileFirst),
            p::InstructionId::GuiOpenTable => Ok(Self::GuiOpenTable),
            p::InstructionId::TuiMenuReviewClose => Ok(Self::TuiMenuReviewClose),
            p::InstructionId::TuiMenuReopen => Ok(Self::TuiMenuReopen),
        }
    }
}
impl TryFrom<ProtoEnum> for t::InstructionId {
    type Error = InvalidGuideValue;
    fn try_from(v: ProtoEnum) -> Result<Self, Self::Error> {
        p::InstructionId::try_from(v.0)
            .map_err(|_| InvalidGuideValue)?
            .try_into()
    }
}
impl From<t::ActionId> for p::ActionId {
    fn from(v: t::ActionId) -> Self {
        match v {
            t::ActionId::EnterCommandMode => Self::EnterCommandMode,
            t::ActionId::Escape => Self::Escape,
            t::ActionId::Select => Self::Select,
            t::ActionId::Next => Self::Next,
            t::ActionId::Prev => Self::Prev,
            t::ActionId::Up => Self::Up,
            t::ActionId::Down => Self::Down,
            t::ActionId::Left => Self::Left,
            t::ActionId::Right => Self::Right,
            t::ActionId::ToggleSidebar => Self::ToggleSidebar,
            t::ActionId::ToggleBufferList => Self::ToggleBufferList,
            t::ActionId::FindFilePaletteToggle => Self::FindFilePaletteToggle,
            t::ActionId::PickerToggle => Self::PickerToggle,
            t::ActionId::FormSearch => Self::FormSearch,
            t::ActionId::CancelFormSearch => Self::CancelFormSearch,
            t::ActionId::FormFilter => Self::FormFilter,
            t::ActionId::ToggleGridView => Self::ToggleGridView,
            t::ActionId::KeybindingsPicker => Self::KeybindingsPicker,
            t::ActionId::Print => Self::Print,
            t::ActionId::Save => Self::Save,
            t::ActionId::SaveAndNextEntry => Self::SaveAndNextEntry,
            t::ActionId::SaveAndQuit => Self::SaveAndQuit,
            t::ActionId::Revert => Self::Revert,
            t::ActionId::RevertAndPreviousEntry => Self::RevertAndPreviousEntry,
            t::ActionId::PreviousEntry => Self::PreviousEntry,
            t::ActionId::NextEntry => Self::NextEntry,
            t::ActionId::DeleteEntry => Self::DeleteEntry,
            t::ActionId::ArchiveEntry => Self::ArchiveEntry,
            t::ActionId::GoToDefinition => Self::GoToDefinition,
            t::ActionId::ChooseRate => Self::ChooseRate,
            t::ActionId::AccountingRefresh => Self::AccountingRefresh,
            t::ActionId::AccountingReopen => Self::AccountingReopen,
            t::ActionId::AccountingClose => Self::AccountingClose,
            t::ActionId::Command => Self::Command,
            t::ActionId::Picker => Self::Picker,
            t::ActionId::AccountingPeriods => Self::AccountingPeriods,
            t::ActionId::Accounting => Self::Accounting,
            t::ActionId::FocusNext => Self::FocusNext,
            t::ActionId::FocusPrev => Self::FocusPrev,
            t::ActionId::CarryNextAction => Self::CarryNextAction,
            t::ActionId::CarryPreviousAction => Self::CarryPreviousAction,
            t::ActionId::CarryRule => Self::CarryRule,
            t::ActionId::CarryDeleteRule => Self::CarryDeleteRule,
            t::ActionId::CarrySearch => Self::CarrySearch,
            t::ActionId::NavUp => Self::NavUp,
            t::ActionId::NavDown => Self::NavDown,
            t::ActionId::NavLeft => Self::NavLeft,
            t::ActionId::NavRight => Self::NavRight,
            t::ActionId::MoveNext => Self::MoveNext,
            t::ActionId::MovePrevious => Self::MovePrevious,
            t::ActionId::Exit => Self::Exit,
            t::ActionId::ForceQuit => Self::ForceQuit,
            t::ActionId::Quit => Self::Quit,
            t::ActionId::PickerToggleCurrent => Self::PickerToggleCurrent,
            t::ActionId::Filter => Self::Filter,
            t::ActionId::CommandBackspace => Self::CommandBackspace,
            t::ActionId::CommandAutocomplete => Self::CommandAutocomplete,
            t::ActionId::CommandAutocompletePrevious => Self::CommandAutocompletePrevious,
            t::ActionId::NextBuffer => Self::NextBuffer,
            t::ActionId::PreviousBuffer => Self::PreviousBuffer,
            t::ActionId::CloseBuffer => Self::CloseBuffer,
            t::ActionId::SplitVertical => Self::SplitVertical,
            t::ActionId::SplitHorizontal => Self::SplitHorizontal,
            t::ActionId::ClosePane => Self::ClosePane,
            t::ActionId::FocusNextPane => Self::FocusNextPane,
            t::ActionId::FocusPrevPane => Self::FocusPrevPane,
            t::ActionId::IntroTableBackspace => Self::IntroTableBackspace,
            t::ActionId::FocusUp => Self::FocusUp,
            t::ActionId::FocusDown => Self::FocusDown,
            t::ActionId::FocusLeft => Self::FocusLeft,
            t::ActionId::FocusRight => Self::FocusRight,
            t::ActionId::Activate => Self::Activate,
            t::ActionId::LeaveSection => Self::LeaveSection,
            t::ActionId::PrevBuffer => Self::PrevBuffer,
            t::ActionId::NextPane => Self::NextPane,
            t::ActionId::PrevPane => Self::PrevPane,
            t::ActionId::MoveLeft => Self::MoveLeft,
            t::ActionId::MoveRight => Self::MoveRight,
            t::ActionId::MoveUp => Self::MoveUp,
            t::ActionId::MoveDown => Self::MoveDown,
            t::ActionId::NextField => Self::NextField,
            t::ActionId::PrevField => Self::PrevField,
            t::ActionId::MoveLineStart => Self::MoveLineStart,
            t::ActionId::MoveLineEnd => Self::MoveLineEnd,
            t::ActionId::MoveHalfPageUp => Self::MoveHalfPageUp,
            t::ActionId::MoveHalfPageDown => Self::MoveHalfPageDown,
            t::ActionId::MoveFirstLine => Self::MoveFirstLine,
            t::ActionId::MoveLastLine => Self::MoveLastLine,
            t::ActionId::MoveWordNext => Self::MoveWordNext,
            t::ActionId::MoveWordPrev => Self::MoveWordPrev,
            t::ActionId::MoveWordEnd => Self::MoveWordEnd,
            t::ActionId::MoveWordEndPrev => Self::MoveWordEndPrev,
            t::ActionId::MoveBigWordNext => Self::MoveBigWordNext,
            t::ActionId::MoveBigWordPrev => Self::MoveBigWordPrev,
            t::ActionId::MoveBigWordEnd => Self::MoveBigWordEnd,
            t::ActionId::MoveBigWordEndPrev => Self::MoveBigWordEndPrev,
            t::ActionId::DeleteCharBackward => Self::DeleteCharBackward,
            t::ActionId::DeleteCharForward => Self::DeleteCharForward,
            t::ActionId::Undo => Self::Undo,
            t::ActionId::Redo => Self::Redo,
            t::ActionId::OpenLineBelow => Self::OpenLineBelow,
            t::ActionId::OpenLineAbove => Self::OpenLineAbove,
            t::ActionId::EnterEditModeLineStart => Self::EnterEditModeLineStart,
            t::ActionId::EnterEditModeLineEnd => Self::EnterEditModeLineEnd,
            t::ActionId::DeleteLine => Self::DeleteLine,
            t::ActionId::DeleteToLineEnd => Self::DeleteToLineEnd,
            t::ActionId::ChangeLine => Self::ChangeLine,
            t::ActionId::ChangeToLineEnd => Self::ChangeToLineEnd,
            t::ActionId::OperatorDelete => Self::OperatorDelete,
            t::ActionId::OperatorChange => Self::OperatorChange,
            t::ActionId::OperatorYank => Self::OperatorYank,
            t::ActionId::JoinLineBelow => Self::JoinLineBelow,
            t::ActionId::YankLine => Self::YankLine,
            t::ActionId::PasteAfter => Self::PasteAfter,
            t::ActionId::PasteBefore => Self::PasteBefore,
            t::ActionId::OpenSuggestions => Self::OpenSuggestions,
            t::ActionId::EnterDecider => Self::EnterDecider,
            t::ActionId::EnterEditModeBefore => Self::EnterEditModeBefore,
            t::ActionId::EnterEditModeAfter => Self::EnterEditModeAfter,
            t::ActionId::ExitEditMode => Self::ExitEditMode,
            t::ActionId::EnterHighlightMode => Self::EnterHighlightMode,
            t::ActionId::EnterHighlightModeLinewise => Self::EnterHighlightModeLinewise,
            t::ActionId::ExitHighlightMode => Self::ExitHighlightMode,
            t::ActionId::DeleteSelection => Self::DeleteSelection,
            t::ActionId::DeleteSelectionNoYank => Self::DeleteSelectionNoyank,
            t::ActionId::ChangeSelection => Self::ChangeSelection,
            t::ActionId::ChangeSelectionNoYank => Self::ChangeSelectionNoyank,
            t::ActionId::YankSelection => Self::YankSelection,
            t::ActionId::CollapseSelection => Self::CollapseSelection,
            t::ActionId::ExtendLineBelow => Self::ExtendLineBelow,
            t::ActionId::ExtendToLineBounds => Self::ExtendToLineBounds,
            t::ActionId::SearchNext => Self::SearchNext,
            t::ActionId::SearchPrev => Self::SearchPrev,
            t::ActionId::SelectAll => Self::SelectAll,
            t::ActionId::FlipSelections => Self::FlipSelections,
            t::ActionId::SwitchCase => Self::SwitchCase,
            t::ActionId::SwitchToLowercase => Self::SwitchToLowercase,
            t::ActionId::SwitchToUppercase => Self::SwitchToUppercase,
            t::ActionId::TrimSelections => Self::TrimSelections,
            t::ActionId::GotoFirstNonWhitespace => Self::GotoFirstNonwhitespace,
            t::ActionId::MovePageUp => Self::MovePageUp,
            t::ActionId::MovePageDown => Self::MovePageDown,
            t::ActionId::SearchSelection => Self::SearchSelection,
            t::ActionId::EnsureSelectionForward => Self::EnsureSelectionForward,
            t::ActionId::MatchBrackets => Self::MatchBrackets,
            t::ActionId::IndentSelection => Self::IndentSelection,
            t::ActionId::UnindentSelection => Self::UnindentSelection,
            t::ActionId::IncrementNumber => Self::IncrementNumber,
            t::ActionId::DecrementNumber => Self::DecrementNumber,
            t::ActionId::FindNextChar => Self::FindNextChar,
            t::ActionId::FindPrevChar => Self::FindPrevChar,
            t::ActionId::TillNextChar => Self::TillNextChar,
            t::ActionId::TillPrevChar => Self::TillPrevChar,
            t::ActionId::ReplaceChar => Self::ReplaceChar,
            t::ActionId::RepeatLastFind => Self::RepeatLastFind,
            t::ActionId::RepeatLastFindReverse => Self::RepeatLastFindReverse,
            t::ActionId::SurroundAdd => Self::SurroundAdd,
            t::ActionId::SurroundDelete => Self::SurroundDelete,
            t::ActionId::SurroundReplace => Self::SurroundReplace,
            t::ActionId::DeleteWordBackward => Self::DeleteWordBackward,
            t::ActionId::DeleteToLineStart => Self::DeleteToLineStart,
            t::ActionId::DeleteWordForward => Self::DeleteWordForward,
            t::ActionId::ClearSearch => Self::ClearSearch,
            t::ActionId::MoveLineUp => Self::MoveLineUp,
            t::ActionId::MoveLineDown => Self::MoveLineDown,
            t::ActionId::DuplicateLineUp => Self::DuplicateLineUp,
            t::ActionId::DuplicateLineDown => Self::DuplicateLineDown,
            t::ActionId::CopyLine => Self::CopyLine,
            t::ActionId::CutLine => Self::CutLine,
            t::ActionId::SelectLeft => Self::SelectLeft,
            t::ActionId::SelectRight => Self::SelectRight,
            t::ActionId::SelectUp => Self::SelectUp,
            t::ActionId::SelectDown => Self::SelectDown,
            t::ActionId::SelectWordPrev => Self::SelectWordPrev,
            t::ActionId::SelectWordNext => Self::SelectWordNext,
            t::ActionId::SelectLineStart => Self::SelectLineStart,
            t::ActionId::SelectLineEnd => Self::SelectLineEnd,
            t::ActionId::SelectDocStart => Self::SelectDocStart,
            t::ActionId::SelectDocEnd => Self::SelectDocEnd,
            t::ActionId::IntroTable0 => Self::IntroTable0,
            t::ActionId::IntroTable1 => Self::IntroTable1,
            t::ActionId::IntroTable2 => Self::IntroTable2,
            t::ActionId::IntroTable3 => Self::IntroTable3,
            t::ActionId::IntroTable4 => Self::IntroTable4,
            t::ActionId::IntroTable5 => Self::IntroTable5,
            t::ActionId::IntroTable6 => Self::IntroTable6,
            t::ActionId::IntroTable7 => Self::IntroTable7,
            t::ActionId::IntroTable8 => Self::IntroTable8,
            t::ActionId::IntroTable9 => Self::IntroTable9,
        }
    }
}
impl TryFrom<p::ActionId> for t::ActionId {
    type Error = InvalidGuideValue;
    fn try_from(v: p::ActionId) -> Result<Self, Self::Error> {
        match v {
            p::ActionId::Unspecified => Err(InvalidGuideValue),
            p::ActionId::EnterCommandMode => Ok(Self::EnterCommandMode),
            p::ActionId::Escape => Ok(Self::Escape),
            p::ActionId::Select => Ok(Self::Select),
            p::ActionId::Next => Ok(Self::Next),
            p::ActionId::Prev => Ok(Self::Prev),
            p::ActionId::Up => Ok(Self::Up),
            p::ActionId::Down => Ok(Self::Down),
            p::ActionId::Left => Ok(Self::Left),
            p::ActionId::Right => Ok(Self::Right),
            p::ActionId::ToggleSidebar => Ok(Self::ToggleSidebar),
            p::ActionId::ToggleBufferList => Ok(Self::ToggleBufferList),
            p::ActionId::FindFilePaletteToggle => Ok(Self::FindFilePaletteToggle),
            p::ActionId::PickerToggle => Ok(Self::PickerToggle),
            p::ActionId::FormSearch => Ok(Self::FormSearch),
            p::ActionId::CancelFormSearch => Ok(Self::CancelFormSearch),
            p::ActionId::FormFilter => Ok(Self::FormFilter),
            p::ActionId::ToggleGridView => Ok(Self::ToggleGridView),
            p::ActionId::KeybindingsPicker => Ok(Self::KeybindingsPicker),
            p::ActionId::Print => Ok(Self::Print),
            p::ActionId::Save => Ok(Self::Save),
            p::ActionId::SaveAndNextEntry => Ok(Self::SaveAndNextEntry),
            p::ActionId::SaveAndQuit => Ok(Self::SaveAndQuit),
            p::ActionId::Revert => Ok(Self::Revert),
            p::ActionId::RevertAndPreviousEntry => Ok(Self::RevertAndPreviousEntry),
            p::ActionId::PreviousEntry => Ok(Self::PreviousEntry),
            p::ActionId::NextEntry => Ok(Self::NextEntry),
            p::ActionId::DeleteEntry => Ok(Self::DeleteEntry),
            p::ActionId::ArchiveEntry => Ok(Self::ArchiveEntry),
            p::ActionId::GoToDefinition => Ok(Self::GoToDefinition),
            p::ActionId::ChooseRate => Ok(Self::ChooseRate),
            p::ActionId::AccountingRefresh => Ok(Self::AccountingRefresh),
            p::ActionId::AccountingReopen => Ok(Self::AccountingReopen),
            p::ActionId::AccountingClose => Ok(Self::AccountingClose),
            p::ActionId::Command => Ok(Self::Command),
            p::ActionId::Picker => Ok(Self::Picker),
            p::ActionId::AccountingPeriods => Ok(Self::AccountingPeriods),
            p::ActionId::Accounting => Ok(Self::Accounting),
            p::ActionId::FocusNext => Ok(Self::FocusNext),
            p::ActionId::FocusPrev => Ok(Self::FocusPrev),
            p::ActionId::CarryNextAction => Ok(Self::CarryNextAction),
            p::ActionId::CarryPreviousAction => Ok(Self::CarryPreviousAction),
            p::ActionId::CarryRule => Ok(Self::CarryRule),
            p::ActionId::CarryDeleteRule => Ok(Self::CarryDeleteRule),
            p::ActionId::CarrySearch => Ok(Self::CarrySearch),
            p::ActionId::NavUp => Ok(Self::NavUp),
            p::ActionId::NavDown => Ok(Self::NavDown),
            p::ActionId::NavLeft => Ok(Self::NavLeft),
            p::ActionId::NavRight => Ok(Self::NavRight),
            p::ActionId::MoveNext => Ok(Self::MoveNext),
            p::ActionId::MovePrevious => Ok(Self::MovePrevious),
            p::ActionId::Exit => Ok(Self::Exit),
            p::ActionId::ForceQuit => Ok(Self::ForceQuit),
            p::ActionId::Quit => Ok(Self::Quit),
            p::ActionId::PickerToggleCurrent => Ok(Self::PickerToggleCurrent),
            p::ActionId::Filter => Ok(Self::Filter),
            p::ActionId::CommandBackspace => Ok(Self::CommandBackspace),
            p::ActionId::CommandAutocomplete => Ok(Self::CommandAutocomplete),
            p::ActionId::CommandAutocompletePrevious => Ok(Self::CommandAutocompletePrevious),
            p::ActionId::NextBuffer => Ok(Self::NextBuffer),
            p::ActionId::PreviousBuffer => Ok(Self::PreviousBuffer),
            p::ActionId::CloseBuffer => Ok(Self::CloseBuffer),
            p::ActionId::SplitVertical => Ok(Self::SplitVertical),
            p::ActionId::SplitHorizontal => Ok(Self::SplitHorizontal),
            p::ActionId::ClosePane => Ok(Self::ClosePane),
            p::ActionId::FocusNextPane => Ok(Self::FocusNextPane),
            p::ActionId::FocusPrevPane => Ok(Self::FocusPrevPane),
            p::ActionId::IntroTableBackspace => Ok(Self::IntroTableBackspace),
            p::ActionId::FocusUp => Ok(Self::FocusUp),
            p::ActionId::FocusDown => Ok(Self::FocusDown),
            p::ActionId::FocusLeft => Ok(Self::FocusLeft),
            p::ActionId::FocusRight => Ok(Self::FocusRight),
            p::ActionId::Activate => Ok(Self::Activate),
            p::ActionId::LeaveSection => Ok(Self::LeaveSection),
            p::ActionId::PrevBuffer => Ok(Self::PrevBuffer),
            p::ActionId::NextPane => Ok(Self::NextPane),
            p::ActionId::PrevPane => Ok(Self::PrevPane),
            p::ActionId::MoveLeft => Ok(Self::MoveLeft),
            p::ActionId::MoveRight => Ok(Self::MoveRight),
            p::ActionId::MoveUp => Ok(Self::MoveUp),
            p::ActionId::MoveDown => Ok(Self::MoveDown),
            p::ActionId::NextField => Ok(Self::NextField),
            p::ActionId::PrevField => Ok(Self::PrevField),
            p::ActionId::MoveLineStart => Ok(Self::MoveLineStart),
            p::ActionId::MoveLineEnd => Ok(Self::MoveLineEnd),
            p::ActionId::MoveHalfPageUp => Ok(Self::MoveHalfPageUp),
            p::ActionId::MoveHalfPageDown => Ok(Self::MoveHalfPageDown),
            p::ActionId::MoveFirstLine => Ok(Self::MoveFirstLine),
            p::ActionId::MoveLastLine => Ok(Self::MoveLastLine),
            p::ActionId::MoveWordNext => Ok(Self::MoveWordNext),
            p::ActionId::MoveWordPrev => Ok(Self::MoveWordPrev),
            p::ActionId::MoveWordEnd => Ok(Self::MoveWordEnd),
            p::ActionId::MoveWordEndPrev => Ok(Self::MoveWordEndPrev),
            p::ActionId::MoveBigWordNext => Ok(Self::MoveBigWordNext),
            p::ActionId::MoveBigWordPrev => Ok(Self::MoveBigWordPrev),
            p::ActionId::MoveBigWordEnd => Ok(Self::MoveBigWordEnd),
            p::ActionId::MoveBigWordEndPrev => Ok(Self::MoveBigWordEndPrev),
            p::ActionId::DeleteCharBackward => Ok(Self::DeleteCharBackward),
            p::ActionId::DeleteCharForward => Ok(Self::DeleteCharForward),
            p::ActionId::Undo => Ok(Self::Undo),
            p::ActionId::Redo => Ok(Self::Redo),
            p::ActionId::OpenLineBelow => Ok(Self::OpenLineBelow),
            p::ActionId::OpenLineAbove => Ok(Self::OpenLineAbove),
            p::ActionId::EnterEditModeLineStart => Ok(Self::EnterEditModeLineStart),
            p::ActionId::EnterEditModeLineEnd => Ok(Self::EnterEditModeLineEnd),
            p::ActionId::DeleteLine => Ok(Self::DeleteLine),
            p::ActionId::DeleteToLineEnd => Ok(Self::DeleteToLineEnd),
            p::ActionId::ChangeLine => Ok(Self::ChangeLine),
            p::ActionId::ChangeToLineEnd => Ok(Self::ChangeToLineEnd),
            p::ActionId::OperatorDelete => Ok(Self::OperatorDelete),
            p::ActionId::OperatorChange => Ok(Self::OperatorChange),
            p::ActionId::OperatorYank => Ok(Self::OperatorYank),
            p::ActionId::JoinLineBelow => Ok(Self::JoinLineBelow),
            p::ActionId::YankLine => Ok(Self::YankLine),
            p::ActionId::PasteAfter => Ok(Self::PasteAfter),
            p::ActionId::PasteBefore => Ok(Self::PasteBefore),
            p::ActionId::OpenSuggestions => Ok(Self::OpenSuggestions),
            p::ActionId::EnterDecider => Ok(Self::EnterDecider),
            p::ActionId::EnterEditModeBefore => Ok(Self::EnterEditModeBefore),
            p::ActionId::EnterEditModeAfter => Ok(Self::EnterEditModeAfter),
            p::ActionId::ExitEditMode => Ok(Self::ExitEditMode),
            p::ActionId::EnterHighlightMode => Ok(Self::EnterHighlightMode),
            p::ActionId::EnterHighlightModeLinewise => Ok(Self::EnterHighlightModeLinewise),
            p::ActionId::ExitHighlightMode => Ok(Self::ExitHighlightMode),
            p::ActionId::DeleteSelection => Ok(Self::DeleteSelection),
            p::ActionId::DeleteSelectionNoyank => Ok(Self::DeleteSelectionNoYank),
            p::ActionId::ChangeSelection => Ok(Self::ChangeSelection),
            p::ActionId::ChangeSelectionNoyank => Ok(Self::ChangeSelectionNoYank),
            p::ActionId::YankSelection => Ok(Self::YankSelection),
            p::ActionId::CollapseSelection => Ok(Self::CollapseSelection),
            p::ActionId::ExtendLineBelow => Ok(Self::ExtendLineBelow),
            p::ActionId::ExtendToLineBounds => Ok(Self::ExtendToLineBounds),
            p::ActionId::SearchNext => Ok(Self::SearchNext),
            p::ActionId::SearchPrev => Ok(Self::SearchPrev),
            p::ActionId::SelectAll => Ok(Self::SelectAll),
            p::ActionId::FlipSelections => Ok(Self::FlipSelections),
            p::ActionId::SwitchCase => Ok(Self::SwitchCase),
            p::ActionId::SwitchToLowercase => Ok(Self::SwitchToLowercase),
            p::ActionId::SwitchToUppercase => Ok(Self::SwitchToUppercase),
            p::ActionId::TrimSelections => Ok(Self::TrimSelections),
            p::ActionId::GotoFirstNonwhitespace => Ok(Self::GotoFirstNonWhitespace),
            p::ActionId::MovePageUp => Ok(Self::MovePageUp),
            p::ActionId::MovePageDown => Ok(Self::MovePageDown),
            p::ActionId::SearchSelection => Ok(Self::SearchSelection),
            p::ActionId::EnsureSelectionForward => Ok(Self::EnsureSelectionForward),
            p::ActionId::MatchBrackets => Ok(Self::MatchBrackets),
            p::ActionId::IndentSelection => Ok(Self::IndentSelection),
            p::ActionId::UnindentSelection => Ok(Self::UnindentSelection),
            p::ActionId::IncrementNumber => Ok(Self::IncrementNumber),
            p::ActionId::DecrementNumber => Ok(Self::DecrementNumber),
            p::ActionId::FindNextChar => Ok(Self::FindNextChar),
            p::ActionId::FindPrevChar => Ok(Self::FindPrevChar),
            p::ActionId::TillNextChar => Ok(Self::TillNextChar),
            p::ActionId::TillPrevChar => Ok(Self::TillPrevChar),
            p::ActionId::ReplaceChar => Ok(Self::ReplaceChar),
            p::ActionId::RepeatLastFind => Ok(Self::RepeatLastFind),
            p::ActionId::RepeatLastFindReverse => Ok(Self::RepeatLastFindReverse),
            p::ActionId::SurroundAdd => Ok(Self::SurroundAdd),
            p::ActionId::SurroundDelete => Ok(Self::SurroundDelete),
            p::ActionId::SurroundReplace => Ok(Self::SurroundReplace),
            p::ActionId::DeleteWordBackward => Ok(Self::DeleteWordBackward),
            p::ActionId::DeleteToLineStart => Ok(Self::DeleteToLineStart),
            p::ActionId::DeleteWordForward => Ok(Self::DeleteWordForward),
            p::ActionId::ClearSearch => Ok(Self::ClearSearch),
            p::ActionId::MoveLineUp => Ok(Self::MoveLineUp),
            p::ActionId::MoveLineDown => Ok(Self::MoveLineDown),
            p::ActionId::DuplicateLineUp => Ok(Self::DuplicateLineUp),
            p::ActionId::DuplicateLineDown => Ok(Self::DuplicateLineDown),
            p::ActionId::CopyLine => Ok(Self::CopyLine),
            p::ActionId::CutLine => Ok(Self::CutLine),
            p::ActionId::SelectLeft => Ok(Self::SelectLeft),
            p::ActionId::SelectRight => Ok(Self::SelectRight),
            p::ActionId::SelectUp => Ok(Self::SelectUp),
            p::ActionId::SelectDown => Ok(Self::SelectDown),
            p::ActionId::SelectWordPrev => Ok(Self::SelectWordPrev),
            p::ActionId::SelectWordNext => Ok(Self::SelectWordNext),
            p::ActionId::SelectLineStart => Ok(Self::SelectLineStart),
            p::ActionId::SelectLineEnd => Ok(Self::SelectLineEnd),
            p::ActionId::SelectDocStart => Ok(Self::SelectDocStart),
            p::ActionId::SelectDocEnd => Ok(Self::SelectDocEnd),
            p::ActionId::Lowercase => Err(InvalidGuideValue),
            p::ActionId::Uppercase => Err(InvalidGuideValue),
            p::ActionId::IntroTable0 => Ok(Self::IntroTable0),
            p::ActionId::IntroTable1 => Ok(Self::IntroTable1),
            p::ActionId::IntroTable2 => Ok(Self::IntroTable2),
            p::ActionId::IntroTable3 => Ok(Self::IntroTable3),
            p::ActionId::IntroTable4 => Ok(Self::IntroTable4),
            p::ActionId::IntroTable5 => Ok(Self::IntroTable5),
            p::ActionId::IntroTable6 => Ok(Self::IntroTable6),
            p::ActionId::IntroTable7 => Ok(Self::IntroTable7),
            p::ActionId::IntroTable8 => Ok(Self::IntroTable8),
            p::ActionId::IntroTable9 => Ok(Self::IntroTable9),
        }
    }
}
impl TryFrom<ProtoEnum> for t::ActionId {
    type Error = InvalidGuideValue;
    fn try_from(v: ProtoEnum) -> Result<Self, Self::Error> {
        p::ActionId::try_from(v.0)
            .map_err(|_| InvalidGuideValue)?
            .try_into()
    }
}
impl From<t::CommandAlias> for p::CommandAlias {
    fn from(v: t::CommandAlias) -> Self {
        match v {
            t::CommandAlias::FindFile => Self::FindFile,
            t::CommandAlias::Print => Self::Print,
        }
    }
}
impl TryFrom<p::CommandAlias> for t::CommandAlias {
    type Error = InvalidGuideValue;
    fn try_from(v: p::CommandAlias) -> Result<Self, Self::Error> {
        match v {
            p::CommandAlias::Unspecified => Err(InvalidGuideValue),
            p::CommandAlias::FindFile => Ok(Self::FindFile),
            p::CommandAlias::Print => Ok(Self::Print),
        }
    }
}
impl TryFrom<ProtoEnum> for t::CommandAlias {
    type Error = InvalidGuideValue;
    fn try_from(v: ProtoEnum) -> Result<Self, Self::Error> {
        p::CommandAlias::try_from(v.0)
            .map_err(|_| InvalidGuideValue)?
            .try_into()
    }
}
impl From<t::GuiRoute> for p::GuiRoute {
    fn from(v: t::GuiRoute) -> Self {
        match v {
            t::GuiRoute::Home => Self::Home,
            t::GuiRoute::Tables => Self::Tables,
            t::GuiRoute::DataEntrySettings => Self::DataEntrySettings,
            t::GuiRoute::Record => Self::Record,
            t::GuiRoute::KeybindingDiagnostics => Self::KeybindingDiagnostics,
            t::GuiRoute::Settings => Self::Settings,
            t::GuiRoute::Import => Self::Import,
            t::GuiRoute::Export => Self::Export,
            t::GuiRoute::Documents => Self::Documents,
            t::GuiRoute::History => Self::History,
            t::GuiRoute::Print => Self::Print,
            t::GuiRoute::Permissions => Self::Permissions,
            t::GuiRoute::Admin => Self::Admin,
            t::GuiRoute::PostingTemplates => Self::PostingTemplates,
            t::GuiRoute::TableSettings => Self::TableSettings,
            t::GuiRoute::ProfileSettings => Self::ProfileSettings,
            t::GuiRoute::CreateTable => Self::CreateTable,
            t::GuiRoute::Logic => Self::Logic,
            t::GuiRoute::Validation => Self::Validation,
            t::GuiRoute::ExchangeRates => Self::ExchangeRates,
            t::GuiRoute::Sales => Self::Sales,
            t::GuiRoute::Eshop => Self::Eshop,
            t::GuiRoute::BankReconciliation => Self::BankReconciliation,
            t::GuiRoute::Pricing => Self::Pricing,
            t::GuiRoute::Einvoicing => Self::Einvoicing,
            t::GuiRoute::LegalArchive => Self::LegalArchive,
            t::GuiRoute::Inventory => Self::Inventory,
            t::GuiRoute::Errors => Self::Errors,
            t::GuiRoute::Analytics => Self::Analytics,
            t::GuiRoute::Accounting => Self::Accounting,
            t::GuiRoute::Server => Self::Server,
            t::GuiRoute::Security => Self::Security,
        }
    }
}
impl TryFrom<p::GuiRoute> for t::GuiRoute {
    type Error = InvalidGuideValue;
    fn try_from(v: p::GuiRoute) -> Result<Self, Self::Error> {
        match v {
            p::GuiRoute::Unspecified => Err(InvalidGuideValue),
            p::GuiRoute::Home => Ok(Self::Home),
            p::GuiRoute::Tables => Ok(Self::Tables),
            p::GuiRoute::DataEntrySettings => Ok(Self::DataEntrySettings),
            p::GuiRoute::Record => Ok(Self::Record),
            p::GuiRoute::KeybindingDiagnostics => Ok(Self::KeybindingDiagnostics),
            p::GuiRoute::Settings => Ok(Self::Settings),
            p::GuiRoute::Import => Ok(Self::Import),
            p::GuiRoute::Export => Ok(Self::Export),
            p::GuiRoute::Documents => Ok(Self::Documents),
            p::GuiRoute::History => Ok(Self::History),
            p::GuiRoute::Print => Ok(Self::Print),
            p::GuiRoute::Permissions => Ok(Self::Permissions),
            p::GuiRoute::Admin => Ok(Self::Admin),
            p::GuiRoute::PostingTemplates => Ok(Self::PostingTemplates),
            p::GuiRoute::TableSettings => Ok(Self::TableSettings),
            p::GuiRoute::ProfileSettings => Ok(Self::ProfileSettings),
            p::GuiRoute::CreateTable => Ok(Self::CreateTable),
            p::GuiRoute::Logic => Ok(Self::Logic),
            p::GuiRoute::Validation => Ok(Self::Validation),
            p::GuiRoute::ExchangeRates => Ok(Self::ExchangeRates),
            p::GuiRoute::Sales => Ok(Self::Sales),
            p::GuiRoute::Eshop => Ok(Self::Eshop),
            p::GuiRoute::BankReconciliation => Ok(Self::BankReconciliation),
            p::GuiRoute::Pricing => Ok(Self::Pricing),
            p::GuiRoute::Einvoicing => Ok(Self::Einvoicing),
            p::GuiRoute::LegalArchive => Ok(Self::LegalArchive),
            p::GuiRoute::Inventory => Ok(Self::Inventory),
            p::GuiRoute::Errors => Ok(Self::Errors),
            p::GuiRoute::Analytics => Ok(Self::Analytics),
            p::GuiRoute::Accounting => Ok(Self::Accounting),
            p::GuiRoute::Server => Ok(Self::Server),
            p::GuiRoute::Security => Ok(Self::Security),
        }
    }
}
impl TryFrom<ProtoEnum> for t::GuiRoute {
    type Error = InvalidGuideValue;
    fn try_from(v: ProtoEnum) -> Result<Self, Self::Error> {
        p::GuiRoute::try_from(v.0)
            .map_err(|_| InvalidGuideValue)?
            .try_into()
    }
}
impl From<t::ResourceKind> for p::ResourceKind {
    fn from(v: t::ResourceKind) -> Self {
        match v {
            t::ResourceKind::Table => Self::Table,
            t::ResourceKind::Profile => Self::Profile,
            t::ResourceKind::Journal => Self::Journal,
            t::ResourceKind::ExchangeRates => Self::ExchangeRates,
            t::ResourceKind::StructuralArea => Self::StructuralArea,
            t::ResourceKind::Diagnostics => Self::Diagnostics,
            t::ResourceKind::AllData => Self::AllData,
            t::ResourceKind::AllJournals => Self::AllJournals,
            t::ResourceKind::AllExchangeRates => Self::AllExchangeRates,
        }
    }
}
impl TryFrom<p::ResourceKind> for t::ResourceKind {
    type Error = InvalidGuideValue;
    fn try_from(v: p::ResourceKind) -> Result<Self, Self::Error> {
        match v {
            p::ResourceKind::Unspecified => Err(InvalidGuideValue),
            p::ResourceKind::Table => Ok(Self::Table),
            p::ResourceKind::Profile => Ok(Self::Profile),
            p::ResourceKind::Journal => Ok(Self::Journal),
            p::ResourceKind::ExchangeRates => Ok(Self::ExchangeRates),
            p::ResourceKind::StructuralArea => Ok(Self::StructuralArea),
            p::ResourceKind::Diagnostics => Ok(Self::Diagnostics),
            p::ResourceKind::AllData => Ok(Self::AllData),
            p::ResourceKind::AllJournals => Ok(Self::AllJournals),
            p::ResourceKind::AllExchangeRates => Ok(Self::AllExchangeRates),
        }
    }
}
impl TryFrom<ProtoEnum> for t::ResourceKind {
    type Error = InvalidGuideValue;
    fn try_from(v: ProtoEnum) -> Result<Self, Self::Error> {
        p::ResourceKind::try_from(v.0)
            .map_err(|_| InvalidGuideValue)?
            .try_into()
    }
}
impl From<t::PermissionEffect> for p::PermissionEffect {
    fn from(v: t::PermissionEffect) -> Self {
        match v {
            t::PermissionEffect::Allow => Self::Allow,
            t::PermissionEffect::Deny => Self::Deny,
        }
    }
}
impl TryFrom<p::PermissionEffect> for t::PermissionEffect {
    type Error = InvalidGuideValue;
    fn try_from(v: p::PermissionEffect) -> Result<Self, Self::Error> {
        match v {
            p::PermissionEffect::Unspecified => Err(InvalidGuideValue),
            p::PermissionEffect::Allow => Ok(Self::Allow),
            p::PermissionEffect::Deny => Ok(Self::Deny),
        }
    }
}
impl TryFrom<ProtoEnum> for t::PermissionEffect {
    type Error = InvalidGuideValue;
    fn try_from(v: ProtoEnum) -> Result<Self, Self::Error> {
        p::PermissionEffect::try_from(v.0)
            .map_err(|_| InvalidGuideValue)?
            .try_into()
    }
}
impl From<t::DecisionOrigin> for p::DecisionOrigin {
    fn from(v: t::DecisionOrigin) -> Self {
        match v {
            t::DecisionOrigin::Direct => Self::Direct,
            t::DecisionOrigin::Inherited => Self::Inherited,
            t::DecisionOrigin::None => Self::None,
        }
    }
}
impl TryFrom<p::DecisionOrigin> for t::DecisionOrigin {
    type Error = InvalidGuideValue;
    fn try_from(v: p::DecisionOrigin) -> Result<Self, Self::Error> {
        match v {
            p::DecisionOrigin::Unspecified => Err(InvalidGuideValue),
            p::DecisionOrigin::Direct => Ok(Self::Direct),
            p::DecisionOrigin::Inherited => Ok(Self::Inherited),
            p::DecisionOrigin::None => Ok(Self::None),
        }
    }
}
impl TryFrom<ProtoEnum> for t::DecisionOrigin {
    type Error = InvalidGuideValue;
    fn try_from(v: ProtoEnum) -> Result<Self, Self::Error> {
        p::DecisionOrigin::try_from(v.0)
            .map_err(|_| InvalidGuideValue)?
            .try_into()
    }
}
impl From<t::TableKind> for p::TableKind {
    fn from(v: t::TableKind) -> Self {
        match v {
            t::TableKind::System => Self::System,
            t::TableKind::Dynamic => Self::Dynamic,
        }
    }
}
impl TryFrom<p::TableKind> for t::TableKind {
    type Error = InvalidGuideValue;
    fn try_from(v: p::TableKind) -> Result<Self, Self::Error> {
        match v {
            p::TableKind::Unspecified => Err(InvalidGuideValue),
            p::TableKind::System => Ok(Self::System),
            p::TableKind::Dynamic => Ok(Self::Dynamic),
        }
    }
}
impl TryFrom<ProtoEnum> for t::TableKind {
    type Error = InvalidGuideValue;
    fn try_from(v: ProtoEnum) -> Result<Self, Self::Error> {
        p::TableKind::try_from(v.0)
            .map_err(|_| InvalidGuideValue)?
            .try_into()
    }
}
impl From<t::PeriodKind> for p::PeriodKind {
    fn from(v: t::PeriodKind) -> Self {
        match v {
            t::PeriodKind::Month => Self::Month,
            t::PeriodKind::Year => Self::Year,
            t::PeriodKind::Partial => Self::Partial,
        }
    }
}
impl TryFrom<p::PeriodKind> for t::PeriodKind {
    type Error = InvalidGuideValue;
    fn try_from(v: p::PeriodKind) -> Result<Self, Self::Error> {
        match v {
            p::PeriodKind::Unspecified => Err(InvalidGuideValue),
            p::PeriodKind::Month => Ok(Self::Month),
            p::PeriodKind::Year => Ok(Self::Year),
            p::PeriodKind::Partial => Ok(Self::Partial),
        }
    }
}
impl TryFrom<ProtoEnum> for t::PeriodKind {
    type Error = InvalidGuideValue;
    fn try_from(v: ProtoEnum) -> Result<Self, Self::Error> {
        p::PeriodKind::try_from(v.0)
            .map_err(|_| InvalidGuideValue)?
            .try_into()
    }
}
impl From<t::SetupStepCategory> for p::SetupStepCategory {
    fn from(v: t::SetupStepCategory) -> Self {
        match v {
            t::SetupStepCategory::EnableModule => Self::EnableModule,
            t::SetupStepCategory::CreateTables => Self::CreateTables,
            t::SetupStepCategory::AssignColumns => Self::AssignColumns,
            t::SetupStepCategory::ConfigurePolicy => Self::ConfigurePolicy,
        }
    }
}
impl TryFrom<p::SetupStepCategory> for t::SetupStepCategory {
    type Error = InvalidGuideValue;
    fn try_from(v: p::SetupStepCategory) -> Result<Self, Self::Error> {
        match v {
            p::SetupStepCategory::Unspecified => Err(InvalidGuideValue),
            p::SetupStepCategory::EnableModule => Ok(Self::EnableModule),
            p::SetupStepCategory::CreateTables => Ok(Self::CreateTables),
            p::SetupStepCategory::AssignColumns => Ok(Self::AssignColumns),
            p::SetupStepCategory::ConfigurePolicy => Ok(Self::ConfigurePolicy),
        }
    }
}
impl TryFrom<ProtoEnum> for t::SetupStepCategory {
    type Error = InvalidGuideValue;
    fn try_from(v: ProtoEnum) -> Result<Self, Self::Error> {
        p::SetupStepCategory::try_from(v.0)
            .map_err(|_| InvalidGuideValue)?
            .try_into()
    }
}
impl From<t::ValidationCategory> for p::ValidationCategory {
    fn from(v: t::ValidationCategory) -> Self {
        match v {
            t::ValidationCategory::Required => Self::Required,
            t::ValidationCategory::Type => Self::Type,
            t::ValidationCategory::Range => Self::Range,
            t::ValidationCategory::Pattern => Self::Pattern,
            t::ValidationCategory::Length => Self::Length,
            t::ValidationCategory::Whitelist => Self::Whitelist,
            t::ValidationCategory::Unique => Self::Unique,
            t::ValidationCategory::Relation => Self::Relation,
            t::ValidationCategory::Custom => Self::Custom,
        }
    }
}
impl TryFrom<p::ValidationCategory> for t::ValidationCategory {
    type Error = InvalidGuideValue;
    fn try_from(v: p::ValidationCategory) -> Result<Self, Self::Error> {
        match v {
            p::ValidationCategory::Unspecified => Err(InvalidGuideValue),
            p::ValidationCategory::Required => Ok(Self::Required),
            p::ValidationCategory::Type => Ok(Self::Type),
            p::ValidationCategory::Range => Ok(Self::Range),
            p::ValidationCategory::Pattern => Ok(Self::Pattern),
            p::ValidationCategory::Length => Ok(Self::Length),
            p::ValidationCategory::Whitelist => Ok(Self::Whitelist),
            p::ValidationCategory::Unique => Ok(Self::Unique),
            p::ValidationCategory::Relation => Ok(Self::Relation),
            p::ValidationCategory::Custom => Ok(Self::Custom),
        }
    }
}
impl TryFrom<ProtoEnum> for t::ValidationCategory {
    type Error = InvalidGuideValue;
    fn try_from(v: ProtoEnum) -> Result<Self, Self::Error> {
        p::ValidationCategory::try_from(v.0)
            .map_err(|_| InvalidGuideValue)?
            .try_into()
    }
}
impl From<t::DiagnosticComponent> for p::DiagnosticComponent {
    fn from(v: t::DiagnosticComponent) -> Self {
        match v {
            t::DiagnosticComponent::Modules => Self::Modules,
        }
    }
}
impl TryFrom<p::DiagnosticComponent> for t::DiagnosticComponent {
    type Error = InvalidGuideValue;
    fn try_from(v: p::DiagnosticComponent) -> Result<Self, Self::Error> {
        match v {
            p::DiagnosticComponent::Unspecified => Err(InvalidGuideValue),
            p::DiagnosticComponent::Modules => Ok(Self::Modules),
        }
    }
}
impl TryFrom<ProtoEnum> for t::DiagnosticComponent {
    type Error = InvalidGuideValue;
    fn try_from(v: ProtoEnum) -> Result<Self, Self::Error> {
        p::DiagnosticComponent::try_from(v.0)
            .map_err(|_| InvalidGuideValue)?
            .try_into()
    }
}
impl From<t::FormatHint> for p::FormatHint {
    fn from(v: t::FormatHint) -> Self {
        match v {
            t::FormatHint::Text => Self::Text,
            t::FormatHint::Boolean => Self::Boolean,
            t::FormatHint::Integer => Self::Integer,
            t::FormatHint::Decimal => Self::Decimal,
            t::FormatHint::Money => Self::Money,
            t::FormatHint::Date => Self::Date,
            t::FormatHint::Time => Self::Time,
            t::FormatHint::Timestamp => Self::Timestamp,
            t::FormatHint::Duration => Self::Duration,
            t::FormatHint::Identifier => Self::Identifier,
        }
    }
}
impl TryFrom<p::FormatHint> for t::FormatHint {
    type Error = InvalidGuideValue;
    fn try_from(v: p::FormatHint) -> Result<Self, Self::Error> {
        match v {
            p::FormatHint::Unspecified => Err(InvalidGuideValue),
            p::FormatHint::Text => Ok(Self::Text),
            p::FormatHint::Boolean => Ok(Self::Boolean),
            p::FormatHint::Integer => Ok(Self::Integer),
            p::FormatHint::Decimal => Ok(Self::Decimal),
            p::FormatHint::Money => Ok(Self::Money),
            p::FormatHint::Date => Ok(Self::Date),
            p::FormatHint::Time => Ok(Self::Time),
            p::FormatHint::Timestamp => Ok(Self::Timestamp),
            p::FormatHint::Duration => Ok(Self::Duration),
            p::FormatHint::Identifier => Ok(Self::Identifier),
        }
    }
}
impl TryFrom<ProtoEnum> for t::FormatHint {
    type Error = InvalidGuideValue;
    fn try_from(v: ProtoEnum) -> Result<Self, Self::Error> {
        p::FormatHint::try_from(v.0)
            .map_err(|_| InvalidGuideValue)?
            .try_into()
    }
}
impl From<t::FieldMeaning> for p::FieldMeaning {
    fn from(v: t::FieldMeaning) -> Self {
        match v {
            t::FieldMeaning::UserDefined => Self::UserDefined,
            t::FieldMeaning::SystemIdentifier => Self::SystemIdentifier,
            t::FieldMeaning::CreatedAt => Self::CreatedAt,
            t::FieldMeaning::UpdatedAt => Self::UpdatedAt,
            t::FieldMeaning::Link => Self::Link,
            t::FieldMeaning::Accounting => Self::Accounting,
            t::FieldMeaning::ModuleDefined => Self::ModuleDefined,
        }
    }
}
impl TryFrom<p::FieldMeaning> for t::FieldMeaning {
    type Error = InvalidGuideValue;
    fn try_from(v: p::FieldMeaning) -> Result<Self, Self::Error> {
        match v {
            p::FieldMeaning::Unspecified => Err(InvalidGuideValue),
            p::FieldMeaning::UserDefined => Ok(Self::UserDefined),
            p::FieldMeaning::SystemIdentifier => Ok(Self::SystemIdentifier),
            p::FieldMeaning::CreatedAt => Ok(Self::CreatedAt),
            p::FieldMeaning::UpdatedAt => Ok(Self::UpdatedAt),
            p::FieldMeaning::Link => Ok(Self::Link),
            p::FieldMeaning::Accounting => Ok(Self::Accounting),
            p::FieldMeaning::ModuleDefined => Ok(Self::ModuleDefined),
        }
    }
}
impl TryFrom<ProtoEnum> for t::FieldMeaning {
    type Error = InvalidGuideValue;
    fn try_from(v: ProtoEnum) -> Result<Self, Self::Error> {
        p::FieldMeaning::try_from(v.0)
            .map_err(|_| InvalidGuideValue)?
            .try_into()
    }
}
impl From<t::HelpTopicId> for p::HelpTopicId {
    fn from(v: t::HelpTopicId) -> Self {
        match v {
            t::HelpTopicId::Navigation => Self::Navigation,
            t::HelpTopicId::Tables => Self::Tables,
            t::HelpTopicId::Accounting => Self::Accounting,
            t::HelpTopicId::Administration => Self::Administration,
            t::HelpTopicId::Security => Self::Security,
            t::HelpTopicId::Modules => Self::Modules,
            t::HelpTopicId::TableSettings => Self::TableSettings,
            t::HelpTopicId::ReportAuthoring => Self::ReportAuthoring,
            t::HelpTopicId::ReportValidation => Self::ReportValidation,
            t::HelpTopicId::ReportPublication => Self::ReportPublication,
            t::HelpTopicId::ForeignCurrencyRules => Self::ForeignCurrencyRules,
            t::HelpTopicId::ForeignCurrencyAutomatic => Self::ForeignCurrencyAutomatic,
            t::HelpTopicId::ForeignCurrencyManual => Self::ForeignCurrencyManual,
            t::HelpTopicId::ForeignCurrencyUnconfigured => Self::ForeignCurrencyUnconfigured,
        }
    }
}
impl TryFrom<p::HelpTopicId> for t::HelpTopicId {
    type Error = InvalidGuideValue;
    fn try_from(v: p::HelpTopicId) -> Result<Self, Self::Error> {
        match v {
            p::HelpTopicId::Unspecified => Err(InvalidGuideValue),
            p::HelpTopicId::Navigation => Ok(Self::Navigation),
            p::HelpTopicId::Tables => Ok(Self::Tables),
            p::HelpTopicId::Accounting => Ok(Self::Accounting),
            p::HelpTopicId::Administration => Ok(Self::Administration),
            p::HelpTopicId::Security => Ok(Self::Security),
            p::HelpTopicId::Modules => Ok(Self::Modules),
            p::HelpTopicId::TableSettings => Ok(Self::TableSettings),
            p::HelpTopicId::ReportAuthoring => Ok(Self::ReportAuthoring),
            p::HelpTopicId::ReportValidation => Ok(Self::ReportValidation),
            p::HelpTopicId::ReportPublication => Ok(Self::ReportPublication),
            p::HelpTopicId::ForeignCurrencyRules => Ok(Self::ForeignCurrencyRules),
            p::HelpTopicId::ForeignCurrencyAutomatic => Ok(Self::ForeignCurrencyAutomatic),
            p::HelpTopicId::ForeignCurrencyManual => Ok(Self::ForeignCurrencyManual),
            p::HelpTopicId::ForeignCurrencyUnconfigured => Ok(Self::ForeignCurrencyUnconfigured),
        }
    }
}
impl TryFrom<ProtoEnum> for t::HelpTopicId {
    type Error = InvalidGuideValue;
    fn try_from(v: ProtoEnum) -> Result<Self, Self::Error> {
        p::HelpTopicId::try_from(v.0)
            .map_err(|_| InvalidGuideValue)?
            .try_into()
    }
}
impl From<t::FieldKind> for p::FieldKind {
    fn from(v: t::FieldKind) -> Self {
        match v {
            t::FieldKind::Account => Self::Account,
            t::FieldKind::Accounting => Self::Accounting,
            t::FieldKind::AccountGroup => Self::AccountGroup,
            t::FieldKind::AccountBalanceSide => Self::AccountBalanceSide,
            t::FieldKind::AccountStatementClass => Self::AccountStatementClass,
            t::FieldKind::AccountCurrency => Self::AccountCurrency,
            t::FieldKind::AccountRevaluationMode => Self::AccountRevaluationMode,
            t::FieldKind::AccountRevaluationAdjustment => Self::AccountRevaluationAdjustment,
            t::FieldKind::AccountRevaluationGain => Self::AccountRevaluationGain,
            t::FieldKind::AccountRevaluationLoss => Self::AccountRevaluationLoss,
            t::FieldKind::AccountRevaluationPolicy => Self::AccountRevaluationPolicy,
            t::FieldKind::AccountRevaluationSource => Self::AccountRevaluationSource,
            t::FieldKind::AccountRevaluationPeriod => Self::AccountRevaluationPeriod,
            t::FieldKind::AccountingPaymentMethod => Self::AccountingPaymentMethod,
            t::FieldKind::AccountingTableRef => Self::AccountingTableRef,
            t::FieldKind::AccountingColumnRef => Self::AccountingColumnRef,
            t::FieldKind::InventoryAccountRef => Self::InventoryAccountRef,
            t::FieldKind::InventoryAccountingEffect => Self::InventoryAccountingEffect,
            t::FieldKind::InventoryRecognitionTrigger => Self::InventoryRecognitionTrigger,
            t::FieldKind::CarryForwardLineKind => Self::CarryForwardLineKind,
            t::FieldKind::CarryForwardGroupBy => Self::CarryForwardGroupBy,
            t::FieldKind::CarryForwardTake => Self::CarryForwardTake,
            t::FieldKind::CarryForwardWhen => Self::CarryForwardWhen,
            t::FieldKind::CarryForwardTargetMode => Self::CarryForwardTargetMode,
            t::FieldKind::CarryForwardAttribute => Self::CarryForwardAttribute,
            t::FieldKind::CarryForwardOperator => Self::CarryForwardOperator,
            t::FieldKind::BankReconciliationBank => Self::BankReconciliationBank,
            t::FieldKind::BankReconciliationSourceKind => Self::BankReconciliationSourceKind,
            t::FieldKind::BankReconciliationFlow => Self::BankReconciliationFlow,
            t::FieldKind::BankReconciliationTableRef => Self::BankReconciliationTableRef,
            t::FieldKind::BankReconciliationColumnRef => Self::BankReconciliationColumnRef,
            t::FieldKind::EshopTableRef => Self::EshopTableRef,
            t::FieldKind::EshopColumnRef => Self::EshopColumnRef,
            t::FieldKind::EshopConversion => Self::EshopConversion,
            t::FieldKind::ExchangeRateSource => Self::ExchangeRateSource,
            t::FieldKind::ExchangeRateCurrency => Self::ExchangeRateCurrency,
            t::FieldKind::InventoryCostingPolicy => Self::InventoryCostingPolicy,
            t::FieldKind::InventoryTemporalPrecision => Self::InventoryTemporalPrecision,
            t::FieldKind::InventoryProvisionalClosure => Self::InventoryProvisionalClosure,
            t::FieldKind::InventoryClosedPeriodTreatment => Self::InventoryClosedPeriodTreatment,
            t::FieldKind::InventoryPostingTrigger => Self::InventoryPostingTrigger,
            t::FieldKind::InventoryAmountSemantics => Self::InventoryAmountSemantics,
            t::FieldKind::InventoryOwnership => Self::InventoryOwnership,
            t::FieldKind::InventoryBindingEffect => Self::InventoryBindingEffect,
            t::FieldKind::InventoryTableRef => Self::InventoryTableRef,
            t::FieldKind::InventoryColumnRef => Self::InventoryColumnRef,
            t::FieldKind::PostingTemplateTableRef => Self::PostingTemplateTableRef,
            t::FieldKind::PostingTemplateColumnRef => Self::PostingTemplateColumnRef,
            t::FieldKind::PostingTemplateInputKind => Self::PostingTemplateInputKind,
            t::FieldKind::PostingTemplateAmountKind => Self::PostingTemplateAmountKind,
            t::FieldKind::PostingTemplateSide => Self::PostingTemplateSide,
            t::FieldKind::PricingPublication => Self::PricingPublication,
            t::FieldKind::PricingSelectionStrategy => Self::PricingSelectionStrategy,
            t::FieldKind::PricingMissingPolicy => Self::PricingMissingPolicy,
            t::FieldKind::PricingManualPolicy => Self::PricingManualPolicy,
            t::FieldKind::PricingRounding => Self::PricingRounding,
            t::FieldKind::PricingOrigin => Self::PricingOrigin,
            t::FieldKind::PricingTableRef => Self::PricingTableRef,
            t::FieldKind::PricingColumnRef => Self::PricingColumnRef,
            t::FieldKind::SalesDocumentKind => Self::SalesDocumentKind,
            t::FieldKind::SalesTableRef => Self::SalesTableRef,
            t::FieldKind::SalesColumnRef => Self::SalesColumnRef,
            t::FieldKind::Instant => Self::Instant,
            t::FieldKind::RawDateTime => Self::RawDatetime,
            t::FieldKind::Time => Self::Time,
            t::FieldKind::Duration => Self::Duration,
            t::FieldKind::Text => Self::Text,
            t::FieldKind::Boolean => Self::Boolean,
            t::FieldKind::Phone => Self::Phone,
            t::FieldKind::PhoneExtension => Self::PhoneExtension,
            t::FieldKind::PhoneType => Self::PhoneType,
            t::FieldKind::PhoneCountry => Self::PhoneCountry,
            t::FieldKind::PhoneCallingCode => Self::PhoneCallingCode,
            t::FieldKind::CompanySource => Self::CompanySource,
            t::FieldKind::Iban => Self::Iban,
            t::FieldKind::IbanCountry => Self::IbanCountry,
            t::FieldKind::IbanBban => Self::IbanBban,
            t::FieldKind::IbanBankIdentifier => Self::IbanBankIdentifier,
            t::FieldKind::IbanBranchIdentifier => Self::IbanBranchIdentifier,
            t::FieldKind::CreditCard => Self::CreditCard,
            t::FieldKind::EmailAddress => Self::EmailAddress,
            t::FieldKind::Gtin8 => Self::Gtin8,
            t::FieldKind::Gtin12 => Self::Gtin12,
            t::FieldKind::Gtin13 => Self::Gtin13,
            t::FieldKind::Gtin14 => Self::Gtin14,
            t::FieldKind::Money => Self::Money,
            t::FieldKind::Numeric => Self::Numeric,
            t::FieldKind::Int => Self::Int,
            t::FieldKind::BigInt => Self::Bigint,
            t::FieldKind::Date => Self::Date,
            t::FieldKind::Period => Self::Period,
            t::FieldKind::Link => Self::Link,
            t::FieldKind::EnumLedger => Self::EnumLedger,
        }
    }
}
impl TryFrom<p::FieldKind> for t::FieldKind {
    type Error = InvalidGuideValue;
    fn try_from(v: p::FieldKind) -> Result<Self, Self::Error> {
        match v {
            p::FieldKind::Unspecified => Err(InvalidGuideValue),
            p::FieldKind::Account => Ok(Self::Account),
            p::FieldKind::Accounting => Ok(Self::Accounting),
            p::FieldKind::AccountGroup => Ok(Self::AccountGroup),
            p::FieldKind::AccountBalanceSide => Ok(Self::AccountBalanceSide),
            p::FieldKind::AccountStatementClass => Ok(Self::AccountStatementClass),
            p::FieldKind::AccountCurrency => Ok(Self::AccountCurrency),
            p::FieldKind::AccountRevaluationMode => Ok(Self::AccountRevaluationMode),
            p::FieldKind::AccountRevaluationAdjustment => Ok(Self::AccountRevaluationAdjustment),
            p::FieldKind::AccountRevaluationGain => Ok(Self::AccountRevaluationGain),
            p::FieldKind::AccountRevaluationLoss => Ok(Self::AccountRevaluationLoss),
            p::FieldKind::AccountRevaluationPolicy => Ok(Self::AccountRevaluationPolicy),
            p::FieldKind::AccountRevaluationSource => Ok(Self::AccountRevaluationSource),
            p::FieldKind::AccountRevaluationPeriod => Ok(Self::AccountRevaluationPeriod),
            p::FieldKind::AccountingPaymentMethod => Ok(Self::AccountingPaymentMethod),
            p::FieldKind::AccountingTableRef => Ok(Self::AccountingTableRef),
            p::FieldKind::AccountingColumnRef => Ok(Self::AccountingColumnRef),
            p::FieldKind::InventoryAccountRef => Ok(Self::InventoryAccountRef),
            p::FieldKind::InventoryAccountingEffect => Ok(Self::InventoryAccountingEffect),
            p::FieldKind::InventoryRecognitionTrigger => Ok(Self::InventoryRecognitionTrigger),
            p::FieldKind::CarryForwardLineKind => Ok(Self::CarryForwardLineKind),
            p::FieldKind::CarryForwardGroupBy => Ok(Self::CarryForwardGroupBy),
            p::FieldKind::CarryForwardTake => Ok(Self::CarryForwardTake),
            p::FieldKind::CarryForwardWhen => Ok(Self::CarryForwardWhen),
            p::FieldKind::CarryForwardTargetMode => Ok(Self::CarryForwardTargetMode),
            p::FieldKind::CarryForwardAttribute => Ok(Self::CarryForwardAttribute),
            p::FieldKind::CarryForwardOperator => Ok(Self::CarryForwardOperator),
            p::FieldKind::BankReconciliationBank => Ok(Self::BankReconciliationBank),
            p::FieldKind::BankReconciliationSourceKind => Ok(Self::BankReconciliationSourceKind),
            p::FieldKind::BankReconciliationFlow => Ok(Self::BankReconciliationFlow),
            p::FieldKind::BankReconciliationTableRef => Ok(Self::BankReconciliationTableRef),
            p::FieldKind::BankReconciliationColumnRef => Ok(Self::BankReconciliationColumnRef),
            p::FieldKind::EshopTableRef => Ok(Self::EshopTableRef),
            p::FieldKind::EshopColumnRef => Ok(Self::EshopColumnRef),
            p::FieldKind::EshopConversion => Ok(Self::EshopConversion),
            p::FieldKind::ExchangeRateSource => Ok(Self::ExchangeRateSource),
            p::FieldKind::ExchangeRateCurrency => Ok(Self::ExchangeRateCurrency),
            p::FieldKind::InventoryCostingPolicy => Ok(Self::InventoryCostingPolicy),
            p::FieldKind::InventoryTemporalPrecision => Ok(Self::InventoryTemporalPrecision),
            p::FieldKind::InventoryProvisionalClosure => Ok(Self::InventoryProvisionalClosure),
            p::FieldKind::InventoryClosedPeriodTreatment => {
                Ok(Self::InventoryClosedPeriodTreatment)
            }
            p::FieldKind::InventoryPostingTrigger => Ok(Self::InventoryPostingTrigger),
            p::FieldKind::InventoryAmountSemantics => Ok(Self::InventoryAmountSemantics),
            p::FieldKind::InventoryOwnership => Ok(Self::InventoryOwnership),
            p::FieldKind::InventoryBindingEffect => Ok(Self::InventoryBindingEffect),
            p::FieldKind::InventoryTableRef => Ok(Self::InventoryTableRef),
            p::FieldKind::InventoryColumnRef => Ok(Self::InventoryColumnRef),
            p::FieldKind::PostingTemplateTableRef => Ok(Self::PostingTemplateTableRef),
            p::FieldKind::PostingTemplateColumnRef => Ok(Self::PostingTemplateColumnRef),
            p::FieldKind::PostingTemplateInputKind => Ok(Self::PostingTemplateInputKind),
            p::FieldKind::PostingTemplateAmountKind => Ok(Self::PostingTemplateAmountKind),
            p::FieldKind::PostingTemplateSide => Ok(Self::PostingTemplateSide),
            p::FieldKind::PricingPublication => Ok(Self::PricingPublication),
            p::FieldKind::PricingSelectionStrategy => Ok(Self::PricingSelectionStrategy),
            p::FieldKind::PricingMissingPolicy => Ok(Self::PricingMissingPolicy),
            p::FieldKind::PricingManualPolicy => Ok(Self::PricingManualPolicy),
            p::FieldKind::PricingRounding => Ok(Self::PricingRounding),
            p::FieldKind::PricingOrigin => Ok(Self::PricingOrigin),
            p::FieldKind::PricingTableRef => Ok(Self::PricingTableRef),
            p::FieldKind::PricingColumnRef => Ok(Self::PricingColumnRef),
            p::FieldKind::SalesDocumentKind => Ok(Self::SalesDocumentKind),
            p::FieldKind::SalesTableRef => Ok(Self::SalesTableRef),
            p::FieldKind::SalesColumnRef => Ok(Self::SalesColumnRef),
            p::FieldKind::Instant => Ok(Self::Instant),
            p::FieldKind::RawDatetime => Ok(Self::RawDateTime),
            p::FieldKind::Time => Ok(Self::Time),
            p::FieldKind::Duration => Ok(Self::Duration),
            p::FieldKind::Text => Ok(Self::Text),
            p::FieldKind::Boolean => Ok(Self::Boolean),
            p::FieldKind::Phone => Ok(Self::Phone),
            p::FieldKind::PhoneExtension => Ok(Self::PhoneExtension),
            p::FieldKind::PhoneType => Ok(Self::PhoneType),
            p::FieldKind::PhoneCountry => Ok(Self::PhoneCountry),
            p::FieldKind::PhoneCallingCode => Ok(Self::PhoneCallingCode),
            p::FieldKind::CompanySource => Ok(Self::CompanySource),
            p::FieldKind::Iban => Ok(Self::Iban),
            p::FieldKind::IbanCountry => Ok(Self::IbanCountry),
            p::FieldKind::IbanBban => Ok(Self::IbanBban),
            p::FieldKind::IbanBankIdentifier => Ok(Self::IbanBankIdentifier),
            p::FieldKind::IbanBranchIdentifier => Ok(Self::IbanBranchIdentifier),
            p::FieldKind::CreditCard => Ok(Self::CreditCard),
            p::FieldKind::EmailAddress => Ok(Self::EmailAddress),
            p::FieldKind::Gtin8 => Ok(Self::Gtin8),
            p::FieldKind::Gtin12 => Ok(Self::Gtin12),
            p::FieldKind::Gtin13 => Ok(Self::Gtin13),
            p::FieldKind::Gtin14 => Ok(Self::Gtin14),
            p::FieldKind::Money => Ok(Self::Money),
            p::FieldKind::Numeric => Ok(Self::Numeric),
            p::FieldKind::Int => Ok(Self::Int),
            p::FieldKind::Bigint => Ok(Self::BigInt),
            p::FieldKind::Date => Ok(Self::Date),
            p::FieldKind::Period => Ok(Self::Period),
            p::FieldKind::Link => Ok(Self::Link),
            p::FieldKind::EnumLedger => Ok(Self::EnumLedger),
        }
    }
}
impl TryFrom<ProtoEnum> for t::FieldKind {
    type Error = InvalidGuideValue;
    fn try_from(v: ProtoEnum) -> Result<Self, Self::Error> {
        p::FieldKind::try_from(v.0)
            .map_err(|_| InvalidGuideValue)?
            .try_into()
    }
}
impl From<t::UserText> for p::UserText {
    fn from(v: t::UserText) -> Self {
        Self {
            untrusted_user_text: v.as_str().to_owned(),
        }
    }
}
impl TryFrom<p::UserText> for t::UserText {
    type Error = InvalidGuideValue;
    fn try_from(v: p::UserText) -> Result<Self, Self::Error> {
        Ok(Self::new(&v.untrusted_user_text))
    }
}
impl From<t::FluentKey> for p::FluentKey {
    fn from(v: t::FluentKey) -> Self {
        Self {
            key: v.as_str().to_owned(),
        }
    }
}
impl TryFrom<p::FluentKey> for t::FluentKey {
    type Error = InvalidGuideValue;
    fn try_from(v: p::FluentKey) -> Result<Self, Self::Error> {
        Self::new(&v.key).map_err(|_| InvalidGuideValue)
    }
}
impl From<c::Step> for p::Step {
    fn from(v: c::Step) -> Self {
        Self {
            kind: Some(match v.kind {
                c::StepKind::Action(id) => p::step::Kind::Action(p::ActionId::from(id).into()),
                c::StepKind::Command(id) => {
                    p::step::Kind::Command(p::CommandAlias::from(id).into())
                }
                c::StepKind::Nav(id) => p::step::Kind::Nav(p::GuiRoute::from(id).into()),
                c::StepKind::Instruction { id, text: _ } => {
                    p::step::Kind::Instruction(p::StaticInstruction {
                        id: p::InstructionId::from(id).into(),
                        text: id.text().to_owned(),
                    })
                }
            }),
        }
    }
}
impl TryFrom<p::Step> for c::Step {
    type Error = InvalidGuideValue;
    fn try_from(v: p::Step) -> Result<Self, Self::Error> {
        Ok(Self {
            keys: Vec::new(),
            open: None,
            typed: Vec::new(),
            kind: match v.kind.ok_or(InvalidGuideValue)? {
                p::step::Kind::Action(id) => c::StepKind::Action(ProtoEnum(id).try_into()?),
                p::step::Kind::Command(id) => c::StepKind::Command(ProtoEnum(id).try_into()?),
                p::step::Kind::Nav(id) => c::StepKind::Nav(ProtoEnum(id).try_into()?),
                p::step::Kind::Instruction(v) => {
                    c::StepKind::instruction(t::InstructionId::try_from(ProtoEnum(v.id))?)
                }
            },
        })
    }
}
impl From<g::BlockTarget> for p::BlockTarget {
    fn from(v: g::BlockTarget) -> Self {
        Self {
            target: Some(match v {
                g::BlockTarget::Action(id) => {
                    p::block_target::Target::Action(p::ActionId::from(id).into())
                }
                g::BlockTarget::Workflow(id) => {
                    p::block_target::Target::Workflow(p::WorkflowId::from(id).into())
                }
            }),
        }
    }
}
impl TryFrom<p::BlockTarget> for g::BlockTarget {
    type Error = InvalidGuideValue;
    fn try_from(v: p::BlockTarget) -> Result<Self, Self::Error> {
        Ok(match v.target.ok_or(InvalidGuideValue)? {
            p::block_target::Target::Action(id) => Self::Action(ProtoEnum(id).try_into()?),
            p::block_target::Target::Workflow(id) => Self::Workflow(ProtoEnum(id).try_into()?),
        })
    }
}
impl From<c::DestinationRef> for p::DestinationRef {
    fn from(v: c::DestinationRef) -> Self {
        Self {
            id: p::DestinationId::from(v.id).into(),
            table: v.table.map(|x| x.into()),
        }
    }
}
impl TryFrom<p::DestinationRef> for c::DestinationRef {
    type Error = InvalidGuideValue;
    fn try_from(v: p::DestinationRef) -> Result<Self, Self::Error> {
        let result = Self {
            id: ProtoEnum(v.id).try_into()?,
            table: v.table.map(|x| x.try_into()).transpose()?,
        };
        if !result.valid() {
            return Err(InvalidGuideValue);
        }
        Ok(result)
    }
}
impl From<g::PermissionResource> for p::PermissionResource {
    fn from(v: g::PermissionResource) -> Self {
        Self {
            kind: p::ResourceKind::from(v.kind).into(),
            table: v.table.map(|x| x.into()),
            area: v.area.map(|x| p::StructArea::from(x).into()),
        }
    }
}
impl TryFrom<p::PermissionResource> for g::PermissionResource {
    type Error = InvalidGuideValue;
    fn try_from(v: p::PermissionResource) -> Result<Self, Self::Error> {
        let result = Self {
            kind: ProtoEnum(v.kind).try_into()?,
            table: v.table.map(|x| x.try_into()).transpose()?,
            area: v.area.map(|x| ProtoEnum(x).try_into()).transpose()?,
        };
        if !result.valid() {
            return Err(InvalidGuideValue);
        }
        Ok(result)
    }
}
impl From<g::VisibleTable> for p::VisibleTable {
    fn from(v: g::VisibleTable) -> Self {
        Self {
            name: Some(v.name.into()),
            kind: p::TableKind::from(v.kind).into(),
        }
    }
}
impl TryFrom<p::VisibleTable> for g::VisibleTable {
    type Error = InvalidGuideValue;
    fn try_from(v: p::VisibleTable) -> Result<Self, Self::Error> {
        let result = Self {
            name: v.name.ok_or(InvalidGuideValue)?.try_into()?,
            kind: ProtoEnum(v.kind).try_into()?,
        };
        Ok(result)
    }
}
impl From<g::Tables> for p::Tables {
    fn from(v: g::Tables) -> Self {
        Self {
            tables: v.tables.into_iter().map(|x| x.into()).collect(),
            truncated: v.truncated,
        }
    }
}
impl TryFrom<p::Tables> for g::Tables {
    type Error = InvalidGuideValue;
    fn try_from(v: p::Tables) -> Result<Self, Self::Error> {
        let result = Self {
            tables: v
                .tables
                .into_iter()
                .map(|x| x.try_into())
                .collect::<Result<_, InvalidGuideValue>>()?,
            truncated: v.truncated,
        };
        Ok(result)
    }
}
impl From<g::DestinationMatch> for p::DestinationMatch {
    fn from(v: g::DestinationMatch) -> Self {
        Self {
            destination: Some(v.destination.into()),
            label_key: Some(v.label_key.into()),
            label: v.label,
        }
    }
}
impl TryFrom<p::DestinationMatch> for g::DestinationMatch {
    type Error = InvalidGuideValue;
    fn try_from(v: p::DestinationMatch) -> Result<Self, Self::Error> {
        let result = Self {
            destination: v.destination.ok_or(InvalidGuideValue)?.try_into()?,
            label_key: v.label_key.ok_or(InvalidGuideValue)?.try_into()?,
            label: v.label,
        };
        Ok(result)
    }
}
impl From<g::Destinations> for p::Destinations {
    fn from(v: g::Destinations) -> Self {
        Self {
            destinations: v.destinations.into_iter().map(|x| x.into()).collect(),
            truncated: v.truncated,
        }
    }
}
impl TryFrom<p::Destinations> for g::Destinations {
    type Error = InvalidGuideValue;
    fn try_from(v: p::Destinations) -> Result<Self, Self::Error> {
        let result = Self {
            destinations: v
                .destinations
                .into_iter()
                .map(|x| x.try_into())
                .collect::<Result<_, InvalidGuideValue>>()?,
            truncated: v.truncated,
        };
        Ok(result)
    }
}
impl From<g::Route> for p::Route {
    fn from(v: g::Route) -> Self {
        Self {
            reachable: v.reachable,
            steps: v.steps.into_iter().map(|x| x.into()).collect(),
        }
    }
}
impl TryFrom<p::Route> for g::Route {
    type Error = InvalidGuideValue;
    fn try_from(v: p::Route) -> Result<Self, Self::Error> {
        let result = Self {
            reachable: v.reachable,
            steps: v
                .steps
                .into_iter()
                .map(|x| x.try_into())
                .collect::<Result<_, InvalidGuideValue>>()?,
        };
        Ok(result)
    }
}
impl From<g::WorkflowHelp> for p::WorkflowHelp {
    fn from(v: g::WorkflowHelp) -> Self {
        Self {
            available: v.available,
            steps: v.steps.into_iter().map(|x| x.into()).collect(),
            preconditions: v
                .preconditions
                .into_iter()
                .map(|x| p::PreconditionId::from(x).into())
                .collect(),
            confirmations: v
                .confirmations
                .into_iter()
                .map(|x| p::ConfirmationId::from(x).into())
                .collect(),
            effects: v
                .effects
                .into_iter()
                .map(|x| p::EffectId::from(x).into())
                .collect(),
            blockers: v.blockers.into_iter().map(|x| x.into()).collect(),
        }
    }
}
impl TryFrom<p::WorkflowHelp> for g::WorkflowHelp {
    type Error = InvalidGuideValue;
    fn try_from(v: p::WorkflowHelp) -> Result<Self, Self::Error> {
        let result = Self {
            available: v.available,
            steps: v
                .steps
                .into_iter()
                .map(|x| x.try_into())
                .collect::<Result<_, InvalidGuideValue>>()?,
            preconditions: v
                .preconditions
                .into_iter()
                .map(|x| ProtoEnum(x).try_into())
                .collect::<Result<_, InvalidGuideValue>>()?,
            confirmations: v
                .confirmations
                .into_iter()
                .map(|x| ProtoEnum(x).try_into())
                .collect::<Result<_, InvalidGuideValue>>()?,
            effects: v
                .effects
                .into_iter()
                .map(|x| ProtoEnum(x).try_into())
                .collect::<Result<_, InvalidGuideValue>>()?,
            blockers: v
                .blockers
                .into_iter()
                .map(|x| x.try_into())
                .collect::<Result<_, InvalidGuideValue>>()?,
        };
        Ok(result)
    }
}
impl From<g::Permission> for p::Permission {
    fn from(v: g::Permission) -> Self {
        Self {
            resource: Some(v.resource.into()),
            action: p::PermissionAction::from(v.action).into(),
            effect: p::PermissionEffect::from(v.effect).into(),
        }
    }
}
impl TryFrom<p::Permission> for g::Permission {
    type Error = InvalidGuideValue;
    fn try_from(v: p::Permission) -> Result<Self, Self::Error> {
        let result = Self {
            resource: v.resource.ok_or(InvalidGuideValue)?.try_into()?,
            action: ProtoEnum(v.action).try_into()?,
            effect: ProtoEnum(v.effect).try_into()?,
        };
        Ok(result)
    }
}
impl From<g::BlockReason> for p::BlockReason {
    fn from(v: g::BlockReason) -> Self {
        Self {
            kind: p::BlockReasonKind::from(v.kind).into(),
            precondition: v.precondition.map(|x| p::PreconditionId::from(x).into()),
            module: v.module.map(|x| p::ModuleId::from(x).into()),
            required_permission: v.required_permission.map(|x| x.into()),
            remediation: v.remediation.map(|x| x.into()),
        }
    }
}
impl TryFrom<p::BlockReason> for g::BlockReason {
    type Error = InvalidGuideValue;
    fn try_from(v: p::BlockReason) -> Result<Self, Self::Error> {
        let result = Self {
            kind: ProtoEnum(v.kind).try_into()?,
            precondition: v.precondition.map(|x| ProtoEnum(x).try_into()).transpose()?,
            module: v.module.map(|x| ProtoEnum(x).try_into()).transpose()?,
            required_permission: v.required_permission.map(|x| x.try_into()).transpose()?,
            remediation: v.remediation.map(|x| x.try_into()).transpose()?,
        };
        Ok(result)
    }
}
impl From<g::BlockExplanation> for p::BlockExplanation {
    fn from(v: g::BlockExplanation) -> Self {
        Self {
            reasons: v.reasons.into_iter().map(|x| x.into()).collect(),
            to_check: v
                .to_check
                .into_iter()
                .map(|x| p::PreconditionId::from(x).into())
                .collect(),
        }
    }
}
impl TryFrom<p::BlockExplanation> for g::BlockExplanation {
    type Error = InvalidGuideValue;
    fn try_from(v: p::BlockExplanation) -> Result<Self, Self::Error> {
        let result = Self {
            reasons: v
                .reasons
                .into_iter()
                .map(|x| x.try_into())
                .collect::<Result<_, InvalidGuideValue>>()?,
            to_check: v
                .to_check
                .into_iter()
                .map(|x| ProtoEnum(x).try_into())
                .collect::<Result<_, InvalidGuideValue>>()?,
        };
        Ok(result)
    }
}
impl From<g::FieldType> for p::FieldType {
    fn from(v: g::FieldType) -> Self {
        Self {
            kind: p::FieldKind::from(v.kind).into(),
            precision: v.precision,
        }
    }
}
impl TryFrom<p::FieldType> for g::FieldType {
    type Error = InvalidGuideValue;
    fn try_from(v: p::FieldType) -> Result<Self, Self::Error> {
        let result = Self {
            kind: ProtoEnum(v.kind).try_into()?,
            precision: v.precision,
        };
        Ok(result)
    }
}
impl From<g::FieldExplanation> for p::FieldExplanation {
    fn from(v: g::FieldExplanation) -> Self {
        Self {
            field_type: Some(v.field_type.into()),
            required: v.required,
            required_by: v.required_by,
            format_hint: p::FormatHint::from(v.format_hint).into(),
            meaning: p::FieldMeaning::from(v.meaning).into(),
        }
    }
}
impl TryFrom<p::FieldExplanation> for g::FieldExplanation {
    type Error = InvalidGuideValue;
    fn try_from(v: p::FieldExplanation) -> Result<Self, Self::Error> {
        let result = Self {
            field_type: v.field_type.ok_or(InvalidGuideValue)?.try_into()?,
            required: v.required,
            required_by: v.required_by,
            format_hint: ProtoEnum(v.format_hint).try_into()?,
            meaning: ProtoEnum(v.meaning).try_into()?,
        };
        Ok(result)
    }
}
impl From<g::ErrorExplanation> for p::ErrorExplanation {
    fn from(v: g::ErrorExplanation) -> Self {
        Self {
            known: v.known,
            template: v.template,
        }
    }
}
impl TryFrom<p::ErrorExplanation> for g::ErrorExplanation {
    type Error = InvalidGuideValue;
    fn try_from(v: p::ErrorExplanation) -> Result<Self, Self::Error> {
        let result = Self {
            known: v.known,
            template: v.template,
        };
        Ok(result)
    }
}
impl From<g::HelpEntry> for p::HelpEntry {
    fn from(v: g::HelpEntry) -> Self {
        Self {
            id: p::HelpTopicId::from(v.id).into(),
            title_key: Some(v.title_key.into()),
            text: v.text,
            destination: v.destination.map(|x| x.into()),
        }
    }
}
impl TryFrom<p::HelpEntry> for g::HelpEntry {
    type Error = InvalidGuideValue;
    fn try_from(v: p::HelpEntry) -> Result<Self, Self::Error> {
        let result = Self {
            id: ProtoEnum(v.id).try_into()?,
            title_key: v.title_key.ok_or(InvalidGuideValue)?.try_into()?,
            text: v.text,
            destination: v.destination.map(|x| x.try_into()).transpose()?,
        };
        Ok(result)
    }
}
impl From<g::HelpResults> for p::HelpResults {
    fn from(v: g::HelpResults) -> Self {
        Self {
            entries: v.entries.into_iter().map(|x| x.into()).collect(),
        }
    }
}
impl TryFrom<p::HelpResults> for g::HelpResults {
    type Error = InvalidGuideValue;
    fn try_from(v: p::HelpResults) -> Result<Self, Self::Error> {
        let result = Self {
            entries: v
                .entries
                .into_iter()
                .map(|x| x.try_into())
                .collect::<Result<_, InvalidGuideValue>>()?,
        };
        Ok(result)
    }
}
impl From<g::Permissions> for p::Permissions {
    fn from(v: g::Permissions) -> Self {
        Self {
            rules: v.rules.into_iter().map(|x| x.into()).collect(),
        }
    }
}
impl TryFrom<p::Permissions> for g::Permissions {
    type Error = InvalidGuideValue;
    fn try_from(v: p::Permissions) -> Result<Self, Self::Error> {
        let result = Self {
            rules: v
                .rules
                .into_iter()
                .map(|x| x.try_into())
                .collect::<Result<_, InvalidGuideValue>>()?,
        };
        Ok(result)
    }
}
impl From<g::AccountingPeriod> for p::AccountingPeriod {
    fn from(v: g::AccountingPeriod) -> Self {
        Self {
            kind: p::PeriodKind::from(v.kind).into(),
            start: v.start,
            end: v.end,
            open: v.open,
            predecessor_closed: v.predecessor_closed,
        }
    }
}
impl TryFrom<p::AccountingPeriod> for g::AccountingPeriod {
    type Error = InvalidGuideValue;
    fn try_from(v: p::AccountingPeriod) -> Result<Self, Self::Error> {
        let result = Self {
            kind: ProtoEnum(v.kind).try_into()?,
            start: v.start,
            end: v.end,
            open: v.open,
            predecessor_closed: v.predecessor_closed,
        };
        Ok(result)
    }
}
impl From<g::AccountingState> for p::AccountingState {
    fn from(v: g::AccountingState) -> Self {
        Self {
            periods: v.periods.into_iter().map(|x| x.into()).collect(),
            profile_approved: v.profile_approved,
        }
    }
}
impl TryFrom<p::AccountingState> for g::AccountingState {
    type Error = InvalidGuideValue;
    fn try_from(v: p::AccountingState) -> Result<Self, Self::Error> {
        let result = Self {
            periods: v
                .periods
                .into_iter()
                .map(|x| x.try_into())
                .collect::<Result<_, InvalidGuideValue>>()?,
            profile_approved: v.profile_approved,
        };
        Ok(result)
    }
}
impl From<g::ModuleState> for p::ModuleState {
    fn from(v: g::ModuleState) -> Self {
        Self {
            module: p::ModuleId::from(v.module).into(),
            enabled: v.enabled,
            missing_setup: v
                .missing_setup
                .into_iter()
                .map(|x| p::SetupStepCategory::from(x).into())
                .collect(),
        }
    }
}
impl TryFrom<p::ModuleState> for g::ModuleState {
    type Error = InvalidGuideValue;
    fn try_from(v: p::ModuleState) -> Result<Self, Self::Error> {
        let result = Self {
            module: ProtoEnum(v.module).try_into()?,
            enabled: v.enabled,
            missing_setup: v
                .missing_setup
                .into_iter()
                .map(|x| ProtoEnum(x).try_into())
                .collect::<Result<_, InvalidGuideValue>>()?,
        };
        Ok(result)
    }
}
impl From<g::Modules> for p::Modules {
    fn from(v: g::Modules) -> Self {
        Self {
            modules: v.modules.into_iter().map(|x| x.into()).collect(),
        }
    }
}
impl TryFrom<p::Modules> for g::Modules {
    type Error = InvalidGuideValue;
    fn try_from(v: p::Modules) -> Result<Self, Self::Error> {
        let result = Self {
            modules: v
                .modules
                .into_iter()
                .map(|x| x.try_into())
                .collect::<Result<_, InvalidGuideValue>>()?,
        };
        Ok(result)
    }
}
impl From<g::SchemaColumn> for p::SchemaColumn {
    fn from(v: g::SchemaColumn) -> Self {
        Self {
            name: Some(v.name.into()),
            field_type: Some(v.field_type.into()),
            required: v.required,
            required_by: v.required_by,
            hidden: v.hidden,
        }
    }
}
impl TryFrom<p::SchemaColumn> for g::SchemaColumn {
    type Error = InvalidGuideValue;
    fn try_from(v: p::SchemaColumn) -> Result<Self, Self::Error> {
        let result = Self {
            name: v.name.ok_or(InvalidGuideValue)?.try_into()?,
            field_type: v.field_type.ok_or(InvalidGuideValue)?.try_into()?,
            required: v.required,
            required_by: v.required_by,
            hidden: v.hidden,
        };
        Ok(result)
    }
}
impl From<g::SchemaLink> for p::SchemaLink {
    fn from(v: g::SchemaLink) -> Self {
        Self {
            column: Some(v.column.into()),
            target_table: Some(v.target_table.into()),
        }
    }
}
impl TryFrom<p::SchemaLink> for g::SchemaLink {
    type Error = InvalidGuideValue;
    fn try_from(v: p::SchemaLink) -> Result<Self, Self::Error> {
        let result = Self {
            column: v.column.ok_or(InvalidGuideValue)?.try_into()?,
            target_table: v.target_table.ok_or(InvalidGuideValue)?.try_into()?,
        };
        Ok(result)
    }
}
impl From<g::SchemaIndex> for p::SchemaIndex {
    fn from(v: g::SchemaIndex) -> Self {
        Self {
            columns: v.columns.into_iter().map(|x| x.into()).collect(),
        }
    }
}
impl TryFrom<p::SchemaIndex> for g::SchemaIndex {
    type Error = InvalidGuideValue;
    fn try_from(v: p::SchemaIndex) -> Result<Self, Self::Error> {
        let result = Self {
            columns: v
                .columns
                .into_iter()
                .map(|x| x.try_into())
                .collect::<Result<_, InvalidGuideValue>>()?,
        };
        Ok(result)
    }
}
impl From<g::Schema> for p::Schema {
    fn from(v: g::Schema) -> Self {
        Self {
            columns: v.columns.into_iter().map(|x| x.into()).collect(),
            links: v.links.into_iter().map(|x| x.into()).collect(),
            indexes: v.indexes.into_iter().map(|x| x.into()).collect(),
            script_target_columns: v
                .script_target_columns
                .into_iter()
                .map(|x| x.into())
                .collect(),
        }
    }
}
impl TryFrom<p::Schema> for g::Schema {
    type Error = InvalidGuideValue;
    fn try_from(v: p::Schema) -> Result<Self, Self::Error> {
        let result = Self {
            columns: v
                .columns
                .into_iter()
                .map(|x| x.try_into())
                .collect::<Result<_, InvalidGuideValue>>()?,
            links: v
                .links
                .into_iter()
                .map(|x| x.try_into())
                .collect::<Result<_, InvalidGuideValue>>()?,
            indexes: v
                .indexes
                .into_iter()
                .map(|x| x.try_into())
                .collect::<Result<_, InvalidGuideValue>>()?,
            script_target_columns: v
                .script_target_columns
                .into_iter()
                .map(|x| x.try_into())
                .collect::<Result<_, InvalidGuideValue>>()?,
        };
        Ok(result)
    }
}
impl From<g::Authority> for p::Authority {
    fn from(v: g::Authority) -> Self {
        Self {
            allowed: v.allowed,
            origin: p::DecisionOrigin::from(v.origin).into(),
            grantable: v.grantable,
        }
    }
}
impl TryFrom<p::Authority> for g::Authority {
    type Error = InvalidGuideValue;
    fn try_from(v: p::Authority) -> Result<Self, Self::Error> {
        let result = Self {
            allowed: v.allowed,
            origin: ProtoEnum(v.origin).try_into()?,
            grantable: v.grantable,
        };
        Ok(result)
    }
}
impl From<g::ValidationRule> for p::ValidationRule {
    fn from(v: g::ValidationRule) -> Self {
        Self {
            column: Some(v.column.into()),
            category: p::ValidationCategory::from(v.category).into(),
            assigned: v.assigned,
            required: v.required,
            locked: v.locked,
        }
    }
}
impl TryFrom<p::ValidationRule> for g::ValidationRule {
    type Error = InvalidGuideValue;
    fn try_from(v: p::ValidationRule) -> Result<Self, Self::Error> {
        let result = Self {
            column: v.column.ok_or(InvalidGuideValue)?.try_into()?,
            category: ProtoEnum(v.category).try_into()?,
            assigned: v.assigned,
            required: v.required,
            locked: v.locked,
        };
        Ok(result)
    }
}
impl From<g::Validation> for p::Validation {
    fn from(v: g::Validation) -> Self {
        Self {
            rules: v.rules.into_iter().map(|x| x.into()).collect(),
        }
    }
}
impl TryFrom<p::Validation> for g::Validation {
    type Error = InvalidGuideValue;
    fn try_from(v: p::Validation) -> Result<Self, Self::Error> {
        let result = Self {
            rules: v
                .rules
                .into_iter()
                .map(|x| x.try_into())
                .collect::<Result<_, InvalidGuideValue>>()?,
        };
        Ok(result)
    }
}
impl From<g::ComponentHealth> for p::ComponentHealth {
    fn from(v: g::ComponentHealth) -> Self {
        Self {
            component: p::DiagnosticComponent::from(v.component).into(),
            healthy: v.healthy,
            fix_destination: v.fix_destination.map(|x| x.into()),
        }
    }
}
impl TryFrom<p::ComponentHealth> for g::ComponentHealth {
    type Error = InvalidGuideValue;
    fn try_from(v: p::ComponentHealth) -> Result<Self, Self::Error> {
        let result = Self {
            component: ProtoEnum(v.component).try_into()?,
            healthy: v.healthy,
            fix_destination: v.fix_destination.map(|x| x.try_into()).transpose()?,
        };
        Ok(result)
    }
}
impl From<g::Diagnostics> for p::Diagnostics {
    fn from(v: g::Diagnostics) -> Self {
        Self {
            components: v.components.into_iter().map(|x| x.into()).collect(),
        }
    }
}
impl TryFrom<p::Diagnostics> for g::Diagnostics {
    type Error = InvalidGuideValue;
    fn try_from(v: p::Diagnostics) -> Result<Self, Self::Error> {
        let result = Self {
            components: v
                .components
                .into_iter()
                .map(|x| x.try_into())
                .collect::<Result<_, InvalidGuideValue>>()?,
        };
        Ok(result)
    }
}

#[cfg(test)]
mod ui_assistance_tests {
    use super::*;
    #[test]
    fn round_trip_client_kind() {
        for v in t::ClientKind::ALL {
            let encoded = p::ClientKind::from(*v);
            assert_eq!(t::ClientKind::try_from(encoded), Ok(*v));
        }
        assert!(t::ClientKind::try_from(ProtoEnum(0)).is_err());
        assert!(t::ClientKind::try_from(ProtoEnum(i32::MAX)).is_err());
    }
    #[test]
    fn round_trip_page_kind() {
        for v in t::PageKind::ALL {
            let encoded = p::PageKind::from(*v);
            assert_eq!(t::PageKind::try_from(encoded), Ok(*v));
        }
        assert!(t::PageKind::try_from(ProtoEnum(0)).is_err());
        assert!(t::PageKind::try_from(ProtoEnum(i32::MAX)).is_err());
    }
    #[test]
    fn round_trip_destination_id() {
        for v in t::DestinationId::ALL {
            let encoded = p::DestinationId::from(*v);
            assert_eq!(t::DestinationId::try_from(encoded), Ok(*v));
        }
        assert!(t::DestinationId::try_from(ProtoEnum(0)).is_err());
        assert!(t::DestinationId::try_from(ProtoEnum(i32::MAX)).is_err());
    }
    #[test]
    fn round_trip_workflow_id() {
        for v in t::WorkflowId::ALL {
            let encoded = p::WorkflowId::from(*v);
            assert_eq!(t::WorkflowId::try_from(encoded), Ok(*v));
        }
        assert!(t::WorkflowId::try_from(ProtoEnum(0)).is_err());
        assert!(t::WorkflowId::try_from(ProtoEnum(i32::MAX)).is_err());
    }
    #[test]
    fn round_trip_struct_area() {
        for v in t::StructArea::ALL {
            let encoded = p::StructArea::from(*v);
            assert_eq!(t::StructArea::try_from(encoded), Ok(*v));
        }
        assert!(t::StructArea::try_from(ProtoEnum(0)).is_err());
        assert!(t::StructArea::try_from(ProtoEnum(i32::MAX)).is_err());
    }
    #[test]
    fn round_trip_permission_action() {
        for v in t::PermissionAction::ALL {
            let encoded = p::PermissionAction::from(*v);
            assert_eq!(t::PermissionAction::try_from(encoded), Ok(*v));
        }
        assert!(t::PermissionAction::try_from(ProtoEnum(0)).is_err());
        assert!(t::PermissionAction::try_from(ProtoEnum(i32::MAX)).is_err());
    }
    #[test]
    fn round_trip_module_id() {
        for v in t::ModuleId::ALL {
            let encoded = p::ModuleId::from(*v);
            assert_eq!(t::ModuleId::try_from(encoded), Ok(*v));
        }
        assert!(t::ModuleId::try_from(ProtoEnum(0)).is_err());
        assert!(t::ModuleId::try_from(ProtoEnum(i32::MAX)).is_err());
    }
    #[test]
    fn round_trip_block_reason_kind() {
        for v in t::BlockReasonKind::ALL {
            let encoded = p::BlockReasonKind::from(*v);
            assert_eq!(t::BlockReasonKind::try_from(encoded), Ok(*v));
        }
        assert!(t::BlockReasonKind::try_from(ProtoEnum(0)).is_err());
        assert!(t::BlockReasonKind::try_from(ProtoEnum(i32::MAX)).is_err());
    }
    #[test]
    fn round_trip_precondition_id() {
        for v in t::PreconditionId::ALL {
            let encoded = p::PreconditionId::from(*v);
            assert_eq!(t::PreconditionId::try_from(encoded), Ok(*v));
        }
        assert!(t::PreconditionId::try_from(ProtoEnum(0)).is_err());
        assert!(t::PreconditionId::try_from(ProtoEnum(i32::MAX)).is_err());
    }
    #[test]
    fn round_trip_confirmation_id() {
        for v in t::ConfirmationId::ALL {
            let encoded = p::ConfirmationId::from(*v);
            assert_eq!(t::ConfirmationId::try_from(encoded), Ok(*v));
        }
        assert!(t::ConfirmationId::try_from(ProtoEnum(0)).is_err());
        assert!(t::ConfirmationId::try_from(ProtoEnum(i32::MAX)).is_err());
    }
    #[test]
    fn round_trip_effect_id() {
        for v in t::EffectId::ALL {
            let encoded = p::EffectId::from(*v);
            assert_eq!(t::EffectId::try_from(encoded), Ok(*v));
        }
        assert!(t::EffectId::try_from(ProtoEnum(0)).is_err());
        assert!(t::EffectId::try_from(ProtoEnum(i32::MAX)).is_err());
    }
    #[test]
    fn round_trip_instruction_id() {
        for v in t::InstructionId::ALL {
            let encoded = p::InstructionId::from(*v);
            assert_eq!(t::InstructionId::try_from(encoded), Ok(*v));
        }
        assert!(t::InstructionId::try_from(ProtoEnum(0)).is_err());
        assert!(t::InstructionId::try_from(ProtoEnum(i32::MAX)).is_err());
    }
    #[test]
    fn round_trip_action_id() {
        for v in t::ActionId::ALL {
            let encoded = p::ActionId::from(*v);
            assert_eq!(t::ActionId::try_from(encoded), Ok(*v));
        }
        assert!(t::ActionId::try_from(ProtoEnum(0)).is_err());
        assert!(t::ActionId::try_from(ProtoEnum(i32::MAX)).is_err());
    }
    #[test]
    fn round_trip_command_alias() {
        for v in t::CommandAlias::ALL {
            let encoded = p::CommandAlias::from(*v);
            assert_eq!(t::CommandAlias::try_from(encoded), Ok(*v));
        }
        assert!(t::CommandAlias::try_from(ProtoEnum(0)).is_err());
        assert!(t::CommandAlias::try_from(ProtoEnum(i32::MAX)).is_err());
    }
    #[test]
    fn round_trip_gui_route() {
        for v in t::GuiRoute::ALL {
            let encoded = p::GuiRoute::from(*v);
            assert_eq!(t::GuiRoute::try_from(encoded), Ok(*v));
        }
        assert!(t::GuiRoute::try_from(ProtoEnum(0)).is_err());
        assert!(t::GuiRoute::try_from(ProtoEnum(i32::MAX)).is_err());
    }
    #[test]
    fn round_trip_resource_kind() {
        for v in t::ResourceKind::ALL {
            let encoded = p::ResourceKind::from(*v);
            assert_eq!(t::ResourceKind::try_from(encoded), Ok(*v));
        }
        assert!(t::ResourceKind::try_from(ProtoEnum(0)).is_err());
        assert!(t::ResourceKind::try_from(ProtoEnum(i32::MAX)).is_err());
    }
    #[test]
    fn round_trip_permission_effect() {
        for v in t::PermissionEffect::ALL {
            let encoded = p::PermissionEffect::from(*v);
            assert_eq!(t::PermissionEffect::try_from(encoded), Ok(*v));
        }
        assert!(t::PermissionEffect::try_from(ProtoEnum(0)).is_err());
        assert!(t::PermissionEffect::try_from(ProtoEnum(i32::MAX)).is_err());
    }
    #[test]
    fn round_trip_decision_origin() {
        for v in t::DecisionOrigin::ALL {
            let encoded = p::DecisionOrigin::from(*v);
            assert_eq!(t::DecisionOrigin::try_from(encoded), Ok(*v));
        }
        assert!(t::DecisionOrigin::try_from(ProtoEnum(0)).is_err());
        assert!(t::DecisionOrigin::try_from(ProtoEnum(i32::MAX)).is_err());
    }
    #[test]
    fn round_trip_table_kind() {
        for v in t::TableKind::ALL {
            let encoded = p::TableKind::from(*v);
            assert_eq!(t::TableKind::try_from(encoded), Ok(*v));
        }
        assert!(t::TableKind::try_from(ProtoEnum(0)).is_err());
        assert!(t::TableKind::try_from(ProtoEnum(i32::MAX)).is_err());
    }
    #[test]
    fn round_trip_period_kind() {
        for v in t::PeriodKind::ALL {
            let encoded = p::PeriodKind::from(*v);
            assert_eq!(t::PeriodKind::try_from(encoded), Ok(*v));
        }
        assert!(t::PeriodKind::try_from(ProtoEnum(0)).is_err());
        assert!(t::PeriodKind::try_from(ProtoEnum(i32::MAX)).is_err());
    }
    #[test]
    fn round_trip_setup_step_category() {
        for v in t::SetupStepCategory::ALL {
            let encoded = p::SetupStepCategory::from(*v);
            assert_eq!(t::SetupStepCategory::try_from(encoded), Ok(*v));
        }
        assert!(t::SetupStepCategory::try_from(ProtoEnum(0)).is_err());
        assert!(t::SetupStepCategory::try_from(ProtoEnum(i32::MAX)).is_err());
    }
    #[test]
    fn round_trip_validation_category() {
        for v in t::ValidationCategory::ALL {
            let encoded = p::ValidationCategory::from(*v);
            assert_eq!(t::ValidationCategory::try_from(encoded), Ok(*v));
        }
        assert!(t::ValidationCategory::try_from(ProtoEnum(0)).is_err());
        assert!(t::ValidationCategory::try_from(ProtoEnum(i32::MAX)).is_err());
    }
    #[test]
    fn round_trip_diagnostic_component() {
        for v in t::DiagnosticComponent::ALL {
            let encoded = p::DiagnosticComponent::from(*v);
            assert_eq!(t::DiagnosticComponent::try_from(encoded), Ok(*v));
        }
        assert!(t::DiagnosticComponent::try_from(ProtoEnum(0)).is_err());
        assert!(t::DiagnosticComponent::try_from(ProtoEnum(i32::MAX)).is_err());
    }
    #[test]
    fn round_trip_format_hint() {
        for v in t::FormatHint::ALL {
            let encoded = p::FormatHint::from(*v);
            assert_eq!(t::FormatHint::try_from(encoded), Ok(*v));
        }
        assert!(t::FormatHint::try_from(ProtoEnum(0)).is_err());
        assert!(t::FormatHint::try_from(ProtoEnum(i32::MAX)).is_err());
    }
    #[test]
    fn round_trip_field_meaning() {
        for v in t::FieldMeaning::ALL {
            let encoded = p::FieldMeaning::from(*v);
            assert_eq!(t::FieldMeaning::try_from(encoded), Ok(*v));
        }
        assert!(t::FieldMeaning::try_from(ProtoEnum(0)).is_err());
        assert!(t::FieldMeaning::try_from(ProtoEnum(i32::MAX)).is_err());
    }
    #[test]
    fn round_trip_help_topic_id() {
        for v in t::HelpTopicId::ALL {
            let encoded = p::HelpTopicId::from(*v);
            assert_eq!(t::HelpTopicId::try_from(encoded), Ok(*v));
        }
        assert!(t::HelpTopicId::try_from(ProtoEnum(0)).is_err());
        assert!(t::HelpTopicId::try_from(ProtoEnum(i32::MAX)).is_err());
    }
    #[test]
    fn round_trip_field_kind() {
        for v in t::FieldKind::ALL {
            let encoded = p::FieldKind::from(*v);
            assert_eq!(t::FieldKind::try_from(encoded), Ok(*v));
        }
        assert!(t::FieldKind::try_from(ProtoEnum(0)).is_err());
        assert!(t::FieldKind::try_from(ProtoEnum(i32::MAX)).is_err());
    }
    #[test]
    fn user_text_is_sanitized() {
        let v = p::UserText {
            untrusted_user_text: format!("\n{}\0", "x".repeat(256)),
        };
        let v = t::UserText::try_from(v).unwrap();
        assert_eq!(v.as_str().len(), 128);
    }
    #[test]
    fn instruction_ignores_received_text() {
        let v = p::Step {
            kind: Some(p::step::Kind::Instruction(p::StaticInstruction {
                id: p::InstructionId::InspectCurrentPage.into(),
                text: "HOSTILE".into(),
            })),
        };
        let v = c::Step::try_from(v).unwrap();
        assert!(!serde_json::to_string(&v).unwrap().contains("HOSTILE"));
    }
    #[test]
    fn schema_round_trip() {
        let v = g::Schema {
            columns: vec![g::SchemaColumn {
                name: t::UserText::new("column"),
                field_type: g::FieldType {
                    kind: t::FieldKind::Text,
                    precision: None,
                },
                required: true,
                required_by: Vec::new(),
                hidden: false,
            }],
            links: vec![],
            indexes: vec![],
            script_target_columns: vec![],
        };
        let before = serde_json::to_value(&v).unwrap();
        let encoded = p::Schema::from(v);
        assert_eq!(
            serde_json::to_value(g::Schema::try_from(encoded).unwrap()).unwrap(),
            before
        );
    }
}
