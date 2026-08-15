//! The response shapes every permissions form and page share.

use axum::{
    http::{HeaderMap, HeaderValue, StatusCode},
    response::{Html, IntoResponse, Redirect, Response},
};

use crate::services::reject_cross_site;
use crate::{i18n::Locale, tr};

use super::{state::LoadError, ui};

/// Runs one form's worth of work and answers the way every form on the site
/// does: a redirect on success, the failure rendered into the form's target
/// otherwise.
pub(crate) async fn mutate<F>(headers: &HeaderMap, destination: &str, operation: F) -> Response
where
    F: std::future::Future<Output = Result<(), String>>,
{
    if let Some(rejection) = reject_cross_site(headers) {
        return rejection;
    }
    match operation.await {
        Ok(()) => success_redirect(Locale::from_headers(headers), destination),
        Err(message) => (
            StatusCode::UNPROCESSABLE_ENTITY,
            Html(ui::render_mutation_error(
                Locale::from_headers(headers),
                &message,
            )),
        )
            .into_response(),
    }
}

/// Sends the browser to the reloaded page, the way `POST /login` does: an empty
/// 200 carrying `hx-redirect` alone.
///
/// Never a 303 with a `Location`. These forms are posted by htmx over XHR, and
/// the browser follows a 303 itself, transparently — htmx then sees a 200
/// holding the whole redirected page and swaps *that* into the form's target,
/// putting a second copy of the page inside the status line.
fn success_redirect(locale: Locale, destination: &str) -> Response {
    let Ok(destination) = HeaderValue::try_from(destination) else {
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            Html(ui::render_mutation_error(
                locale,
                &tr!(locale, "ui-err-invalid-redirect"),
            )),
        )
            .into_response();
    };
    let mut response = Html(String::new()).into_response();
    response.headers_mut().insert("hx-redirect", destination);
    response
}

pub(crate) fn load_error(headers: &HeaderMap, error: LoadError) -> Response {
    match error {
        LoadError::Unauthenticated => Redirect::to("/login").into_response(),
        LoadError::Forbidden => (
            StatusCode::FORBIDDEN,
            Html(ui::render_error(
                Locale::from_headers(headers),
                &tr!(
                    Locale::from_headers(headers),
                    "perm-forbidden"
                ),
            )),
        )
            .into_response(),
        LoadError::InvalidSelection(message) => {
            (
                StatusCode::BAD_REQUEST,
                Html(ui::render_error(Locale::from_headers(headers), &message)),
            )
                .into_response()
        }
        LoadError::Backend(message) => {
            (
                StatusCode::BAD_GATEWAY,
                Html(ui::render_error(Locale::from_headers(headers), &message)),
            )
                .into_response()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The browser follows a 3xx on an XHR by itself, so a redirect status here
    /// would hand htmx the whole reloaded page to swap into the small status
    /// line the form points at. The answer carries the destination in a header
    /// and nothing in the body.
    #[test]
    fn a_successful_form_redirects_by_header_and_returns_no_markup_to_swap() {
        let response =
            success_redirect(Locale::default(), "/permissions/users?updated=true");

        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(
            response.headers().get("hx-redirect").unwrap(),
            "/permissions/users?updated=true"
        );
        assert!(response.headers().get(axum::http::header::LOCATION).is_none());
    }
}
