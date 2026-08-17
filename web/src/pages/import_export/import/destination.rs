//! The columns an import may write into, and how the form names one.
//!
//! The mapping is read destination-first: every writable column of the table
//! gets one row, and the row asks where its value comes from. That is what
//! makes "one destination filled twice" impossible to express rather than
//! merely refused — each destination appears exactly once, by construction.

use crate::definitions::table_structure::{TableColumn, TableStructureResponse};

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

/// One column an import may write into.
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
}

/// The columns of `schema` an import may write into, in the order the table
/// declares them.
///
/// The exclusions are the server's own flags rather than a guess:
///
/// * `is_primary_key` — `id` comes from a sequence.
/// * `read_only` — set for a quantity-ledger column and for a link projection,
///   and an insert naming either is refused. Accounting columns are marked
///   `generated` but *not* read-only, so they stay: they are a user's to fill
///   in.
/// * system columns, except the ones an insert actually takes. `deleted` is
///   offered, because writing it is how a file that recorded deleted rows loads
///   back as deleted rows; `row_revision` and `created_at` are not, because the
///   server assigns them and answers `Invalid column` to anything else.
pub(crate) fn destination_columns(schema: &TableStructureResponse) -> Vec<DestinationColumn> {
    schema
        .columns
        .iter()
        .filter(|column| !column.is_primary_key && !column.read_only)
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
        })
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
                column("created_at", 0),
            ],
        }
    }

    #[test]
    fn only_the_columns_an_insert_takes_are_offered() {
        let columns = destination_columns(&schema());
        assert_eq!(
            columns
                .iter()
                .map(|column| column.name.as_str())
                .collect::<Vec<_>>(),
            vec!["deleted", "number", "debit"]
        );
    }

    /// A user column is identified by the id the server gave it, so a rename
    /// cannot move a mapping onto a different column. A system column has no
    /// id and no rename, so its name is identity enough.
    #[test]
    fn a_user_column_is_named_by_its_stable_id_and_a_system_one_by_its_name() {
        let columns = destination_columns(&schema());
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
        let posted = destination_columns(&schema())[1].key.encode();

        let mut renamed = schema();
        renamed.columns[3].name = "invoice_number".to_string();
        let columns = destination_columns(&renamed);
        let resolved =
            resolve(&columns, &posted).expect("column 42 is column 42 whatever it is called");
        assert_eq!(resolved.name, "invoice_number");
    }

    /// A destination that is gone, or that the table has since made read-only,
    /// resolves to nothing — which the caller has to refuse rather than guess
    /// past.
    #[test]
    fn a_destination_the_table_no_longer_offers_resolves_to_nothing() {
        let columns = destination_columns(&schema());
        assert!(resolve(&columns, "id:57").is_none());
        assert!(resolve(&columns, "id:999").is_none());
        assert!(resolve(&columns, "system:row_revision").is_none());
        assert!(resolve(&columns, "number").is_none());
        assert!(resolve(&columns, "").is_none());
    }

    /// Only the user's own `NOT NULL` columns are reported as required.
    #[test]
    fn required_is_the_users_own_not_null_columns() {
        let columns = destination_columns(&schema());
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
