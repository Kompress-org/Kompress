//! Deleting a table means deleting the table and everything the person saw in
//! its plan, and nothing else.
use crate::proto::kompress::document_data::DocumentTemplateDeletionTable;
use crate::proto::kompress::table_definition::{DeleteTableRequest, TableDeletionPlan};

use super::{InvalidValue, Reviewed, TableId};

impl TryFrom<&TableDeletionPlan> for Reviewed<TableId> {
    type Error = InvalidValue;

    fn try_from(plan: &TableDeletionPlan) -> Result<Self, InvalidValue> {
        Ok(Self::new(plan.table_id.try_into()?, plan.review_token.parse()?))
    }
}

impl TryFrom<&DeleteTableRequest> for Reviewed<TableId> {
    type Error = InvalidValue;

    fn try_from(request: &DeleteTableRequest) -> Result<Self, InvalidValue> {
        Ok(Self::new(request.table_id.try_into()?, request.review_token.parse()?))
    }
}

/// A table that goes with its document template.
impl TryFrom<&DocumentTemplateDeletionTable> for Reviewed<TableId> {
    type Error = InvalidValue;

    fn try_from(table: &DocumentTemplateDeletionTable) -> Result<Self, InvalidValue> {
        Ok(Self::new(table.table_definition_id.try_into()?, table.review_token.parse()?))
    }
}

impl Reviewed<TableId> {
    /// The deletion the person confirmed. The names only find the table, its
    /// id and the token decide.
    pub fn delete_request(self, profile_name: String, table_name: String) -> DeleteTableRequest {
        DeleteTableRequest {
            profile_name,
            table_name,
            table_id: self.subject.get(),
            review_token: self.token.into(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plan() -> TableDeletionPlan {
        TableDeletionPlan { table_id: 12, review_token: "reviewed".into(), ..Default::default() }
    }

    #[test]
    fn a_confirmed_deletion_carries_the_reviewed_table_and_token() {
        let review = Reviewed::<TableId>::try_from(&plan()).unwrap();
        let request = review.clone().delete_request("firma".into(), "sklad".into());
        assert_eq!((request.table_id, request.review_token.as_str()), (12, "reviewed"));
        assert_eq!(Reviewed::<TableId>::try_from(&request).unwrap(), review);
    }

    #[test]
    fn a_deletion_without_the_table_or_the_token_is_refused() {
        let unnamed = TableDeletionPlan { table_id: 0, ..plan() };
        assert_eq!(Reviewed::<TableId>::try_from(&unnamed), Err(InvalidValue::TableId));
        let by_name = DeleteTableRequest {
            profile_name: "firma".into(), table_name: "sklad".into(), table_id: 12, ..Default::default()
        };
        assert_eq!(Reviewed::<TableId>::try_from(&by_name), Err(InvalidValue::ReviewToken));
    }

    #[test]
    fn a_generated_table_is_reviewed_by_its_token_and_not_by_its_revision() {
        let table = DocumentTemplateDeletionTable {
            table_definition_id: 12, table_revision: 3, review_token: "reviewed".into(), ..Default::default()
        };
        assert_eq!(Reviewed::<TableId>::try_from(&table), Reviewed::<TableId>::try_from(&plan()));
        let revision_only = DocumentTemplateDeletionTable { review_token: String::new(), ..table.clone() };
        assert_eq!(Reviewed::<TableId>::try_from(&revision_only), Err(InvalidValue::ReviewToken));
        let unnamed = DocumentTemplateDeletionTable { table_definition_id: 0, ..table };
        assert_eq!(Reviewed::<TableId>::try_from(&unnamed), Err(InvalidValue::TableId));
    }
}
