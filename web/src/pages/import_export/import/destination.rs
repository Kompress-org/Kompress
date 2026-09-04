//! The columns an import may write into or verify, and how the form names one.
//!
//! The review is source-first: every file position gets one row and chooses a
//! destination by stable identity. Duplicate destination choices are prevented
//! in the browser and refused again by the Rust mapping validation.

use std::collections::HashSet;

use crate::definitions::table_structure::{
    ImportFieldDescriptor, TableColumn, TableStructureResponse,
};

use super::super::common::schema::{is_importable_system_column, is_system_column};

/// How a destination column is named in the form.
///
/// Not by its display name. A user column has a stable identity the server
/// assigns once — `column_id` — and it keeps that identity through a rename, so
/// a mapping built before a rename still means the same column afterwards
/// rather than silently pointing at whatever now answers to the old name.
///
/// The system columns have no such id (`column_id` is zero for them), so they
/// are named by the one thing they do have. That is safe for exactly the reason
/// the id exists: a system column's name is the server's and cannot be renamed.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum DestinationKey {
    Column(i64),
    System(String),
}

impl DestinationKey {
    fn of(column: &TableColumn) -> Self {
        if column.column_id == 0 {
            Self::System(column.name.clone())
        } else {
            Self::Column(column.column_id)
        }
    }

    /// What the hidden field carries.
    pub(crate) fn encode(&self) -> String {
        match self {
            Self::Column(id) => format!("id:{id}"),
            Self::System(name) => format!("system:{name}"),
        }
    }

    pub(crate) fn parse(raw: &str) -> Option<Self> {
        if let Some(id) = raw.strip_prefix("id:") {
            return id.parse().ok().map(Self::Column);
        }
        raw.strip_prefix("system:")
            .map(|name| Self::System(name.to_string()))
    }
}

/// One column an import may write into or use to verify a linked projection.
#[derive(Clone, Debug)]
pub(crate) struct DestinationColumn {
    pub key: DestinationKey,
    /// The name the table currently shows, which is what the page displays and
    /// what the prepared CSV's header says. The identity is `key`.
    pub name: String,
    /// Declared `NOT NULL`. A warning in the preview rather than a rule: the
    /// column may have a default, and `information_schema` does not say which
    /// do, so refusing here would block imports the server would accept.
    pub required: bool,
    /// A linked projection is not written by the import. When mapped, its CSV
    /// value is carried to the server as an assertion against the value copied
    /// through its LINK column.
    pub verification: bool,
}

/// The columns of `schema` an import may write into or verify, in the order the
/// table declares them.
///
/// The exclusions are the server's own flags rather than a guess:
///
/// * `is_primary_key` — `id` comes from a sequence.
/// * `read_only` — ordinary read-only columns remain excluded. A linked
///   projection is the exception: it is offered as an optional verification
///   destination, although the import still never writes it. Accounting
///   columns are marked `generated` but *not* read-only, so they stay: they are
///   a user's to fill in.
/// * system columns, except the ones an insert actually takes. `deleted` is
///   offered, because writing it is how a file that recorded deleted rows loads
///   back as deleted rows; `row_revision` and `created_at` are not, because the
///   server assigns them and answers `Invalid column` to anything else.
pub(crate) fn destination_columns(
    schema: &TableStructureResponse,
    projection_column_ids: &HashSet<i64>,
) -> Vec<DestinationColumn> {
    schema
        .columns
        .iter()
        .filter(|column| {
            !column.is_primary_key
                && (!column.read_only || projection_column_ids.contains(&column.column_id))
        })
        .filter(|column| {
            !is_system_column(&column.name) || is_importable_system_column(&column.name)
        })
        .map(|column| DestinationColumn {
            key: DestinationKey::of(column),
            name: column.name.clone(),
            // A system column's nullability is the server's business, and
            // `deleted` is NOT NULL with a default on every managed table —
            // reporting it would warn about every import ever prepared.
            required: !column.is_nullable && !is_system_column(&column.name),
            verification: projection_column_ids.contains(&column.column_id),
        })
        .collect()
}

/// Stable column identities of read-only outputs whose recorded source begins
/// with an actual LINK column's complete alias. Looking at punctuation alone
/// is insufficient because aliases themselves may contain dots.
pub(crate) fn projection_verification_column_ids(
    fields: &[ImportFieldDescriptor],
) -> HashSet<i64> {
    let link_prefixes = fields
        .iter()
        .filter(|field| field.link.is_some())
        .map(|field| format!("{}.", field.name))
        .collect::<Vec<_>>();
    fields
        .iter()
        .filter(|field| {
            !field.writable
                && field.generated
                && link_prefixes
                    .iter()
                    .any(|prefix| field.generated_from.starts_with(prefix))
        })
        .map(|field| field.column_id)
        .collect()
}

/// The column a posted key names, in the table as it stands right now.
///
/// `None` means the table no longer has it — dropped, or made read-only, while
/// the form sat open. The caller turns that into a refusal; it must never
/// become "write it somewhere else".
pub(crate) fn resolve<'a>(
    columns: &'a [DestinationColumn],
    raw: &str,
) -> Option<&'a DestinationColumn> {
    let key = DestinationKey::parse(raw)?;
    columns.iter().find(|column| column.key == key)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn destinations(schema: &TableStructureResponse) -> Vec<DestinationColumn> {
        destination_columns(schema, &HashSet::from([92]))
    }

    fn column(name: &str, column_id: i64) -> TableColumn {
        TableColumn {
            name: name.to_string(),
            data_type: "TEXT".to_string(),
            is_nullable: true,
            column_id,
            ..Default::default()
        }
    }

    fn schema() -> TableStructureResponse {
        TableStructureResponse {
            columns: vec![
                TableColumn {
                    is_primary_key: true,
                    ..column("id", 0)
                },
                column("deleted", 0),
                column("row_revision", 0),
                TableColumn {
                    is_nullable: false,
                    ..column("number", 42)
                },
                // A quantity-ledger column: the server refuses an insert that
                // names it, so it is not a destination.
                TableColumn {
                    read_only: true,
                    ..column("stock", 57)
                },
                // Accounting columns are generated companions but stay
                // writable, so they are destinations like any other.
                TableColumn {
                    generated: true,
                    generated_from: "accounting".to_string(),
                    ..column("debit", 81)
                },
                // A linked projection is visible for verification, but remains
                // distinguished from columns the import writes.
                TableColumn {
                    generated: true,
                    read_only: true,
                    generated_from: "customer.name".to_string(),
                    ..column("customer_name", 92)
                },
                column("created_at", 0),
            ],
        }
    }

    #[test]
    fn only_outputs_reached_through_real_links_are_verifications() {
        let fields = vec![
            ImportFieldDescriptor {
                column_id: 10,
                name: "customer.link".to_string(),
                link: Some(Default::default()),
                ..Default::default()
            },
            ImportFieldDescriptor {
                column_id: 92,
                name: "customer_name".to_string(),
                generated: true,
                generated_from: "customer.link.name".to_string(),
                ..Default::default()
            },
            ImportFieldDescriptor {
                column_id: 93,
                name: "phone_country".to_string(),
                generated: true,
                generated_from: "phone.with.dot".to_string(),
                ..Default::default()
            },
        ];

        assert_eq!(
            projection_verification_column_ids(&fields),
            HashSet::from([92])
        );
    }

    #[test]
    fn only_the_columns_an_insert_takes_are_offered() {
        let columns = destinations(&schema());
        assert_eq!(
            columns
                .iter()
                .map(|column| column.name.as_str())
                .collect::<Vec<_>>(),
            vec!["deleted", "number", "debit", "customer_name"]
        );
        assert!(!columns[2].verification);
        assert!(columns[3].verification);
    }

    /// A user column is identified by the id the server gave it, so a rename
    /// cannot move a mapping onto a different column. A system column has no
    /// id and no rename, so its name is identity enough.
    #[test]
    fn a_user_column_is_named_by_its_stable_id_and_a_system_one_by_its_name() {
        let columns = destinations(&schema());
        assert_eq!(columns[0].key.encode(), "system:deleted");
        assert_eq!(columns[1].key.encode(), "id:42");

        for column in &columns {
            assert_eq!(
                DestinationKey::parse(&column.key.encode()).as_ref(),
                Some(&column.key)
            );
        }
    }

    /// The point of the id: the mapping survives the rename, and follows the
    /// column rather than the name.
    #[test]
    fn a_renamed_column_is_still_the_same_destination() {
        let posted = destinations(&schema())[1].key.encode();

        let mut renamed = schema();
        renamed.columns[3].name = "invoice_number".to_string();
        let columns = destinations(&renamed);
        let resolved =
            resolve(&columns, &posted).expect("column 42 is column 42 whatever it is called");
        assert_eq!(resolved.name, "invoice_number");
    }

    /// A destination that is gone, or that the table has since become an
    /// ordinary read-only column, resolves to nothing — which the caller has
    /// to refuse rather than guess past.
    #[test]
    fn a_destination_the_table_no_longer_offers_resolves_to_nothing() {
        let columns = destinations(&schema());
        assert!(resolve(&columns, "id:57").is_none());
        assert!(resolve(&columns, "id:999").is_none());
        assert!(resolve(&columns, "system:row_revision").is_none());
        assert!(resolve(&columns, "number").is_none());
        assert!(resolve(&columns, "").is_none());
    }

    /// Only the user's own `NOT NULL` columns are reported as required.
    #[test]
    fn required_is_the_users_own_not_null_columns() {
        let columns = destinations(&schema());
        assert_eq!(
            columns
                .iter()
                .filter(|column| column.required)
                .map(|column| column.name.as_str())
                .collect::<Vec<_>>(),
            vec!["number"]
        );
    }
}
