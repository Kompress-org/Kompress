//! How a person opens each GUI route. The labels are the exact on-screen text, and
//! `ui_guide_catalog` checks them against the locale files and the sidebar and palette code.
use super::*;

const fn text(key: &'static str, en: &'static str, sk: &'static str, cs: &'static str) -> GuiLabel {
    GuiLabel { key, labels: DestinationLabels { en, sk, cs } }
}

pub const PALETTE_BUTTON: GuiLabel = text("gui-search-commands", "Search commands…", "Hľadať príkazy…", "Hledat příkazy…");

pub const fn gui_entry(route: GuiRoute) -> GuiEntry {
    let (sidebar_group, sidebar, palette, button) = match route {
        GuiRoute::Home => (None, Some(text("nav-home", "Home", "Domov", "Domů")), Some(text("msg-home", "Home", "Domov", "Domů")), None),
        GuiRoute::Tables => (None, Some(text("nav-tables", "Tables", "Tabuľky", "Tabulky")), Some(text("msg-tables-3", "Tables", "Tabuľky", "Tabulky")), None),
        GuiRoute::Record => (None, Some(text("nav-record", "Record", "Záznam", "Záznam")), Some(text("msg-record-2", "Record", "Záznam", "Záznam")), None),
        GuiRoute::DataEntrySettings => (None, None, None, Some(text("settings-carry-rules", "Carry rules", "Pravidlá prenosu", "Pravidla přenosu"))),
        GuiRoute::KeybindingDiagnostics => (Some(text("nav-diagnostics", "Diagnostics", "Diagnostika", "Diagnostika")), Some(text("nav-keybindings", "Keybindings", "Klávesové skratky", "Klávesové zkratky")), Some(text("nav-keybindings", "Keybindings", "Klávesové skratky", "Klávesové zkratky")), None),
        GuiRoute::Settings => (None, None, Some(text("msg-settings", "Settings", "Nastavenia", "Nastavení")), None),
        GuiRoute::Import => (Some(text("nav-data-reports", "Data & Reports", "Dáta a zostavy", "Data a sestavy")), Some(text("nav-import", "Import", "Importovať", "Importovat")), Some(text("msg-import-csv", "Import CSV", "Importovať CSV", "Importovat CSV")), None),
        GuiRoute::Export => (Some(text("nav-data-reports", "Data & Reports", "Dáta a zostavy", "Data a sestavy")), Some(text("nav-export", "Export", "Exportovať", "Exportovat")), Some(text("msg-export-csv", "Export CSV", "Exportovať CSV", "Exportovat CSV")), None),
        GuiRoute::Documents => (Some(text("nav-workspace", "Workspace", "Pracovný priestor", "Pracovní prostor")), Some(text("nav-documents", "Documents", "Dokumenty", "Dokumenty")), Some(text("msg-documents", "Documents", "Dokumenty", "Dokumenty")), None),
        GuiRoute::History => (Some(text("nav-workspace", "Workspace", "Pracovný priestor", "Pracovní prostor")), Some(text("nav-history", "History", "História", "Historie")), Some(text("msg-history", "History", "História", "Historie")), None),
        GuiRoute::Print => (Some(text("nav-workspace", "Workspace", "Pracovný priestor", "Pracovní prostor")), Some(text("nav-print", "Print", "Tlač", "Tisk")), Some(text("msg-print", "Print", "Tlač", "Tisk")), None),
        GuiRoute::Permissions => (Some(text("nav-management", "Management", "Správa", "Správa")), Some(text("nav-permissions", "Permissions", "Oprávnenia", "Oprávnění")), Some(text("msg-permissions", "Permissions", "Oprávnenia", "Oprávnění")), None),
        GuiRoute::Admin => (Some(text("nav-management", "Management", "Správa", "Správa")), Some(text("nav-admin", "Admin", "Administrácia", "Administrace")), Some(text("msg-admin", "Admin", "Administrácia", "Administrace")), None),
        GuiRoute::PostingTemplates => (Some(text("nav-management", "Management", "Správa", "Správa")), Some(text("posting-templates-admin-title", "Posting templates", "Predkontácie", "Předkontace")), None, None),
        GuiRoute::TableSettings => (Some(text("nav-management", "Management", "Správa", "Správa")), Some(text("nav-design", "Table settings", "Nastavenia tabuľky", "Nastavení tabulky")), Some(text("msg-design", "Table settings", "Nastavenia tabuľky", "Nastavení tabulky")), None),
        GuiRoute::ProfileSettings => (Some(text("nav-management", "Management", "Správa", "Správa")), Some(text("nav-profile-settings", "Profile settings", "Nastavenia profilu", "Nastavení profilu")), Some(text("nav-profile-settings", "Profile settings", "Nastavenia profilu", "Nastavení profilu")), None),
        GuiRoute::CreateTable => (Some(text("nav-management", "Management", "Správa", "Správa")), Some(text("nav-create-table", "Create table", "Vytvoriť tabuľku", "Vytvořit tabulku")), Some(text("msg-create-table", "Create table", "Vytvoriť tabuľku", "Vytvořit tabulku")), None),
        GuiRoute::Logic => (Some(text("nav-management", "Management", "Správa", "Správa")), Some(text("nav-table-logic", "Table logic", "Logika tabuľky", "Logika tabulky")), Some(text("msg-table-logic", "Table logic", "Logika tabuľky", "Logika tabulky")), None),
        GuiRoute::Validation => (Some(text("nav-management", "Management", "Správa", "Správa")), Some(text("nav-validations", "Validations", "Validácie", "Validace")), Some(text("msg-validations", "Validations", "Validácie", "Ověření")), None),
        GuiRoute::ExchangeRates => (Some(text("nav-management", "Management", "Správa", "Správa")), Some(text("nav-rates", "Rates", "Kurzy", "Kurzy")), Some(text("msg-exchange-rates", "Exchange rates", "Výmenné kurzy", "Směnné kurzy")), None),
        GuiRoute::Sales => (Some(text("nav-data-reports", "Data & Reports", "Dáta a zostavy", "Data a sestavy")), Some(text("sales-title", "Sales", "Predaj", "Prodej")), None, None),
        GuiRoute::Eshop => (Some(text("nav-data-reports", "Data & Reports", "Dáta a zostavy", "Data a sestavy")), Some(text("eshop-title", "Eshop", "E-shop", "E-shop")), None, None),
        GuiRoute::BankReconciliation => (Some(text("nav-data-reports", "Data & Reports", "Dáta a zostavy", "Data a sestavy")), Some(text("bank-title", "Bank statements & reconciliation", "Bankové výpisy a odsúhlasenie", "Bankovní výpisy a odsouhlasení")), None, None),
        GuiRoute::Pricing => (Some(text("nav-data-reports", "Data & Reports", "Dáta a zostavy", "Data a sestavy")), Some(text("nav-pricing", "Pricing", "Cenotvorba", "Cenotvorba")), None, None),
        GuiRoute::Einvoicing => (Some(text("nav-data-reports", "Data & Reports", "Dáta a zostavy", "Data a sestavy")), Some(text("einvoicing-title", "E-invoicing", "eFaktúra", "E-faktura")), None, None),
        GuiRoute::LegalArchive => (Some(text("nav-data-reports", "Data & Reports", "Dáta a zostavy", "Data a sestavy")), Some(text("legal-archive-title", "Legal archive", "Zákonný archív", "Zákonný archiv")), None, None),
        GuiRoute::Inventory => (Some(text("nav-data-reports", "Data & Reports", "Dáta a zostavy", "Data a sestavy")), Some(text("inventory-title", "Inventory valuation", "Oceňovanie zásob", "Oceňování zásob")), None, None),
        GuiRoute::Errors => (Some(text("nav-management", "Management", "Správa", "Správa")), Some(text("nav-errors", "Errors", "Chyby", "Chyby")), Some(text("nav-errors", "Errors", "Chyby", "Chyby")), None),
        GuiRoute::Analytics => (Some(text("nav-data-reports", "Data & Reports", "Dáta a zostavy", "Data a sestavy")), Some(text("nav-analytics", "Reports", "Prehľady", "Přehledy")), Some(text("msg-analytics", "Analytics", "Analytika", "Analytika")), None),
        GuiRoute::Accounting => (Some(text("nav-data-reports", "Data & Reports", "Dáta a zostavy", "Data a sestavy")), Some(text("nav-accounting", "Accounting", "Účtovníctvo", "Účetnictví")), Some(text("nav-accounting", "Accounting", "Účtovníctvo", "Účetnictví")), None),
        GuiRoute::Server => (Some(text("nav-management", "Management", "Správa", "Správa")), Some(text("nav-server", "Server operations", "Operácie servera", "Operace serveru")), Some(text("nav-server", "Server operations", "Operácie servera", "Operace serveru")), None),
        GuiRoute::Security => (None, None, Some(text("msg-settings", "Settings", "Nastavenia", "Nastavení")), Some(text("nav-security", "Security", "Zabezpečenie", "Zabezpečení"))),
    };
    GuiEntry { sidebar_group, sidebar, palette, button }
}
