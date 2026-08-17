use axum::http::HeaderMap;

use crate::AppState;

use super::{
    super::common::loader::{LoadError, load_catalog},
    state::{ImportForm, ImportPageState, Step},
};

pub(crate) async fn load_page(
    state: AppState,
    headers: &HeaderMap,
    form: ImportForm,
    step: Step,
) -> Result<ImportPageState, LoadError> {
    let catalog = load_catalog(state, headers, crate::authz::IMPORT, "insert").await?;
    Ok(ImportPageState {
        nav: crate::ui::Nav::from_authorization(headers, "", &catalog.authorization),
        catalog,
        form,
        step,
    })
}
