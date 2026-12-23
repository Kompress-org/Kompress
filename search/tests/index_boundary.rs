//! The search crate through its public API only: rows written as typed
//! documents come back as typed candidates, and the caller decides which of
//! them are still valid.

use std::collections::{HashMap, HashSet};
use std::sync::Mutex;

use search::{
    Candidate, CandidateKey, CandidateValidator, ConstraintMode, IndexQuery, ProfileIndex,
    RowDocument, SavedVersion, SearchConstraint, SearchConstraintTarget, SearchError, VersionScope,
};

fn row(pairs: &[(&str, &str)]) -> HashMap<String, String> {
    pairs
        .iter()
        .map(|(column, value)| (column.to_string(), value.to_string()))
        .collect()
}

fn customers() -> ProfileIndex {
    let profile = ProfileIndex::in_memory().expect("in-memory index should open");
    let mut writer = profile.writer().expect("writer should open");
    let no_links = HashMap::new();
    for (row_id, revision, name) in [
        (1, 3, "Alice Example"),
        (2, 1, "Alicia Other"),
        (3, 1, "Bob"),
    ] {
        let values = row(&[("1", name), ("2", "Bratislava")]);
        writer
            .replace_current(
                "customers",
                row_id,
                Some(&RowDocument {
                    row_revision: revision,
                    values: &values,
                    link_ids: &no_links,
                }),
            )
            .expect("current row should index");
    }
    let old = row(&[("1", "Alice Former")]);
    writer
        .replace_saved_version(
            "customers",
            40,
            1,
            2,
            Some(&RowDocument {
                row_revision: 2,
                values: &old,
                link_ids: &no_links,
            }),
        )
        .expect("saved version should index");
    let linked = row(&[("1", "Invoice"), ("5", "Alice Example")]);
    writer
        .replace_current(
            "invoices",
            9,
            Some(&RowDocument {
                row_revision: 1,
                values: &linked,
                link_ids: &HashMap::from([("5".to_string(), "1".to_string())]),
            }),
        )
        .expect("linked row should index");
    writer.commit().expect("documents should commit");
    profile.reload().expect("reader should reload");
    profile
}

fn exact(column: &str, value: &str) -> SearchConstraint {
    SearchConstraint {
        targets: vec![SearchConstraintTarget {
            table_name: None,
            column: column.to_string(),
            query: value.to_string(),
        }],
        mode: ConstraintMode::Exact,
    }
}

/// Accepts only the keys it was given, each at its version, and records every
/// batch it checked.
struct Accepting {
    valid: HashMap<CandidateKey, i64>,
    checked: Mutex<Vec<usize>>,
}

impl CandidateValidator for Accepting {
    type Error = SearchError;

    async fn valid_versions(
        &self,
        candidates: &[Candidate],
    ) -> Result<HashMap<CandidateKey, i64>, SearchError> {
        self.checked.lock().unwrap().push(candidates.len());
        Ok(candidates
            .iter()
            .map(Candidate::key)
            .filter_map(|key| self.valid.get_key_value(&key))
            .map(|(key, version)| (key.clone(), *version))
            .collect())
    }
}

#[test]
fn typed_documents_come_back_as_typed_candidates() {
    let profile = customers();
    let constraints = [exact("1", "alice former")];
    let saved = profile
        .search(IndexQuery {
            constraints: &constraints,
            table_name: Some("customers"),
            version_scope: VersionScope::SavedVersions,
            ..IndexQuery::default()
        })
        .unwrap()
        .ranked_candidates()
        .unwrap();

    assert_eq!(saved.len(), 1);
    assert_eq!(saved[0].table_name, "customers");
    assert_eq!(saved[0].row_id, 1);
    assert_eq!(
        saved[0].saved_version,
        Some(SavedVersion {
            table_definition_id: 40,
            version: 2,
        })
    );

    let current = profile
        .search(IndexQuery {
            constraints: &constraints,
            table_name: Some("customers"),
            ..IndexQuery::default()
        })
        .unwrap()
        .ranked_candidates()
        .unwrap();
    assert!(current.is_empty());
}

#[test]
fn link_ids_match_exactly_while_text_matches_the_label() {
    let profile = customers();
    for (free_query, constraint, expected) in [
        ("", Some(exact("5", "1")), 1),
        ("", Some(exact("5", "alice example")), 0),
        ("Alice", None, 1),
    ] {
        let constraints = constraint.into_iter().collect::<Vec<_>>();
        let found = profile
            .search(IndexQuery {
                free_query,
                constraints: &constraints,
                table_name: Some("invoices"),
                ..IndexQuery::default()
            })
            .unwrap()
            .ranked_candidates()
            .unwrap();
        assert_eq!(found.len(), expected, "{free_query} {constraints:?}");
    }
}

#[test]
fn allowed_ids_and_table_filter_narrow_free_text() {
    let profile = customers();
    let allowed = HashSet::from([2]);
    let found = profile
        .search(IndexQuery {
            free_query: "Bratislava",
            table_name: Some("customers"),
            allowed_ids: Some(&allowed),
            ..IndexQuery::default()
        })
        .unwrap()
        .ranked_candidates()
        .unwrap();

    assert_eq!(found.iter().map(|hit| hit.row_id).collect::<Vec<_>>(), [2]);
}

#[test]
fn invalid_constraints_are_reported_as_invalid_queries() {
    let profile = customers();
    for constraint in [
        SearchConstraint {
            targets: Vec::new(),
            mode: ConstraintMode::Exact,
        },
        exact("1", "   "),
    ] {
        let constraints = [constraint];
        let error = profile
            .search(IndexQuery {
                constraints: &constraints,
                ..IndexQuery::default()
            })
            .err()
            .expect("query should be rejected");
        assert!(error.is_invalid_query(), "{error}");
    }
}

#[tokio::test]
async fn valid_page_skips_candidates_the_caller_rejects() {
    let profile = customers();
    let run = profile
        .search(IndexQuery {
            free_query: "Bratislava",
            table_name: Some("customers"),
            ..IndexQuery::default()
        })
        .unwrap();
    let ranked = run.ranked_candidates().unwrap();
    assert_eq!(ranked.len(), 3);
    // Row 1 changed since it was indexed: its revision no longer matches.
    let valid = ranked
        .iter()
        .filter(|candidate| candidate.row_id != 1)
        .map(|candidate| (candidate.key(), candidate.row_id * 10))
        .collect::<HashMap<_, _>>();
    assert!(valid.contains_key(&CandidateKey::Current {
        table_name: "customers".to_string(),
        row_id: 2,
        row_revision: 1,
    }));
    let validator = Accepting {
        valid,
        checked: Mutex::new(Vec::new()),
    };

    let page = run.valid_page(0, 1, &validator).await.unwrap();
    assert_eq!(page.len(), 1);
    assert_ne!(page[0].candidate.row_id, 1);

    let rest = run.valid_page(1, 5, &validator).await.unwrap();
    assert_eq!(rest.len(), 1);
    assert_ne!(rest[0].candidate.row_id, page[0].candidate.row_id);
    // Each one comes back at the version the caller confirmed it at.
    for valid in page.iter().chain(&rest) {
        assert_eq!(valid.version, valid.candidate.row_id * 10);
    }
    assert!(
        validator
            .checked
            .lock()
            .unwrap()
            .iter()
            .all(|batch| *batch <= 3)
    );
}

#[test]
fn candidates_of_a_profile_search_keep_their_own_table() {
    let profile = customers();
    for (free_query, expected) in [
        ("Alice", vec![("customers", 1), ("invoices", 9)]),
        ("Bratislava", vec![("customers", 1), ("customers", 2), ("customers", 3)]),
    ] {
        let found = profile
            .search(IndexQuery {
                free_query,
                ..IndexQuery::default()
            })
            .unwrap()
            .ranked_candidates()
            .unwrap();
        let mut rows = found
            .iter()
            .map(|hit| (hit.table_name.as_str(), hit.row_id))
            .collect::<Vec<_>>();
        rows.sort_unstable();

        assert_eq!(rows, expected, "{free_query}");
    }
}
