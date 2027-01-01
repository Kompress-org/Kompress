use crate::proto::kompress::common::{AcceptLink, CellWrite, cell_write::Operation};
use crate::proto::kompress::companies::SelectCompanyResponse;
use crate::proto::kompress::tables_data::ResolvedTableLink;

use super::{InvalidValue, RecordId, RecordRevision};

/// A linked record with the revision whose values the person reviewed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReviewedLink {
    pub id: RecordId,
    pub revision: RecordRevision,
}

impl ReviewedLink {
    pub fn new(id: i64, revision: i64) -> Result<Self, InvalidValue> {
        Ok(Self { id: id.try_into()?, revision: revision.try_into()? })
    }

    /// The other values a link offers, or `None` when it offers none.
    pub fn available_update(link: &ResolvedTableLink) -> Result<Option<Self>, InvalidValue> {
        link.available_update.as_ref()
            .map(|update| Self::new(link.id, update.source_revision))
            .transpose()
    }
}

impl TryFrom<&AcceptLink> for ReviewedLink {
    type Error = InvalidValue;

    fn try_from(link: &AcceptLink) -> Result<Self, InvalidValue> {
        Self::new(link.id, link.reviewed_revision)
    }
}

impl TryFrom<&SelectCompanyResponse> for ReviewedLink {
    type Error = InvalidValue;

    fn try_from(company: &SelectCompanyResponse) -> Result<Self, InvalidValue> {
        Self::new(company.id, company.record_revision)
    }
}

impl From<ReviewedLink> for AcceptLink {
    fn from(link: ReviewedLink) -> Self {
        Self { id: link.id.get(), reviewed_revision: link.revision.get() }
    }
}

impl From<ReviewedLink> for CellWrite {
    fn from(link: ReviewedLink) -> Self {
        Self { operation: Some(Operation::AcceptLink(link.into())) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::proto::kompress::tables_data::ResolvedTableLinkUpdate;

    #[test]
    fn accepting_an_update_names_the_reviewed_revision_and_not_the_present_one() {
        let mut link = ResolvedTableLink { id: 42, ..Default::default() };
        assert_eq!(ReviewedLink::available_update(&link), Ok(None));
        link.available_update = Some(ResolvedTableLinkUpdate { source_revision: 7, ..Default::default() });
        let update = ReviewedLink::available_update(&link).unwrap().unwrap();
        assert_eq!(
            CellWrite::from(update).operation,
            Some(Operation::AcceptLink(AcceptLink { id: 42, reviewed_revision: 7 }))
        );
    }

    #[test]
    fn a_link_is_accepted_only_with_a_revision() {
        assert_eq!(
            ReviewedLink::try_from(&AcceptLink { id: 42, reviewed_revision: 0 }),
            Err(InvalidValue::RecordRevision)
        );
        assert_eq!(
            ReviewedLink::try_from(&SelectCompanyResponse { record_revision: 3, ..Default::default() }),
            Err(InvalidValue::RecordId)
        );
    }

    #[test]
    fn a_reviewed_link_crosses_the_desktop_boundary_without_losing_digits() {
        let link = ReviewedLink::new(i64::MAX, 2).unwrap();
        let json = serde_json::to_value(link).unwrap();
        assert_eq!(json, serde_json::json!({ "id": "9223372036854775807", "revision": "2" }));
        assert_eq!(serde_json::from_value::<ReviewedLink>(json).unwrap(), link);
        assert!(serde_json::from_value::<ReviewedLink>(serde_json::json!({ "id": "1" })).is_err());
    }
}
