//! The search crate through its public API only: rows written as typed
//! documents come back as typed candidates, and the caller decides which of
//! them are still valid.

use std::collections::{HashMap, HashSet};
use std::sync::Mutex;

use search::{
    Candidate, CandidateKey, CandidateValidator, ConstraintMode, IndexQuery, ProfileIndex,
    ProfileIndexWriter, RowDocument, SearchConstraint, SearchConstraintTarget, SearchError,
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

struct Accepting {
    valid: HashSet<CandidateKey>,
    checked: Mutex<Vec<usize>>,
}

impl CandidateValidator for Accepting {
    type Error = SearchError;

    async fn valid_keys(
        &self,
        candidates: &[Candidate],
    ) -> Result<HashSet<CandidateKey>, SearchError> {
        self.checked.lock().unwrap().push(candidates.len());
        Ok(candidates
            .iter()
            .map(Candidate::key)
            .filter(|key| self.valid.contains(key))
            .collect())
    }
}

#[test]
fn current_search_excludes_values_absent_from_current_records() {
    let profile = customers();
    let constraints = [exact("1", "alice former")];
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
        .map(Candidate::key)
        .collect::<HashSet<_>>();
    assert!(valid.contains(&CandidateKey {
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
    assert_ne!(page[0].row_id, 1);

    let rest = run.valid_page(1, 5, &validator).await.unwrap();
    assert_eq!(rest.len(), 1);
    assert_ne!(rest[0].row_id, page[0].row_id);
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

#[test]
fn an_index_on_disk_is_complete_after_reopening() {
    let directory = tempfile::tempdir().expect("temporary directory should open");
    let no_links = HashMap::new();
    let mut writer =
        ProfileIndexWriter::create_at(directory.path()).expect("index should be created");
    // One segment per commit, with a replaced and a deleted row among them.
    for (row_id, revision, name) in [
        (1, 1, "Alica Novotná"),
        (2, 1, "Boris Kováč"),
        (3, 1, "Cyril Horský"),
        (1, 2, "Alica Šťastná"),
    ] {
        let values = row(&[("1", name), ("2", "Nové Zámky")]);
        let document = RowDocument {
            row_revision: revision,
            values: &values,
            link_ids: &no_links,
        };
        writer
            .replace_current("customers", row_id, Some(&document))
            .expect("row should index");
        writer.commit().expect("row should commit");
    }
    writer.delete_current("customers", 2);
    writer.commit().expect("deletion should commit");
    writer.finish().expect("merges should finish");

    let profile = ProfileIndex::open(directory.path()).expect("index should reopen");
    for (free_query, expected) in [
        ("stastna", vec![(1, 2)]),
        ("Novotná", vec![]),
        ("Kovac", vec![]),
        ("nove zamky", vec![(1, 2), (3, 1)]),
    ] {
        let mut found = profile
            .search(IndexQuery {
                free_query,
                table_name: Some("customers"),
                ..IndexQuery::default()
            })
            .unwrap()
            .ranked_candidates()
            .unwrap()
            .iter()
            .map(|hit| (hit.row_id, hit.row_revision))
            .collect::<Vec<_>>();
        found.sort_unstable();
        assert_eq!(found, expected, "{free_query}");
    }
}
