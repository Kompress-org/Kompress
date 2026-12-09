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
    pub mod komp_ac {
        pub mod ui_assistance {
            include!("proto/komp_ac.ui_assistance.rs");
        }
        #[cfg(feature = "custom_eshop")]
        pub mod eshop {
            include!("proto/komp_ac.eshop.rs");
        }
        pub mod inventory_valuation {
            include!("proto/komp_ac.inventory_valuation.rs");
        }
        pub mod sales {
            include!("proto/komp_ac.sales.rs");
        }
        pub mod bank_reconciliation {
            include!("proto/komp_ac.bank_reconciliation.rs");
        }
        pub mod single_entry_accounting {
            include!("proto/komp_ac.single_entry_accounting.rs");
        }
        pub mod pricing {
            include!("proto/komp_ac.pricing.rs");
        }
        pub mod posting_templates {
            include!("proto/komp_ac.posting_templates.rs");
        }
        pub mod xml {
            include!("proto/komp_ac.xml.rs");
        }
        pub mod einvoicing {
            include!("proto/komp_ac.einvoicing.rs");
        }
        pub mod legal_archive {
            include!("proto/komp_ac.legal_archive.rs");
        }
        pub mod companies {
            include!("proto/komp_ac.companies.rs");
        }
        pub mod carry_rules {
            include!("proto/komp_ac.carry_rules.rs");
        }
        pub mod accounting {
            include!("proto/komp_ac.accounting.rs");
        }
        pub mod analytics {
            include!("proto/komp_ac.analytics.rs");
        }
        pub mod ssh_auth {
            include!("proto/komp_ac.ssh_auth.rs");
        }
        pub mod auth {
            include!("proto/komp_ac.auth.rs");
        }
        pub mod connection_management {
            include!("proto/komp_ac.connection_management.rs");
        }
        pub mod backup {
            include!("proto/komp_ac.backup.rs");
        }
        pub mod common {
            include!("proto/komp_ac.common.rs");
        }
        pub mod document_data {
            include!("proto/komp_ac.document_data.rs");
        }
        pub mod ecb {
            include!("proto/komp_ac.ecb.rs");
        }
        pub mod exchange_rates {
            include!("proto/komp_ac.exchange_rates.rs");
        }
        pub mod table_structure {
            include!("proto/komp_ac.table_structure.rs");
        }
        pub mod table_definition {
            include!("proto/komp_ac.table_definition.rs");
        }
        pub mod tables_data {
            include!("proto/komp_ac.tables_data.rs");
        }
        pub mod table_script {
            include!("proto/komp_ac.table_script.rs");
        }
        pub mod search {
            include!("proto/komp_ac.search.rs");
        }
        pub mod search2 {
            include!("proto/komp_ac.search2.rs");
        }
        pub mod table_validation {
            include!("proto/komp_ac.table_validation.rs");
        }
        pub const FILE_DESCRIPTOR_SET: &[u8] =
            include_bytes!(concat!(env!("OUT_DIR"), "/descriptor.bin"));
    }
}
