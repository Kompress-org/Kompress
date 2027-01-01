use crate::proto::kompress::document_data as wire;
use crate::proto::kompress::legal_archive::StoreDocumentRequest;

use super::{DocumentId, DocumentRevision, InvalidValue};

/// One exact revision of a document in its profile.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DocumentRevisionRef {
    pub profile_name: String,
    pub document_id: DocumentId,
    pub revision: DocumentRevision,
}

impl DocumentRevisionRef {
    fn new(profile_name: &str, document_id: i64, revision: i32) -> Result<Self, InvalidValue> {
        if profile_name.trim().is_empty() {
            return Err(InvalidValue::ProfileName);
        }
        Ok(Self {
            profile_name: profile_name.to_owned(),
            document_id: document_id.try_into()?,
            revision: revision.try_into()?,
        })
    }
}

impl TryFrom<&wire::DocumentRevisionRef> for DocumentRevisionRef {
    type Error = InvalidValue;

    fn try_from(document: &wire::DocumentRevisionRef) -> Result<Self, InvalidValue> {
        Self::new(&document.profile_name, document.document_id, document.document_revision)
    }
}

/// The revision a document was read at.
impl TryFrom<&wire::Document> for DocumentRevisionRef {
    type Error = InvalidValue;

    fn try_from(document: &wire::Document) -> Result<Self, InvalidValue> {
        Self::new(&document.profile_name, document.document_id, document.document_revision)
    }
}

impl TryFrom<&wire::GetDocumentTemplateRevisionRequest> for DocumentRevisionRef {
    type Error = InvalidValue;

    fn try_from(request: &wire::GetDocumentTemplateRevisionRequest) -> Result<Self, InvalidValue> {
        Self::new(&request.profile_name, request.document_id, request.document_revision)
    }
}

impl TryFrom<&StoreDocumentRequest> for DocumentRevisionRef {
    type Error = InvalidValue;

    fn try_from(request: &StoreDocumentRequest) -> Result<Self, InvalidValue> {
        Self::new(&request.profile_name, request.document_id, request.document_revision)
    }
}

impl From<DocumentRevisionRef> for wire::DocumentRevisionRef {
    fn from(document: DocumentRevisionRef) -> Self {
        Self {
            profile_name: document.profile_name,
            document_id: document.document_id.get(),
            document_revision: document.revision.get(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_document_is_named_by_the_revision_it_was_read_at() {
        let document = wire::Document {
            profile_name: "firma".into(),
            document_id: 9,
            document_revision: 4,
            document_version: 2,
            draft_revision: 1,
            ..Default::default()
        };
        let reference = DocumentRevisionRef::try_from(&document).unwrap();
        let request = wire::DocumentRevisionRef::from(reference.clone());
        assert_eq!((request.document_id, request.document_revision), (9, 4));
        assert_eq!(DocumentRevisionRef::try_from(&request), Ok(reference));
    }

    #[test]
    fn a_reference_without_a_revision_never_means_the_latest_one() {
        let mut request = wire::DocumentRevisionRef {
            profile_name: "firma".into(), document_id: 9, document_revision: 0,
        };
        assert_eq!(DocumentRevisionRef::try_from(&request), Err(InvalidValue::DocumentRevision));
        request.document_revision = 1;
        request.profile_name = " ".into();
        assert_eq!(DocumentRevisionRef::try_from(&request), Err(InvalidValue::ProfileName));
    }
}
