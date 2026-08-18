use askama::Template;

use crate::ui::{Alert, Nav, render};
use crate::{i18n::Locale, tr};

// `Step` is named by the step template's `{% match %}`, so it has to be in
// scope here — the derive expands into this module.
use super::state::{ImportPageState, Step};

/// GET /admin/import — the whole page, whichever step it is showing.
#[derive(Template)]
#[template(path = "pages/import_export/import/import.html")]
struct ImportPage<'a> {
    nav: Nav,
    page: &'a ImportPageState,
}

/// The step block on its own. Every button that advances or goes back swaps
/// this, so the form around it — and the file the user chose — stays put.
#[derive(Template)]
#[template(path = "pages/import_export/import/step.html")]
struct ImportStep<'a> {
    nav: Nav,
    page: &'a ImportPageState,
}

pub(crate) fn render_page(page: &ImportPageState) -> String {
    render(&ImportPage {
        nav: page.nav.clone(),
        page,
    })
}

pub(crate) fn render_step(page: &ImportPageState) -> String {
    render(&ImportStep {
        nav: page.nav.clone(),
        page,
    })
}

/// The #submission-status swaps.
pub(crate) fn render_error(locale: Locale, message: &str) -> String {
    render(&Alert::error(
        locale,
        &tr!(locale, "import-error-title"),
        message,
    ))
}

pub(crate) fn render_import_failure(
    locale: Locale,
    inserted: usize,
    prepared_rows: usize,
    csv_row: usize,
    backend_message: &str,
) -> String {
    let message_key = if inserted == 0 {
        "import-failure-no-rows-message"
    } else {
        "import-failure-message"
    };
    render(&Alert::error(
        locale,
        &tr!(locale, "import-error-title"),
        &tr!(
            locale,
            message_key,
            "inserted" => inserted as i64,
            "source_rows" => prepared_rows as i64,
            "row" => csv_row as i64,
            "error" => backend_message.to_string(),
        ),
    ))
}

pub(crate) fn render_success(
    locale: Locale,
    inserted: usize,
    prepared_rows: usize,
    table_name: &str,
) -> String {
    render(&Alert::success(
        locale,
        &tr!(locale, "import-success-title"),
        &tr!(
            locale,
            "import-success-message",
            "inserted" => inserted as i64,
            "source_rows" => prepared_rows as i64,
            "table" => table_name.to_string(),
        ),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::auth::AuthorizationSnapshot;
    use crate::pages::import_export::common::loader::{Catalog, Profile};

    use super::super::state::{
        DateFormat, ImportForm, MappingRow, MappingStep, PreviewStep, SourceOption,
    };

    fn strings(values: &[&str]) -> Vec<String> {
        values.iter().map(|value| value.to_string()).collect()
    }

    fn page(step: Step) -> ImportPageState {
        let authorization = AuthorizationSnapshot {
            role: "bookkeeper".to_string(),
            permissions: Vec::new(),
        };
        ImportPageState {
            nav: Nav::from_authorization(&axum::http::HeaderMap::new(), "", &authorization),
            catalog: Catalog {
                profiles: vec![Profile {
                    name: "acme".to_string(),
                    label: "acme".to_string(),
                    tables: strings(&["customers"]),
                }],
                authorization,
            },
            form: ImportForm {
                profile_name: "acme".to_string(),
                table_name: "customers".to_string(),
                csv_data: "\"hl\",\"he\"\n\"value-a\",\"value-b\"\n".to_string(),
                date_format: DateFormat::YearMonthDayFourDigit,
                destination: strings(&["id:42", "id:57"]),
                source_position: strings(&["1", "2"]),
            },
            date_formats: DateFormat::options(
                Locale::English,
                DateFormat::YearMonthDayFourDigit,
            ),
            step,
        }
    }

    fn mapping() -> Step {
        Step::Mapping(MappingStep {
            table_name: "customers".to_string(),
            rows: vec![
                MappingRow {
                    key: "id:42".to_string(),
                    name: "a".to_string(),
                    required: true,
                    example: "value-a".to_string(),
                    chosen: "1".to_string(),
                },
                MappingRow {
                    key: "id:57".to_string(),
                    name: "b".to_string(),
                    required: false,
                    example: String::new(),
                    chosen: String::new(),
                },
            ],
            sources: vec![
                SourceOption {
                    position: 1,
                    name: "hl".to_string(),
                    label: "hl — position 1".to_string(),
                    example: "value-a".to_string(),
                },
                SourceOption {
                    position: 2,
                    name: "he".to_string(),
                    label: "he — position 2".to_string(),
                    example: "value-b".to_string(),
                },
            ],
            source_rows: 1,
            mapped: 1,
            attention: 1,
        })
    }

    /// The first step stays focused on the destination and file. The first-row
    /// question comes after parsing, where the page can show the real values.
    #[test]
    fn the_first_step_asks_for_a_table_and_a_file() {
        let html = render_page(&page(Step::Source));

        assert!(html.contains(r#"action="/admin/import""#), "{html}");
        assert!(html.contains(r#"name="table_name""#), "{html}");
        assert!(html.contains(r#"name="csv_data""#), "{html}");
        assert!(html.contains(r#"name="date_format""#), "{html}");
        for value in ["yy-mm-dd", "dd-mm-yy", "yyyy-mm-dd", "dd-mm-yyyy"] {
            assert!(html.contains(&format!(r#"value="{value}""#)), "{html}");
        }
        assert!(html.contains(r#"value="yyyy-mm-dd" selected"#), "{html}");
        assert!(!html.contains(r#"name="header_mode""#), "{html}");
    }

    #[test]
    fn selected_date_format_is_carried_through_later_steps() {
        let mut page = page(mapping());
        page.form.date_format = DateFormat::DayMonthYearTwoDigit;
        let html = render_step(&page);

        assert!(
            html.contains(r#"name="date_format" value="dd-mm-yy""#),
            "{html}"
        );
    }

    /// The table columns stay fixed while parsed CSV columns can be connected
    /// to them or deliberately left unused.
    #[test]
    fn the_mapping_step_reviews_every_source_column_once() {
        let html = render_step(&page(mapping()));

        assert_eq!(html.matches(r#"name="source_position""#).count(), 2);
        assert_eq!(html.matches(r#"name="destination""#).count(), 2);
        assert!(html.contains("CSV columns found"), "{html}");
        assert!(html.contains("Original table columns"), "{html}");
        assert!(html.contains(r#"data-source-position="1""#), "{html}");
        assert!(html.contains("value-a"), "{html}");
        assert!(html.contains(r#"name="destination" value="id:42""#), "{html}");
        assert!(html.contains(r#"<option value="1" data-example="value-a" selected>"#), "{html}");
        assert!(html.contains(">Not mapped — leave empty</option>"), "{html}");
    }

    /// The two sides are two lists, not one zipped table: a source chip carries
    /// only its own position, and a destination row only its own key. Nothing
    /// in the markup pairs the two by their displayed order.
    #[test]
    fn the_mapping_step_keeps_the_two_sides_apart() {
        let html = render_step(&page(mapping()));

        assert_eq!(html.matches(r#"class="source-chip""#).count(), 2);
        assert_eq!(html.matches("data-map-target").count(), 2);
        // A destination names itself, so the palette can say where a column went.
        assert!(html.contains(r#"data-destination-name="a""#), "{html}");
    }

    /// Moving a batch is the point of the step, so both ways of doing it are on
    /// the page: the whole file at once, and a selection placed by hand.
    #[test]
    fn the_mapping_step_offers_the_batch_actions() {
        let html = render_step(&page(mapping()));

        assert!(html.contains("data-map-in-order"), "{html}");
        assert!(html.contains("data-clear-all-mappings"), "{html}");
        assert!(html.contains("data-select-all-sources"), "{html}");
        assert!(html.contains(r#"draggable="true""#), "{html}");
    }

    /// The destination travels as its stable identity, never as its name, so a
    /// rename between the mapping and the import moves with the column.
    #[test]
    fn a_destination_is_carried_as_its_identity() {
        let html = render_step(&page(mapping()));

        assert!(html.contains(r#"name="destination" value="id:42""#), "{html}");
        assert!(!html.contains(r#"name="destination" value="a""#), "{html}");
    }

    /// The preview shows the values under the columns they will be written to,
    /// says what is being left out, and offers both exits.
    #[test]
    fn the_preview_shows_the_prepared_import_and_both_ways_out() {
        let html = render_step(&page(Step::Preview(PreviewStep {
            table_name: "customers".to_string(),
            columns: strings(&["a", "b", "c", "note", "number"]),
            rows: vec![strings(&["value-a", "value-b", "value-c", "", ""])],
            hidden_rows: 3,
            source_rows: 4,
            ignored: strings(&["1 \u{2014} position 1", "aa \u{2014} position 6"]),
            empty: strings(&["note", "number"]),
            missing_required: strings(&["number"]),
            csv: "\"a\",\"b\",\"c\",\"note\",\"number\"\n".to_string(),
        })));

        assert!(html.contains("<th>a</th>"), "{html}");
        assert!(html.contains("<td>value-a</td>"), "{html}");
        assert!(html.contains("aa \u{2014} position 6"), "{html}");
        assert!(html.contains("number"), "{html}");
        assert!(html.contains(r#"hx-post="/admin/import""#), "{html}");
        assert!(
            html.contains(r#"formaction="/admin/import/prepared.csv""#),
            "{html}"
        );
        assert!(html.contains("&#34;a&#34;,&#34;b&#34;,&#34;c&#34;"), "{html}");
        // The mapping travels with it, so the download and the import prepare
        // the identical file.
        assert!(html.contains(r#"name="destination" value="id:42""#), "{html}");
        assert!(html.contains(r#"name="source_position" value="1""#), "{html}");
    }

    #[test]
    fn an_import_failure_explains_partial_progress_and_the_backend_error() {
        let html = render_import_failure(
            Locale::English,
            599,
            1_200,
            601,
            "Internal server error (reference: example-id)",
        );

        assert!(html.contains("Imported 599 of 1200 rows"), "{html}");
        assert!(html.contains("CSV row 601 failed"), "{html}");
        assert!(html.contains("reference: example-id"), "{html}");
        assert!(html.contains("Rows already imported remain"), "{html}");
    }

    #[test]
    fn a_first_row_failure_does_not_claim_that_rows_remain() {
        let html = render_import_failure(Locale::English, 0, 20, 2, "Invalid value");

        assert!(html.contains("Nothing was imported"), "{html}");
        assert!(!html.contains("already imported remain"), "{html}");
    }
}
