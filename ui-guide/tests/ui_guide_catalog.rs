use std::{collections::HashSet, fs, path::PathBuf};
use ui_guide::{
    catalog::{data, *},
    types::*,
};

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .to_owned()
}
fn read(path: &str) -> String {
    fs::read_to_string(root().join(path)).unwrap()
}

// These are not navigation promises. Each exception names the missing or conditional entry path.
const ROUTE_EXEMPTIONS: &[(ClientKind, DestinationId, &str)] = &[
    (
        ClientKind::Tui,
        DestinationId::Welcome,
        "Startup screen; no in-session route back is exposed.",
    ),
    (
        ClientKind::Tui,
        DestinationId::AddValidationRulePicker,
        "Router accepts this view but no reachable UI entry was found.",
    ),
    (
        ClientKind::Tui,
        DestinationId::Connections,
        "Only outside a session, and every guide answer needs one.",
    ),
    (
        ClientKind::Tui,
        DestinationId::Login,
        "Requires ending the current session.",
    ),
    (
        ClientKind::Tui,
        DestinationId::Register,
        "Requires ending the current session.",
    ),
    (
        ClientKind::Gui,
        DestinationId::Connections,
        "Unauthenticated connection selection is outside the logged-in shell.",
    ),
    (
        ClientKind::Gui,
        DestinationId::Login,
        "Requires ending the current session.",
    ),
    (
        ClientKind::Gui,
        DestinationId::Register,
        "Available only in the unauthenticated shell.",
    ),
];

#[test]
fn ui_guide_every_static_destination_is_reachable_or_explicitly_exempt() {
    let catalog = data::seed();
    for destination in &catalog.destinations {
        for client in &destination.clients {
            let from = data::reference(match client {
                ClientKind::Tui => DestinationId::Intro,
                ClientKind::Gui => DestinationId::Home,
            });
            let route = catalog.route(&from, &destination.destination, *client, |_| true);
            let exemption = ROUTE_EXEMPTIONS
                .iter()
                .find(|(c, id, _)| c == client && *id == destination.destination.id);
            assert!(
                route.is_some() || exemption.is_some(),
                "missing route: {client} {}",
                destination.destination.id
            );
            if let Some((_, _, reason)) = exemption {
                assert!(!reason.is_empty());
                assert!(route.is_none(), "stale exemption");
            }
        }
    }
    assert!(
        catalog
            .destinations
            .iter()
            .all(|d| d.destination.id != DestinationId::Table)
    );
}

fn steps(catalog: &Catalog) -> Vec<(ClientKind, &StepKind)> {
    catalog
        .edges
        .iter()
        .map(|e| (e.client, &e.step))
        .chain(catalog.workflows.iter().flat_map(|w| {
            w.variants
                .iter()
                .flat_map(move |v| v.steps.iter().map(move |s| (v.client, s)))
        }))
        .collect()
}

#[test]
fn ui_guide_every_used_gui_route_is_mounted() {
    let source = read("client-gui2/src/App.tsx");
    let catalog = data::seed();
    for route in GuiRoute::ALL {
        let path = route.path().split('?').next().unwrap();
        assert!(
            source.contains(&format!("path=\"{path}\"")),
            "unmounted GUI route vocabulary: {route}"
        );
    }
    let mut count = 0;
    for (client, step) in steps(&catalog) {
        if let StepKind::Nav(route) = step {
            assert_eq!(client, ClientKind::Gui);
            assert!(
                source.contains(&format!("path=\"{}\"", route.path())),
                "unmounted route: {}",
                route.path()
            );
            count += 1;
        }
    }
    assert!(count > 20);
}

fn locale(client: ClientKind, language: Language) -> Vec<String> {
    match client {
        ClientKind::Tui => vec![read(&format!(
            "client/locales/{}/main.ftl",
            language.as_str()
        ))],
        ClientKind::Gui => vec![
            read(&format!(
                "client-gui2/src/i18n/locales/{}/main.ftl",
                language.as_str()
            )),
            read(&format!(
                "client-gui2/src/i18n/locales/{}/messages.ftl",
                language.as_str()
            )),
            read(&format!(
                "client-gui2/src/features/sales/locales/{}.ftl",
                language.as_str()
            )),
        ],
    }
}
fn locale_value(files: &[String], key: &str) -> Option<String> {
    files
        .iter()
        .flat_map(|s| s.lines())
        .find_map(|line| line.strip_prefix(&format!("{key} = ")).map(str::to_owned))
}
#[test]
fn ui_guide_destination_labels_are_exact_locale_values() {
    let catalog = data::seed();
    for destination in &catalog.destinations {
        for language in Language::ALL {
            let client = destination.clients[0];
            let value = locale_value(&locale(client, *language), destination.label_key.as_str())
                // Several TUI titles are hardcoded; the matching GUI locale label is explicit in the catalog.
                .or_else(|| {
                    locale_value(
                        &locale(ClientKind::Gui, *language),
                        destination.label_key.as_str(),
                    )
                })
                .unwrap();
            assert_eq!(
                destination.labels.get(*language),
                value,
                "{} {client} {language}",
                destination.destination.id
            );
        }
    }
}

#[test]
fn ui_guide_search_uses_all_static_locales_and_filters_before_returning() {
    let catalog = data::seed();
    let admin = catalog
        .destinations
        .iter()
        .find(|d| d.destination.id == DestinationId::Admin && d.clients == [ClientKind::Tui])
        .unwrap();
    for language in Language::ALL {
        let query = admin.labels.get(*language).to_uppercase();
        assert!(
            catalog
                .search(&query, ClientKind::Tui, |_| true)
                .iter()
                .any(|d| d.destination.id == DestinationId::Admin)
        );
        assert!(
            catalog
                .search(&query, ClientKind::Tui, |_| false)
                .is_empty()
        );
    }
    assert!(
        catalog
            .search("SENTINEL_HIDDEN_TABLE", ClientKind::Gui, |_| true)
            .is_empty()
    );
    assert_eq!(admin.labels.get(Language::English), admin.labels.en);
}

#[test]
fn ui_guide_tui_actions_and_aliases_exist_in_client_source() {
    let config: toml::Value = toml::from_str(&read("client/default_config.toml")).unwrap();
    let mut source = String::new();
    fn collect(path: PathBuf, source: &mut String) {
        for entry in fs::read_dir(path).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                collect(path, source);
            } else if path.extension().is_some_and(|v| v == "rs") {
                source.push_str(&fs::read_to_string(path).unwrap());
            }
        }
    }
    collect(root().join("client/src/interaction"), &mut source);
    let identifiers: HashSet<_> = source
        .split('"')
        .enumerate()
        .filter(|(i, _)| i % 2 == 1)
        .map(|(_, s)| s)
        .collect();
    let catalog = data::seed();
    for (client, step) in steps(&catalog) {
        if client != ClientKind::Tui {
            continue;
        }
        match step {
            StepKind::Action(id) => assert!(
                identifiers.contains(id.as_str()),
                "unknown TUI action: {id}"
            ),
            StepKind::Command(alias) => assert!(
                config["commands"].as_table().unwrap().values().any(|v| v
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|v| v.as_str() == Some(alias.as_str()))),
                "unknown TUI alias: {alias}"
            ),
            StepKind::Instruction { id, text } => assert_eq!(text, id.text()),
            StepKind::Nav(_) => panic!("GUI navigation in TUI"),
        }
    }
}

fn nonempty(requirement: &Requirement) {
    match requirement {
        Requirement::AnyOf(v) | Requirement::AllOf(v) => {
            assert!(!v.is_empty());
            for r in v {
                nonempty(r);
            }
        }
        Requirement::AnyTable(_)
        | Requirement::StructuralRole
        | Requirement::Superadmin
        | Requirement::Authenticated
        | Requirement::Area(_)
        | Requirement::Journal(_)
        | Requirement::Table { .. }
        | Requirement::Module(_) => {}
    }
}
fn requires_area(requirement: &Requirement, area: StructArea) -> bool {
    // An AnyOf containing the area does not make that area mandatory.
    match requirement {
        Requirement::Area(a) => *a == area,
        Requirement::AllOf(v) => v.iter().any(|r| requires_area(r, area)),
        _ => false,
    }
}
#[test]
fn ui_guide_workflows_have_steps_and_mandatory_sensitive_requirements() {
    let catalog = data::seed();
    for d in &catalog.destinations {
        nonempty(&d.requirement);
    }
    for e in &catalog.edges {
        nonempty(&e.requirement);
    }
    let mut ids = HashSet::new();
    for w in &catalog.workflows {
        assert!(ids.insert(w.id), "duplicate workflow");
        assert!(!w.variants.is_empty());
        let mut clients = HashSet::new();
        for variant in &w.variants {
            assert!(clients.insert(variant.client));
            assert!(!variant.steps.is_empty());
            assert!(catalog.how_to(w.id, variant.client, |_| true).available);
            assert!(!catalog.how_to(w.id, variant.client, |_| false).available);
        }
        nonempty(&w.requirement);
        let id = w.id.as_str();
        if !id.contains("single_entry") && (id.contains("period") || id.contains("approve_profile")) {
            assert!(
                requires_area(&w.requirement, StructArea::Accounting),
                "{id}"
            );
        }
        if id.contains("backup") || id.contains("restore") {
            assert!(requires_area(&w.requirement, StructArea::Backup), "{id}");
        }
    }
    assert_eq!(ids, WorkflowId::ALL.iter().copied().collect());
    for h in data::help() {
        nonempty(&h.requirement);
        assert!(!h.text.is_empty());
    }
}

#[test]
fn ui_guide_catalog_has_no_private_examples_or_currency_amounts() {
    let catalog = data::seed();
    let text = format!("{catalog:?} {:?}", data::help()).to_lowercase();
    for private in [
        "filipko",
        "slovakia",
        "sentinel_script",
        "sentinel_literal",
        "sentinel_default",
        "sentinel_error_args",
        "sentinel_hidden",
    ] {
        assert!(!text.contains(private));
    }
    let chars: Vec<_> = text.chars().collect();
    for (i, ch) in chars.iter().enumerate() {
        if ch.is_ascii_digit() {
            let tail: String = chars[i..].iter().take(32).collect();
            let suffix = tail.trim_start_matches(|c: char| {
                c.is_ascii_digit() || c == '.' || c == ',' || c.is_whitespace()
            });
            assert!(
                !["eur", "usd", "czk", "€", "$"]
                    .iter()
                    .any(|c| suffix.starts_with(c)),
                "currency example in catalog"
            );
        }
    }
}

#[test]
fn ui_guide_proto_vocabulary_matches_rust() {
    let proto = read("common/proto/ui_assistance.proto");
    for (name, values) in [
        (
            "DestinationId",
            DestinationId::ALL
                .iter()
                .map(|v| v.as_str())
                .collect::<Vec<_>>(),
        ),
        (
            "WorkflowId",
            WorkflowId::ALL.iter().map(|v| v.as_str()).collect(),
        ),
        (
            "InstructionId",
            InstructionId::ALL.iter().map(|v| v.as_str()).collect(),
        ),
        (
            "PreconditionId",
            PreconditionId::ALL.iter().map(|v| v.as_str()).collect(),
        ),
        (
            "ConfirmationId",
            ConfirmationId::ALL.iter().map(|v| v.as_str()).collect(),
        ),
        (
            "EffectId",
            EffectId::ALL.iter().map(|v| v.as_str()).collect(),
        ),
        (
            "HelpTopicId",
            HelpTopicId::ALL.iter().map(|v| v.as_str()).collect(),
        ),
    ] {
        let body = proto
            .split(&format!("enum {name} {{"))
            .nth(1)
            .unwrap()
            .split('}')
            .next()
            .unwrap();
        let prefix: String = name
            .chars()
            .enumerate()
            .flat_map(|(i, c)| {
                if c.is_uppercase() && i > 0 {
                    vec!['_', c]
                } else {
                    vec![c.to_ascii_uppercase()]
                }
            })
            .collect();
        let wire: HashSet<_> = body
            .lines()
            .filter_map(|line| line.trim().split(" = ").next())
            .filter(|line| line.starts_with(&prefix))
            .filter_map(|line| line.strip_prefix(&format!("{prefix}_")))
            .filter(|line| *line != "UNSPECIFIED")
            .map(str::to_ascii_lowercase)
            .collect();
        assert_eq!(
            wire,
            values.into_iter().map(str::to_owned).collect(),
            "{name}"
        );
    }
    let destination_match = proto
        .split("message DestinationMatch {")
        .nth(1)
        .unwrap()
        .split('}')
        .next()
        .unwrap();
    assert!(destination_match.contains("string label = 3;"));
}

#[test]
fn ui_guide_help_search_filters_requirements_and_does_not_echo_unknown_text() {
    assert!(data::search_help("modules", |_| false).is_empty());
    assert!(!data::search_help("modules", |_| true).is_empty());
    assert!(data::search_help("SENTINEL_SCRIPT_SOURCE", |_| true).is_empty());
    assert!(data::search_help("", |_| true).is_empty());
    assert!(data::search_help(&"a".repeat(513), |_| true).is_empty());
    assert!(data::search_help("developer", |_| true).is_empty());
    for entry in data::help() {
        if let Some(target) = entry.destination {
            assert!(
                data::seed()
                    .destinations
                    .iter()
                    .any(|d| d.destination == target)
            );
        }
    }
}

#[test]
fn ui_guide_button_routes_include_context_then_a_real_action() {
    let catalog = data::seed();
    let route = catalog
        .route(
            &data::reference(DestinationId::Intro),
            &data::reference(DestinationId::AddTable),
            ClientKind::Tui,
            |_| true,
        )
        .unwrap();
    assert_eq!(route.len(), 4);
    assert!(matches!(
        route[0],
        StepKind::Instruction {
            id: InstructionId::OpenAdmin,
            ..
        }
    ));
    assert!(matches!(route[1], StepKind::Action(ActionId::Select)));
    assert!(matches!(
        route[2],
        StepKind::Instruction {
            id: InstructionId::OpenAddTable,
            ..
        }
    ));
    assert!(matches!(route[3], StepKind::Action(ActionId::Select)));
    for edge in &catalog.edges {
        if edge.client == ClientKind::Tui {
            assert!(matches!(
                edge.step,
                StepKind::Action(_) | StepKind::Command(_)
            ));
        }
    }
    assert!(
        !DestinationRef {
            id: DestinationId::Admin,
            table: Some(UserText::new("SENTINEL_TABLE"))
        }
        .valid()
    );
    let home = catalog
        .destinations
        .iter()
        .find(|d| d.destination.id == DestinationId::Home)
        .unwrap();
    assert_eq!(home.label(None), home.labels.en);
    assert_eq!(home.label(Some(Language::Slovak)), home.labels.sk);
}

#[test]
fn ui_guide_all_real_client_pages_have_destinations() {
    let catalog = data::seed();
    let router = read("client/src/navigation/router.rs");
    let body = router
        .split("pub enum Page {")
        .nth(1)
        .unwrap()
        .split("\n}")
        .next()
        .unwrap();
    for line in body.lines() {
        let Some((name, _)) = line.trim().split_once('(') else {
            continue;
        };
        if name == "Form" {
            continue;
        } // Generic Table instances are synthesized with a table value.
        let page: PageKind = name
            .chars()
            .enumerate()
            .flat_map(|(i, c)| {
                if c.is_uppercase() && i > 0 {
                    vec!['_', c.to_ascii_lowercase()]
                } else {
                    vec![c.to_ascii_lowercase()]
                }
            })
            .collect::<String>()
            .parse()
            .unwrap();
        assert!(
            catalog
                .destinations
                .iter()
                .any(|d| d.page == page && d.clients.contains(&ClientKind::Tui)),
            "{name}"
        );
    }
    let app = read("client-gui2/src/App.tsx");
    for line in app.lines() {
        let Some(tail) = line.split("<Route path=\"").nth(1) else {
            continue;
        };
        let path = tail.split('"').next().unwrap();
        if path == "*" || path == "/record" {
            continue;
        }
        assert!(
            catalog
                .destinations
                .iter()
                .filter(|d| d.clients.contains(&ClientKind::Gui))
                .any(|d| {
                    GuiRoute::ALL
                        .iter()
                        .any(|r| r.path() == path && r.as_str() == d.destination.id.as_str())
                        || matches!(
                            (path, d.destination.id),
                            ("/connections", DestinationId::Connections)
                                | ("/login", DestinationId::Login)
                                | ("/register", DestinationId::Register)
                        )
                }),
            "missing GUI destination: {path}"
        );
    }
}

#[test]
fn ui_guide_merged_workflows_keep_client_variants_and_deny_missing_clients() {
    let catalog = data::seed();
    for id in [WorkflowId::ClosePeriod, WorkflowId::ReopenPeriod, WorkflowId::ApproveProfile,
        WorkflowId::CreateTable, WorkflowId::CreateLogic, WorkflowId::AssignValidation,
        WorkflowId::CreateValidationRule, WorkflowId::CreateValidationSet, WorkflowId::ViewTrialBalance] {
        let workflow = catalog.workflows.iter().find(|w| w.id == id).unwrap();
        assert_eq!(workflow.variants.len(), 2);
        for client in ClientKind::ALL {
            assert!(catalog.how_to(id, *client, |_| true).available);
        }
    }
    let unavailable = catalog.how_to(WorkflowId::CreateDatabase, ClientKind::Tui, |_| true);
    assert_eq!(serde_json::to_value(unavailable).unwrap(),
        serde_json::to_value(ui_guide::protocol::WorkflowHelp::unavailable()).unwrap());
    let label = ui_guide::protocol::DestinationMatch {
        destination: data::reference(DestinationId::Home),
        label_key: FluentKey::new("nav-home").unwrap(), label: "Home".into(),
    };
    assert_eq!(serde_json::to_value(label).unwrap()["label"], "Home");
}

#[test]
fn ui_guide_new_requirement_leaves_fail_closed() {
    for requirement in [
        Requirement::AnyTable(PermissionAction::Insert),
        Requirement::AnyTable(PermissionAction::Read),
        Requirement::AnyTable(PermissionAction::Update),
        Requirement::AnyTable(PermissionAction::Import),
        Requirement::AnyTable(PermissionAction::Export),
        Requirement::StructuralRole,
        Requirement::Superadmin,
    ] {
        assert!(!evaluate(&requirement, &|_| false));
        assert!(evaluate(&requirement, &|_| true));
        assert!(!evaluate(&Requirement::AllOf(vec![Requirement::Authenticated, requirement.clone()]),
            &|leaf| matches!(leaf, Requirement::Authenticated)));
        let serialized = serde_json::to_string(&requirement).unwrap();
        let decoded: Requirement = serde_json::from_str(&serialized).unwrap();
        assert!(!evaluate(&decoded, &|_| false));
    }
    assert!(serde_json::from_str::<Requirement>(r#"{"kind":"unknown"}"#).is_err());
}

#[test]
fn ui_guide_third_pass_workflows_and_runtime_target_preconditions() {
    let catalog = data::seed();
    for id in [
        WorkflowId::PostWithTemplate, WorkflowId::FinancialStatements,
        WorkflowId::BankImport, WorkflowId::BankReconcile, WorkflowId::BankUndoResolution,
        WorkflowId::GenerateInvoiceDocument, WorkflowId::SendEinvoice, WorkflowId::ReceiveEinvoice,
        WorkflowId::SalesDocumentTransition, WorkflowId::InventoryValuationOperation,
        WorkflowId::InspectJournalSource, WorkflowId::DeleteProfile,
        WorkflowId::ManageRolesAndGrants, WorkflowId::AssignUserRole,
        WorkflowId::ResetUserPassword, WorkflowId::RevokeUserSessions,
        WorkflowId::ViewInternalErrors, WorkflowId::ImportCsv, WorkflowId::ExportCsv,
    ] {
        let workflow = catalog.workflows.iter().find(|w| w.id == id).unwrap();
        for variant in &workflow.variants {
            let help = catalog.how_to(id, variant.client, |_| true);
            assert!(help.available);
            assert!(!catalog.how_to(id, variant.client, |_| false).available);
            if matches!(id, WorkflowId::PostWithTemplate | WorkflowId::FinancialStatements |
                WorkflowId::GenerateInvoiceDocument | WorkflowId::SendEinvoice |
                WorkflowId::ReceiveEinvoice | WorkflowId::SalesDocumentTransition |
                WorkflowId::InventoryValuationOperation | WorkflowId::InspectJournalSource |
                WorkflowId::ImportCsv | WorkflowId::ExportCsv) {
                assert!(help.preconditions.contains(&PreconditionId::TargetPermissionRequired));
            }
            if matches!(id, WorkflowId::ManageRolesAndGrants | WorkflowId::AssignUserRole |
                WorkflowId::ResetUserPassword | WorkflowId::RevokeUserSessions) {
                assert!(help.preconditions.contains(&PreconditionId::TargetHierarchyRequired));
            }
        }
    }
    for id in [WorkflowId::ImportCsv, WorkflowId::ExportCsv] {
        assert_eq!(catalog.workflows.iter().find(|w| w.id == id).unwrap().variants.len(), 2);
    }
    let deletion = &catalog.workflows.iter().find(|w| w.id == WorkflowId::DeleteProfile).unwrap().requirement;
    assert!(!evaluate(deletion, &|r| !matches!(r, Requirement::Superadmin)));
    assert!(!evaluate(deletion, &|r| !matches!(r, Requirement::Area(StructArea::Profile))));
    let errors = &catalog.workflows.iter().find(|w| w.id == WorkflowId::ViewInternalErrors).unwrap().requirement;
    assert!(matches!(errors, Requirement::StructuralRole));
}

#[test]
fn ui_guide_authenticated_destinations_are_only_session_and_local_pages() {
    let catalog = data::seed();
    for destination in &catalog.destinations {
        if matches!(destination.requirement, Requirement::Authenticated) {
            assert!(matches!(destination.destination.id,
                DestinationId::Welcome | DestinationId::Connections | DestinationId::Intro |
                DestinationId::Auth | DestinationId::Login | DestinationId::Register |
                DestinationId::ChangePassword | DestinationId::SshAuth | DestinationId::Security |
                DestinationId::NonAdmin | DestinationId::Home | DestinationId::Tables |
                DestinationId::KeybindingDiagnostics | DestinationId::Settings));
        }
    }
    for id in [DestinationId::Documents, DestinationId::History, DestinationId::Print,
        DestinationId::PrintPreview, DestinationId::Import, DestinationId::Export] {
        for destination in catalog.destinations.iter().filter(|d| d.destination.id == id) {
            assert!(matches!(destination.requirement, Requirement::AnyTable(_)));
        }
    }
    assert!(catalog.destinations.iter().filter(|d| d.destination.id == DestinationId::Errors)
        .all(|d| matches!(d.requirement, Requirement::StructuralRole)));
}

/// A person following a GUI step must find what it names on screen: the text comes from
/// the locale files, and the sidebar and palette really have that entry.
#[test]
fn ui_guide_gui_steps_name_real_sidebar_and_palette_entries() {
    use ui_guide::catalog::GuiLabel;
    let sidebar = read("client-gui2/src/components/layout/Sidebar.tsx")
        + &read("client-gui2/src/components/layout/moduleNav.ts");
    let palette = read("client-gui2/src/components/CommandPalette.tsx");
    let module_locale = |language: Language| {
        let mut files = locale(ClientKind::Gui, language);
        for feature in ["eshop", "einvoicing", "legal_archive", "bank_reconciliation", "inventory", "posting_templates"] {
            for path in [
                format!("client-gui2/src/features/{feature}/locales/{}.ftl", language.as_str()),
            ] {
                if let Ok(text) = fs::read_to_string(root().join(path)) {
                    files.push(text);
                }
            }
        }
        files
    };
    let check_text = |label: &GuiLabel| {
        for language in Language::ALL {
            assert_eq!(
                locale_value(&module_locale(*language), label.key).as_deref(),
                Some(label.labels.get(*language)),
                "{} in {language}",
                label.key
            );
        }
    };
    for route in GuiRoute::ALL {
        let entry = data::gui_entry(*route);
        assert!(
            entry.sidebar.is_some() || entry.palette.is_some() || entry.button.is_some(),
            "no way to open {route}"
        );
        if let Some(label) = entry.sidebar_group {
            check_text(&label);
            assert!(sidebar.contains(&format!("\"{}\"", label.key)), "{} not in the sidebar", label.key);
        }
        if let Some(label) = entry.sidebar {
            check_text(&label);
            assert!(sidebar.contains(&format!("\"{}\"", label.key)), "{} not in the sidebar", label.key);
        }
        if let Some(label) = entry.palette {
            check_text(&label);
            assert!(palette.contains(&format!("\"{}\"", label.key)), "{} not in the palette", label.key);
        }
        if let Some(label) = entry.button {
            check_text(&label);
        }
    }
    check_text(&data::PALETTE_BUTTON);
}

/// Words in any order, with or without accents. An empty query lists everything.
#[test]
fn ui_guide_search_finds_what_people_type() {
    let catalog = data::seed();
    let found = |query: &str| {
        catalog
            .search(query, ClientKind::Gui, |_| true)
            .iter()
            .map(|d| d.destination.id)
            .collect::<Vec<_>>()
    };
    assert!(found("uctovnictvo").contains(&DestinationId::Accounting));
    assert!(found("účtovníctvo").contains(&DestinationId::Accounting));
    assert!(found("settings table").contains(&DestinationId::TableSettings));
    assert!(found("").len() > 20);
    assert!(found("SENTINEL_NOTHING").is_empty());
}
