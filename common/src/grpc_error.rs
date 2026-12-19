pub const ERROR_REASON_METADATA_KEY: &str = "kompress-error-reason";
pub const AFFECTED_PROFILES_METADATA_KEY: &str = "kompress-affected-profiles";
pub const ACCOUNT_PATH_METADATA_KEY: &str = "kompress-account-path-bin";
pub const ACCOUNT_PREFIX_METADATA_KEY: &str = "kompress-account-prefix-bin";
pub const ACCOUNT_CURRENCY_METADATA_KEY: &str = "kompress-account-currency";
pub const ACCOUNT_FIELD_METADATA_KEY: &str = "kompress-account-field-bin";
pub const IMPORT_FAILED_ROW_INDEX_METADATA_KEY: &str = "kompress-import-failed-row-index";
pub const IMPORT_ROW_PROBLEM_METADATA_KEY: &str = "kompress-import-row-problem-bin";
pub const COMPUTED_VALUE_MISMATCH_REASON: &str = "computed-value-mismatch";
pub const ACCOUNT_NOT_FOUND_REASON: &str = "account-not-found";
pub const ROW_STALE_REASON: &str = "row-stale";
pub const ROW_ID_CONFLICT_REASON: &str = "row-id-conflict";
pub const VERSIONED_UPDATE_CONFIRMATION_REASON: &str = "versioned-update-confirmation";
pub const RATE_SELECTION_REQUIRED_REASON: &str = "rate-selection-required";

pub const RATE_DEPENDENCY_BLOCKER_KEY: &str = "kompress-rate-dependency-blocker-bin";
pub const NEGATIVE_BALANCE_BLOCKERS_KEY: &str = "kompress-negative-balance-blockers-bin";

pub fn with_rate_dependency_blocker(
    mut status: tonic::Status,
    blocker: &crate::proto::kompress::tables_data::RateDependencyBlocker,
) -> tonic::Status {
    let bytes = prost::Message::encode_to_vec(blocker);
    status.metadata_mut().insert_bin(
        RATE_DEPENDENCY_BLOCKER_KEY,
        tonic::metadata::MetadataValue::from_bytes(&bytes),
    );
    status
}

pub fn rate_dependency_blocker(
    status: &tonic::Status,
) -> Option<crate::proto::kompress::tables_data::RateDependencyBlocker> {
    let bytes = status.metadata().get_bin(RATE_DEPENDENCY_BLOCKER_KEY)?.to_bytes().ok()?;
    let blocker = <crate::proto::kompress::tables_data::RateDependencyBlocker as prost::Message>::decode(bytes.as_ref()).ok()?;
    (!blocker.table_name.trim().is_empty()).then_some(blocker)
}

pub fn with_negative_balance_blockers(
    mut status: tonic::Status,
    blockers: &crate::proto::kompress::table_definition::NegativeBalanceBlockers,
) -> tonic::Status {
    let bytes = prost::Message::encode_to_vec(blockers);
    status.metadata_mut().insert_bin(
        NEGATIVE_BALANCE_BLOCKERS_KEY,
        tonic::metadata::MetadataValue::from_bytes(&bytes),
    );
    status
}

pub fn negative_balance_blockers(
    status: &tonic::Status,
) -> Option<crate::proto::kompress::table_definition::NegativeBalanceBlockers> {
    let bytes = status.metadata().get_bin(NEGATIVE_BALANCE_BLOCKERS_KEY)?.to_bytes().ok()?;
    prost::Message::decode(bytes.as_ref()).ok()
}

/// Attaches a row problem to a failed import status.
pub fn with_import_row_problem(
    mut status: tonic::Status,
    problem: &crate::proto::kompress::tables_data::ImportRowProblem,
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
) -> Option<crate::proto::kompress::tables_data::ImportRowProblem> {
    let bytes = status
        .metadata()
        .get_bin(IMPORT_ROW_PROBLEM_METADATA_KEY)?
        .to_bytes()
        .ok()?;
    prost::Message::decode(bytes.as_ref()).ok()
}

#[cfg(test)]
#[test]
fn rate_dependency_metadata_preserves_aliases_and_rejects_missing_table() {
    use crate::proto::kompress::tables_data::RateDependencyBlocker;

    let status = tonic::Status::failed_precondition("review blocked");
    assert!(rate_dependency_blocker(&status).is_none());
    let blocker = RateDependencyBlocker {
        table_name: "Položky".into(),
        input_column: "Net in EUR".into(),
        calculation_column: "Commission".into(),
    };
    let status = with_rate_dependency_blocker(status, &blocker);
    assert_eq!(rate_dependency_blocker(&status), Some(blocker));
    let status = with_rate_dependency_blocker(status, &RateDependencyBlocker::default());
    assert!(rate_dependency_blocker(&status).is_none());
}
