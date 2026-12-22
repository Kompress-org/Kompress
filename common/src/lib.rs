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
pub mod grpc_error;
pub mod http_body;
pub mod money;
pub mod money_layout;
pub mod iso_money;
pub mod lifecycle_policy;
pub mod link_mode;
pub mod qr_input_config;
pub mod ui_helper;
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

            #[cfg(test)]
            #[test]
            fn custom_rate_usage_is_in_the_exchange_rate_service_descriptor() {
                use prost::Message;

                let descriptor =
                    prost_types::FileDescriptorSet::decode(super::FILE_DESCRIPTOR_SET).unwrap();
                let method = descriptor
                    .file
                    .iter()
                    .filter(|file| file.package.as_deref() == Some("kompress.exchange_rates"))
                    .flat_map(|file| &file.service)
                    .filter(|service| service.name.as_deref() == Some("ExchangeRateService"))
                    .flat_map(|service| &service.method)
                    .find(|method| method.name.as_deref() == Some("ListCustomRateUsage"))
                    .unwrap();
                assert_eq!(
                    method.input_type.as_deref(),
                    Some(".kompress.exchange_rates.ListCustomRateUsageRequest")
                );
                assert_eq!(
                    method.output_type.as_deref(),
                    Some(".kompress.exchange_rates.ListCustomRateUsageResponse")
                );
                assert!(!method.client_streaming.unwrap_or_default());
                assert!(!method.server_streaming.unwrap_or_default());
            }
        }
        pub mod table_structure {
            include!("proto/kompress.table_structure.rs");
        }
        pub mod table_definition {
            include!("proto/kompress.table_definition.rs");
        }
        pub mod tables_data {
            include!("proto/kompress.tables_data.rs");

            /// Protobuf uses a nonnegative fractional second, including before 1970.
            pub fn record_timestamp(value: jiff::Timestamp) -> prost_types::Timestamp {
                let mut timestamp = prost_types::Timestamp {
                    seconds: value.as_second(),
                    nanos: value.subsec_nanosecond(),
                };
                timestamp.normalize();
                timestamp
            }

            pub fn record_instant(value: prost_types::Timestamp) -> Result<jiff::Timestamp, String> {
                if !(0..1_000_000_000).contains(&value.nanos) {
                    return Err("Invalid timestamp fraction".into());
                }
                jiff::Timestamp::new(value.seconds, value.nanos).map_err(|error| error.to_string())
            }

            impl From<jiff::civil::Date> for LedgerEffectiveDate {
                fn from(date: jiff::civil::Date) -> Self {
                    Self {
                        year: date.year().into(),
                        month: date.month().into(),
                        day: date.day().into(),
                    }
                }
            }

            impl TryFrom<LedgerEffectiveDate> for jiff::civil::Date {
                type Error = String;

                fn try_from(date: LedgerEffectiveDate) -> Result<Self, String> {
                    let range = |error: std::num::TryFromIntError| error.to_string();
                    Self::new(
                        date.year.try_into().map_err(range)?,
                        date.month.try_into().map_err(range)?,
                        date.day.try_into().map_err(range)?,
                    ).map_err(|error| error.to_string())
                }
            }

            #[cfg(test)]
            #[test]
            fn affected_records_preserve_waiting_origins_and_revisions() {
                use prost::Message;

                let affected = AffectedRecord {
                    table_name: "Invoice".into(),
                    id: 8,
                    row_revision: i64::MAX,
                    field_states: [("Total".to_owned(), FieldState {
                        state: ValueState::Waiting.into(),
                        reason: "Missing quote".into(),
                        source_table: "Lines".into(),
                        source_id: 33,
                        source_column: "Price".into(),
                        basis_date: Some("2026-11-25".into()),
                    })].into(),
                    ..Default::default()
                };
                let response = PutTableDataResponse {
                    affected_records: vec![affected],
                    ..Default::default()
                };
                let wire = response.encode_to_vec();
                assert_eq!(PutTableDataResponse::decode(wire.as_slice()).unwrap(), response);
                let json = serde_json::to_string(&response).unwrap();
                assert_eq!(serde_json::from_str::<PutTableDataResponse>(&json).unwrap(), response);
            }

            #[cfg(test)]
            #[test]
            fn review_preserves_the_requested_rate_and_each_owned_conversion() {
                use super::exchange_rates::{AcceptedRate, ConversionEvidence};
                use prost::Message;

                let review = RecordChangeReview {
                    refresh_rate_columns: vec!["Invoice".into()],
                    ..Default::default()
                };
                assert_eq!(RecordChangeReview::decode(review.encode_to_vec().as_slice()).unwrap(), review);
                assert!(review.owner.is_none());
                let preview = RecordChangePreview {
                    affected_records: vec![AffectedRecord {
                        table_name: "Invoice".into(),
                        id: 17,
                        row_revision: 23,
                        changes: vec![DuplicateValueChange {
                            column: "Commission".into(),
                            ..Default::default()
                        }],
                        ..Default::default()
                    }],
                    conversions: vec![ConversionChange {
                        table_name: "Lines".into(),
                        id: i64::MAX,
                        amount_column: "Price".into(),
                        rate_column: "Invoice".into(),
                        before: Some(ConversionEvidence {
                            evidence_id: i64::MAX - 1,
                            official_observation_id: Some(i64::MAX),
                            ..Default::default()
                        }),
                        after: None,
                        waiting: true,
                        ..Default::default()
                    }, ConversionChange {
                        table_name: "Header".into(),
                        id: 17,
                        rate_column: "Invoice".into(),
                        before_waiting: true,
                        after_rate: Some(AcceptedRate {
                            original_currency: "USD".into(),
                            target_currency: "EUR".into(),
                            official_observation_id: Some(i64::MAX),
                            ..Default::default()
                        }),
                        ..Default::default()
                    }],
                    ..Default::default()
                };
                assert_eq!(RecordChangePreview::decode(preview.encode_to_vec().as_slice()).unwrap(), preview);
            }

            #[cfg(test)]
            mod record_time_tests {
                use super::*;

                #[test]
                fn record_times_preserve_fractional_seconds_and_reject_invalid_dates() {
                    for instant in ["1969-12-31T23:59:59.125Z", "2026-10-25T01:30:00.123456Z"] {
                        let time = instant.parse::<jiff::Timestamp>().unwrap();
                        let wire = record_timestamp(time);
                        assert!((0..1_000_000_000).contains(&wire.nanos));
                        assert_eq!(record_instant(wire).unwrap(), time);
                    }
                    let day = jiff::civil::date(2024, 2, 29);
                    let mut wire = LedgerEffectiveDate::from(day);
                    assert_eq!(jiff::civil::Date::try_from(wire).unwrap(), day);
                    wire.year = 2025;
                    assert!(jiff::civil::Date::try_from(wire).is_err());
                }
            }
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
