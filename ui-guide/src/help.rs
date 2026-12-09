//! Curated user-facing help gated by server-owned RBAC requirements.
use crate::types::{FluentKey, PermissionAction, StructArea};

/// Necessary minimum for showing a help topic; the server still authorizes every action.
#[derive(Clone, Debug)]
pub enum Requirement {
    StructuralRole,
    Superadmin,
    Authenticated,
    Area(StructArea),
    Journal(PermissionAction),
    Module(&'static str),
    AnyOf(Vec<Requirement>),
    AllOf(Vec<Requirement>),
}

/// Adapter implementations call existing RBAC guards. Empty AnyOf and AllOf are denied.
pub fn evaluate(requirement: &Requirement, leaf: &impl Fn(&Requirement) -> bool) -> bool {
    match requirement {
        Requirement::AnyOf(items) => !items.is_empty() && items.iter().any(|r| evaluate(r, leaf)),
        Requirement::AllOf(items) => !items.is_empty() && items.iter().all(|r| evaluate(r, leaf)),
        Requirement::StructuralRole
        | Requirement::Superadmin
        | Requirement::Authenticated
        | Requirement::Area(_)
        | Requirement::Journal(_)
        | Requirement::Module(_) => leaf(requirement),
    }
}

/// Curated static help entry. Filtered by `requirement` before reaching the caller.
#[derive(Clone, Debug)]
pub struct CuratedHelp {
    pub id: &'static str,
    pub title_key: FluentKey,
    pub text: &'static str,
    pub keywords: &'static [&'static str],
    pub requirement: Requirement,
}

fn key(value: &str) -> FluentKey {
    FluentKey::new(value).expect("static Fluent key")
}

pub fn help() -> Vec<CuratedHelp> {
    vec![
        CuratedHelp {
            id: "navigation_and_tables",
            title_key: key("nav-tables"),
            text: "Use client navigation (sidebar, menu, or command palette) to switch pages. To open a table record form, pick the profile, open Tables (or press the picker keybinding if bound), and choose the table. Check active_keys for the shortcuts configured on the current screen.",
            keywords: &["navigacia", "tabulky", "tabulka", "zaznam", "formular", "skratky", "klavesy", "stranky"],
            requirement: Requirement::Authenticated,
        },
        CuratedHelp {
            id: "modules",
            title_key: key("modules-title"),
            text: "Inspect the available, selected, inherited, and effective modules in Profile settings before changing module selection. Setting a selection replaces it; an empty selection clears it. Reopen affected forms after changes so their metadata is refreshed.",
            keywords: &["moduly", "modul", "profil", "nastavenia profilu"],
            requirement: Requirement::Area(StructArea::Profile),
        },
        CuratedHelp {
            id: "table_settings",
            title_key: key("nav-design"),
            text: "Inspect table settings before editing. Changes supply the current revision, and stale edits are rejected. Required settings select a column; row-display settings select aliases in label order. Column presentation includes every column exactly once. Reopen affected forms after changes.",
            keywords: &["nastavenia tabulky", "stlpce", "sloupce", "povinne", "zobrazenie"],
            requirement: Requirement::Area(StructArea::Table),
        },
        CuratedHelp {
            id: "permissions_and_roles",
            title_key: key("nav-permissions"),
            text: "In Permissions, create or select a role, stage allow/deny grants on resources, and save changes. Explicit deny beats allow. Only roles you outrank and permissions you hold can be granted.",
            keywords: &["opravnenia", "opravneni", "role", "rola", "pristup", "zakaz", "povolit"],
            requirement: Requirement::Area(StructArea::Role),
        },
        CuratedHelp {
            id: "report_authoring",
            title_key: key("reports-title"),
            text: "A report combines named queries, charts, and user controls. Query keys connect queries to charts and controls. Saving a draft stores its definition; optional preview executes queries with the caller’s permissions.",
            keywords: &["reporty", "zostavy", "grafy", "analytika", "navrh"],
            requirement: Requirement::Area(StructArea::Analytics),
        },
        CuratedHelp {
            id: "report_publication",
            title_key: key("reports-publish"),
            text: "Publishing revalidates the saved draft. Later draft edits do not change the publication. Structural validation does not establish business meaning, runtime performance, or another user’s access.",
            keywords: &["publikovanie", "publikovat", "reporty", "zostavy"],
            requirement: Requirement::Area(StructArea::Analytics),
        },
        CuratedHelp {
            id: "accounting_periods",
            title_key: key("nav-accounting"),
            text: "In Accounting, review periods and closing status. Predecessor periods must be closed before closing a later period, and missing foreign-currency decisions block closing. Reopening reverses closing adjustments on the latest closed period unless the profile has been permanently approved.",
            keywords: &["uctovnictvo", "ucetnictvi", "obdobie", "obdobia", "uzavierka", "uzaverka", "uzavriet", "otvorit", "schvalenie"],
            requirement: Requirement::AllOf(vec![
                Requirement::Module("accounting"),
                Requirement::Journal(PermissionAction::Read),
            ]),
        },
        CuratedHelp {
            id: "single_entry_accounting",
            title_key: key("single-entry-title"),
            text: "In Accounting, single-entry profiles manage periods, cash accounts, postings, obligations, categories, and inventory counts inside the Single-entry workspace.",
            keywords: &["jednoduche uctovnictvo", "jednoduchy", "uctovnictvo", "pokladna", "penazny dennik"],
            requirement: Requirement::Module("single_entry_accounting"),
        },
        CuratedHelp {
            id: "carry_forward",
            title_key: key("nav-accounting"),
            text: "In Accounting, open Opening balances to inspect carry-forward results and edit the carry-forward transfer rules in ordinary record forms. There is no separate roll-year wizard.",
            keywords: &["pociatocne stavy", "otvaracie", "prevod", "zostatky", "uctovnictvo", "pocatecni"],
            requirement: Requirement::AllOf(vec![
                Requirement::Module("accounting"),
                Requirement::Journal(PermissionAction::Read),
            ]),
        },
        CuratedHelp {
            id: "foreign_currency_rules",
            title_key: key("forms-fx-currency-help"),
            text: "Choose the account currency. For a foreign-currency account, add its decision in fx_rules before closing.",
            keywords: &["cudzia mena", "cizi mena", "kurzove rozdiely", "fx", "precenenie", "mena"],
            requirement: Requirement::AllOf(vec![
                Requirement::Module("accounting"),
                Requirement::Journal(PermissionAction::Read),
            ]),
        },
        CuratedHelp {
            id: "foreign_currency_automatic",
            title_key: key("forms-fx-automatic-help"),
            text: "Automatic: closing previews and posts adjustments; reopening reverses them. Select the three destination accounts and rate policy.",
            keywords: &["automaticke", "precenenie", "kurzove", "cudzia mena", "fx"],
            requirement: Requirement::AllOf(vec![
                Requirement::Module("accounting"),
                Requirement::Journal(PermissionAction::Read),
            ]),
        },
        CuratedHelp {
            id: "foreign_currency_manual",
            title_key: key("forms-fx-manual-help"),
            text: "Manual: you calculate and post adjustments yourself. Closing does not verify that you posted them. Clear automatic settings.",
            keywords: &["manualne", "rucne", "precenenie", "kurzove", "cudzia mena", "fx"],
            requirement: Requirement::AllOf(vec![
                Requirement::Module("accounting"),
                Requirement::Journal(PermissionAction::Read),
            ]),
        },
        CuratedHelp {
            id: "foreign_currency_unconfigured",
            title_key: key("forms-fx-unconfigured-help"),
            text: "Choose Manual, Automatic, or Not applicable using suggestions. Missing decisions block closing.",
            keywords: &["nenastavene", "kurzove", "cudzia mena", "uzavierka", "fx"],
            requirement: Requirement::AllOf(vec![
                Requirement::Module("accounting"),
                Requirement::Journal(PermissionAction::Read),
            ]),
        },
        CuratedHelp {
            id: "posting_templates",
            title_key: key("posting-templates-admin-title"),
            text: "Open a bound table record form, open the posting-template dialog, choose a template and fill its inputs, review the generated preview, then post.",
            keywords: &["predkontacie", "predkontace", "sablony uctovania", "zauctovanie"],
            requirement: Requirement::Module("posting_templates"),
        },
        CuratedHelp {
            id: "bank_reconciliation",
            title_key: key("bank-title"),
            text: "In Bank reconciliation, select a configured bank account, import a statement file, run analysis, and resolve unmatched items with a reason. Existing resolutions can be undone with a reason.",
            keywords: &["banka", "bankove vypisy", "vypis", "parovanie", "platby"],
            requirement: Requirement::Module("bank_reconciliation"),
        },
        CuratedHelp {
            id: "inventory_valuation",
            title_key: key("inventory-title"),
            text: "In Inventory, select a pool and operation, fill inputs and reason, run Preview to inspect stock and cost effects, then Accept and apply (or cancel the preview with a reason).",
            keywords: &["sklad", "zasoby", "ocenenie", "fifo", "priemerna cena"],
            requirement: Requirement::Module("inventory_valuation"),
        },
        CuratedHelp {
            id: "einvoicing",
            title_key: key("einvoicing-title"),
            text: "In E-invoicing, choose a channel and record, run Check before Send, and inspect delivery history. Receiving pulls inbound documents from the selected channel.",
            keywords: &["efaktura", "e-faktura", "faktury", "peppol", "odoslat", "prijem"],
            requirement: Requirement::Module("einvoicing"),
        },
        CuratedHelp {
            id: "backups_and_server",
            title_key: key("nav-server"),
            text: "In Server, manage databases, run pending migrations on an inactive database, configure pgBackRest, run full/differential/incremental backups, check backups, or create and restore dumps.",
            keywords: &["zaloha", "zalohy", "obnova", "databaza", "migracie", "server"],
            requirement: Requirement::Area(StructArea::Backup),
        },
    ]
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

pub fn search_words(query: &str) -> Vec<String> {
    fold(query).split_whitespace().map(str::to_string).collect()
}

/// Search curated user-facing text only after its server-owned requirements pass.
/// An empty query lists every permitted help topic.
pub fn search_help(query: &str, permitted: impl Fn(&Requirement) -> bool) -> Vec<CuratedHelp> {
    if query.len() > 512 {
        return Vec::new();
    }
    let words = search_words(query);
    let allowed: Vec<CuratedHelp> = help()
        .into_iter()
        .filter(|entry| evaluate(&entry.requirement, &permitted))
        .collect();
    if words.is_empty() {
        return allowed;
    }
    let haystack = |entry: &CuratedHelp| {
        fold(&format!(
            "{} {} {}",
            entry.id.replace('_', " "),
            entry.text,
            entry.keywords.join(" ")
        ))
    };
    let exact: Vec<CuratedHelp> = allowed
        .iter()
        .filter(|entry| {
            let text = haystack(entry);
            words.iter().all(|word| text.contains(word.as_str()))
        })
        .cloned()
        .collect();
    if !exact.is_empty() || words.len() == 1 {
        return exact;
    }
    allowed
        .into_iter()
        .filter(|entry| {
            let text = haystack(entry);
            words.iter().any(|word| text.contains(word.as_str()))
        })
        .collect()
}
