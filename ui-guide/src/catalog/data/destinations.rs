//! Verified page labels; Form/Record table instances are synthesized by the server.
use super::*;
pub(super) fn destinations() -> Vec<Destination> {
    vec![
        // client/src/navigation/router.rs:23
        // Hardcoded TUI title: use the corresponding GUI locale label.
        Destination {
            destination: reference(DestinationId::Welcome),
            page: PageKind::Welcome,
            label_key: FluentKey::new("login-welcome").expect("static locale key"),
            labels: DestinationLabels {
                en: "Welcome back",
                sk: "Vitajte späť",
                cs: "Vítejte zpět",
            },
            clients: vec![ClientKind::Tui],
            requirement: Requirement::Authenticated,
        },
        // client/src/navigation/router.rs:24
        // Hardcoded TUI title: use the corresponding GUI locale label.
        Destination {
            destination: reference(DestinationId::Connections),
            page: PageKind::Connections,
            label_key: FluentKey::new("settings-tab-connection").expect("static locale key"),
            labels: DestinationLabels {
                en: "Connections",
                sk: "Pripojenia",
                cs: "Připojení",
            },
            clients: vec![ClientKind::Tui],
            requirement: Requirement::Authenticated,
        },
        // client/src/navigation/router.rs:25
        Destination {
            destination: reference(DestinationId::Intro),
            page: PageKind::Intro,
            label_key: FluentKey::new("intro-forms-title").expect("static locale key"),
            labels: DestinationLabels {
                en: "Forms",
                sk: "Formuláre",
                cs: "Formuláře",
            },
            clients: vec![ClientKind::Tui],
            requirement: Requirement::Authenticated,
        },
        // client/src/navigation/router.rs:26
        Destination {
            destination: reference(DestinationId::Auth),
            page: PageKind::Auth,
            label_key: FluentKey::new("auth-title").expect("static locale key"),
            labels: DestinationLabels {
                en: "Authentication",
                sk: "Autentifikácia",
                cs: "Autentizace",
            },
            clients: vec![ClientKind::Tui],
            requirement: Requirement::Authenticated,
        },
        // client/src/navigation/router.rs:27
        Destination {
            destination: reference(DestinationId::Login),
            page: PageKind::Login,
            label_key: FluentKey::new("login-title").expect("static locale key"),
            labels: DestinationLabels {
                en: "Login",
                sk: "Prihlásenie",
                cs: "Přihlášení",
            },
            clients: vec![ClientKind::Tui],
            requirement: Requirement::Authenticated,
        },
        // client/src/navigation/router.rs:28
        Destination {
            destination: reference(DestinationId::Register),
            page: PageKind::Register,
            label_key: FluentKey::new("register-title").expect("static locale key"),
            labels: DestinationLabels {
                en: "Register",
                sk: "Registrácia",
                cs: "Registrace",
            },
            clients: vec![ClientKind::Tui],
            requirement: Requirement::Authenticated,
        },
        // client/src/navigation/router.rs:29
        Destination {
            destination: reference(DestinationId::ChangePassword),
            page: PageKind::ChangePassword,
            label_key: FluentKey::new("password-title").expect("static locale key"),
            labels: DestinationLabels {
                en: "Change password",
                sk: "Zmena hesla",
                cs: "Změna hesla",
            },
            clients: vec![ClientKind::Tui],
            requirement: Requirement::Authenticated,
        },
        // client/src/navigation/router.rs:30
        // Hardcoded TUI title: use the corresponding GUI locale label.
        Destination {
            destination: reference(DestinationId::SshAuth),
            page: PageKind::SshAuth,
            label_key: FluentKey::new("settings-security-ssh").expect("static locale key"),
            labels: DestinationLabels {
                en: "SSH keys",
                sk: "SSH kľúče",
                cs: "SSH klíče",
            },
            clients: vec![ClientKind::Tui],
            requirement: Requirement::Authenticated,
        },
        // client/src/navigation/router.rs:31
        // Hardcoded TUI title: use the corresponding GUI locale label.
        Destination {
            destination: reference(DestinationId::Security),
            page: PageKind::Security,
            label_key: FluentKey::new("nav-security").expect("static locale key"),
            labels: DestinationLabels {
                en: "Security",
                sk: "Zabezpečenie",
                cs: "Zabezpečení",
            },
            clients: vec![ClientKind::Tui],
            requirement: Requirement::Authenticated,
        },
        // client/src/navigation/router.rs:32
        // Conservative structural gate for this multi-resource page; no wildcard grant is assumed.
        Destination {
            destination: reference(DestinationId::Admin),
            page: PageKind::Admin,
            label_key: FluentKey::new("admin-title").expect("static locale key"),
            labels: DestinationLabels {
                en: "Admin Panel",
                sk: "Administrácia",
                cs: "Administrace",
            },
            clients: vec![ClientKind::Tui],
            requirement: Requirement::Area(StructArea::Table),
        },
        // client/src/navigation/router.rs:33
        Destination {
            destination: reference(DestinationId::NonAdmin),
            page: PageKind::NonAdmin,
            label_key: FluentKey::new("admin-title").expect("static locale key"),
            labels: DestinationLabels {
                en: "Admin Panel",
                sk: "Administrácia",
                cs: "Administrace",
            },
            clients: vec![ClientKind::Tui],
            requirement: Requirement::Authenticated,
        },
        // client/src/navigation/router.rs:34
        Destination {
            destination: reference(DestinationId::Print),
            page: PageKind::Print,
            label_key: FluentKey::new("print-title").expect("static locale key"),
            labels: DestinationLabels {
                en: "Print",
                sk: "Tlač",
                cs: "Tisk",
            },
            clients: vec![ClientKind::Tui],
            // server/src/documents/grpc.rs:128,183; client/src/pages/print/state/workflow.rs:250
            requirement: Requirement::AnyTable(PermissionAction::Read),
        },
        // client/src/navigation/router.rs:35
        Destination {
            destination: reference(DestinationId::PrintPreview),
            page: PageKind::PrintPreview,
            label_key: FluentKey::new("common-preview").expect("static locale key"),
            labels: DestinationLabels {
                en: "Preview",
                sk: "Náhľad",
                cs: "Náhled",
            },
            clients: vec![ClientKind::Tui],
            // client/src/pages/print/state/workflow.rs:250: requires a loaded source form
            requirement: Requirement::AnyTable(PermissionAction::Read),
        },
        // client/src/navigation/router.rs:36
        Destination {
            destination: reference(DestinationId::AddValidation),
            page: PageKind::AddValidation,
            label_key: FluentKey::new("add-validation-title").expect("static locale key"),
            labels: DestinationLabels {
                en: "Add Column Validation",
                sk: "Pridať validáciu stĺpca",
                cs: "Přidat validaci sloupce",
            },
            clients: vec![ClientKind::Tui],
            requirement: Requirement::Area(StructArea::Validation),
        },
        // client/src/navigation/router.rs:37
        Destination {
            destination: reference(DestinationId::AddValidationSet),
            page: PageKind::AddValidationSet,
            label_key: FluentKey::new("validation-rules-title").expect("static locale key"),
            labels: DestinationLabels {
                en: "Rules",
                sk: "Pravidlá",
                cs: "Pravidla",
            },
            clients: vec![ClientKind::Tui],
            requirement: Requirement::Area(StructArea::Validation),
        },
        // client/src/navigation/router.rs:38
        Destination {
            destination: reference(DestinationId::AddValidationRule),
            page: PageKind::AddValidationRule,
            label_key: FluentKey::new("validation-add-rule-title").expect("static locale key"),
            labels: DestinationLabels {
                en: "Add Rule",
                sk: "Pridať pravidlo",
                cs: "Přidat pravidlo",
            },
            clients: vec![ClientKind::Tui],
            requirement: Requirement::Area(StructArea::Validation),
        },
        // client/src/navigation/router.rs:39
        Destination {
            destination: reference(DestinationId::AddValidationRulePicker),
            page: PageKind::AddValidationRulePicker,
            label_key: FluentKey::new("validation-rules-title").expect("static locale key"),
            labels: DestinationLabels {
                en: "Rules",
                sk: "Pravidlá",
                cs: "Pravidla",
            },
            clients: vec![ClientKind::Tui],
            requirement: Requirement::Area(StructArea::Validation),
        },
        // client/src/navigation/router.rs:40
        Destination {
            destination: reference(DestinationId::AddLogic),
            page: PageKind::AddLogic,
            label_key: FluentKey::new("add-logic-title").expect("static locale key"),
            labels: DestinationLabels {
                en: "Add New Logic Script",
                sk: "Pridať nový logický skript",
                cs: "Přidat nový logický skript",
            },
            clients: vec![ClientKind::Tui],
            requirement: Requirement::Area(StructArea::Script),
        },
        // client/src/navigation/router.rs:41
        Destination {
            destination: reference(DestinationId::AddTable),
            page: PageKind::AddTable,
            label_key: FluentKey::new("add-table-title").expect("static locale key"),
            labels: DestinationLabels {
                en: "Create Table Definition",
                sk: "Vytvoriť definíciu tabuľky",
                cs: "Vytvořit definici tabulky",
            },
            clients: vec![ClientKind::Tui],
            requirement: Requirement::Area(StructArea::Table),
        },
        // client/src/navigation/router.rs:42
        Destination {
            destination: reference(DestinationId::Import),
            page: PageKind::Import,
            label_key: FluentKey::new("import-title").expect("static locale key"),
            labels: DestinationLabels {
                en: "Import",
                sk: "Import",
                cs: "Import",
            },
            clients: vec![ClientKind::Tui],
            // server/src/tables_data/grpc.rs:350,397; client-gui2/src/pages/ImportPage.tsx:821
            requirement: Requirement::AnyTable(PermissionAction::Import),
        },
        // client/src/navigation/router.rs:43
        Destination {
            destination: reference(DestinationId::Export),
            page: PageKind::Export,
            label_key: FluentKey::new("export-title").expect("static locale key"),
            labels: DestinationLabels {
                en: "Export",
                sk: "Export",
                cs: "Export",
            },
            clients: vec![ClientKind::Tui],
            // server/src/table_structure/grpc.rs:52; client-gui2/src/pages/ExportPage.tsx:273
            requirement: Requirement::AnyTable(PermissionAction::Export),
        },
        // client/src/navigation/router.rs:45
        // Hardcoded TUI title: use the corresponding GUI locale label.
        Destination {
            destination: reference(DestinationId::Accounting),
            page: PageKind::Accounting,
            label_key: FluentKey::new("accounting-title").expect("static locale key"),
            labels: DestinationLabels {
                en: "Accounting",
                sk: "Účtovníctvo",
                cs: "Účetnictví",
            },
            clients: vec![ClientKind::Tui],
            requirement: Requirement::AllOf(vec![
                Requirement::Module(ModuleId::Accounting),
                Requirement::Journal(PermissionAction::Read),
            ]),
        },
        // client/src/navigation/router.rs:46
        // Conservative structural gate for this multi-resource page; no wildcard grant is assumed.
        Destination {
            destination: reference(DestinationId::Preview),
            page: PageKind::Preview,
            label_key: FluentKey::new("common-preview").expect("static locale key"),
            labels: DestinationLabels {
                en: "Preview",
                sk: "Náhľad",
                cs: "Náhled",
            },
            clients: vec![ClientKind::Tui],
            requirement: Requirement::Journal(PermissionAction::Read),
        },
        // client-gui2/src/App.tsx:546
        Destination {
            destination: reference(DestinationId::Home),
            page: PageKind::Home,
            label_key: FluentKey::new("nav-home").expect("static locale key"),
            labels: DestinationLabels {
                en: "Home",
                sk: "Domov",
                cs: "Domů",
            },
            clients: vec![ClientKind::Gui],
            requirement: Requirement::Authenticated,
        },
        // client-gui2/src/App.tsx:547
        Destination {
            destination: reference(DestinationId::Tables),
            page: PageKind::Tables,
            label_key: FluentKey::new("nav-tables").expect("static locale key"),
            labels: DestinationLabels {
                en: "Tables",
                sk: "Tabuľky",
                cs: "Tabulky",
            },
            clients: vec![ClientKind::Gui],
            requirement: Requirement::Authenticated,
        },
        // client-gui2/src/App.tsx:548
        // Conservative structural gate for this multi-resource page; no wildcard grant is assumed.
        Destination {
            destination: reference(DestinationId::DataEntrySettings),
            page: PageKind::DataEntrySettings,
            label_key: FluentKey::new("settings-data-entry").expect("static locale key"),
            labels: DestinationLabels {
                en: "Carry rules",
                sk: "Pravidlá prenosu",
                cs: "Pravidla přenosu",
            },
            clients: vec![ClientKind::Gui],
            requirement: Requirement::Area(StructArea::Table),
        },
        // client-gui2/src/App.tsx:550
        Destination {
            destination: reference(DestinationId::KeybindingDiagnostics),
            page: PageKind::KeybindingDiagnostics,
            label_key: FluentKey::new("nav-keybindings").expect("static locale key"),
            labels: DestinationLabels {
                en: "Keybindings",
                sk: "Klávesové skratky",
                cs: "Klávesové zkratky",
            },
            clients: vec![ClientKind::Gui],
            requirement: Requirement::Authenticated,
        },
        // client-gui2/src/App.tsx:551
        Destination {
            destination: reference(DestinationId::Settings),
            page: PageKind::Settings,
            label_key: FluentKey::new("nav-settings").expect("static locale key"),
            labels: DestinationLabels {
                en: "Settings",
                sk: "Nastavenia",
                cs: "Nastavení",
            },
            clients: vec![ClientKind::Gui],
            requirement: Requirement::Authenticated,
        },
        // client-gui2/src/App.tsx:552
        Destination {
            destination: reference(DestinationId::Import),
            page: PageKind::Import,
            label_key: FluentKey::new("nav-import").expect("static locale key"),
            labels: DestinationLabels {
                en: "Import",
                sk: "Importovať",
                cs: "Importovat",
            },
            clients: vec![ClientKind::Gui],
            // server/src/tables_data/grpc.rs:350,397; client-gui2/src/pages/ImportPage.tsx:821
            requirement: Requirement::AnyTable(PermissionAction::Import),
        },
        // client-gui2/src/App.tsx:553
        Destination {
            destination: reference(DestinationId::Export),
            page: PageKind::Export,
            label_key: FluentKey::new("nav-export").expect("static locale key"),
            labels: DestinationLabels {
                en: "Export",
                sk: "Exportovať",
                cs: "Exportovat",
            },
            clients: vec![ClientKind::Gui],
            // server/src/table_structure/grpc.rs:52; client-gui2/src/pages/ExportPage.tsx:273
            requirement: Requirement::AnyTable(PermissionAction::Export),
        },
        // client-gui2/src/App.tsx:554
        Destination {
            destination: reference(DestinationId::Documents),
            page: PageKind::Documents,
            label_key: FluentKey::new("nav-documents").expect("static locale key"),
            labels: DestinationLabels {
                en: "Documents",
                sk: "Dokumenty",
                cs: "Dokumenty",
            },
            clients: vec![ClientKind::Gui],
            // server/src/documents/grpc.rs:310,370: source-table reads gate document access
            requirement: Requirement::AnyTable(PermissionAction::Read),
        },
        // client-gui2/src/App.tsx:555
        Destination {
            destination: reference(DestinationId::History),
            page: PageKind::History,
            label_key: FluentKey::new("nav-history").expect("static locale key"),
            labels: DestinationLabels {
                en: "History",
                sk: "História",
                cs: "Historie",
            },
            clients: vec![ClientKind::Gui],
            // client-gui2/src/pages/HistoryPage.tsx:54; server/src/search/fulltext/grpc.rs:213
            requirement: Requirement::AnyTable(PermissionAction::Read),
        },
        // client-gui2/src/App.tsx:556
        Destination {
            destination: reference(DestinationId::Print),
            page: PageKind::Print,
            label_key: FluentKey::new("nav-print").expect("static locale key"),
            labels: DestinationLabels {
                en: "Print",
                sk: "Tlač",
                cs: "Tisk",
            },
            clients: vec![ClientKind::Gui],
            // server/src/documents/grpc.rs:128,183; client/src/pages/print/state/workflow.rs:250
            requirement: Requirement::AnyTable(PermissionAction::Read),
        },
        // client-gui2/src/App.tsx:557
        // Conservative structural gate for this multi-resource page; no wildcard grant is assumed.
        Destination {
            destination: reference(DestinationId::Permissions),
            page: PageKind::Permissions,
            label_key: FluentKey::new("nav-permissions").expect("static locale key"),
            labels: DestinationLabels {
                en: "Permissions",
                sk: "Oprávnenia",
                cs: "Oprávnění",
            },
            clients: vec![ClientKind::Gui],
            requirement: Requirement::Area(StructArea::Role),
        },
        // client-gui2/src/App.tsx:558
        // Conservative structural gate for this multi-resource page; no wildcard grant is assumed.
        Destination {
            destination: reference(DestinationId::Admin),
            page: PageKind::Admin,
            label_key: FluentKey::new("nav-admin").expect("static locale key"),
            labels: DestinationLabels {
                en: "Admin",
                sk: "Administrácia",
                cs: "Administrace",
            },
            clients: vec![ClientKind::Gui],
            requirement: Requirement::Area(StructArea::Table),
        },
        // client-gui2/src/App.tsx:559
        Destination {
            destination: reference(DestinationId::PostingTemplates),
            page: PageKind::PostingTemplates,
            label_key: FluentKey::new("posting-templates-admin-title").expect("static locale key"),
            labels: DestinationLabels {
                en: "Posting templates",
                sk: "Predkontácie",
                cs: "Předkontace",
            },
            clients: vec![ClientKind::Gui],
            requirement: Requirement::AllOf(vec![
                Requirement::Module(ModuleId::PostingTemplates),
                Requirement::Area(StructArea::Profile),
            ]),
        },
        // client-gui2/src/App.tsx:560
        Destination {
            destination: reference(DestinationId::TableSettings),
            page: PageKind::TableSettings,
            label_key: FluentKey::new("nav-design").expect("static locale key"),
            labels: DestinationLabels {
                en: "Table settings",
                sk: "Nastavenia tabuľky",
                cs: "Nastavení tabulky",
            },
            clients: vec![ClientKind::Gui],
            requirement: Requirement::Area(StructArea::Table),
        },
        // client-gui2/src/App.tsx:561
        Destination {
            destination: reference(DestinationId::ProfileSettings),
            page: PageKind::ProfileSettings,
            label_key: FluentKey::new("nav-profile-settings").expect("static locale key"),
            labels: DestinationLabels {
                en: "Profile settings",
                sk: "Nastavenia profilu",
                cs: "Nastavení profilu",
            },
            clients: vec![ClientKind::Gui],
            requirement: Requirement::Area(StructArea::Profile),
        },
        // client-gui2/src/App.tsx:562
        Destination {
            destination: reference(DestinationId::CreateTable),
            page: PageKind::CreateTable,
            label_key: FluentKey::new("nav-create-table").expect("static locale key"),
            labels: DestinationLabels {
                en: "Create table",
                sk: "Vytvoriť tabuľku",
                cs: "Vytvořit tabulku",
            },
            clients: vec![ClientKind::Gui],
            requirement: Requirement::Area(StructArea::Table),
        },
        // client-gui2/src/App.tsx:563
        Destination {
            destination: reference(DestinationId::Logic),
            page: PageKind::Logic,
            label_key: FluentKey::new("nav-table-logic").expect("static locale key"),
            labels: DestinationLabels {
                en: "Table logic",
                sk: "Logika tabuľky",
                cs: "Logika tabulky",
            },
            clients: vec![ClientKind::Gui],
            requirement: Requirement::Area(StructArea::Script),
        },
        // client-gui2/src/App.tsx:564
        Destination {
            destination: reference(DestinationId::Validation),
            page: PageKind::Validation,
            label_key: FluentKey::new("nav-validations").expect("static locale key"),
            labels: DestinationLabels {
                en: "Validations",
                sk: "Validácie",
                cs: "Validace",
            },
            clients: vec![ClientKind::Gui],
            requirement: Requirement::Area(StructArea::Validation),
        },
        // client-gui2/src/App.tsx:565
        // Conservative structural gate for this multi-resource page; no wildcard grant is assumed.
        Destination {
            destination: reference(DestinationId::ExchangeRates),
            page: PageKind::ExchangeRates,
            label_key: FluentKey::new("nav-rates").expect("static locale key"),
            labels: DestinationLabels {
                en: "Rates",
                sk: "Kurzy",
                cs: "Kurzy",
            },
            clients: vec![ClientKind::Gui],
            requirement: Requirement::AllOf(vec![
                Requirement::Module(ModuleId::ExchangeRates),
                Requirement::Area(StructArea::Table),
            ]),
        },
        // client-gui2/src/App.tsx:566
        // Conservative structural gate for this multi-resource page; no wildcard grant is assumed.
        Destination {
            destination: reference(DestinationId::Sales),
            page: PageKind::Sales,
            label_key: FluentKey::new("sales-title").expect("static locale key"),
            labels: DestinationLabels {
                en: "Sales",
                sk: "Predaj",
                cs: "Prodej",
            },
            clients: vec![ClientKind::Gui],
            requirement: Requirement::AllOf(vec![
                Requirement::Module(ModuleId::Sales),
                Requirement::Area(StructArea::Table),
            ]),
        },
        // client-gui2/src/App.tsx:567
        // Conservative structural gate for this multi-resource page; no wildcard grant is assumed.
        Destination {
            destination: reference(DestinationId::Eshop),
            page: PageKind::Eshop,
            label_key: FluentKey::new("eshop-title").expect("static locale key"),
            labels: DestinationLabels {
                en: "Eshop",
                sk: "E-shop",
                cs: "E-shop",
            },
            clients: vec![ClientKind::Gui],
            requirement: Requirement::AllOf(vec![
                Requirement::Module(ModuleId::Eshop),
                Requirement::Area(StructArea::Table),
            ]),
        },
        // client-gui2/src/App.tsx:568
        // Conservative structural gate for this multi-resource page; no wildcard grant is assumed.
        Destination {
            destination: reference(DestinationId::BankReconciliation),
            page: PageKind::BankReconciliation,
            label_key: FluentKey::new("bank-title").expect("static locale key"),
            labels: DestinationLabels {
                en: "Bank statements & reconciliation",
                sk: "Bankové výpisy a odsúhlasenie",
                cs: "Bankovní výpisy a odsouhlasení",
            },
            clients: vec![ClientKind::Gui],
            requirement: Requirement::AllOf(vec![
                Requirement::Module(ModuleId::BankReconciliation),
                Requirement::Area(StructArea::Table),
            ]),
        },
        // client-gui2/src/App.tsx:569
        // Conservative structural gate for this multi-resource page; no wildcard grant is assumed.
        Destination {
            destination: reference(DestinationId::Pricing),
            page: PageKind::Pricing,
            label_key: FluentKey::new("nav-pricing").expect("static locale key"),
            labels: DestinationLabels {
                en: "Pricing",
                sk: "Cenotvorba",
                cs: "Cenotvorba",
            },
            clients: vec![ClientKind::Gui],
            requirement: Requirement::AllOf(vec![
                Requirement::Module(ModuleId::Pricing),
                Requirement::Area(StructArea::Table),
            ]),
        },
        // client-gui2/src/App.tsx:570
        // Conservative structural gate for this multi-resource page; no wildcard grant is assumed.
        Destination {
            destination: reference(DestinationId::Einvoicing),
            page: PageKind::Einvoicing,
            label_key: FluentKey::new("einvoicing-title").expect("static locale key"),
            labels: DestinationLabels {
                en: "E-invoicing",
                sk: "eFaktúra",
                cs: "E-faktura",
            },
            clients: vec![ClientKind::Gui],
            requirement: Requirement::AllOf(vec![
                Requirement::Module(ModuleId::Einvoicing),
                Requirement::Area(StructArea::Table),
            ]),
        },
        // client-gui2/src/App.tsx:571
        // Conservative structural gate for this multi-resource page; no wildcard grant is assumed.
        Destination {
            destination: reference(DestinationId::LegalArchive),
            page: PageKind::LegalArchive,
            label_key: FluentKey::new("legal-archive-title").expect("static locale key"),
            labels: DestinationLabels {
                en: "Legal archive",
                sk: "Zákonný archív",
                cs: "Zákonný archiv",
            },
            clients: vec![ClientKind::Gui],
            requirement: Requirement::AllOf(vec![
                Requirement::Module(ModuleId::LegalArchive),
                Requirement::Area(StructArea::Profile),
            ]),
        },
        // client-gui2/src/App.tsx:572
        // Conservative structural gate for this multi-resource page; no wildcard grant is assumed.
        Destination {
            destination: reference(DestinationId::Inventory),
            page: PageKind::Inventory,
            label_key: FluentKey::new("inventory-title").expect("static locale key"),
            labels: DestinationLabels {
                en: "Inventory valuation",
                sk: "Oceňovanie zásob",
                cs: "Oceňování zásob",
            },
            clients: vec![ClientKind::Gui],
            requirement: Requirement::AllOf(vec![
                Requirement::Module(ModuleId::InventoryValuation),
                Requirement::Area(StructArea::Table),
            ]),
        },
        // client-gui2/src/App.tsx:573
        Destination {
            destination: reference(DestinationId::Errors),
            page: PageKind::Errors,
            label_key: FluentKey::new("nav-errors").expect("static locale key"),
            labels: DestinationLabels {
                en: "Errors",
                sk: "Chyby",
                cs: "Chyby",
            },
            clients: vec![ClientKind::Gui],
            // server/src/diagnostics/grpc.rs:124: is_structural, not profile management
            requirement: Requirement::StructuralRole,
        },
        // client-gui2/src/App.tsx:574
        Destination {
            destination: reference(DestinationId::Analytics),
            page: PageKind::Analytics,
            label_key: FluentKey::new("nav-analytics").expect("static locale key"),
            labels: DestinationLabels {
                en: "Reports",
                sk: "Prehľady",
                cs: "Přehledy",
            },
            clients: vec![ClientKind::Gui],
            requirement: Requirement::Area(StructArea::Analytics),
        },
        // client-gui2/src/App.tsx:575
        Destination {
            destination: reference(DestinationId::Accounting),
            page: PageKind::Accounting,
            label_key: FluentKey::new("nav-accounting").expect("static locale key"),
            labels: DestinationLabels {
                en: "Accounting",
                sk: "Účtovníctvo",
                cs: "Účetnictví",
            },
            clients: vec![ClientKind::Gui],
            requirement: Requirement::AllOf(vec![
                Requirement::Module(ModuleId::Accounting),
                Requirement::Journal(PermissionAction::Read),
            ]),
        },
        // client-gui2/src/App.tsx:576
        // Conservative structural gate for this multi-resource page; no wildcard grant is assumed.
        Destination {
            destination: reference(DestinationId::Server),
            page: PageKind::Server,
            label_key: FluentKey::new("nav-server").expect("static locale key"),
            labels: DestinationLabels {
                en: "Server operations",
                sk: "Operácie servera",
                cs: "Operace serveru",
            },
            clients: vec![ClientKind::Gui],
            requirement: Requirement::Area(StructArea::Backup),
        },
        // client-gui2/src/App.tsx:465
        Destination {
            destination: reference(DestinationId::Connections),
            page: PageKind::Connections,
            label_key: FluentKey::new("settings-tab-connection").expect("static locale key"),
            labels: DestinationLabels {
                en: "Connections",
                sk: "Pripojenia",
                cs: "Připojení",
            },
            clients: vec![ClientKind::Gui],
            requirement: Requirement::Authenticated,
        },
        // client-gui2/src/App.tsx:466
        Destination {
            destination: reference(DestinationId::Login),
            page: PageKind::Login,
            label_key: FluentKey::new("login-title").expect("static locale key"),
            labels: DestinationLabels {
                en: "Sign in",
                sk: "Prihlásenie",
                cs: "Přihlášení",
            },
            clients: vec![ClientKind::Gui],
            requirement: Requirement::Authenticated,
        },
        // client-gui2/src/App.tsx:467
        Destination {
            destination: reference(DestinationId::Register),
            page: PageKind::Register,
            label_key: FluentKey::new("register-title").expect("static locale key"),
            labels: DestinationLabels {
                en: "Register",
                sk: "Registrácia",
                cs: "Registrace",
            },
            clients: vec![ClientKind::Gui],
            requirement: Requirement::Authenticated,
        },
    ]
}
