// common/src/lib.rs

pub mod ui_assistance;
pub mod account_number;
pub mod alias;
pub mod blueprint;
pub mod catalog_storage;
pub mod carry;
pub mod cell_input;
pub mod company_registry;
pub mod decimal;
pub mod field_type;
pub mod fx_rule;
pub mod interaction;
pub mod interaction_eval;
pub mod grpc_error;
pub mod http_body;
pub mod money;
pub mod money_layout;
pub mod iso_money;
pub mod lifecycle_policy;
pub mod link_mode;
pub mod qr_input_config;
pub mod steel;
pub mod relationship;
pub mod reporting;
pub mod row_currency;
pub mod script_operations;
#[cfg_attr(not(feature = "tantivy"), path = "search_core.rs")]
pub mod search;
#[cfg(feature = "tantivy")]
mod search_core;
pub mod system_column;
pub mod text_template;
pub mod text_pdf;
pub mod typst_contract;

pub mod ssh_auth;

pub mod proto {
    pub mod kompress {
        pub mod ui_assistance {
            include!("proto/kompress.ui_assistance.rs");
        }
        #[cfg(feature = "custom_eshop")]
        pub mod eshop {
            include!("proto/kompress.eshop.rs");
        }
        pub mod inventory_valuation {
            include!("proto/kompress.inventory_valuation.rs");
        }
        pub mod sales {
            include!("proto/kompress.sales.rs");
        }
        pub mod bank_reconciliation {
            include!("proto/kompress.bank_reconciliation.rs");
        }
        pub mod single_entry_accounting {
            include!("proto/kompress.single_entry_accounting.rs");
        }
        pub mod pricing {
            include!("proto/kompress.pricing.rs");
        }
        pub mod posting_templates {
            include!("proto/kompress.posting_templates.rs");
        }
        pub mod xml {
            include!("proto/kompress.xml.rs");
        }
        pub mod einvoicing {
            include!("proto/kompress.einvoicing.rs");
        }
        pub mod legal_archive {
            include!("proto/kompress.legal_archive.rs");
        }
        pub mod companies {
            include!("proto/kompress.companies.rs");
        }
        pub mod carry_rules {
            include!("proto/kompress.carry_rules.rs");
        }
        pub mod accounting {
            include!("proto/kompress.accounting.rs");
        }
        pub mod analytics {
            include!("proto/kompress.analytics.rs");
        }
        pub mod ssh_auth {
            include!("proto/kompress.ssh_auth.rs");
        }
        pub mod auth {
            include!("proto/kompress.auth.rs");
        }
        pub mod connection_management {
            include!("proto/kompress.connection_management.rs");
        }
        pub mod backup {
            include!("proto/kompress.backup.rs");
        }
        pub mod common {
            include!("proto/kompress.common.rs");
        }
        pub mod document_data {
            include!("proto/kompress.document_data.rs");
        }
        pub mod ecb {
            include!("proto/kompress.ecb.rs");
        }
        pub mod exchange_rates {
            include!("proto/kompress.exchange_rates.rs");
        }
        pub mod table_structure {
            include!("proto/kompress.table_structure.rs");
        }
        pub mod table_definition {
            include!("proto/kompress.table_definition.rs");
        }
        pub mod tables_data {
            include!("proto/kompress.tables_data.rs");
        }
        pub mod table_script {
            include!("proto/kompress.table_script.rs");
        }
        pub mod table_interaction {
            include!("proto/kompress.table_interaction.rs");
        }
        pub mod search {
            include!("proto/kompress.search.rs");
        }
        pub mod search2 {
            include!("proto/kompress.search2.rs");
        }
        pub mod table_validation {
            include!("proto/kompress.table_validation.rs");
        }
        pub const FILE_DESCRIPTOR_SET: &[u8] =
            include_bytes!(concat!(env!("OUT_DIR"), "/descriptor.bin"));
    }
}
