pub const ERROR_REASON_METADATA_KEY: &str = "komp-ac-error-reason";
pub const AFFECTED_PROFILES_METADATA_KEY: &str = "komp-ac-affected-profiles";
pub const ACCOUNT_PATH_METADATA_KEY: &str = "komp-ac-account-path-bin";
pub const ACCOUNT_PREFIX_METADATA_KEY: &str = "komp-ac-account-prefix-bin";
pub const ACCOUNT_CURRENCY_METADATA_KEY: &str = "komp-ac-account-currency";
pub const ACCOUNT_FIELD_METADATA_KEY: &str = "komp-ac-account-field-bin";
pub const IMPORT_FAILED_ROW_INDEX_METADATA_KEY: &str = "komp-ac-import-failed-row-index";
pub const IMPORT_ROW_PROBLEM_METADATA_KEY: &str = "komp-ac-import-row-problem-bin";
pub const COMPUTED_VALUE_MISMATCH_REASON: &str = "computed-value-mismatch";
pub const ACCOUNT_NOT_FOUND_REASON: &str = "account-not-found";
pub const ROW_STALE_REASON: &str = "row-stale";
pub const ROW_ID_CONFLICT_REASON: &str = "row-id-conflict";
pub const VERSIONED_UPDATE_CONFIRMATION_REASON: &str = "versioned-update-confirmation";
pub const RATE_SELECTION_REQUIRED_REASON: &str = "rate-selection-required";

/// Attaches a row problem to a failed import status.
pub fn with_import_row_problem(
    mut status: tonic::Status,
    problem: &crate::proto::komp_ac::tables_data::ImportRowProblem,
) -> tonic::Status {
    let bytes = prost::Message::encode_to_vec(problem);
    status.metadata_mut().insert_bin(
        IMPORT_ROW_PROBLEM_METADATA_KEY,
        tonic::metadata::MetadataValue::from_bytes(&bytes),
    );
    status
}

/// Reads the row problem a failed import status carries, if any.
pub fn import_row_problem(
    status: &tonic::Status,
) -> Option<crate::proto::komp_ac::tables_data::ImportRowProblem> {
    let bytes = status
        .metadata()
        .get_bin(IMPORT_ROW_PROBLEM_METADATA_KEY)?
        .to_bytes()
        .ok()?;
    prost::Message::decode(bytes.as_ref()).ok()
}
