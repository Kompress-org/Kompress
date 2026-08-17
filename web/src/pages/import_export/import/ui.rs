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
        ImportForm, MappingRow, MappingStep, PreviewStep, TemplateRow, TemplateStep,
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
                source_mode: "header".to_string(),
                csv_data: "\"Company\"\n\"Acme\"\n".to_string(),
                mapping: strings(&["name"]),
                ..ImportForm::default()
            },
            step,
        }
    }

    /// The first step asks where the data goes and how the source is laid out,
    /// and asks the second question outright — the page never decides for
    /// itself whether the first row is a header.
    #[test]
    fn the_first_step_asks_how_the_source_is_laid_out() {
        let html = render_page(&page(Step::Source));

        for mode in ["header", "data", "template"] {
            assert!(
                html.contains(&format!(r#"name="source_mode" value="{mode}""#)),
                "{html}"
            );
        }
        assert!(html.contains(r#"name="table_name""#), "{html}");
        assert!(html.contains(r#"name="csv_data""#), "{html}");
    }

    /// The mapping step is one picker per source position, and every picker
    /// offers Ignore alongside the table's own columns. The source's own name
    /// is shown next to it and is not what any option is built from.
    #[test]
    fn the_mapping_step_offers_a_destination_for_every_position() {
        let html = render_step(&page(Step::Mapping(MappingStep {
            table_name: "customers".to_string(),
            columns: strings(&["name", "company_number"]),
            rows: vec![
                MappingRow {
                    position: 1,
                    source_name: Some("Company".to_string()),
                    example: "Acme".to_string(),
                    target: "name".to_string(),
                },
                MappingRow {
                    position: 2,
                    source_name: Some("Internal note".to_string()),
                    example: "old customer".to_string(),
                    target: String::new(),
                },
            ],
            source_rows: 2,
            has_source_names: true,
        })));

        assert_eq!(html.matches(r#"name="mapping""#).count(), 2);
        assert!(html.contains(r#"<option value="name" selected>"#), "{html}");
        assert!(html.contains("Internal note"), "{html}");
        assert!(html.contains("old customer"), "{html}");
        // The destination and the source it came from are carried forward, so
        // going back does not lose the file.
        assert!(html.contains(r#"name="csv_data""#), "{html}");
    }

    /// The template step is a chooser with an arrangement, and it shows the
    /// header it would generate rather than describing it.
    #[test]
    fn the_template_step_shows_the_header_it_generates() {
        let html = render_step(&page(Step::Template(TemplateStep {
            table_name: "customers".to_string(),
            rows: vec![
                TemplateRow {
                    index: 0,
                    name: "name".to_string(),
                    chosen: true,
                    required: true,
                    first: true,
                    last: false,
                },
                TemplateRow {
                    index: 1,
                    name: "note".to_string(),
                    chosen: false,
                    required: false,
                    first: false,
                    last: true,
                },
            ],
            header: "\"name\"\n".to_string(),
            chosen: 1,
        })));

        assert!(html.contains("&#34;name&#34;"), "{html}");
        assert_eq!(html.matches(r#"name="template_order""#).count(), 2);
        assert!(html.contains(r#"formaction="/admin/import/template.csv""#), "{html}");
        // The ends of the arrangement have nowhere to move to.
        assert_eq!(html.matches("disabled").count(), 2);
    }

    /// The preview shows the values under the columns they will actually be
    /// written to, says what is being left out, and offers both exits.
    #[test]
    fn the_preview_shows_the_prepared_import_and_both_ways_out() {
        let html = render_step(&page(Step::Preview(PreviewStep {
            table_name: "customers".to_string(),
            columns: strings(&["name", "active"]),
            rows: vec![strings(&["Acme", "true"])],
            hidden_rows: 3,
            source_rows: 4,
            ignored: strings(&["2 (Internal note)"]),
            omitted: strings(&["note"]),
            missing_required: strings(&["company_number"]),
            csv: "\"name\",\"active\"\n\"Acme\",\"true\"\n".to_string(),
        })));

        assert!(html.contains("<th>name</th>"), "{html}");
        assert!(html.contains("<td>Acme</td>"), "{html}");
        assert!(html.contains("2 (Internal note)"), "{html}");
        assert!(html.contains("company_number"), "{html}");
        // Import, and download the very same file.
        assert!(html.contains(r#"hx-post="/admin/import""#), "{html}");
        assert!(html.contains("&#34;name&#34;,&#34;active&#34;"), "{html}");
        // The mapping travels with it, so the download and the import prepare
        // the identical file.
        assert!(html.contains(r#"name="mapping" value="name""#), "{html}");
    }
}
