//! A posting template posts what its preview showed. The preview request holds
//! the values the person filled in, and its answer the token they confirm.
use crate::proto::kompress::posting_templates::{
    ApplyPostingTemplateRequest, PostingTemplatePreview, PreviewPostingTemplateRequest,
};

use super::{InvalidValue, PostingTemplateId, ReviewToken, Reviewed};

impl PreviewPostingTemplateRequest {
    /// The posting of these values once the person confirmed their preview.
    pub fn reviewed(self, preview: &PostingTemplatePreview) -> Result<Reviewed<Self>, InvalidValue> {
        let template = PostingTemplateId::try_from(self.template_id)?;
        if PostingTemplateId::try_from(preview.template_id)? != template {
            return Err(InvalidValue::OtherPreview);
        }
        Ok(Reviewed::new(self, preview.review_token.parse()?))
    }
}

impl From<Reviewed<PreviewPostingTemplateRequest>> for ApplyPostingTemplateRequest {
    fn from(reviewed: Reviewed<PreviewPostingTemplateRequest>) -> Self {
        let Reviewed { subject, token } = reviewed;
        Self {
            profile_name: subject.profile_name,
            template_id: subject.template_id,
            document: subject.document,
            date: subject.date,
            inputs: subject.inputs,
            review_token: token.into(),
        }
    }
}

impl TryFrom<ApplyPostingTemplateRequest> for Reviewed<PreviewPostingTemplateRequest> {
    type Error = InvalidValue;

    fn try_from(request: ApplyPostingTemplateRequest) -> Result<Self, InvalidValue> {
        PostingTemplateId::try_from(request.template_id)?;
        let token = ReviewToken::try_from(request.review_token)?;
        let subject = PreviewPostingTemplateRequest {
            profile_name: request.profile_name,
            template_id: request.template_id,
            document: request.document,
            date: request.date,
            inputs: request.inputs,
        };
        Ok(Self::new(subject, token))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn values() -> PreviewPostingTemplateRequest {
        PreviewPostingTemplateRequest {
            profile_name: "firma".into(),
            template_id: 3,
            document: "FA1".into(),
            date: "2027-01-01".into(),
            inputs: [("suma".to_owned(), "10.50".to_owned())].into(),
        }
    }

    fn preview(template_id: i64, review_token: &str) -> PostingTemplatePreview {
        PostingTemplatePreview { template_id, review_token: review_token.into(), ..Default::default() }
    }

    #[test]
    fn the_confirmed_posting_keeps_the_previewed_values_and_their_token() {
        let reviewed = values().reviewed(&preview(3, "reviewed")).unwrap();
        let request = ApplyPostingTemplateRequest::from(reviewed.clone());
        assert_eq!(request.review_token, "reviewed");
        assert_eq!(Reviewed::<PreviewPostingTemplateRequest>::try_from(request).unwrap(), reviewed);
        assert_eq!(reviewed.subject, values());
    }

    #[test]
    fn a_posting_without_its_own_preview_is_refused() {
        assert_eq!(values().reviewed(&preview(4, "reviewed")), Err(InvalidValue::OtherPreview));
        assert_eq!(values().reviewed(&preview(3, "")), Err(InvalidValue::ReviewToken));
        let unreviewed = ApplyPostingTemplateRequest { template_id: 3, ..Default::default() };
        assert_eq!(
            Reviewed::<PreviewPostingTemplateRequest>::try_from(unreviewed),
            Err(InvalidValue::ReviewToken)
        );
    }
}
