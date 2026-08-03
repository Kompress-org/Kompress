use axum::http::HeaderMap;

use crate::AppState;

use super::{super::common::loader::{LoadError, load_catalog}, state::ExportPageState};

pub(crate) async fn load_page(
    state: AppState,
    headers: &HeaderMap,
) -> Result<ExportPageState, LoadError> {
    Ok(ExportPageState {
        nav: crate::ui::Nav::new(headers, "admin"),
        catalog: load_catalog(state, headers).await?,
    })
}
