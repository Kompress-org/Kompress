use axum::http::HeaderMap;

use crate::AppState;

use super::{
    super::common::loader::{LoadError, load_catalog},
    state::{DateFormat, ImportForm, ImportPageState, Step},
};

pub(crate) async fn load_page(
    state: AppState,
    headers: &HeaderMap,
    form: ImportForm,
    step: Step,
) -> Result<ImportPageState, LoadError> {
    let catalog = load_catalog(state, headers, crate::authz::IMPORT, None).await?;
    let date_formats = DateFormat::options(
        crate::i18n::Locale::from_headers(headers),
        form.date_format,
    );
    Ok(ImportPageState {
        nav: crate::ui::Nav::from_authorization(headers, "", &catalog.authorization),
        catalog,
        form,
        date_formats,
        step,
    })
}
