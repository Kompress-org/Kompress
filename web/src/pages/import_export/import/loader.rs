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
    Ok(ImportPageState {
        nav: crate::ui::Nav::new(headers, "admin"),
        catalog: load_catalog(state, headers).await?,
        form,
        error,
    })
}
