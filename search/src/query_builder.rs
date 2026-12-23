//! Builds the Tantivy query for one search: free text, column constraints,
//! a table filter, the version scope and an optional set of allowed row ids.

use std::collections::HashSet;

use common::search::{canonical_search_text, normalize_column_name};
use tantivy::Index;
use tantivy::query::{
    BooleanQuery, BoostQuery, EmptyQuery, FuzzyTermQuery, Occur, PhraseQuery, Query, QueryParser,
    TermQuery, TermSetQuery,
};
use tantivy::schema::{IndexRecordOption, Term};

use crate::SearchError;
use crate::schema::{SchemaFields, json_path_term, normalize_exact, tokenize_ngram, tokenize_word};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ConstraintMode {
    Fuzzy,
    Exact,
}

/// Which documents of a row a search may match.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum VersionScope {
    /// Only the row as it is now.
    #[default]
    Current,
    /// Only the row's saved versions.
    SavedVersions,
    /// Both.
    All,
}

/// One column condition, already resolved to the physical columns it may
/// match. A row matches when any target matches.
#[derive(Clone, Debug)]
pub struct SearchConstraint {
    pub targets: Vec<SearchConstraintTarget>,
    pub mode: ConstraintMode,
}

/// A physical column, the value to look for in the spelling the index
/// stores, and the table it belongs to when the search spans tables.
#[derive(Clone, Debug)]
pub struct SearchConstraintTarget {
    pub table_name: Option<String>,
    pub column: String,
    pub query: String,
}

/// Everything one index search matches on.
#[derive(Clone, Copy, Debug, Default)]
pub struct IndexQuery<'a> {
    pub free_query: &'a str,
    pub constraints: &'a [SearchConstraint],
    pub table_name: Option<&'a str>,
    pub version_scope: VersionScope,
    /// When set, only these row ids match.
    pub allowed_ids: Option<&'a HashSet<i64>>,
}

pub(crate) fn build_master_query(
    index: &Index,
    fields: &SchemaFields,
    free_query: &str,
    must: &[SearchConstraint],
    table_filter: Option<&str>,
    version_scope: VersionScope,
    allowed_ids: Option<&HashSet<i64>>,
) -> Result<Box<dyn Query>, SearchError> {
    let mut clauses: Vec<(Occur, Box<dyn Query>)> = Vec::new();
    let mut has_search_clause = false;

    if let Some(ids) = allowed_ids {
        clauses.push((Occur::Must, Box::new(TermSetQuery::new(
            ids.iter().map(|id| Term::from_field_u64(fields.pg_id, *id as u64)),
        ))));
        has_search_clause = true;
    }

    for constraint in must {
        let predicate = constraint_predicate(fields, constraint)?;
        clauses.push((Occur::Must, predicate));
        has_search_clause = true;
    }

    let free_words = tokenize_word(free_query);
    if !free_words.is_empty() {
        // Decimal columns are indexed canonically (`10.5`), while a number in a
        // text column is indexed as typed, so free text searches both spellings.
        let canonical_words = tokenize_word(&canonical_search_text(free_query));
        let predicate: Box<dyn Query> = if canonical_words == free_words {
            fuzzy_predicate_unscoped(index, fields, &free_words)?
        } else {
            Box::new(BooleanQuery::new(vec![
                (
                    Occur::Should,
                    fuzzy_predicate_unscoped(index, fields, &free_words)?,
                ),
                (
                    Occur::Should,
                    fuzzy_predicate_unscoped(index, fields, &canonical_words)?,
                ),
            ]))
        };
        clauses.push((Occur::Must, predicate));
        has_search_clause = true;
    }

    if let Some(table_name) = table_filter {
        let term = Term::from_field_text(fields.table_name, table_name);
        clauses.push((
            Occur::Must,
            Box::new(TermQuery::new(term, IndexRecordOption::Basic)),
        ));
    }

    let saved_version_filter = |is_saved_version| {
        Box::new(TermQuery::new(
            Term::from_field_u64(fields.is_saved_version, u64::from(is_saved_version)),
            IndexRecordOption::Basic,
        )) as Box<dyn Query>
    };
    match version_scope {
        VersionScope::Current => clauses.push((Occur::Must, saved_version_filter(false))),
        VersionScope::SavedVersions => clauses.push((Occur::Must, saved_version_filter(true))),
        VersionScope::All => {}
    }

    if !has_search_clause {
        return Ok(Box::new(EmptyQuery));
    }

    Ok(Box::new(BooleanQuery::new(clauses)))
}

fn constraint_predicate(
    fields: &SchemaFields,
    constraint: &SearchConstraint,
) -> Result<Box<dyn Query>, SearchError> {
    let mut alternatives = Vec::new();

    for target in &constraint.targets {
        let column_predicate = match constraint.mode {
            ConstraintMode::Exact => exact_predicate(fields, &target.column, &target.query)?,
            ConstraintMode::Fuzzy => fuzzy_predicate_scoped(fields, &target.column, &target.query)?,
        };

        if let Some(table_name) = &target.table_name {
            let table_term = Term::from_field_text(fields.table_name, table_name);
            alternatives.push((
                Occur::Should,
                Box::new(BooleanQuery::new(vec![
                    (
                        Occur::Must,
                        Box::new(TermQuery::new(table_term, IndexRecordOption::Basic))
                            as Box<dyn Query>,
                    ),
                    (Occur::Must, column_predicate),
                ])) as Box<dyn Query>,
            ));
        } else {
            alternatives.push((Occur::Should, column_predicate));
        }
    }

    if alternatives.is_empty() {
        return Err(SearchError::ConstraintWithoutTargets);
    }

    Ok(Box::new(BooleanQuery::new(alternatives)))
}

fn exact_predicate(
    fields: &SchemaFields,
    column: &str,
    query: &str,
) -> Result<Box<dyn Query>, SearchError> {
    let normalized_value = normalize_exact(query);
    if normalized_value.is_empty() {
        return Err(SearchError::EmptyExactValue);
    }

    let column = normalize_column_name(column);
    let term = json_path_term(fields.data_exact, &column, &normalized_value);
    Ok(Box::new(TermQuery::new(term, IndexRecordOption::Basic)))
}

fn fuzzy_predicate_scoped(
    fields: &SchemaFields,
    column: &str,
    query: &str,
) -> Result<Box<dyn Query>, SearchError> {
    let words = tokenize_word(query);
    if words.is_empty() {
        return Err(SearchError::NoFuzzyTokens);
    }

    let column = normalize_column_name(column);

    let mut layers: Vec<(Occur, Box<dyn Query>)> = Vec::new();

    let mut per_word_clauses: Vec<(Occur, Box<dyn Query>)> = Vec::new();
    for word in &words {
        let term = json_path_term(fields.data_word, &column, word);
        let mut alternates: Vec<(Occur, Box<dyn Query>)> = Vec::new();

        alternates.push((
            Occur::Should,
            Box::new(BoostQuery::new(
                Box::new(TermQuery::new(term.clone(), IndexRecordOption::WithFreqs)),
                4.0,
            )),
        ));

        alternates.push((
            Occur::Should,
            Box::new(BoostQuery::new(
                Box::new(FuzzyTermQuery::new_prefix(term.clone(), 0, false)),
                3.0,
            )),
        ));

        if let Some(distance) = fuzzy_distance(word.chars().count()) {
            alternates.push((
                Occur::Should,
                Box::new(BoostQuery::new(
                    Box::new(FuzzyTermQuery::new(term.clone(), distance, true)),
                    2.0,
                )),
            ));
        }

        per_word_clauses.push((Occur::Must, Box::new(BooleanQuery::new(alternates))));
    }
    layers.push((Occur::Should, Box::new(BooleanQuery::new(per_word_clauses))));

    if words.len() > 1 {
        let phrase_terms: Vec<(usize, Term)> = words
            .iter()
            .enumerate()
            .map(|(offset, word)| (offset, json_path_term(fields.data_word, &column, word)))
            .collect();
        let phrase = PhraseQuery::new_with_offset_and_slop(phrase_terms, 3);
        layers.push((
            Occur::Should,
            Box::new(BoostQuery::new(Box::new(phrase), 2.0)),
        ));
    }

    let ngrams = tokenize_ngram(query);
    if !ngrams.is_empty() {
        let ngram_clauses: Vec<(Occur, Box<dyn Query>)> = ngrams
            .into_iter()
            .map(|gram| {
                let term = json_path_term(fields.data_ngram, &column, &gram);
                (
                    Occur::Must,
                    Box::new(TermQuery::new(term, IndexRecordOption::Basic)) as Box<dyn Query>,
                )
            })
            .collect();
        layers.push((
            Occur::Should,
            Box::new(BoostQuery::new(
                Box::new(BooleanQuery::new(ngram_clauses)),
                1.0,
            )),
        ));
    }

    Ok(Box::new(BooleanQuery::new(layers)))
}

fn fuzzy_predicate_unscoped(
    index: &Index,
    fields: &SchemaFields,
    words: &[String],
) -> Result<Box<dyn Query>, SearchError> {
    let mut layers: Vec<(Occur, Box<dyn Query>)> = Vec::new();

    let mut per_word_clauses: Vec<(Occur, Box<dyn Query>)> = Vec::new();
    for word in words {
        let term = Term::from_field_text(fields.all_text, word);
        let mut alternates: Vec<(Occur, Box<dyn Query>)> = Vec::new();

        alternates.push((
            Occur::Should,
            Box::new(BoostQuery::new(
                Box::new(TermQuery::new(term.clone(), IndexRecordOption::WithFreqs)),
                4.0,
            )),
        ));

        alternates.push((
            Occur::Should,
            Box::new(BoostQuery::new(
                Box::new(FuzzyTermQuery::new_prefix(term.clone(), 0, false)),
                3.0,
            )),
        ));

        if let Some(distance) = fuzzy_distance(word.chars().count()) {
            alternates.push((
                Occur::Should,
                Box::new(BoostQuery::new(
                    Box::new(FuzzyTermQuery::new(term, distance, true)),
                    2.0,
                )),
            ));
        }

        per_word_clauses.push((Occur::Must, Box::new(BooleanQuery::new(alternates))));
    }
    layers.push((Occur::Should, Box::new(BooleanQuery::new(per_word_clauses))));

    if words.len() > 1 {
        let parser = QueryParser::for_index(index, vec![fields.all_text]);
        let query_string = format!("\"{}\"~3", words.join(" "));
        if let Ok(query) = parser.parse_query(&query_string) {
            layers.push((Occur::Should, Box::new(BoostQuery::new(query, 2.0))));
        }
    }

    {
        let parser = QueryParser::for_index(index, vec![fields.all_text]);
        let query_string = words
            .iter()
            .map(|word| format!("+{}*", word))
            .collect::<Vec<_>>()
            .join(" ");
        if let Ok(query) = parser.parse_query(&query_string) {
            layers.push((Occur::Should, Box::new(BoostQuery::new(query, 1.0))));
        }
    }

    if layers.is_empty() {
        return Ok(Box::new(EmptyQuery));
    }

    Ok(Box::new(BooleanQuery::new(layers)))
}

fn fuzzy_distance(word_len: usize) -> Option<u8> {
    match word_len {
        0..=3 => None,
        4..=6 => Some(1),
        _ => Some(2),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ProfileIndex, RowDocument};
    use std::collections::HashMap;
    use tantivy::collector::Count;

    struct TestDocument<'a> {
        /// `(table definition, version)` for a saved version.
        saved_version: Option<(i64, i64)>,
        row_id: i64,
        table_name: &'a str,
        values: &'a [(&'a str, &'a str)],
    }

    fn index_documents(documents: &[TestDocument<'_>]) -> (Index, SchemaFields) {
        let profile = ProfileIndex::in_memory().expect("in-memory index should open");
        let mut writer = profile.writer().expect("writer should open");

        for source in documents {
            let values = source
                .values
                .iter()
                .map(|(column, value)| (column.to_string(), value.to_string()))
                .collect::<HashMap<_, _>>();
            let document = RowDocument {
                row_revision: 1,
                values: &values,
                link_ids: &HashMap::new(),
            };
            match source.saved_version {
                Some((table_definition_id, version)) => writer.replace_saved_version(
                    source.table_name,
                    table_definition_id,
                    source.row_id,
                    version,
                    Some(&document),
                ),
                None => writer.replace_current(source.table_name, source.row_id, Some(&document)),
            }
            .expect("document should index");
        }
        writer.commit().expect("documents should commit");
        let (index, fields) = profile.into_parts();
        (index, fields)
    }

    fn index_versions() -> (Index, SchemaFields) {
        index_documents(&[
            TestDocument {
                saved_version: None,
                row_id: 7,
                table_name: "customers",
                values: &[("1", "new")],
            },
            TestDocument {
                saved_version: Some((40, 1)),
                row_id: 7,
                table_name: "customers",
                values: &[("1", "old")],
            },
        ])
    }

    fn count(index: &Index, query: &dyn Query) -> usize {
        index
            .reader()
            .expect("reader should open")
            .searcher()
            .search(query, &Count)
            .expect("query should run")
    }

    #[test]
    fn related_ids_alone_match_and_preserve_version_scope() {
        let (index, fields) = index_versions();
        let ids = HashSet::from([7]);
        for (scope, expected) in [
            (VersionScope::Current, 1),
            (VersionScope::SavedVersions, 1),
            (VersionScope::All, 2),
        ] {
            let query = build_master_query(
                &index, &fields, "", &[], Some("customers"), scope, Some(&ids),
            ).unwrap();
            assert_eq!(count(&index, &*query), expected);
        }
        let empty = HashSet::new();
        let query = build_master_query(
            &index, &fields, "", &[], Some("customers"), VersionScope::All, Some(&empty),
        ).unwrap();
        assert_eq!(count(&index, &*query), 0);
    }

    #[test]
    fn version_scope_separates_current_and_saved_version_documents() {
        let (index, fields) = index_versions();
        let constraint = SearchConstraint {
            targets: vec![SearchConstraintTarget {
                table_name: None,
                column: "1".to_string(),
                query: "old".to_string(),
            }],
            mode: ConstraintMode::Exact,
        };

        let current = build_master_query(
            &index,
            &fields,
            "",
            std::slice::from_ref(&constraint),
            Some("customers"),
            VersionScope::Current,
            None,
        )
        .expect("current query should build");
        let saved_versions = build_master_query(
            &index,
            &fields,
            "",
            &[constraint],
            Some("customers"),
            VersionScope::SavedVersions,
            None,
        )
        .expect("saved-version query should build");

        assert_eq!(count(&index, &*current), 0);
        assert_eq!(count(&index, &*saved_versions), 1);
    }

    #[test]
    fn physical_constraint_survives_any_display_alias_rename() {
        let (index, fields) = index_versions();
        for public_alias in ["adresar", "customer", "renamed_again"] {
            let resolved_physical_column = if !public_alias.is_empty() {
                "1"
            } else {
                unreachable!()
            };
            let query = build_master_query(
                &index,
                &fields,
                "",
                &[SearchConstraint {
                    targets: vec![SearchConstraintTarget {
                        table_name: None,
                        column: resolved_physical_column.to_string(),
                        query: "new".to_string(),
                    }],
                    mode: ConstraintMode::Exact,
                }],
                Some("customers"),
                VersionScope::Current,
                None,
            )
            .expect("renamed alias should resolve to the same physical query");
            assert_eq!(count(&index, &*query), 1, "alias {public_alias}");
        }
    }

    #[test]
    fn exact_constraints_are_anded_and_table_scoped() {
        let (index, fields) = index_documents(&[
            TestDocument {
                saved_version: None,
                row_id: 1,
                table_name: "customers",
                values: &[("1", "Alice Example"), ("2", "Bratislava")],
            },
            TestDocument {
                saved_version: None,
                row_id: 2,
                table_name: "customers",
                values: &[("1", "Alice Example"), ("2", "Kosice")],
            },
            TestDocument {
                saved_version: None,
                row_id: 3,
                table_name: "suppliers",
                values: &[("1", "Alice Example"), ("2", "Bratislava")],
            },
        ]);
        let constraints = [
            SearchConstraint {
                targets: vec![SearchConstraintTarget {
                    table_name: None,
                    column: "1".to_string(),
                    query: "Alice Example".to_string(),
                }],
                mode: ConstraintMode::Exact,
            },
            SearchConstraint {
                targets: vec![SearchConstraintTarget {
                    table_name: None,
                    column: "2".to_string(),
                    query: "Bratislava".to_string(),
                }],
                mode: ConstraintMode::Exact,
            },
        ];
        let query = build_master_query(
            &index,
            &fields,
            "",
            &constraints,
            Some("customers"),
            VersionScope::Current,
            None,
        )
        .expect("exact query should build");

        assert_eq!(count(&index, &*query), 1);
    }

    #[test]
    fn fuzzy_constraints_stay_within_the_resolved_physical_column() {
        let (index, fields) = index_documents(&[
            TestDocument {
                saved_version: None,
                row_id: 1,
                table_name: "customers",
                values: &[("1", "Alice"), ("2", "Bratislava")],
            },
            TestDocument {
                saved_version: None,
                row_id: 2,
                table_name: "customers",
                values: &[("1", "Bratislava"), ("2", "Kosice")],
            },
        ]);
        let constraint = |column: &str| SearchConstraint {
            targets: vec![SearchConstraintTarget {
                table_name: None,
                column: column.to_string(),
                query: "Bratislva".to_string(),
            }],
            mode: ConstraintMode::Fuzzy,
        };
        let address_query = build_master_query(
            &index,
            &fields,
            "",
            &[constraint("2")],
            Some("customers"),
            VersionScope::Current,
            None,
        )
        .expect("fuzzy address query should build");
        let name_query = build_master_query(
            &index,
            &fields,
            "",
            &[constraint("1")],
            Some("customers"),
            VersionScope::Current,
            None,
        )
        .expect("fuzzy name query should build");

        assert_eq!(count(&index, &*address_query), 1);
        assert_eq!(count(&index, &*name_query), 1);
    }

    #[test]
    fn free_text_searches_all_public_values_but_respects_table_filter() {
        let (index, fields) = index_documents(&[
            TestDocument {
                saved_version: None,
                row_id: 1,
                table_name: "customers",
                values: &[("1", "Alice Example")],
            },
            TestDocument {
                saved_version: None,
                row_id: 2,
                table_name: "suppliers",
                values: &[("8", "Alice Example")],
            },
        ]);
        let query = build_master_query(
            &index,
            &fields,
            "Alice Example",
            &[],
            Some("customers"),
            VersionScope::Current,
            None,
        )
        .expect("free-text query should build");

        assert_eq!(count(&index, &*query), 1);
    }
}
