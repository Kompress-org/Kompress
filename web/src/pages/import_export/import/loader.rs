use axum::http::HeaderMap;

use crate::AppState;

use super::{
    super::common::loader::{LoadError, load_catalog},
    state::{ImportForm, ImportPageState},
};

pub(crate) async fn load_page(
    state: AppState,
    headers: &HeaderMap,
    form: ImportForm,
    error: Option<String>,
) -> Result<ImportPageState, LoadError> {
    let catalog = load_catalog(state, headers, "insert").await?;
    Ok(ImportPageState {
        nav: crate::ui::Nav::new(headers, "").with_authorization(&catalog.authorization),
        catalog,
        form,
        error,
    })
}
