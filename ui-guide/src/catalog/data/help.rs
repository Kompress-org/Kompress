//! User-facing help only. No diagnostics, SQL examples, literal defaults, or developer notes.
use super::*;
pub fn help() -> Vec<CuratedHelp> {
    vec![
        // client/docs/server-settings.md:5-13; client/docs/server-settings.md:29
        CuratedHelp {
            id: HelpTopicId::Modules,
            title_key: FluentKey::new("modules-title").expect("static key"),
            text: "Inspect the available, selected, inherited, and effective modules before changing module selection. Setting a selection replaces it; an empty selection clears it. Reopen affected forms after changes so their metadata is refreshed.",
            requirement: Requirement::Area(StructArea::Profile),
            destination: Some(reference(DestinationId::ProfileSettings)),
        },
        // client/docs/server-settings.md:15-29
        CuratedHelp {
            id: HelpTopicId::TableSettings,
            title_key: FluentKey::new("nav-design").expect("static key"),
            text: "Inspect table settings before editing. Changes supply the current revision, and stale edits are rejected. Required settings select a column; row-display settings select aliases in label order. Column presentation includes every column exactly once. Reopen affected forms after changes.",
            requirement: Requirement::Area(StructArea::Table),
            destination: Some(reference(DestinationId::TableSettings)),
        },
        // client-gui2/docs/report-authoring.md:3-32 (concepts only; ReportsPage is not mounted in App.tsx)
        CuratedHelp {
            id: HelpTopicId::ReportAuthoring,
            title_key: FluentKey::new("reports-title").expect("static key"),
            text: "A report combines named queries, charts, and user controls. Query keys connect queries to charts and controls. Saving a draft stores its definition; optional preview executes queries with the caller’s permissions.",
            requirement: Requirement::Area(StructArea::Analytics),
            destination: None,
        },
        // client-gui2/docs/report-authoring.md:24-33
        CuratedHelp {
            id: HelpTopicId::ReportPublication,
            title_key: FluentKey::new("reports-publish").expect("static key"),
            text: "Publishing revalidates the saved draft. Later draft edits do not change the publication. Structural validation does not establish business meaning, runtime performance, or another user’s access.",
            requirement: Requirement::Area(StructArea::Analytics),
            destination: None,
        },
        // client/locales/en/main.ftl:686
        CuratedHelp {
            id: HelpTopicId::ForeignCurrencyRules,
            title_key: FluentKey::new("forms-fx-currency-help").expect("static key"),
            text: "Choose the account currency. For a foreign-currency account, add its decision in fx_rules before closing.",
            requirement: Requirement::AllOf(vec![
                Requirement::Module(ModuleId::Accounting),
                Requirement::Journal(PermissionAction::Read),
            ]),
            destination: Some(reference(DestinationId::Accounting)),
        },
        // client/locales/en/main.ftl:695
        CuratedHelp {
            id: HelpTopicId::ForeignCurrencyAutomatic,
            title_key: FluentKey::new("forms-fx-automatic-help").expect("static key"),
            text: "Automatic: closing previews and posts adjustments; reopening reverses them. Select the three destination accounts and rate policy.",
            requirement: Requirement::AllOf(vec![
                Requirement::Module(ModuleId::Accounting),
                Requirement::Journal(PermissionAction::Read),
            ]),
            destination: Some(reference(DestinationId::Accounting)),
        },
        // client/locales/en/main.ftl:694
        CuratedHelp {
            id: HelpTopicId::ForeignCurrencyManual,
            title_key: FluentKey::new("forms-fx-manual-help").expect("static key"),
            text: "Manual: you calculate and post adjustments yourself. Closing does not verify that you posted them. Clear automatic settings.",
            requirement: Requirement::AllOf(vec![
                Requirement::Module(ModuleId::Accounting),
                Requirement::Journal(PermissionAction::Read),
            ]),
            destination: Some(reference(DestinationId::Accounting)),
        },
        // client/locales/en/main.ftl:697
        CuratedHelp {
            id: HelpTopicId::ForeignCurrencyUnconfigured,
            title_key: FluentKey::new("forms-fx-unconfigured-help").expect("static key"),
            text: "Choose Manual, Automatic, or Not applicable using suggestions. Missing decisions block closing.",
            requirement: Requirement::AllOf(vec![
                Requirement::Module(ModuleId::Accounting),
                Requirement::Journal(PermissionAction::Read),
            ]),
            destination: Some(reference(DestinationId::Accounting)),
        },
    ]
}

/// Search curated user-facing text only after its server-owned requirements pass.
pub fn search_help(query: &str, permitted: impl Fn(&Requirement) -> bool) -> Vec<CuratedHelp> {
    if query.is_empty() || query.len() > 512 {
        return Vec::new();
    }
    let words = search_words(query);
    help()
        .into_iter()
        .filter(|entry| evaluate(&entry.requirement, &permitted))
        .filter(|entry| {
            let haystack = fold(&format!("{} {}", entry.id.as_str().replace('_', " "), entry.text));
            words.iter().all(|word| haystack.contains(word.as_str()))
        })
        .collect()
}
