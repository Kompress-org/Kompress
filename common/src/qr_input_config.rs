//! Per-table client-side QR input configuration shared by the server,
//! blueprints, and clients.
//!
//! `{}` deserializes as disabled with no explicit field mappings.
//! The server stores and advertises this configuration only; all QR image
//! decoding and payload parsing stays purely client-side.

use crate::proto::kompress::table_definition as proto;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

/// Typed QR payload field key that a table column may receive from a client QR scan.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QrFieldKind {
    InvoiceId,
    Amount,
    Currency,
    DueDate,
    IssueDate,
    TaxDate,
    VariableSymbol,
    ConstantSymbol,
    SpecificSymbol,
    Reference,
    Iban,
    Bic,
    BeneficiaryName,
    BeneficiaryAddress,
    SupplierIco,
    SupplierVatId,
    ReceiptId,
    Note,
    Purpose,
    RawPayload,
}

impl QrFieldKind {
    pub const ALL: [Self; 20] = [
        Self::InvoiceId,
        Self::Amount,
        Self::Currency,
        Self::DueDate,
        Self::IssueDate,
        Self::TaxDate,
        Self::VariableSymbol,
        Self::ConstantSymbol,
        Self::SpecificSymbol,
        Self::Reference,
        Self::Iban,
        Self::Bic,
        Self::BeneficiaryName,
        Self::BeneficiaryAddress,
        Self::SupplierIco,
        Self::SupplierVatId,
        Self::ReceiptId,
        Self::Note,
        Self::Purpose,
        Self::RawPayload,
    ];

    pub fn from_proto_i32(value: i32) -> Result<Self, &'static str> {
        match proto::QrFieldKind::try_from(value) {
            Ok(proto::QrFieldKind::InvoiceId) => Ok(Self::InvoiceId),
            Ok(proto::QrFieldKind::Amount) => Ok(Self::Amount),
            Ok(proto::QrFieldKind::Currency) => Ok(Self::Currency),
            Ok(proto::QrFieldKind::DueDate) => Ok(Self::DueDate),
            Ok(proto::QrFieldKind::IssueDate) => Ok(Self::IssueDate),
            Ok(proto::QrFieldKind::TaxDate) => Ok(Self::TaxDate),
            Ok(proto::QrFieldKind::VariableSymbol) => Ok(Self::VariableSymbol),
            Ok(proto::QrFieldKind::ConstantSymbol) => Ok(Self::ConstantSymbol),
            Ok(proto::QrFieldKind::SpecificSymbol) => Ok(Self::SpecificSymbol),
            Ok(proto::QrFieldKind::Reference) => Ok(Self::Reference),
            Ok(proto::QrFieldKind::Iban) => Ok(Self::Iban),
            Ok(proto::QrFieldKind::Bic) => Ok(Self::Bic),
            Ok(proto::QrFieldKind::BeneficiaryName) => Ok(Self::BeneficiaryName),
            Ok(proto::QrFieldKind::BeneficiaryAddress) => Ok(Self::BeneficiaryAddress),
            Ok(proto::QrFieldKind::SupplierIco) => Ok(Self::SupplierIco),
            Ok(proto::QrFieldKind::SupplierVatId) => Ok(Self::SupplierVatId),
            Ok(proto::QrFieldKind::ReceiptId) => Ok(Self::ReceiptId),
            Ok(proto::QrFieldKind::Note) => Ok(Self::Note),
            Ok(proto::QrFieldKind::Purpose) => Ok(Self::Purpose),
            Ok(proto::QrFieldKind::RawPayload) => Ok(Self::RawPayload),
            Ok(proto::QrFieldKind::Unspecified) | Err(_) => Err("Unknown or unspecified QR field kind"),
        }
    }

    pub fn to_proto(self) -> proto::QrFieldKind {
        match self {
            Self::InvoiceId => proto::QrFieldKind::InvoiceId,
            Self::Amount => proto::QrFieldKind::Amount,
            Self::Currency => proto::QrFieldKind::Currency,
            Self::DueDate => proto::QrFieldKind::DueDate,
            Self::IssueDate => proto::QrFieldKind::IssueDate,
            Self::TaxDate => proto::QrFieldKind::TaxDate,
            Self::VariableSymbol => proto::QrFieldKind::VariableSymbol,
            Self::ConstantSymbol => proto::QrFieldKind::ConstantSymbol,
            Self::SpecificSymbol => proto::QrFieldKind::SpecificSymbol,
            Self::Reference => proto::QrFieldKind::Reference,
            Self::Iban => proto::QrFieldKind::Iban,
            Self::Bic => proto::QrFieldKind::Bic,
            Self::BeneficiaryName => proto::QrFieldKind::BeneficiaryName,
            Self::BeneficiaryAddress => proto::QrFieldKind::BeneficiaryAddress,
            Self::SupplierIco => proto::QrFieldKind::SupplierIco,
            Self::SupplierVatId => proto::QrFieldKind::SupplierVatId,
            Self::ReceiptId => proto::QrFieldKind::ReceiptId,
            Self::Note => proto::QrFieldKind::Note,
            Self::Purpose => proto::QrFieldKind::Purpose,
            Self::RawPayload => proto::QrFieldKind::RawPayload,
        }
    }

    pub fn as_key(self) -> &'static str {
        match self {
            Self::InvoiceId => "invoice_id",
            Self::Amount => "amount",
            Self::Currency => "currency",
            Self::DueDate => "due_date",
            Self::IssueDate => "issue_date",
            Self::TaxDate => "tax_date",
            Self::VariableSymbol => "variable_symbol",
            Self::ConstantSymbol => "constant_symbol",
            Self::SpecificSymbol => "specific_symbol",
            Self::Reference => "reference",
            Self::Iban => "iban",
            Self::Bic => "bic",
            Self::BeneficiaryName => "beneficiary_name",
            Self::BeneficiaryAddress => "beneficiary_address",
            Self::SupplierIco => "supplier_ico",
            Self::SupplierVatId => "supplier_vat_id",
            Self::ReceiptId => "receipt_id",
            Self::Note => "note",
            Self::Purpose => "purpose",
            Self::RawPayload => "raw_payload",
        }
    }
}

/// Maps one parsed QR field to a target table column.
///
/// Stored as a physical column name in `table_definitions.qr_input_config` and
/// exposed as the column's public display alias in gRPC APIs and blueprints.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct QrFieldMapping {
    pub qr_field: QrFieldKind,
    pub column_name: String,
}

/// Per-table configuration telling clients whether QR scanning is enabled for
/// this table and, optionally, which QR fields map to which columns by default.
#[derive(Clone, Debug, Default, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct TableQrInputConfig {
    pub enabled: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub field_mappings: Vec<QrFieldMapping>,
}

impl PartialEq for TableQrInputConfig {
    fn eq(&self, other: &Self) -> bool {
        if self.enabled != other.enabled || self.field_mappings.len() != other.field_mappings.len()
        {
            return false;
        }
        let mut left: Vec<(QrFieldKind, &str)> = self
            .field_mappings
            .iter()
            .map(|mapping| (mapping.qr_field, mapping.column_name.as_str()))
            .collect();
        let mut right: Vec<(QrFieldKind, &str)> = other
            .field_mappings
            .iter()
            .map(|mapping| (mapping.qr_field, mapping.column_name.as_str()))
            .collect();
        left.sort_unstable();
        right.sort_unstable();
        left == right
    }
}

impl TableQrInputConfig {
    pub fn is_default(&self) -> bool {
        !self.enabled && self.field_mappings.is_empty()
    }

    pub fn normalized(&self) -> Self {
        let mut field_mappings = self.field_mappings.clone();
        field_mappings.sort_by(|left, right| {
            left.qr_field
                .cmp(&right.qr_field)
                .then_with(|| left.column_name.cmp(&right.column_name))
        });
        Self {
            enabled: self.enabled,
            field_mappings,
        }
    }

    pub fn validate_invariants(&self) -> Result<(), &'static str> {
        let mut seen_fields = HashSet::with_capacity(self.field_mappings.len());
        let mut seen_columns = HashSet::with_capacity(self.field_mappings.len());
        for mapping in &self.field_mappings {
            let column = mapping.column_name.trim();
            if column.is_empty() {
                return Err("QR field mapping column name must not be empty");
            }
            if !seen_fields.insert(mapping.qr_field) {
                return Err("QR field mapping lists the same QR field more than once");
            }
            if !seen_columns.insert(column) {
                return Err("QR field mapping targets the same table column more than once");
            }
        }
        Ok(())
    }

    pub fn from_proto(value: Option<proto::TableQrInputConfig>) -> Result<Self, &'static str> {
        let Some(value) = value else {
            return Ok(Self::default());
        };
        let mut field_mappings = Vec::with_capacity(value.field_mappings.len());
        for mapping in value.field_mappings {
            field_mappings.push(QrFieldMapping {
                qr_field: QrFieldKind::from_proto_i32(mapping.qr_field)?,
                column_name: mapping.column_name,
            });
        }
        let config = Self {
            enabled: value.enabled,
            field_mappings,
        };
        config.validate_invariants()?;
        Ok(config)
    }

    pub fn to_proto(&self) -> proto::TableQrInputConfig {
        proto::TableQrInputConfig {
            enabled: self.enabled,
            field_mappings: self
                .field_mappings
                .iter()
                .map(|mapping| proto::TableQrFieldMapping {
                    qr_field: mapping.qr_field.to_proto().into(),
                    column_name: mapping.column_name.clone(),
                })
                .collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_json_object_deserializes_as_disabled_default() {
        let config: TableQrInputConfig = serde_json::from_value(serde_json::json!({})).unwrap();
        assert_eq!(config, TableQrInputConfig::default());
        assert!(config.is_default());
    }

    #[test]
    fn config_round_trips_and_rejects_unknown_fields() {
        let config = TableQrInputConfig {
            enabled: true,
            field_mappings: vec![
                QrFieldMapping {
                    qr_field: QrFieldKind::Amount,
                    column_name: "total".to_owned(),
                },
                QrFieldMapping {
                    qr_field: QrFieldKind::Iban,
                    column_name: "iban".to_owned(),
                },
            ],
        };
        assert!(!config.is_default());
        assert!(config.validate_invariants().is_ok());

        let value = serde_json::to_value(&config).unwrap();
        let decoded: TableQrInputConfig = serde_json::from_value(value).unwrap();
        assert_eq!(decoded, config);

        assert!(
            serde_json::from_value::<TableQrInputConfig>(serde_json::json!({ "unknown": true }))
                .is_err()
        );
    }

    #[test]
    fn invariants_reject_duplicate_fields_columns_and_empty_names() {
        let dup_field = TableQrInputConfig {
            enabled: true,
            field_mappings: vec![
                QrFieldMapping {
                    qr_field: QrFieldKind::Amount,
                    column_name: "a".to_owned(),
                },
                QrFieldMapping {
                    qr_field: QrFieldKind::Amount,
                    column_name: "b".to_owned(),
                },
            ],
        };
        assert!(dup_field.validate_invariants().is_err());

        let dup_col = TableQrInputConfig {
            enabled: true,
            field_mappings: vec![
                QrFieldMapping {
                    qr_field: QrFieldKind::Amount,
                    column_name: "same".to_owned(),
                },
                QrFieldMapping {
                    qr_field: QrFieldKind::Note,
                    column_name: "same".to_owned(),
                },
            ],
        };
        assert!(dup_col.validate_invariants().is_err());

        let empty_col = TableQrInputConfig {
            enabled: true,
            field_mappings: vec![QrFieldMapping {
                qr_field: QrFieldKind::Note,
                column_name: "   ".to_owned(),
            }],
        };
        assert!(empty_col.validate_invariants().is_err());
    }

    #[test]
    fn proto_round_trip_covers_every_qr_field_kind() {
        let mappings = QrFieldKind::ALL
            .iter()
            .enumerate()
            .map(|(i, &qr_field)| QrFieldMapping {
                qr_field,
                column_name: format!("col_{i}"),
            })
            .collect();
        let config = TableQrInputConfig {
            enabled: true,
            field_mappings: mappings,
        };
        let proto = config.to_proto();
        let back = TableQrInputConfig::from_proto(Some(proto)).unwrap();
        assert_eq!(back, config);
        assert!(QrFieldKind::from_proto_i32(0).is_err());
        assert!(QrFieldKind::from_proto_i32(999).is_err());
    }

    #[test]
    fn equality_ignores_mapping_order_and_normalized_sorts_canonically() {
        let first = TableQrInputConfig {
            enabled: true,
            field_mappings: vec![
                QrFieldMapping {
                    qr_field: QrFieldKind::Iban,
                    column_name: "iban".to_owned(),
                },
                QrFieldMapping {
                    qr_field: QrFieldKind::Amount,
                    column_name: "total".to_owned(),
                },
            ],
        };
        let second = TableQrInputConfig {
            enabled: true,
            field_mappings: vec![
                QrFieldMapping {
                    qr_field: QrFieldKind::Amount,
                    column_name: "total".to_owned(),
                },
                QrFieldMapping {
                    qr_field: QrFieldKind::Iban,
                    column_name: "iban".to_owned(),
                },
            ],
        };
        assert_eq!(first, second);
        assert_eq!(first.normalized().field_mappings, second.field_mappings);
    }
}
