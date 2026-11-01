use super::*;
pub(super) fn edges(destinations: &[Destination]) -> Vec<Edge> {
    let mut edges = Vec::new();
    // client-gui2/src/components/CommandPalette.tsx:129
    // client-gui2/src/components/layout/Sidebar.tsx:40
    // client-gui2/src/components/layout/moduleNav.ts:28
    // Verified global navigation entries are available throughout the authenticated GUI shell.
    let global_gui = [
        (DestinationId::Home, GuiRoute::Home),
        (DestinationId::Tables, GuiRoute::Tables),
        (
            DestinationId::KeybindingDiagnostics,
            GuiRoute::KeybindingDiagnostics,
        ),
        (DestinationId::Settings, GuiRoute::Settings),
        (DestinationId::Import, GuiRoute::Import),
        (DestinationId::Export, GuiRoute::Export),
        (DestinationId::Documents, GuiRoute::Documents),
        (DestinationId::History, GuiRoute::History),
        (DestinationId::Print, GuiRoute::Print),
        (DestinationId::Permissions, GuiRoute::Permissions),
        (DestinationId::Admin, GuiRoute::Admin),
        (DestinationId::PostingTemplates, GuiRoute::PostingTemplates),
        (DestinationId::TableSettings, GuiRoute::TableSettings),
        (DestinationId::ProfileSettings, GuiRoute::ProfileSettings),
        (DestinationId::CreateTable, GuiRoute::CreateTable),
        (DestinationId::Logic, GuiRoute::Logic),
        (DestinationId::Validation, GuiRoute::Validation),
        (DestinationId::ExchangeRates, GuiRoute::ExchangeRates),
        (DestinationId::Sales, GuiRoute::Sales),
        (DestinationId::Eshop, GuiRoute::Eshop),
        (
            DestinationId::BankReconciliation,
            GuiRoute::BankReconciliation,
        ),
        (DestinationId::Pricing, GuiRoute::Pricing),
        (DestinationId::Einvoicing, GuiRoute::Einvoicing),
        (DestinationId::LegalArchive, GuiRoute::LegalArchive),
        (DestinationId::Inventory, GuiRoute::Inventory),
        (DestinationId::Errors, GuiRoute::Errors),
        (DestinationId::Analytics, GuiRoute::Analytics),
        (DestinationId::Accounting, GuiRoute::Accounting),
        (DestinationId::Server, GuiRoute::Server),
    ];
    for from in destinations.iter().filter(|d| {
        d.clients.contains(&ClientKind::Gui)
            && !matches!(
                d.destination.id,
                DestinationId::Connections | DestinationId::Login | DestinationId::Register
            )
    }) {
        for (id, route) in global_gui {
            edges.push(edge(
                from.destination.id,
                id,
                ClientKind::Gui,
                StepKind::Nav(route),
            ));
        }
    }
    // client-gui2/src/pages/AdminPage.tsx:540
    edges.push(edge(
        DestinationId::Admin,
        DestinationId::DataEntrySettings,
        ClientKind::Gui,
        StepKind::Nav(GuiRoute::DataEntrySettings),
    ));
    // Each line below is followed with real keys by client/src/ui_guide_conformance.rs.
    use DestinationId as D;
    use InstructionId as I;
    for (from, to, instruction) in [
        (D::Intro, D::Admin, I::OpenAdmin),
        // The same button: a data role lands here instead of on Admin.
        (D::Intro, D::NonAdmin, I::OpenAdmin),
        (D::Intro, D::Auth, I::OpenAuth),
        (D::Intro, D::PrintPreview, I::OpenDocuments),
        (D::Auth, D::Intro, I::OpenCancel),
        (D::Admin, D::Intro, I::OpenCancel),
        (D::NonAdmin, D::Intro, I::OpenCancel),
        (D::Auth, D::ChangePassword, I::OpenChangePassword),
        (D::Auth, D::SshAuth, I::OpenSshKeys),
        (D::Auth, D::Security, I::OpenSecurity),
        (D::SshAuth, D::Auth, I::OpenReturn),
        (D::ChangePassword, D::Auth, I::OpenReturn),
        (D::Admin, D::AddLogic, I::OpenAddLogic),
        (D::Admin, D::AddValidation, I::OpenAddValidation),
        (D::Admin, D::AddValidationSet, I::OpenAddRules),
        (D::Admin, D::AddTable, I::OpenAddTable),
        (D::Admin, D::Import, I::OpenImport),
        (D::Admin, D::Export, I::OpenExport),
        (D::Import, D::Admin, I::OpenCancel),
        (D::Export, D::Admin, I::OpenCancel),
        (D::AddValidationSet, D::AddValidationRule, I::OpenValidationRule),
    ] {
        edges.push(button_edge(from, to, instruction));
    }
    // client/src/pages/accounting/logic.rs: this key opens the page, and on the page its menu.
    let mut report = edge(
        D::Accounting,
        D::Preview,
        ClientKind::Tui,
        StepKind::Action(ActionId::Accounting),
    );
    report.then = Some(I::OpenAccountingReport);
    edges.push(report);
    for destination in destinations
        .iter()
        .filter(|d| d.clients.contains(&ClientKind::Tui) && in_a_session(d.destination.id))
    {
        edges.extend(tui_anywhere_edges(&destination.destination));
    }
    edges
}

/// Pages a logged-in user can stand on. The rest only exist outside a session, or never.
fn in_a_session(id: DestinationId) -> bool {
    !matches!(
        id,
        DestinationId::Welcome
            | DestinationId::Connections
            | DestinationId::Login
            | DestinationId::Register
            | DestinationId::AddValidationRulePicker
    )
}

/// Moves that work from every page of a session once the user is not typing.
pub fn tui_anywhere_edges(from: &DestinationRef) -> Vec<Edge> {
    use DestinationId as D;
    let mut edges = Vec::new();
    let mut push = |to, step, instruction, then| {
        if from.id != to {
            edges.push(Edge {
                from: from.clone(),
                to: reference(to),
                client: ClientKind::Tui,
                step,
                instruction,
                then,
                requirement: Requirement::Authenticated,
            });
        }
    };
    // client/src/pages/accounting/logic.rs:96-130
    push(
        D::Accounting,
        StepKind::Action(ActionId::Accounting),
        Some(InstructionId::TuiProfileFirst),
        None,
    );
    // client/default_config.toml [commands] print
    push(D::Print, StepKind::Command(CommandAlias::Print), None, None);
    // client/src/navigation/coordinator.rs:168-221: closing the last buffer shows Intro.
    push(
        D::Intro,
        StepKind::Action(ActionId::CloseBuffer),
        None,
        Some(InstructionId::CloseBuffersToIntro),
    );
    edges
}

/// client/default_config.toml [commands] find_file_palette_toggle
pub fn tui_open_table(from: &DestinationRef, table: &DestinationRef) -> Edge {
    Edge {
        from: from.clone(),
        to: table.clone(),
        client: ClientKind::Tui,
        step: StepKind::Command(CommandAlias::FindFile),
        instruction: None,
        then: Some(InstructionId::ChooseTableInPalette),
        requirement: Requirement::Authenticated,
    }
}
