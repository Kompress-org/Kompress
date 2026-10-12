use axum::http::HeaderMap;

use crate::AppState;

use super::{
    super::common::loader::{LoadError, load_catalog},
    state::ExportPageState,
};

pub(crate) async fn load_page(
    state: AppState,
    headers: &HeaderMap,
) -> Result<ExportPageState, LoadError> {
    let catalog = load_catalog(state, headers, crate::authz::EXPORT, Some("read")).await?;
    Ok(ExportPageState {
        nav: crate::ui::Nav::from_authorization(headers, "", &catalog.authorization),
        catalog,
    })
}
