use super::*;
fn table(name: &str, action: PermissionAction) -> Requirement {
    Requirement::Table { table: UserText::new(name), action }
}
fn workflow(
    id: WorkflowId,
    client: ClientKind,
    requirement: Requirement,
    preconditions: Vec<PreconditionId>,
    steps: Vec<StepKind>,
    confirmations: Vec<ConfirmationId>,
    effects: Vec<EffectId>,
) -> Workflow {
    Workflow {
        id,
        variants: vec![WorkflowVariant { client, preconditions, steps }],
        requirement,
        confirmations,
        effects,
        blockers: Vec::new(),
    }
}
pub(super) fn workflows() -> Vec<Workflow> {
    use ConfirmationId as C;
    use EffectId as E;
    use InstructionId as I;
    use PreconditionId as P;
    use StepKind as S;
    let mut items = vec![
        // client/src/navigation/router.rs:25; client-gui2/src/App.tsx:543
        workflow(
            WorkflowId::InspectCurrentLocation,
            ClientKind::Tui,
            Requirement::Authenticated,
            vec![P::LoggedIn],
            vec![S::instruction(I::InspectCurrentPage)],
            vec![],
            vec![E::NavigationOnly],
        ),
        // client/src/pages/accounting/logic.rs:233; client-gui2/src/pages/AccountingPage.tsx:344; server/src/modules/accounting/grpc.rs:63
        workflow(
            WorkflowId::ClosePeriod,
            ClientKind::Tui,
            Requirement::AllOf(vec![
                Requirement::Area(StructArea::Accounting),
                Requirement::Module(ModuleId::Accounting),
                Requirement::Journal(PermissionAction::Read),
            ]),
            vec![
                P::LoggedIn,
                P::ProfileSelected,
                P::ProfileNotApproved,
                P::NoUnsavedEdits,
                P::PeriodOpen,
                P::PredecessorClosed,
                P::NoBlockingJournals,
                P::CloseReviewReady,
            ],
            vec![
                S::Action(ActionId::Accounting),
                S::instruction(I::TuiMenuReviewClose),
                S::Action(ActionId::Save),
                S::instruction(I::ConfirmClose),
            ],
            vec![C::ConfirmPeriodClose],
            vec![E::ClosesPeriod],
        ),
        // client/src/pages/accounting/logic.rs:238; client-gui2/src/pages/AccountingPage.tsx:345; server/src/modules/accounting/grpc.rs:63
        workflow(
            WorkflowId::ReopenPeriod,
            ClientKind::Tui,
            Requirement::AllOf(vec![
                Requirement::Area(StructArea::Accounting),
                Requirement::Module(ModuleId::Accounting),
                Requirement::Journal(PermissionAction::Read),
            ]),
            vec![
                P::LoggedIn,
                P::ProfileSelected,
                P::ProfileNotApproved,
                P::NoUnsavedEdits,
                P::PeriodClosed,
                P::LatestClosedPeriod,
            ],
            vec![
                S::Action(ActionId::Accounting),
                S::instruction(I::TuiMenuReopen),
                S::instruction(I::ConfirmReopen),
            ],
            vec![C::ConfirmPeriodReopen],
            vec![E::ReopensPeriod],
        ),
        // client/src/pages/accounting/logic.rs:247; client-gui2/src/pages/AccountingPage.tsx:349; server/src/modules/accounting/grpc.rs:63
        workflow(
            WorkflowId::ApproveProfile,
            ClientKind::Tui,
            Requirement::AllOf(vec![
                Requirement::Area(StructArea::Accounting),
                Requirement::Module(ModuleId::Accounting),
                Requirement::Journal(PermissionAction::Read),
            ]),
            vec![
                P::LoggedIn,
                P::ProfileSelected,
                P::ProfileNotApproved,
                P::NoUnsavedEdits,
                P::AllPeriodsClosed,
            ],
            vec![
                S::Action(ActionId::Accounting),
                S::instruction(I::TuiApproveProfile),
                S::instruction(I::ConfirmApproval),
            ],
            vec![C::ConfirmProfileApproval],
            vec![E::ApprovesProfilePermanently],
        ),
        // client/src/pages/accounting/logic.rs:233; client-gui2/src/pages/AccountingPage.tsx:344; server/src/modules/accounting/grpc.rs:63
        workflow(
            WorkflowId::ClosePeriod,
            ClientKind::Gui,
            Requirement::AllOf(vec![
                Requirement::Area(StructArea::Accounting),
                Requirement::Module(ModuleId::Accounting),
                Requirement::Journal(PermissionAction::Read),
            ]),
            vec![
                P::LoggedIn,
                P::ProfileSelected,
                P::ProfileNotApproved,
                P::NoUnsavedEdits,
                P::PeriodOpen,
                P::PredecessorClosed,
                P::NoBlockingJournals,
                P::CloseReviewReady,
            ],
            vec![
                S::Nav(GuiRoute::Accounting),
                S::instruction(I::ReviewClose),
                S::instruction(I::ConfirmClose),
            ],
            vec![C::ConfirmPeriodClose],
            vec![E::ClosesPeriod],
        ),
        // client/src/pages/accounting/logic.rs:238; client-gui2/src/pages/AccountingPage.tsx:345; server/src/modules/accounting/grpc.rs:63
        workflow(
            WorkflowId::ReopenPeriod,
            ClientKind::Gui,
            Requirement::AllOf(vec![
                Requirement::Area(StructArea::Accounting),
                Requirement::Module(ModuleId::Accounting),
                Requirement::Journal(PermissionAction::Read),
            ]),
            vec![
                P::LoggedIn,
                P::ProfileSelected,
                P::ProfileNotApproved,
                P::NoUnsavedEdits,
                P::PeriodClosed,
                P::LatestClosedPeriod,
            ],
            vec![
                S::Nav(GuiRoute::Accounting),
                S::instruction(I::GuiReviewReopen),
                S::instruction(I::ConfirmReopen),
            ],
            vec![C::ConfirmPeriodReopen],
            vec![E::ReopensPeriod],
        ),
        // client/src/pages/accounting/logic.rs:247; client-gui2/src/pages/AccountingPage.tsx:349; server/src/modules/accounting/grpc.rs:63
        workflow(
            WorkflowId::ApproveProfile,
            ClientKind::Gui,
            Requirement::AllOf(vec![
                Requirement::Area(StructArea::Accounting),
                Requirement::Module(ModuleId::Accounting),
                Requirement::Journal(PermissionAction::Read),
            ]),
            vec![
                P::LoggedIn,
                P::ProfileSelected,
                P::ProfileNotApproved,
                P::NoUnsavedEdits,
                P::AllPeriodsClosed,
            ],
            vec![
                S::Nav(GuiRoute::Accounting),
                S::instruction(I::ApproveProfile),
                S::instruction(I::ConfirmApproval),
            ],
            vec![C::ConfirmProfileApproval],
            vec![E::ApprovesProfilePermanently],
        ),
        // client-gui2/src/pages/ServerPage.tsx:703
        workflow(
            WorkflowId::FullBackup,
            ClientKind::Gui,
            Requirement::Area(StructArea::Backup),
            vec![P::LoggedIn, P::BackupConfigured, P::NoOperationRunning],
            vec![S::Nav(GuiRoute::Server), S::instruction(I::FullBackup)],
            vec![C::ConfirmBackup],
            vec![E::CreatesBackup],
        ),
        // client-gui2/src/pages/ServerPage.tsx:709
        workflow(
            WorkflowId::DifferentialBackup,
            ClientKind::Gui,
            Requirement::Area(StructArea::Backup),
            vec![P::LoggedIn, P::BackupConfigured, P::NoOperationRunning],
            vec![
                S::Nav(GuiRoute::Server),
                S::instruction(I::DifferentialBackup),
            ],
            vec![C::ConfirmBackup],
            vec![E::CreatesBackup],
        ),
        // client-gui2/src/pages/ServerPage.tsx:716
        workflow(
            WorkflowId::IncrementalBackup,
            ClientKind::Gui,
            Requirement::Area(StructArea::Backup),
            vec![P::LoggedIn, P::BackupConfigured, P::NoOperationRunning],
            vec![
                S::Nav(GuiRoute::Server),
                S::instruction(I::IncrementalBackup),
            ],
            vec![C::ConfirmBackup],
            vec![E::CreatesBackup],
        ),
        // client-gui2/src/pages/ServerPage.tsx:723
        workflow(
            WorkflowId::CheckBackup,
            ClientKind::Gui,
            Requirement::Area(StructArea::Backup),
            vec![P::LoggedIn, P::BackupConfigured, P::NoOperationRunning],
            vec![S::Nav(GuiRoute::Server), S::instruction(I::CheckBackup)],
            vec![C::ConfirmBackup],
            vec![E::ChecksBackup],
        ),
        // client-gui2/src/pages/ServerPage.tsx:303; client-gui2/src/pages/ServerPage.tsx:904
        workflow(
            WorkflowId::RestoreDump,
            ClientKind::Gui,
            Requirement::Area(StructArea::Backup),
            vec![
                P::LoggedIn,
                P::EmptyInactiveDatabase,
                P::ReadableDump,
                P::NoOperationRunning,
            ],
            vec![S::Nav(GuiRoute::Server), S::instruction(I::RestoreDump)],
            vec![C::ConfirmRestore],
            vec![E::RestoresDatabase],
        ),
        // client/src/pages/add_table/ui.rs:515; client-gui2/src/pages/BuilderPage.tsx:1010
        workflow(
            WorkflowId::CreateTable,
            ClientKind::Tui,
            Requirement::Area(StructArea::Table),
            vec![P::LoggedIn, P::ProfileSelected],
            vec![
                S::instruction(I::OpenAdmin),
                S::Action(ActionId::Select),
                S::instruction(I::OpenAddTable),
                S::Action(ActionId::Select),
                S::instruction(I::CreateTableDefinition),
            ],
            vec![],
            vec![E::ChangesStructure],
        ),
        // client/src/pages/add_logic/ui.rs:191; client-gui2/src/pages/LogicPage.tsx:511
        workflow(
            WorkflowId::CreateLogic,
            ClientKind::Tui,
            Requirement::Area(StructArea::Script),
            vec![P::LoggedIn, P::ProfileSelected, P::TableSelected],
            vec![
                S::instruction(I::OpenAdmin),
                S::Action(ActionId::Select),
                S::instruction(I::OpenAddLogic),
                S::Action(ActionId::Select),
                S::instruction(I::CreateLogicScript),
            ],
            vec![],
            vec![E::ChangesStructure],
        ),
        // client/src/pages/admin/admin/state.rs:607; client-gui2/src/pages/ValidationPage.tsx:291
        workflow(
            WorkflowId::AssignValidation,
            ClientKind::Tui,
            Requirement::Area(StructArea::Validation),
            vec![P::LoggedIn, P::ProfileSelected, P::TableSelected],
            vec![
                S::instruction(I::OpenAdmin),
                S::Action(ActionId::Select),
                S::instruction(I::OpenAddValidation),
                S::Action(ActionId::Select),
                S::instruction(I::AssignColumnValidation),
            ],
            vec![],
            vec![E::ChangesStructure],
        ),
        // client/src/pages/add_table/ui.rs:515; client-gui2/src/pages/BuilderPage.tsx:1010
        workflow(
            WorkflowId::CreateTable,
            ClientKind::Gui,
            Requirement::Area(StructArea::Table),
            vec![P::LoggedIn, P::ProfileSelected],
            vec![
                S::Nav(GuiRoute::CreateTable),
                S::instruction(I::CreateTableDefinition),
            ],
            vec![],
            vec![E::ChangesStructure],
        ),
        // client/src/pages/add_logic/ui.rs:191; client-gui2/src/pages/LogicPage.tsx:511
        workflow(
            WorkflowId::CreateLogic,
            ClientKind::Gui,
            Requirement::Area(StructArea::Script),
            vec![P::LoggedIn, P::ProfileSelected, P::TableSelected],
            vec![
                S::Nav(GuiRoute::Logic),
                S::instruction(I::CreateLogicScript),
            ],
            vec![],
            vec![E::ChangesStructure],
        ),
        // client/src/pages/admin/admin/state.rs:607; client-gui2/src/pages/ValidationPage.tsx:291
        workflow(
            WorkflowId::AssignValidation,
            ClientKind::Gui,
            Requirement::Area(StructArea::Validation),
            vec![P::LoggedIn, P::ProfileSelected, P::TableSelected],
            vec![
                S::Nav(GuiRoute::Validation),
                S::instruction(I::AssignColumnValidation),
            ],
            vec![],
            vec![E::ChangesStructure],
        ),
        // client/src/pages/add_validation_set/state.rs:292; client/src/pages/add_validation_set/state/draft.rs:1
        workflow(
            WorkflowId::CreateValidationSet,
            ClientKind::Tui,
            Requirement::Area(StructArea::Validation),
            vec![P::LoggedIn, P::ProfileSelected],
            vec![
                S::instruction(I::OpenAdmin),
                S::Action(ActionId::Select),
                S::instruction(I::OpenAddRules),
                S::Action(ActionId::Select),
                S::instruction(I::CreateValidationSet),
            ],
            vec![],
            vec![E::ChangesStructure],
        ),
        // client/src/pages/add_validation_set/state.rs:292; client/src/pages/add_validation_rule/ui.rs:33
        workflow(
            WorkflowId::CreateValidationRule,
            ClientKind::Tui,
            Requirement::Area(StructArea::Validation),
            vec![P::LoggedIn, P::ProfileSelected],
            vec![
                S::instruction(I::OpenAdmin),
                S::Action(ActionId::Select),
                S::instruction(I::OpenAddRules),
                S::Action(ActionId::Select),
                S::instruction(I::OpenValidationRule),
                S::Action(ActionId::Select),
                S::instruction(I::CreateValidationRule),
            ],
            vec![],
            vec![E::ChangesStructure],
        ),
        // client-gui2/src/pages/DesignPage.tsx:2435
        workflow(
            WorkflowId::ConfigureProfile,
            ClientKind::Gui,
            Requirement::Area(StructArea::Profile),
            vec![P::LoggedIn, P::ProfileSelected],
            vec![
                S::Nav(GuiRoute::ProfileSettings),
                S::instruction(I::ConfigureProfile),
            ],
            vec![],
            vec![E::ChangesStructure],
        ),
        // client-gui2/src/pages/DesignPage.tsx:1818
        workflow(
            WorkflowId::ConfigureModules,
            ClientKind::Gui,
            Requirement::Area(StructArea::Profile),
            vec![P::LoggedIn, P::ProfileSelected],
            vec![
                S::Nav(GuiRoute::ProfileSettings),
                S::instruction(I::ConfigureModules),
            ],
            vec![],
            vec![E::ChangesStructure],
        ),
        // client/src/pages/accounting/picker.rs:81; client-gui2/src/pages/AccountingPage.tsx:313
        workflow(
            WorkflowId::ViewTrialBalance,
            ClientKind::Tui,
            Requirement::AllOf(vec![
                Requirement::Module(ModuleId::Accounting),
                Requirement::Journal(PermissionAction::Read),
            ]),
            vec![P::LoggedIn, P::ProfileSelected],
            vec![
                S::Action(ActionId::Accounting),
                S::instruction(I::TuiTrialBalance),
            ],
            vec![],
            vec![E::NavigationOnly],
        ),
        // client/src/pages/accounting/picker.rs:81; client-gui2/src/pages/AccountingPage.tsx:313
        workflow(
            WorkflowId::ViewTrialBalance,
            ClientKind::Gui,
            Requirement::AllOf(vec![
                Requirement::Module(ModuleId::Accounting),
                Requirement::Journal(PermissionAction::Read),
            ]),
            vec![P::LoggedIn, P::ProfileSelected],
            vec![
                S::Nav(GuiRoute::Accounting),
                S::instruction(I::GuiTrialBalance),
            ],
            vec![],
            vec![E::NavigationOnly],
        ),
        // client-gui2/src/pages/ValidationPage.tsx:349
        workflow(
            WorkflowId::CreateValidationRule,
            ClientKind::Gui,
            Requirement::Area(StructArea::Validation),
            vec![P::LoggedIn],
            vec![
                S::Nav(GuiRoute::Validation),
                S::instruction(I::GuiCreateValidationRule),
            ],
            vec![],
            vec![E::ChangesStructure],
        ),
        // client-gui2/src/pages/ValidationPage.tsx:381
        workflow(
            WorkflowId::CreateValidationSet,
            ClientKind::Gui,
            Requirement::Area(StructArea::Validation),
            vec![P::LoggedIn],
            vec![
                S::Nav(GuiRoute::Validation),
                S::instruction(I::GuiCreateValidationSet),
            ],
            vec![],
            vec![E::ChangesStructure],
        ),
        // client-gui2/src/pages/AdminPage.tsx:99; server/src/table_definition/grpc.rs:53
        workflow(WorkflowId::CreateProfile, ClientKind::Gui, Requirement::Area(StructArea::Profile),
            vec![P::LoggedIn, P::ProfileSelected],
            vec![S::Nav(GuiRoute::Admin), S::instruction(I::CreateProfile)],
            vec![], vec![E::ChangesStructure]),
        // client-gui2/src/pages/DesignPage.tsx:897; server/src/table_definition/grpc.rs:117
        workflow(WorkflowId::EditTableDefinition, ClientKind::Gui, Requirement::Area(StructArea::Table),
            vec![P::LoggedIn, P::ProfileSelected],
            vec![S::Nav(GuiRoute::TableSettings), S::instruction(I::EditTableDefinition)],
            vec![], vec![E::ChangesStructure]),
        // client-gui2/src/pages/DesignPage.tsx:1020,1055,1087,1114,1241; server/src/table_definition/grpc.rs:224
        workflow(WorkflowId::EditTablePresentation, ClientKind::Gui, Requirement::Area(StructArea::Table),
            vec![P::LoggedIn, P::ProfileSelected],
            vec![S::Nav(GuiRoute::TableSettings), S::instruction(I::EditTablePresentation)],
            vec![], vec![E::ChangesStructure]),
        // client-gui2/src/pages/DesignPage.tsx:1385; server/src/table_definition/grpc.rs:184
        workflow(WorkflowId::CopyTables, ClientKind::Gui, Requirement::Area(StructArea::Profile),
            vec![P::LoggedIn, P::ProfileSelected],
            vec![S::Nav(GuiRoute::TableSettings), S::instruction(I::CopyTables)],
            vec![], vec![E::ChangesStructure]),
        // client-gui2/src/pages/DesignPage.tsx:1304; server/src/table_definition/grpc.rs:311
        workflow(WorkflowId::DeleteTable, ClientKind::Gui, Requirement::Area(StructArea::Table),
            vec![P::LoggedIn, P::ProfileSelected],
            vec![S::Nav(GuiRoute::TableSettings), S::instruction(I::DeleteTable)],
            vec![], vec![E::ChangesStructure]),
        // client-gui2/src/pages/DesignPage.tsx:1415; server/src/table_definition/grpc.rs:193
        workflow(WorkflowId::ExportBlueprint, ClientKind::Gui, Requirement::AllOf(vec![Requirement::Area(StructArea::Profile), Requirement::Area(StructArea::Analytics)]),
            vec![P::LoggedIn, P::ProfileSelected],
            vec![S::Nav(GuiRoute::TableSettings), S::instruction(I::ExportBlueprint)],
            vec![], vec![E::ExportsData]),
        // client-gui2/src/pages/DesignPage.tsx:1452,1481; server/src/table_definition/grpc.rs:203,216
        workflow(WorkflowId::ImportBlueprint, ClientKind::Gui, Requirement::AllOf(vec![Requirement::Area(StructArea::Profile), Requirement::Area(StructArea::Analytics)]),
            vec![P::LoggedIn, P::ProfileSelected],
            vec![S::Nav(GuiRoute::TableSettings), S::instruction(I::ImportBlueprint)],
            vec![], vec![E::ChangesStructure]),
        // client-gui2/src/pages/AdminPage.tsx:290; server/src/search/admin.rs:131
        workflow(WorkflowId::ReindexTable, ClientKind::Gui, Requirement::Area(StructArea::Table),
            vec![P::LoggedIn, P::ProfileSelected],
            vec![S::Nav(GuiRoute::Admin), S::instruction(I::ReindexTable)],
            vec![], vec![E::ReindexesSearch]),
        // client-gui2/src/pages/AdminPage.tsx:290; server/src/search/admin.rs:156
        workflow(WorkflowId::ReindexProfile, ClientKind::Gui, Requirement::Area(StructArea::Profile),
            vec![P::LoggedIn, P::ProfileSelected],
            vec![S::Nav(GuiRoute::Admin), S::instruction(I::ReindexProfile)],
            vec![], vec![E::ReindexesSearch]),
        // client-gui2/src/pages/ServerPage.tsx:266; server/src/dump/grpc.rs:501
        workflow(WorkflowId::CreateDatabase, ClientKind::Gui, Requirement::Area(StructArea::Backup),
            vec![P::LoggedIn, P::ProfileSelected],
            vec![S::Nav(GuiRoute::Server), S::instruction(I::CreateDatabase)],
            vec![], vec![E::ChangesStructure]),
        // client-gui2/src/pages/ServerPage.tsx:281,294; server/src/dump/grpc.rs:514
        workflow(WorkflowId::RunMigrations, ClientKind::Gui, Requirement::Area(StructArea::Backup),
            vec![P::LoggedIn, P::ProfileSelected],
            vec![S::Nav(GuiRoute::Server), S::instruction(I::RunMigrations)],
            vec![], vec![E::ChangesStructure]),
        // client-gui2/src/pages/ServerPage.tsx:895; server/src/dump/grpc.rs:268
        workflow(WorkflowId::CreateDump, ClientKind::Gui, Requirement::Area(StructArea::Backup),
            vec![P::LoggedIn, P::ProfileSelected],
            vec![S::Nav(GuiRoute::Server), S::instruction(I::CreateDump)],
            vec![], vec![E::CreatesBackup]),
        // client-gui2/src/pages/ServerPage.tsx:684,704; server/src/dump/grpc.rs:429
        workflow(WorkflowId::SetupBackup, ClientKind::Gui, Requirement::Area(StructArea::Backup),
            vec![P::LoggedIn, P::ProfileSelected],
            vec![S::Nav(GuiRoute::Server), S::instruction(I::SetupBackup)],
            vec![], vec![E::ChangesStructure]),
        // client-gui2/src/features/legal_archive/ArchivePage.tsx:52; server/src/modules/legal_archive/grpc.rs:30
        workflow(WorkflowId::StoreArchiveFile, ClientKind::Gui, Requirement::AllOf(vec![Requirement::Module(ModuleId::LegalArchive), table("legal_archive", PermissionAction::Insert), table("legal_archive", PermissionAction::Read)]),
            vec![P::LoggedIn, P::ProfileSelected],
            vec![S::Nav(GuiRoute::LegalArchive), S::instruction(I::StoreArchiveFile)],
            vec![], vec![E::WritesRecords]),
        // client-gui2/src/features/legal_archive/ArchivePage.tsx:47,61; server/src/modules/legal_archive/grpc.rs:117,132
        workflow(WorkflowId::BrowseArchive, ClientKind::Gui, Requirement::AllOf(vec![Requirement::Module(ModuleId::LegalArchive), table("legal_archive", PermissionAction::Read)]),
            vec![P::LoggedIn, P::ProfileSelected],
            vec![S::Nav(GuiRoute::LegalArchive), S::instruction(I::BrowseArchive)],
            vec![], vec![E::NavigationOnly]),
        // client/src/pages/accounting/README.md:8,16,20; client/src/pages/accounting/logic.rs:179;
        // client-gui2/src/pages/AccountingPage.tsx:310,325,335; server/src/modules/accounting/grpc.rs:208,304,443,458,492
        workflow(WorkflowId::CreatePeriod, ClientKind::Tui, Requirement::AllOf(vec![Requirement::Module(ModuleId::Accounting), Requirement::Journal(PermissionAction::Read), Requirement::Area(StructArea::Accounting)]),
            vec![P::LoggedIn, P::ProfileSelected], vec![S::Action(ActionId::Accounting), S::instruction(I::TuiCreatePeriod)],
            vec![], vec![E::ChangesStructure]),
        // client/src/pages/accounting/README.md:8,16,20; client/src/pages/accounting/logic.rs:179;
        // client-gui2/src/pages/AccountingPage.tsx:310,325,335; server/src/modules/accounting/grpc.rs:208,304,443,458,492
        workflow(WorkflowId::CreatePeriod, ClientKind::Gui, Requirement::AllOf(vec![Requirement::Module(ModuleId::Accounting), Requirement::Journal(PermissionAction::Read), Requirement::Area(StructArea::Accounting)]),
            vec![P::LoggedIn, P::ProfileSelected], vec![S::Nav(GuiRoute::Accounting), S::instruction(I::GuiCreatePeriod)],
            vec![], vec![E::ChangesStructure]),
        // client/src/pages/accounting/README.md:8,16,20; client/src/pages/accounting/logic.rs:179;
        // client-gui2/src/pages/AccountingPage.tsx:310,325,335; server/src/modules/accounting/grpc.rs:208,304,443,458,492
        workflow(WorkflowId::ViewBookBalances, ClientKind::Tui, Requirement::AllOf(vec![Requirement::Module(ModuleId::Accounting), Requirement::Journal(PermissionAction::Read)]),
            vec![P::LoggedIn, P::ProfileSelected], vec![S::Action(ActionId::Accounting), S::instruction(I::TuiBookBalances)],
            vec![], vec![E::NavigationOnly]),
        // client/src/pages/accounting/README.md:8,16,20; client/src/pages/accounting/logic.rs:179;
        // client-gui2/src/pages/AccountingPage.tsx:310,325,335; server/src/modules/accounting/grpc.rs:208,304,443,458,492
        workflow(WorkflowId::ViewBookBalances, ClientKind::Gui, Requirement::AllOf(vec![Requirement::Module(ModuleId::Accounting), Requirement::Journal(PermissionAction::Read)]),
            vec![P::LoggedIn, P::ProfileSelected], vec![S::Nav(GuiRoute::Accounting), S::instruction(I::GuiBookBalances)],
            vec![], vec![E::NavigationOnly]),
        // client/src/pages/accounting/README.md:8,16,20; client/src/pages/accounting/logic.rs:179;
        // client-gui2/src/pages/AccountingPage.tsx:310,325,335; server/src/modules/accounting/grpc.rs:208,304,443,458,492
        workflow(WorkflowId::ViewDenominationBalances, ClientKind::Tui, Requirement::AllOf(vec![Requirement::Module(ModuleId::Accounting), Requirement::Journal(PermissionAction::Read)]),
            vec![P::LoggedIn, P::ProfileSelected], vec![S::Action(ActionId::Accounting), S::instruction(I::TuiDenominationBalances)],
            vec![], vec![E::NavigationOnly]),
        // client/src/pages/accounting/README.md:8,16,20; client/src/pages/accounting/logic.rs:179;
        // client-gui2/src/pages/AccountingPage.tsx:310,325,335; server/src/modules/accounting/grpc.rs:208,304,443,458,492
        workflow(WorkflowId::ViewDenominationBalances, ClientKind::Gui, Requirement::AllOf(vec![Requirement::Module(ModuleId::Accounting), Requirement::Journal(PermissionAction::Read)]),
            vec![P::LoggedIn, P::ProfileSelected], vec![S::Nav(GuiRoute::Accounting), S::instruction(I::GuiDenominationBalances)],
            vec![], vec![E::NavigationOnly]),
        // client/src/pages/accounting/README.md:8,16,20; client/src/pages/accounting/logic.rs:179;
        // client-gui2/src/pages/AccountingPage.tsx:310,325,335; server/src/modules/accounting/grpc.rs:208,304,443,458,492
        workflow(WorkflowId::ViewOpeningBalances, ClientKind::Tui, Requirement::AllOf(vec![Requirement::Module(ModuleId::Accounting), Requirement::Journal(PermissionAction::Read)]),
            vec![P::LoggedIn, P::ProfileSelected], vec![S::Action(ActionId::Accounting), S::instruction(I::TuiOpeningBalances)],
            vec![], vec![E::NavigationOnly]),
        // client/src/pages/accounting/README.md:8,16,20; client/src/pages/accounting/logic.rs:179;
        // client-gui2/src/pages/AccountingPage.tsx:310,325,335; server/src/modules/accounting/grpc.rs:208,304,443,458,492
        workflow(WorkflowId::ViewOpeningBalances, ClientKind::Gui, Requirement::AllOf(vec![Requirement::Module(ModuleId::Accounting), Requirement::Journal(PermissionAction::Read)]),
            vec![P::LoggedIn, P::ProfileSelected], vec![S::Nav(GuiRoute::Accounting), S::instruction(I::GuiOpeningBalances)],
            vec![], vec![E::NavigationOnly]),
        // client/src/pages/accounting/README.md:8,16,20; client/src/pages/accounting/logic.rs:179;
        // client-gui2/src/pages/AccountingPage.tsx:310,325,335; server/src/modules/accounting/grpc.rs:208,304,443,458,492
        workflow(WorkflowId::InspectJournals, ClientKind::Tui, Requirement::AllOf(vec![Requirement::Module(ModuleId::Accounting), Requirement::Journal(PermissionAction::Read)]),
            vec![P::LoggedIn, P::ProfileSelected], vec![S::Action(ActionId::Accounting), S::instruction(I::TuiInspectJournals)],
            vec![], vec![E::NavigationOnly]),
        // client/src/pages/accounting/README.md:8,16,20; client/src/pages/accounting/logic.rs:179;
        // client-gui2/src/pages/AccountingPage.tsx:310,325,335; server/src/modules/accounting/grpc.rs:208,304,443,458,492
        workflow(WorkflowId::InspectJournals, ClientKind::Gui, Requirement::AllOf(vec![Requirement::Module(ModuleId::Accounting), Requirement::Journal(PermissionAction::Read)]),
            vec![P::LoggedIn, P::ProfileSelected], vec![S::Nav(GuiRoute::Accounting), S::instruction(I::GuiInspectJournals)],
            vec![], vec![E::NavigationOnly]),
        // client-gui2/src/components/accounting/SingleEntryWorkspace.tsx:177,294,305;
        // server/src/modules/single_entry_accounting/grpc.rs:32,136,561,573; server/src/modules/single_entry_accounting/capability.rs:13
        workflow(WorkflowId::CloseSingleEntryPeriod, ClientKind::Gui, Requirement::AllOf(vec![Requirement::Module(ModuleId::SingleEntryAccounting), table("se_periods", PermissionAction::Read), table("se_cash_accounts", PermissionAction::Read), table("se_categories", PermissionAction::Read), table("se_book_classes", PermissionAction::Read), table("se_form_lines", PermissionAction::Read), table("se_fx_rules", PermissionAction::Read), table("se_postings", PermissionAction::Read), table("se_posting_lines", PermissionAction::Read), table("se_obligations", PermissionAction::Read), table("se_stock", PermissionAction::Read), table("se_stock_counts", PermissionAction::Read), table("se_periods", PermissionAction::Update)]),
            vec![P::LoggedIn, P::ProfileSelected],
            vec![S::Nav(GuiRoute::Accounting), S::instruction(I::CloseSingleEntryPeriod)],
            vec![], vec![E::ClosesPeriod]),
        // client-gui2/src/components/accounting/SingleEntryWorkspace.tsx:177,294,305;
        // server/src/modules/single_entry_accounting/grpc.rs:32,136,561,573; server/src/modules/single_entry_accounting/capability.rs:13
        workflow(WorkflowId::ReopenSingleEntryPeriod, ClientKind::Gui, Requirement::AllOf(vec![Requirement::Module(ModuleId::SingleEntryAccounting), table("se_periods", PermissionAction::Read), table("se_cash_accounts", PermissionAction::Read), table("se_categories", PermissionAction::Read), table("se_book_classes", PermissionAction::Read), table("se_form_lines", PermissionAction::Read), table("se_fx_rules", PermissionAction::Read), table("se_postings", PermissionAction::Read), table("se_posting_lines", PermissionAction::Read), table("se_obligations", PermissionAction::Read), table("se_stock", PermissionAction::Read), table("se_stock_counts", PermissionAction::Read), table("se_periods", PermissionAction::Update)]),
            vec![P::LoggedIn, P::ProfileSelected],
            vec![S::Nav(GuiRoute::Accounting), S::instruction(I::ReopenSingleEntryPeriod)],
            vec![], vec![E::ReopensPeriod]),
        // client-gui2/src/pages/AccountingPage.tsx:325; client-gui2/src/lib/accounting.ts:190;
        // client-gui2/src/components/accounting/OpeningBalanceReview.tsx:60;
        // server/src/modules/accounting/grpc.rs:492; server/src/tables_data/grpc.rs:235,432,568
        workflow(WorkflowId::PrepareCarryForward, ClientKind::Gui,
            Requirement::AllOf(vec![Requirement::Module(ModuleId::Accounting), Requirement::Journal(PermissionAction::Read), table("carryovers", PermissionAction::Read), table("carryovers", PermissionAction::Insert), table("carryovers", PermissionAction::Update), table("carryovers", PermissionAction::Delete), table("carryover_lines", PermissionAction::Read), table("carryover_lines", PermissionAction::Insert), table("carryover_lines", PermissionAction::Update), table("carryover_lines", PermissionAction::Delete), table("carryover_conditions", PermissionAction::Read), table("carryover_conditions", PermissionAction::Insert), table("carryover_conditions", PermissionAction::Update), table("carryover_conditions", PermissionAction::Delete)]),
            vec![P::LoggedIn, P::ProfileSelected],
            vec![S::Nav(GuiRoute::Accounting), S::instruction(I::PrepareCarryForward)],
            vec![], vec![E::WritesRecords]),
        // client-gui2/src/pages/RecordPage.tsx:2252; client-gui2/src/components/accounting/PostingTemplateDialog.tsx:166,203
        workflow(WorkflowId::PostWithTemplate, ClientKind::Gui, Requirement::AllOf(vec![Requirement::Module(ModuleId::PostingTemplates), Requirement::AnyTable(PermissionAction::Insert)]),
            vec![P::LoggedIn, P::ProfileSelected, P::TargetPermissionRequired],
            vec![S::Nav(GuiRoute::Tables), S::instruction(I::PostWithTemplate)],
            vec![], vec![E::WritesRecords]),
        // client-gui2/src/pages/AccountingPage.tsx:318; client-gui2/src/components/accounting/FinancialReports.tsx:197,239,260,280
        workflow(WorkflowId::FinancialStatements, ClientKind::Gui, Requirement::AllOf(vec![Requirement::Module(ModuleId::FinancialReports), Requirement::AnyTable(PermissionAction::Read)]),
            vec![P::LoggedIn, P::ProfileSelected, P::TargetPermissionRequired],
            vec![S::Nav(GuiRoute::Accounting), S::instruction(I::FinancialStatements)],
            vec![], vec![E::WritesRecords]),
        // client-gui2/src/pages/BankReconciliationPage.tsx:118,203,235
        workflow(WorkflowId::BankImport, ClientKind::Gui, Requirement::AllOf(vec![Requirement::Module(ModuleId::BankReconciliation), table("bank_imports", PermissionAction::Import)]),
            vec![P::LoggedIn, P::ProfileSelected],
            vec![S::Nav(GuiRoute::BankReconciliation), S::instruction(I::BankImport)],
            vec![], vec![E::ImportsData]),
        // client-gui2/src/pages/BankReconciliationPage.tsx:145,150,253,258; client-gui2/src/components/modules/BankTransactionReview.tsx:58,111
        workflow(WorkflowId::BankReconcile, ClientKind::Gui, Requirement::AllOf(vec![Requirement::Module(ModuleId::BankReconciliation), table("bank_matches", PermissionAction::Insert)]),
            vec![P::LoggedIn, P::ProfileSelected],
            vec![S::Nav(GuiRoute::BankReconciliation), S::instruction(I::BankReconcile)],
            vec![], vec![E::WritesRecords]),
        // client-gui2/src/pages/BankReconciliationPage.tsx:157,258; client-gui2/src/components/modules/BankTransactionReview.tsx:117
        workflow(WorkflowId::BankUndoResolution, ClientKind::Gui, Requirement::AllOf(vec![Requirement::Module(ModuleId::BankReconciliation), table("bank_matches", PermissionAction::Update)]),
            vec![P::LoggedIn, P::ProfileSelected],
            vec![S::Nav(GuiRoute::BankReconciliation), S::instruction(I::BankUndoResolution)],
            vec![], vec![E::WritesRecords]),
        // client-gui2/src/pages/PrintPage.tsx:223,370,419,441
        workflow(WorkflowId::GenerateInvoiceDocument, ClientKind::Gui, Requirement::AllOf(vec![Requirement::Module(ModuleId::DocumentsTypst), Requirement::AnyTable(PermissionAction::Read)]),
            vec![P::LoggedIn, P::ProfileSelected, P::TargetPermissionRequired],
            vec![S::Nav(GuiRoute::Print), S::instruction(I::GenerateInvoiceDocument)],
            vec![], vec![E::GeneratesDocument]),
        // client-gui2/src/features/einvoicing/EinvoicingPage.tsx:123,199,203
        workflow(WorkflowId::SendEinvoice, ClientKind::Gui, Requirement::AllOf(vec![Requirement::Module(ModuleId::Einvoicing), Requirement::AnyTable(PermissionAction::Read)]),
            vec![P::LoggedIn, P::ProfileSelected, P::TargetPermissionRequired],
            vec![S::Nav(GuiRoute::Einvoicing), S::instruction(I::SendEinvoice)],
            vec![], vec![E::WritesRecords]),
        // client-gui2/src/features/einvoicing/EinvoicingPage.tsx:104,114,230,232
        workflow(WorkflowId::ReceiveEinvoice, ClientKind::Gui, Requirement::AllOf(vec![Requirement::Module(ModuleId::Einvoicing), Requirement::AnyTable(PermissionAction::Import)]),
            vec![P::LoggedIn, P::ProfileSelected, P::TargetPermissionRequired],
            vec![S::Nav(GuiRoute::Einvoicing), S::instruction(I::ReceiveEinvoice)],
            vec![], vec![E::ImportsData]),
        // client-gui2/src/features/sales/SalesPage.tsx:33; client-gui2/src/features/sales/SalesRecordTools.tsx:70,77
        workflow(WorkflowId::SalesDocumentTransition, ClientKind::Gui, Requirement::AllOf(vec![Requirement::Module(ModuleId::Sales), Requirement::AnyTable(PermissionAction::Update)]),
            vec![P::LoggedIn, P::ProfileSelected, P::TargetPermissionRequired],
            vec![S::Nav(GuiRoute::Sales), S::instruction(I::SalesDocumentTransition)],
            vec![C::ConfirmSave], vec![E::WritesRecords]),
        // client-gui2/src/pages/InventoryPage.tsx:77,326,345
        workflow(WorkflowId::InventoryValuationOperation, ClientKind::Gui, Requirement::AllOf(vec![Requirement::Module(ModuleId::InventoryValuation), Requirement::AnyTable(PermissionAction::Insert)]),
            vec![P::LoggedIn, P::ProfileSelected, P::TargetPermissionRequired],
            vec![S::Nav(GuiRoute::Inventory), S::instruction(I::InventoryValuationOperation)],
            vec![], vec![E::WritesRecords]),
        // client-gui2/src/pages/DesignPage.tsx:1326,2778; server/src/table_definition/grpc.rs:323
        workflow(WorkflowId::DeleteProfile, ClientKind::Gui, Requirement::AllOf(vec![Requirement::Area(StructArea::Profile), Requirement::Superadmin]),
            vec![P::LoggedIn, P::ProfileSelected],
            vec![S::Nav(GuiRoute::ProfileSettings), S::instruction(I::DeleteProfile)],
            vec![C::ConfirmDelete], vec![E::ChangesStructure]),
        // client-gui2/src/pages/PermissionsPage.tsx:469,492,762,792
        workflow(WorkflowId::ManageRolesAndGrants, ClientKind::Gui, Requirement::Area(StructArea::Role),
            vec![P::LoggedIn, P::ProfileSelected, P::TargetHierarchyRequired],
            vec![S::Nav(GuiRoute::Permissions), S::instruction(I::ManageRolesAndGrants)],
            vec![], vec![E::ChangesStructure]),
        // client-gui2/src/pages/PermissionsPage.tsx:516,957
        workflow(WorkflowId::AssignUserRole, ClientKind::Gui, Requirement::Area(StructArea::User),
            vec![P::LoggedIn, P::ProfileSelected, P::TargetHierarchyRequired],
            vec![S::Nav(GuiRoute::Permissions), S::instruction(I::AssignUserRole)],
            vec![], vec![E::ChangesStructure]),
        // client-gui2/src/pages/PermissionsPage.tsx:547,1023
        workflow(WorkflowId::ResetUserPassword, ClientKind::Gui, Requirement::Area(StructArea::User),
            vec![P::LoggedIn, P::ProfileSelected, P::TargetHierarchyRequired],
            vec![S::Nav(GuiRoute::Permissions), S::instruction(I::ResetUserPassword)],
            vec![], vec![E::ChangesStructure]),
        // client-gui2/src/pages/PermissionsPage.tsx:536,970
        workflow(WorkflowId::RevokeUserSessions, ClientKind::Gui, Requirement::Area(StructArea::User),
            vec![P::LoggedIn, P::ProfileSelected, P::TargetHierarchyRequired],
            vec![S::Nav(GuiRoute::Permissions), S::instruction(I::RevokeUserSessions)],
            vec![C::ConfirmSave], vec![E::ChangesStructure]),
        // client-gui2/src/pages/ErrorsPage.tsx:98,193,298; server/src/diagnostics/grpc.rs:124
        workflow(WorkflowId::ViewInternalErrors, ClientKind::Gui, Requirement::StructuralRole,
            vec![P::LoggedIn, P::ProfileSelected],
            vec![S::Nav(GuiRoute::Errors), S::instruction(I::ViewInternalErrors)],
            vec![], vec![E::NavigationOnly]),
        // client-gui2/src/pages/ImportPage.tsx:501,744,821
        workflow(WorkflowId::ImportCsv, ClientKind::Gui, Requirement::AnyTable(PermissionAction::Import),
            vec![P::LoggedIn, P::ProfileSelected, P::TargetPermissionRequired],
            vec![S::Nav(GuiRoute::Import), S::instruction(I::ImportCsv)],
            vec![], vec![E::ImportsData]),
        // client-gui2/src/pages/ExportPage.tsx:143,259,273
        workflow(WorkflowId::ExportCsv, ClientKind::Gui, Requirement::AnyTable(PermissionAction::Export),
            vec![P::LoggedIn, P::ProfileSelected, P::TargetPermissionRequired],
            vec![S::Nav(GuiRoute::Export), S::instruction(I::ExportCsv)],
            vec![], vec![E::ExportsData]),
        // client/src/pages/accounting/README.md:20; client/src/pages/accounting/picker.rs:289
        workflow(WorkflowId::InspectJournalSource, ClientKind::Tui, Requirement::Journal(PermissionAction::Read),
            vec![P::LoggedIn, P::ProfileSelected, P::TargetPermissionRequired],
            vec![S::Action(ActionId::Accounting), S::instruction(I::InspectJournalSource), S::Action(ActionId::GoToDefinition)],
            vec![], vec![E::NavigationOnly]),
        // client/src/pages/admin/admin/state.rs:637,662; client/src/pages/import_export/import/ui.rs
        workflow(WorkflowId::ImportCsv, ClientKind::Tui, Requirement::AnyTable(PermissionAction::Import),
            vec![P::LoggedIn, P::ProfileSelected, P::TableSelected, P::TargetPermissionRequired],
            vec![S::instruction(I::OpenAdmin), S::Action(ActionId::Select),
                S::instruction(I::OpenImport), S::Action(ActionId::Select), S::instruction(I::TuiImportCsv)],
            vec![], vec![E::ImportsData]),
        // client/src/pages/admin/admin/state.rs:637,662; client/src/pages/import_export/export/ui.rs
        workflow(WorkflowId::ExportCsv, ClientKind::Tui, Requirement::AnyTable(PermissionAction::Export),
            vec![P::LoggedIn, P::ProfileSelected, P::TableSelected, P::TargetPermissionRequired],
            vec![S::instruction(I::OpenAdmin), S::Action(ActionId::Select),
                S::instruction(I::OpenExport), S::Action(ActionId::Select), S::instruction(I::TuiExportCsv)],
            vec![], vec![E::ExportsData]),
    ];
    // client-gui2/src/App.tsx:543: snapshot inspection is also available in the GUI.
    // Keep one definition for the identical payload-free operation in both clients.
    let mut gui = items[0].variants[0].clone();
    gui.client = ClientKind::Gui;
    items[0].variants.push(gui);
    let mut merged: Vec<Workflow> = Vec::new();
    for item in items {
        if let Some(existing) = merged.iter_mut().find(|w| w.id == item.id) {
            assert_eq!(serde_json::to_value(&existing.requirement).unwrap(), serde_json::to_value(&item.requirement).unwrap());
            assert_eq!(existing.confirmations, item.confirmations);
            assert_eq!(existing.effects, item.effects);
            existing.variants.extend(item.variants);
        } else {
            merged.push(item);
        }
    }
    merged
}
